//! GPUI shell — window chrome and the three-part workspace layout.
//!
//! The title bar holds appearance and window controls. The workspace contains
//! section navigation, the current page, and a resizable form panel.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::base::{Placement, TestSupportExt as _, TooltipOverlay, TooltipRequest};
use gpui_kit::component::Disableable as _;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarGroup, SidebarMenu, SidebarMenuItem,
};

mod artwork;
mod canvas;
mod data;
mod deletion;
mod marlow;
mod motion;
use gpui_kit::AnimationExt as _;
#[cfg(test)]
mod orders;
mod printing;
mod records;
mod tables;
use gpui_kit::component::button::{
    Button, ButtonVariants as _, Toggle, ToggleGroup, ToggleVariants as _,
};
use gpui_kit::component::chart::AreaChart;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::color_picker::{ColorPickerEvent, ColorPickerState};
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::input::{
    Input, InputEvent, InputGroup, InputState, Textarea, TextareaState,
};
use gpui_kit::component::radio::Radio;
use gpui_kit::component::separator::Separator;
use gpui_kit::component::{
    ActiveTheme as _, ElementExt as _, Icon, Sizable as _, status_bar::StatusBar, tooltip::Tooltip,
    window_corner_radii,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Bounds, Context, CursorStyle, ElementId, Entity, ExternalPaths,
    Focusable as _, FontWeight, Hsla, Image, ImageFormat, ImageSource, InteractiveElement as _,
    IntoElement, KeyUpEvent, MouseButton, ObjectFit, ParentElement as _, PathPromptOptions, Pixels,
    Point, Render, ScrollDelta, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Subscription, Window, WindowControlArea, deferred, div, img, px, relative,
    rems, svg,
};
use kemxtri_artwork::{ArtworkDto, ArtworkFileDto, ArtworkFitDto, ArtworkKindDto};
use kemxtri_dataset::{
    ColumnInput, ColumnKindDto, DataDto, DataSourceDto, RowDto, TablePreviewDto,
};
use kemxtri_export::ScopeDto;
use kemxtri_host::error::MessageDto;
use kemxtri_host::workflows::canvas::PresetDto;
use kemxtri_host::workflows::dashboard::DashboardOverview;
use kemxtri_host::workflows::generate::{GeneratePlanDto, SheetRangeDto};
use kemxtri_host::workflows::project_file::{ProjectFileSummaryDto, suggested_filename};
use kemxtri_merge::{AlignDto, ColorDto, ElementDto, ElementKindDto, FontDto, GuideDto};
use kemxtri_projects::{
    ProjectDto, ProjectInput, SecurityCutDto, WristbandDto, WristbandInput, WristbandStatusDto,
};
use tables::{Column, TableKind, TableState};

use crate::i18n::{self, Lang};
use crate::service::Service;
use crate::settings::{AppMode, Settings, ThemeChoice};

/// The brand wordmark's native aspect from `brand/logo.svg`
/// (viewBox 3027.006 × 512); every rendering derives its other
/// dimension from this so the glyphs are never stretched.
const LOGO_ASPECT: f32 = 3027.006 / 512.;
/// Console and Studio use the same header and sidebar dimensions.
const TITLE_BAR_H: Pixels = px(56.);
const STATUS_BAR_H: Pixels = px(28.);
const TITLE_BAR_BORDER_H: Pixels = px(1.);
const LOGO_HEIGHT: Pixels = px(20.);
const SIDEBAR_WIDTH: f32 = 248.;
const CONTROL_WIDTH: Pixels = px(32.);
const SIDE_PANE_WIDTH: Pixels = px(SIDEBAR_WIDTH);
const PANEL_MIN_WIDTH: f32 = 256.;
const PANEL_MAX_WIDTH: f32 = 512.;
const PANEL_STEP: f32 = 64.;
/// How long the pointer must dwell on a workspace edge before its
/// peek pane opens, so merely passing by does not trigger it.
const PEEK_DELAY: Duration = Duration::from_millis(1000);

#[derive(Clone, Copy, PartialEq, Eq)]
enum PeekSide {
    Sidebar,
    Panel,
}

fn snap_panel_width(raw: f32) -> f32 {
    let clamped = raw.clamp(PANEL_MIN_WIDTH, PANEL_MAX_WIDTH);
    let steps = ((clamped - PANEL_MIN_WIDTH) / PANEL_STEP).round();
    PANEL_MIN_WIDTH + steps * PANEL_STEP
}

gpui_kit::actions!(kemxtri, [ToggleSidebar, TogglePanel]);

fn control_label(key: &str) -> SharedString {
    i18n::translate(Lang::En, key, &[]).into()
}

fn control_label_n(key: &str, count: u32) -> SharedString {
    i18n::translate(Lang::En, key, &[("count", i18n::P::N(count as f64))]).into()
}

fn control_label_with(key: &str, name: &str, value: &str) -> SharedString {
    i18n::translate(Lang::En, key, &[(name, i18n::P::S(value))]).into()
}

fn theme_icon(choice: ThemeChoice) -> CatalogIcon {
    match choice {
        ThemeChoice::Light => CatalogIcon::Sun,
        ThemeChoice::Dark => CatalogIcon::Moon,
        ThemeChoice::System => CatalogIcon::Monitor,
    }
}

fn theme_label(choice: ThemeChoice) -> SharedString {
    control_label(match choice {
        ThemeChoice::Light => "settings.light",
        ThemeChoice::Dark => "settings.dark",
        ThemeChoice::System => "settings.system",
    })
}

/// Workspace sections reachable from the Sidebar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SidebarSection {
    Projects,
    CodeRegistry,
    History,
    Settings,
}

impl SidebarSection {
    fn title_key(self) -> &'static str {
        match self {
            Self::Projects => "nav.projectsSection",
            Self::CodeRegistry => "nav.codeRegistry",
            Self::History => "nav.history",
            Self::Settings => "nav.settings",
        }
    }

    fn description_key(self) -> &'static str {
        match self {
            Self::Projects => "projects.description",
            Self::CodeRegistry => "registry.description",
            Self::History => "history.description",
            Self::Settings => "settings.themeText",
        }
    }

    fn icon(self) -> CatalogIcon {
        match self {
            Self::Projects => CatalogIcon::FolderKanban,
            Self::CodeRegistry => CatalogIcon::DatabaseSearch,
            Self::History => CatalogIcon::Clock,
            Self::Settings => CatalogIcon::Settings,
        }
    }
}

/// Time range for the dashboard's material chart.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum ChartRange {
    #[default]
    Last90,
    Last30,
    Last7,
}

impl ChartRange {
    fn label_key(self) -> &'static str {
        match self {
            Self::Last90 => "dashboard.chart.last90",
            Self::Last30 => "dashboard.chart.last30",
            Self::Last7 => "dashboard.chart.last7",
        }
    }

    fn days(self) -> i64 {
        match self {
            Self::Last90 => 90,
            Self::Last30 => 30,
            Self::Last7 => 7,
        }
    }

    const ALL: [Self; 3] = [Self::Last90, Self::Last30, Self::Last7];
}

/// One material series of the projects chart.
#[derive(Clone)]
struct MaterialSeriesInfo {
    name: SharedString,
    total: u32,
    color: Hsla,
}

/// One day on the projects chart, with one value per material series.
#[derive(Clone)]
struct MaterialDay {
    label: SharedString,
    values: Vec<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProjectTableStatus {
    Empty,
    InProgress,
    ReadyToExport,
    Exported,
}

impl ProjectTableStatus {
    fn label_key(self) -> &'static str {
        match self {
            Self::Empty => "projects.status.empty",
            Self::InProgress => "projects.status.inProgress",
            Self::ReadyToExport => "projects.status.readyToExport",
            Self::Exported => "projects.status.exported",
        }
    }
}

#[derive(Clone, Copy)]
enum WristbandFile {
    Artwork,
    Data,
}

struct PendingArtwork {
    path: String,
    info: ArtworkFileDto,
    image: Option<Arc<Image>>,
    // Dropping the draft or changing fit cancels delivery of the old render.
    preview_task: gpui_kit::Task<()>,
}

/// An in-progress drag of canvas elements (mm positions at drag start).
struct CanvasDrag {
    rotate_on_click: Option<usize>,
    moved: bool,
    horizontal_lock: Option<bool>,
    handle: Option<(usize, ElementDto)>,
    indices: Vec<usize>,
    start: Point<Pixels>,
    orig: Vec<(f64, f64)>,
}

/// An in-progress rotation of one canvas element (screen angles in degrees,
/// y down, so the element's own +x axis sits at `-rotation_deg`).
struct CanvasRotate {
    ix: usize,
    centre_mm: (f64, f64),
    start_screen_deg: f64,
    orig_deg: f64,
}

/// An in-progress guideline drag: either creating one from a ruler (its
/// live position is the draft) or moving an existing one by index.
enum CanvasGuideDrag {
    Creating { vertical: bool },
    Moving { ix: usize, checkpointed: bool },
}

/// One stop in the Back/Forward history: the page shown, plus the
/// wizard step when the stop is a wristband page.
#[derive(Clone, PartialEq, Eq)]
struct NavLocation {
    section: SidebarSection,
    project: Option<String>,
    wristband: Option<String>,
    wizard_step: WizardStep,
}

impl NavLocation {
    fn root(section: SidebarSection) -> Self {
        Self {
            section,
            project: None,
            wristband: None,
            wizard_step: WizardStep::Artwork,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum WizardStep {
    #[default]
    Artwork,
    Data,
    Canvas,
    Preview,
}

impl WizardStep {
    const ALL: [Self; 4] = [Self::Artwork, Self::Data, Self::Canvas, Self::Preview];

    fn label_key(self) -> &'static str {
        match self {
            Self::Artwork => "projects.detail.artwork",
            Self::Data => "projects.detail.data",
            Self::Canvas => "canvas.canvas",
            Self::Preview => "wizard.previewMerge",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum CanvasTool {
    #[default]
    Select,
    Hand,
}

/// A right-click menu opened on the canvas, positioned relative to
/// the editor section's top-left, over an element or empty canvas.
#[derive(Clone, Copy)]
struct CanvasContext {
    x: f32,
    y: f32,
    element: Option<usize>,
    /// The click point in wristband millimetres, for adding at a point.
    mm: Option<(f64, f64)>,
}

const CANVAS_VIEWPORT_H: f64 = 360.0;
const CANVAS_FIT_PAD: f64 = 96.0;
const CANVAS_ACTUAL_WIDTH_PX: f64 = 850.0;

struct PendingDataImport {
    path: String,
    preview: TablePreviewDto,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DataCreateKind {
    Uid,
    Sequential,
    Static,
}

struct CanvasDraft {
    saved: Vec<ElementDto>,
    elements: Vec<ElementDto>,
    saved_guides: Vec<GuideDto>,
    guides: Vec<GuideDto>,
}

#[derive(Clone)]
struct ProjectTableRow {
    id: String,
    name: SharedString,
    organizer: SharedString,
    material: SharedString,
    quantity: SharedString,
    status: ProjectTableStatus,
}

fn pointer_menu_item(label: SharedString) -> PopupMenuItem {
    // The Kit styles the menu row internally. An out-of-flow icon supplies
    // its cursor hitbox while the row still owns rendering and activation.
    PopupMenuItem::new(label).icon(
        Icon::empty()
            .absolute()
            .inset_0()
            .size_full()
            .cursor_pointer(),
    )
}

fn pointer_checked_menu_item(
    label: SharedString,
    checked: bool,
    has_check_column: bool,
) -> PopupMenuItem {
    PopupMenuItem::element({
        let label = label.clone();
        move |_, _| {
            // Cover the Kit's row padding and optional leading check slot.
            let leading = if has_check_column { -1.5 } else { -0.5 };
            div()
                .relative()
                .flex()
                .flex_1()
                .min_w_0()
                .h(rems(1.625))
                .items_center()
                .child(div().flex_1().min_w_0().truncate().child(label.clone()))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .left(rems(leading))
                        .right(rems(-0.5))
                        .cursor_pointer(),
                )
        }
    })
    .accessibility_label(label)
    .checked(checked)
}

fn theme_options(mut menu: PopupMenu, shell: &Entity<Shell>, theme: ThemeChoice) -> PopupMenu {
    for choice in [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark] {
        let shell = shell.clone();
        menu = menu.item(
            pointer_checked_menu_item(theme_label(choice), choice == theme, true).on_click(
                move |_, window, cx| shell.update(cx, |s, cx| s.set_theme(choice, window, cx)),
            ),
        );
    }
    menu
}

fn appearance_menu(shell: &Entity<Shell>, theme: ThemeChoice) -> impl IntoElement {
    let shell = shell.clone();
    Button::new("appearance-menu")
        .cursor_pointer()
        .ghost()
        .w(CONTROL_WIDTH)
        .h(TITLE_BAR_H - TITLE_BAR_BORDER_H)
        .icon(theme_icon(theme))
        .accessibility_label(control_label("settings.theme"))
        .tooltip(control_label("settings.theme"))
        .dropdown_menu(move |menu, _, _| theme_options(menu, &shell, theme))
}

fn brand_logo(id: &'static str, color: Hsla) -> impl IntoElement {
    svg()
        .path("brand/logo.svg")
        .id(id)
        .test_support()
        .w(LOGO_HEIGHT * LOGO_ASPECT)
        .h(LOGO_HEIGHT)
        .text_color(color)
}

fn sidebar_toggle(open: bool) -> (CatalogIcon, SharedString) {
    let (icon, key) = if open {
        (CatalogIcon::PanelLeftClose, "sidebar.hide")
    } else {
        (CatalogIcon::PanelLeftOpen, "sidebar.show")
    };
    (icon, control_label(key))
}

fn mode_switch(mode: AppMode, shell: &Entity<Shell>) -> impl IntoElement {
    let shell = shell.clone();
    ToggleGroup::new("app-mode")
        .w_full()
        .outline()
        .single()
        .segmented()
        .children(
            [
                (AppMode::Console, "mode.console"),
                (AppMode::Studio, "mode.studio"),
            ]
            .into_iter()
            .map(|(value, key)| {
                Toggle::new(key)
                    .flex_1()
                    .label(control_label(key))
                    .cursor_pointer()
                    .checked(mode == value)
            }),
        )
        .on_click(move |states, _, cx| {
            if let Some(ix) = states.iter().position(|checked| *checked) {
                shell.update(cx, |s, cx| {
                    s.set_mode([AppMode::Console, AppMode::Studio][ix], cx)
                });
            }
        })
}

fn workspace_sidebar(
    view: &PageView,
    cx: &App,
    shell: &Entity<Shell>,
    id: &'static str,
    collapsed: bool,
) -> impl IntoElement {
    let recent: Vec<_> = view
        .projects
        .iter()
        .filter(|project| !project.archived)
        .take(5)
        .collect();
    let current = view.open_project.map(|project| project.id.as_str());
    let in_recent = recent
        .iter()
        .any(|project| Some(project.id.as_str()) == current);
    let menu = SidebarMenu::new().gap_1().children(
        [
            (SidebarSection::Projects, "sidebar-projects"),
            (SidebarSection::CodeRegistry, "sidebar-code-registry"),
            (SidebarSection::History, "sidebar-history"),
        ]
        .map(|(item, id)| {
            let shell = shell.clone();
            SidebarMenuItem::new(control_label(item.title_key()))
                .id(id)
                .cursor_pointer()
                .icon(item.icon())
                .rounded(crate::theme::RADIUS)
                .text_size(rems(0.8125))
                .text_color(cx.theme().sidebar_foreground)
                .active(item == view.section && !in_recent)
                .on_click(move |_, _, cx| shell.update(cx, |s, cx| s.open_section(item, cx)))
        }),
    );
    Sidebar::new(id)
        .collapsible(SidebarCollapsible::Offcanvas)
        .collapsed(collapsed)
        .w(SIDE_PANE_WIDTH)
        .h_full()
        .header(
            div()
                .id("current-module")
                .test_support()
                .flex()
                .items_center()
                .w_full()
                .child(mode_switch(AppMode::Studio, shell)),
        )
        .child(SidebarGroup::new(control_label("sidebar.production")).child(menu))
        .when(!recent.is_empty(), |sidebar| {
            sidebar.child(
                SidebarGroup::new(control_label("sidebar.recentProjects")).child(
                    SidebarMenu::new()
                        .gap_1()
                        .children(recent.into_iter().map(|project| {
                            let shell = shell.clone();
                            let project_id = project.id.clone();
                            SidebarMenuItem::new(project.name.clone())
                                .id(SharedString::from(format!("recent-project-{project_id}")))
                                .icon(CatalogIcon::FolderOpen)
                                .rounded(crate::theme::RADIUS)
                                .text_size(rems(0.8125))
                                .active(Some(project.id.as_str()) == current)
                                .disable(view.editing_form)
                                .when(!view.editing_form, |item| item.cursor_pointer())
                                .on_click(move |_, _, cx| {
                                    shell.update(cx, |s, cx| s.open_project(project_id.clone(), cx))
                                })
                        })),
                ),
            )
        })
        .footer({
            let shell = shell.clone();
            Button::new("sidebar-settings")
                .ghost()
                .w_full()
                .justify_start()
                .cursor_pointer()
                .icon(CatalogIcon::Settings)
                .label(control_label("nav.settings"))
                .when(view.section == SidebarSection::Settings, |b| {
                    b.bg(cx.theme().sidebar_accent)
                })
                .on_click(move |_, _, cx| {
                    shell.update(cx, |s, cx| s.open_section(SidebarSection::Settings, cx))
                })
        })
}

fn page_heading(
    id: &'static str,
    title: SharedString,
    subtitle: SharedString,
    cx: &App,
) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .child(
            div()
                .id(SharedString::from(format!("{id}-title")))
                .test_support()
                .font_family(crate::theme::display_font())
                .text_size(rems(1.125))
                .line_height(rems(1.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().foreground)
                .child(title),
        )
        .child(
            div()
                .id(SharedString::from(format!("{id}-subtitle")))
                .test_support()
                .text_xs()
                .line_height(rems(1.25))
                .text_color(cx.theme().muted_foreground)
                .child(subtitle),
        )
}

fn section_header(
    title: SharedString,
    description: Option<SharedString>,
    action: impl IntoElement,
    cx: &App,
) -> gpui_kit::Div {
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap_4()
        .w_full()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_family(crate::theme::display_font())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                        .child(title),
                )
                .when_some(description, |header, description| {
                    header.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(description),
                    )
                }),
        )
        .child(action)
}

fn metric_card(
    id: &'static str,
    icon: CatalogIcon,
    label: SharedString,
    value: Option<u32>,
    description: Option<SharedString>,
    note: SharedString,
    cx: &App,
) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    div()
        .id(id)
        .test_support()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .py_3()
        .gap_0p5()
        .px_4()
        .min_h(if description.is_some() {
            rems(7.375)
        } else {
            rems(6.)
        })
        .justify_between()
        .rounded(cx.theme().radius)
        .bg(cx.theme().group_box)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .text_xs()
                .text_color(muted)
                .child(label)
                .child(Icon::new(icon).small().text_color(cx.theme().primary)),
        )
        .child(
            div()
                .font_features(crate::theme::tabular_numbers())
                .font_family(crate::theme::display_font())
                .text_2xl()
                .line_height(rems(1.75))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().group_box_foreground)
                .child(
                    value
                        .map(|n| i18n::count_format(Lang::En, n.into()))
                        .unwrap_or_else(|| "-".into()),
                ),
        )
        .when_some(description, |card, text| {
            card.child(div().text_xs().line_height(rems(1.25)).child(text))
        })
        .child(
            div()
                .text_xs()
                .line_height(rems(1.))
                .text_color(muted)
                .child(note),
        )
}

fn chart_range_tabs(selected: ChartRange, _cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let shell = shell.clone();
    div().child(
        ToggleGroup::new("dashboard-range")
            .outline()
            .single()
            .segmented()
            .w(rems(15.75))
            .children(ChartRange::ALL.into_iter().enumerate().map(|(ix, range)| {
                Toggle::new(("dashboard-range", ix))
                    .flex_1()
                    .cursor_pointer()
                    .label(control_label(range.label_key()))
                    .checked(range == selected)
            }))
            .on_click(move |states, _, cx| {
                if let Some(ix) = states.iter().position(|state| *state) {
                    let range = ChartRange::ALL[ix];
                    shell.update(cx, |this, cx| this.set_dashboard_range(range, cx));
                }
            }),
    )
}

fn nice_chart_max(max: f64) -> f64 {
    if max <= 0.0 {
        return 1.0;
    }
    let magnitude = 10f64.powf(max.log10().floor());
    let normalized = max / magnitude;
    let nice = if normalized <= 1.0 {
        1.0
    } else if normalized <= 2.0 {
        2.0
    } else if normalized <= 2.5 {
        2.5
    } else if normalized <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * magnitude
}

fn range_dates(range: ChartRange) -> Vec<(String, SharedString)> {
    let today = kemxtri_host::startup::local_now().date();
    (0..range.days())
        .rev()
        .map(|offset| {
            let date = today
                .checked_sub(time::Duration::days(offset))
                .unwrap_or(today);
            let key = format!(
                "{:04}-{:02}-{:02}",
                date.year(),
                u8::from(date.month()),
                date.day()
            );
            let label = format!(
                "{} {}",
                i18n::month_short(Lang::En, u8::from(date.month())),
                date.day()
            );
            (key, label.into())
        })
        .collect()
}

fn material_series(
    overview: &DashboardOverview,
    range: ChartRange,
    cx: &App,
) -> (Vec<MaterialSeriesInfo>, Vec<MaterialDay>, f64) {
    let t = cx.theme();
    let palette = [t.info, t.primary, t.chart_2, t.chart_3, t.chart_1];
    let dates = range_dates(range);
    let cutoff = dates.first().map(|(key, _)| key.as_str()).unwrap_or("");
    let mut totals: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    let mut by_key: std::collections::HashMap<(String, String), u32> =
        std::collections::HashMap::new();
    for row in &overview.material_days {
        if row.date.as_str() >= cutoff {
            *totals.entry(row.material.clone()).or_default() += row.wristbands;
            by_key.insert((row.material.clone(), row.date.clone()), row.wristbands);
        }
    }
    let mut materials: Vec<(String, u32)> = totals.into_iter().collect();
    materials.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let series: Vec<MaterialSeriesInfo> = materials
        .iter()
        .enumerate()
        .map(|(index, (name, total))| MaterialSeriesInfo {
            name: name.clone().into(),
            total: *total,
            color: palette[index % palette.len()],
        })
        .collect();
    let days: Vec<MaterialDay> = dates
        .into_iter()
        .map(|(key, label)| MaterialDay {
            label,
            values: materials
                .iter()
                .map(|(name, _)| {
                    by_key
                        .get(&(name.clone(), key.clone()))
                        .copied()
                        .unwrap_or(0) as f64
                })
                .collect(),
        })
        .collect();
    let max = days
        .iter()
        .flat_map(|day| day.values.iter().copied())
        .fold(0.0, f64::max);
    (series, days, max)
}

fn material_chart(
    series: &[MaterialSeriesInfo],
    days: &[MaterialDay],
    max: f64,
) -> impl IntoElement {
    let mut chart = AreaChart::new(days.to_vec())
        .id("projects-material-chart")
        .x(|day| day.label.clone());
    for (index, info) in series.iter().enumerate() {
        let color = info.color;
        chart = chart
            .y(move |day| day.values[index])
            .stroke(color)
            .fill(color.opacity(0.09))
            .name(info.name.clone());
    }
    chart
        .natural()
        .appear_key(days.len())
        .x_axis(true)
        .y_axis(true)
        .y_domain(0.0, nice_chart_max(max))
        .y_padding(0., 0.)
        .y_tick_count(4)
        .y_tick_format(|value| i18n::count_format(Lang::En, value.round()))
        .x_tick_count(6)
        .grid(true)
        .grid_dashed(false)
        .tooltip_value(|_, _, value| i18n::count_format(Lang::En, value).into())
        .accessibility_label(control_label("projects.chart.title"))
}

fn projects_chart_card(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let fg = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    let range = view.range;
    let (series, days, max) = match view.dashboard {
        Some(overview) => material_series(overview, range, cx),
        None => (Vec::new(), Vec::new(), 0.0),
    };
    let range_label = control_label(range.label_key()).to_lowercase();
    let subtitle = control_label_with("projects.chart.subtitle", "range", &range_label);
    let empty = series.is_empty() || days.is_empty() || max <= 0.0;

    div()
        .id("projects-chart-card")
        .test_support()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .when(view.compact_projects_chart, |chart| chart.gap_2().p_3())
        .w_full()
        .bg(cx.theme().group_box)
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            section_header(
                control_label("projects.chart.title"),
                Some(subtitle),
                chart_range_tabs(range, cx, shell),
                cx,
            )
            .items_center()
            .flex_wrap()
            .gap_2(),
        )
        .when(!empty, |this| {
            this.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x_4()
                    .gap_y_1()
                    .children(series.iter().map(|info| {
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .child(div().size_2().rounded_full().bg(info.color))
                            .child(div().text_color(muted).child(info.name.clone()))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(i18n::count_format(Lang::En, info.total.into())),
                            )
                    })),
            )
        })
        .child(
            div()
                .w_full()
                .when(empty, |this| {
                    this.flex()
                        .flex_col()
                        .items_center()
                        .py_4()
                        .gap_1()
                        .when(view.dashboard.is_some(), |this| {
                            this.child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(fg)
                                    .child(control_label("projects.chart.emptyTitle")),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(control_label("projects.chart.emptyDescription")),
                            )
                        })
                        .when(view.dashboard.is_none(), |this| {
                            this.text_sm()
                                .text_color(muted)
                                .child(control_label("projects.chart.unavailable"))
                        })
                })
                .when(!empty, |this| {
                    this.h(if view.compact_projects_chart {
                        rems(7.)
                    } else {
                        rems(10.)
                    })
                    .child(material_chart(&series, &days, max))
                }),
        )
}

fn distinct_materials(wristbands: &[WristbandDto]) -> Vec<String> {
    let mut names: Vec<String> = wristbands
        .iter()
        .filter(|item| !item.archived)
        .map(|item| item.material.trim().to_owned())
        .filter(|material| !material.is_empty())
        .collect();
    names.sort();
    names.dedup();
    if names.is_empty() {
        names = vec![
            "Art Paper".to_owned(),
            "LMO Paper".to_owned(),
            "Tyvek Paper".to_owned(),
        ];
    }
    names
}

fn distinct_organizers(projects: &[ProjectDto]) -> Vec<String> {
    let mut names: Vec<String> = projects
        .iter()
        .map(|project| project.organizer.trim().to_owned())
        .filter(|organizer| !organizer.is_empty())
        .collect();
    names.sort();
    names.dedup();
    names
}

fn listed_projects(projects: &[ProjectDto], archived: bool) -> Vec<&ProjectDto> {
    let mut rows: Vec<_> = projects.iter().filter(|p| p.archived == archived).collect();
    rows.sort_by(|a, b| b.updated_at_ms.total_cmp(&a.updated_at_ms));
    rows
}

fn project_table_rows(
    projects: &[&ProjectDto],
    wristbands: &[WristbandDto],
) -> Vec<ProjectTableRow> {
    projects
        .iter()
        .map(|project| {
            let items: Vec<&WristbandDto> = wristbands
                .iter()
                .filter(|item| item.project_id == project.id && !item.archived)
                .collect();
            let mut materials: Vec<&str> = items
                .iter()
                .map(|item| item.material.trim())
                .filter(|material| !material.is_empty())
                .collect();
            materials.sort_unstable();
            materials.dedup();
            let quantity: u32 = items.iter().map(|item| item.quantity).sum();
            let exported = items
                .iter()
                .filter(|item| item.status == WristbandStatusDto::Exported)
                .count();
            let status = if items.is_empty() {
                ProjectTableStatus::Empty
            } else if exported == items.len() {
                ProjectTableStatus::Exported
            } else if items
                .iter()
                .any(|item| item.status == WristbandStatusDto::InProgress)
            {
                ProjectTableStatus::InProgress
            } else {
                ProjectTableStatus::ReadyToExport
            };
            ProjectTableRow {
                id: project.id.clone(),
                name: project.name.clone().into(),
                organizer: dash_or(&project.organizer),
                material: if materials.is_empty() {
                    "-".into()
                } else {
                    materials.join(", ").into()
                },
                quantity: i18n::count_format(Lang::En, quantity as f64).into(),
                status,
            }
        })
        .collect()
}

fn dash_or(text: &str) -> SharedString {
    let text = text.trim();
    if text.is_empty() {
        "-".into()
    } else {
        text.to_string().into()
    }
}

fn project_status_badge(status: ProjectTableStatus, cx: &App) -> impl IntoElement {
    let color = match status {
        ProjectTableStatus::Exported => cx.theme().success,
        ProjectTableStatus::InProgress => cx.theme().warning,
        ProjectTableStatus::ReadyToExport => cx.theme().info,
        ProjectTableStatus::Empty => cx.theme().muted_foreground,
    };
    status_badge(control_label(status.label_key()), color)
}

fn status_badge(label: SharedString, color: Hsla) -> impl IntoElement {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(5.))
        .px(px(6.))
        .h(px(19.))
        .rounded(crate::theme::RADIUS)
        .bg(color.opacity(0.13))
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(div().size_1p5().rounded_full().bg(color))
        .child(label)
}

fn table_header_cell(label: SharedString, width: Option<Pixels>, cx: &App) -> gpui_kit::Div {
    div()
        .when_some(width, |this, width| this.w(width).flex_shrink_0())
        .when(width.is_none(), |this| this.flex_1().min_w(px(0.)))
        .flex()
        .items_center()
        .justify_start()
        .text_left()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(label)
}

fn table_number_cell(value: SharedString, width: Pixels, cx: &App) -> gpui_kit::Div {
    div()
        .w(width)
        .flex_shrink_0()
        .flex()
        .justify_end()
        .text_right()
        .text_size(rems(0.8125))
        .font_family(crate::theme::MONO)
        .font_features(crate::theme::tabular_numbers())
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().foreground)
        .child(value)
}

fn projects_table_toolbar(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let new_shell = shell.clone();
    let import_shell = shell.clone();
    let import_pending = view.project_transfer.pending();
    let add = Button::new("projects-add")
        .cursor_pointer()
        .when_some(
            view.page_focus.filter(|f| f.id == "projects-add"),
            |b, f| b.track_focus(&f.handle),
        )
        .primary()
        .icon(CatalogIcon::Plus)
        .label(control_label("projects.table.add"))
        .dropdown_menu_with_anchor(gpui_kit::Anchor::TopRight, move |menu, _, _| {
            let new_shell = new_shell.clone();
            let item_shell = import_shell.clone();
            let new_item = pointer_menu_item(control_label("projects.table.new")).on_click(
                move |_, window, cx| {
                    new_shell.update(cx, |this, cx| this.open_new_project_form(window, cx));
                },
            );
            let import_item = if import_pending {
                PopupMenuItem::new(control_label("projectFile.chooseImport"))
                    .disabled(true)
                    .on_click(move |_, _, cx| item_shell.update(cx, Shell::choose_project_import))
            } else {
                pointer_menu_item(control_label("projectFile.chooseImport"))
                    .on_click(move |_, _, cx| item_shell.update(cx, Shell::choose_project_import))
            };
            menu.item(new_item).item(import_item)
        });
    let actions = TableKind::Projects
        .actions(view.project_table, shell)
        .flex_wrap()
        .children([add]);

    section_header(control_label("projects.table.title"), None, actions, cx)
        .items_center()
        .flex_wrap()
        .pb_4()
}

fn projects_table_row(
    row: &ProjectTableRow,
    view: &PageView,
    last: bool,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let border = cx.theme().border;
    let selected = view.project_table.selected.contains(&row.id);
    let hover = cx.theme().muted.opacity(0.5);
    let selected_bg = cx.theme().accent;
    let muted = cx.theme().muted_foreground;
    let open_shell = shell.clone();
    let open_id = row.id.clone();
    let ring = cx.theme().ring;
    let content = div()
        .id(SharedString::from(format!("projects-row-open-{}", row.id)))
        .cursor_pointer()
        .test_support()
        .focusable()
        .tab_stop(true)
        .when_some(view.page_focus.filter(|f| f.id == row.id), |row, focus| {
            row.track_focus(&focus.handle)
        })
        .role(gpui_kit::Role::Row)
        .aria_label(control_label_with("projects.table.open", "name", &row.name))
        .flex()
        .flex_1()
        .h_full()
        .min_w_0()
        .gap_3()
        .items_center()
        .border_t_1()
        .border_b_1()
        .border_color(gpui_kit::transparent_black())
        .focus_visible(move |style| style.border_color(ring))
        .on_click(move |_, _, cx| {
            open_shell.update(cx, |this, cx| this.open_project(open_id.clone(), cx));
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_left()
                .text_size(rems(0.8125))
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().foreground)
                .child(row.name.clone()),
        )
        .when(view.project_table.shows(Column::Organizer), |this| {
            this.child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_left()
                    .text_size(rems(0.8125))
                    .text_color(muted)
                    .child(row.organizer.clone()),
            )
        })
        .when(view.project_table.shows(Column::Material), |this| {
            this.child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_left()
                    .text_size(rems(0.8125))
                    .text_color(cx.theme().foreground)
                    .child(row.material.clone()),
            )
        })
        .when(view.project_table.shows(Column::Quantity), |this| {
            this.child(
                table_number_cell(row.quantity.clone(), px(100.), cx)
                    .id(SharedString::from(format!(
                        "projects-row-quantity-{}",
                        row.id
                    )))
                    .test_support(),
            )
        })
        .when(view.project_table.shows(Column::Status), |this| {
            this.child(
                div()
                    .id(SharedString::from(format!(
                        "projects-row-status-{}",
                        row.id
                    )))
                    .test_support()
                    .w(px(130.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_start()
                    .when(view.project_table.shows(Column::Quantity), |cell| {
                        cell.ml_3()
                    })
                    .child(project_status_badge(row.status, cx)),
            )
        });

    div()
        .id(SharedString::from(format!("projects-row-{}", row.id)))
        .test_support()
        .flex()
        .items_center()
        .h_10()
        .px_4()
        .gap_3()
        .when(selected, move |this| this.bg(selected_bg))
        .when(!selected, |row| row.hover(move |style| style.bg(hover)))
        .when(!last, move |this| this.border_b_1().border_color(border))
        .child(TableKind::Projects.row_checkbox(&row.id, &row.name, selected, shell))
        .child(content)
        .child(project_row_menu(row, view, shell))
}

fn project_actions_slot() -> gpui_kit::Div {
    div().w_8().flex_shrink_0()
}

fn project_menu_id(id: &str) -> String {
    format!("projects-row-menu-{id}")
}

fn project_row_menu(
    row: &ProjectTableRow,
    view: &PageView,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let id = row.id.clone();
    let trigger = project_menu_id(&id);
    let label = control_label_with("projects.table.rowActionsFor", "name", &row.name);
    let archived = view.show_archived_projects;
    let shell = shell.clone();

    project_actions_slot().flex().justify_end().child(
        Button::new(SharedString::from(trigger.clone()))
            .cursor_pointer()
            .when_some(
                view.page_focus.filter(|f| f.id == trigger),
                |button, focus| button.track_focus(&focus.handle),
            )
            .small()
            .ghost()
            .icon(CatalogIcon::Ellipsis)
            .accessibility_label(label.clone())
            .tooltip(label)
            .dropdown_menu_with_anchor(gpui_kit::Anchor::TopRight, move |menu, _, _| {
                let edit_shell = shell.clone();
                let edit_id = id.clone();
                let archive_shell = shell.clone();
                let archive_id = id.clone();
                let delete_shell = shell.clone();
                let delete_id = id.clone();
                menu.item(
                    pointer_menu_item(control_label("projects.table.edit")).on_click(
                        move |_, window, cx| {
                            edit_shell.update(cx, |this, cx| {
                                this.open_edit_project_form(&edit_id, window, cx);
                            });
                        },
                    ),
                )
                .item(
                    pointer_menu_item(control_label(if archived {
                        "projects.table.restore"
                    } else {
                        "projects.table.archive"
                    }))
                    .on_click(move |_, _, cx| {
                        archive_shell.update(cx, |this, cx| {
                            this.set_project_archived(&archive_id, !archived, cx);
                        });
                    }),
                )
                .separator()
                .item(
                    pointer_menu_item(control_label("projects.table.delete"))
                        .danger()
                        .on_click(move |_, window, cx| {
                            let shell = delete_shell.clone();
                            let id = delete_id.clone();
                            // Let the menu restore its trigger before the dialog captures focus.
                            window.defer(cx, move |window, cx| {
                                shell.update(cx, |this, cx| {
                                    this.request_delete(TableKind::Projects, Some(&id), window, cx);
                                });
                            });
                        }),
                )
            }),
    )
}

fn wristband_menu_id(id: &str) -> String {
    format!("detail-row-menu-{id}")
}

fn wristband_row_menu(
    item: &WristbandDto,
    view: &PageView,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let id = item.id.clone();
    let trigger = wristband_menu_id(&id);
    let label = control_label_with("projects.table.rowActionsFor", "name", &item.name);
    let archived = item.archived;
    let shell = shell.clone();

    div().w_8().flex_shrink_0().flex().justify_end().child(
        Button::new(SharedString::from(trigger.clone()))
            .cursor_pointer()
            .when_some(
                view.page_focus.filter(|f| f.id == trigger),
                |button, focus| button.track_focus(&focus.handle),
            )
            .small()
            .ghost()
            .icon(CatalogIcon::Ellipsis)
            .accessibility_label(label.clone())
            .tooltip(label)
            .dropdown_menu_with_anchor(gpui_kit::Anchor::TopRight, move |menu, _, _| {
                let edit_shell = shell.clone();
                let edit_id = id.clone();
                let archive_shell = shell.clone();
                let archive_id = id.clone();
                let delete_shell = shell.clone();
                let delete_id = id.clone();
                menu.item(
                    pointer_menu_item(control_label("projects.table.edit")).on_click(
                        move |_, window, cx| {
                            edit_shell.update(cx, |this, cx| {
                                this.open_edit_wristband_form(&edit_id, window, cx);
                            });
                        },
                    ),
                )
                .item(
                    pointer_menu_item(control_label(if archived {
                        "projects.table.restore"
                    } else {
                        "projects.table.archive"
                    }))
                    .on_click(move |_, _, cx| {
                        archive_shell.update(cx, |this, cx| {
                            this.set_wristband_archived(&archive_id, !archived, cx);
                        });
                    }),
                )
                .separator()
                .item(
                    pointer_menu_item(control_label("projects.table.delete"))
                        .danger()
                        .on_click(move |_, window, cx| {
                            let shell = delete_shell.clone();
                            let id = delete_id.clone();
                            // Let the menu restore its trigger before the dialog captures focus.
                            window.defer(cx, move |window, cx| {
                                shell.update(cx, |this, cx| {
                                    this.request_delete(
                                        TableKind::Wristbands,
                                        Some(&id),
                                        window,
                                        cx,
                                    );
                                });
                            });
                        }),
                )
            }),
    )
}

fn is_project_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("kemxtri"))
}

struct PageFocus {
    id: String,
    handle: gpui_kit::FocusHandle,
    pending: bool,
}

impl PageFocus {
    fn new(id: impl Into<String>, cx: &App) -> Self {
        Self {
            id: id.into(),
            handle: cx.focus_handle().tab_stop(true),
            pending: true,
        }
    }
}

enum ProjectTransfer {
    Idle,
    Busy(&'static str),
    Review(PathBuf, ProjectFileSummaryDto),
    Finished(Result<String, String>),
}

#[derive(PartialEq, Eq)]
enum ProjectForm {
    New,
    Edit(String),
}

#[derive(Clone, PartialEq, Eq)]
enum WristbandForm {
    New,
    Edit(String),
}

impl ProjectTransfer {
    fn pending(&self) -> bool {
        matches!(self, Self::Busy(_) | Self::Review(..))
    }
}

fn project_transfer_feedback(
    transfer: &ProjectTransfer,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let feedback = div().flex().flex_col().gap_2().text_sm();
    match transfer {
        ProjectTransfer::Idle => feedback,
        ProjectTransfer::Busy(label) => feedback.child(control_label(label)),
        ProjectTransfer::Finished(Ok(message)) => feedback
            .text_color(cx.theme().success)
            .child(message.clone()),
        ProjectTransfer::Finished(Err(message)) => feedback
            .text_color(cx.theme().danger)
            .child(message.clone()),
        ProjectTransfer::Review(_, summary) => {
            let confirm = shell.clone();
            let cancel = shell.clone();
            let details = i18n::translate(
                Lang::En,
                "projectFile.contents",
                &[
                    ("name", i18n::P::S(&summary.name)),
                    ("count", i18n::P::N(summary.wristbands.into())),
                ],
            );
            feedback
                .child(details)
                .when_some(summary.existing_name.as_deref(), |this, name| {
                    this.child(control_label_with(
                        "projectFile.confirmReplace",
                        "name",
                        name,
                    ))
                })
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("cancel-project-import")
                                .cursor_pointer()
                                .outline()
                                .label(control_label("common.cancel"))
                                .on_click(move |_, _, cx| {
                                    cancel.update(cx, |this, cx| {
                                        this.project_transfer = ProjectTransfer::Idle;
                                        cx.notify();
                                    })
                                }),
                        )
                        .child(
                            Button::new("confirm-project-import")
                                .cursor_pointer()
                                .when(summary.exists, |this| this.danger())
                                .when(!summary.exists, |this| this.primary())
                                .label(control_label(if summary.exists {
                                    "projects.replace"
                                } else {
                                    "projectFile.import"
                                }))
                                .on_click(move |_, _, cx| {
                                    confirm.update(cx, Shell::confirm_project_import)
                                }),
                        ),
                )
        }
    }
}

fn projects_table_card(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let archived = view.show_archived_projects;
    let projects = listed_projects(view.projects, archived);
    let rows = project_table_rows(view.project_table.visible_rows(&projects), view.wristbands);
    let total_rows = projects.len();
    let ids = rows.iter().map(|row| row.id.clone()).collect();
    let muted = cx.theme().muted_foreground;

    div()
        .id("projects-table")
        .flex()
        .flex_col()
        .w_full()
        .child(projects_table_toolbar(view, cx, shell))
        .when(
            archived || view.projects.iter().any(|p| p.archived),
            |this| {
                let toggle_shell = shell.clone();
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .pb_2()
                        .text_sm()
                        .when(archived, |this| {
                            this.child(control_label("projects.table.archived"))
                        })
                        .child(div().flex_1())
                        .child(
                            Button::new("projects-archive-view")
                                .cursor_pointer()
                                .when_some(
                                    view.page_focus.filter(|f| f.id == "projects-archive-view"),
                                    |button, focus| button.track_focus(&focus.handle),
                                )
                                .ghost()
                                .small()
                                .label(control_label(if archived {
                                    "projects.table.showCurrent"
                                } else {
                                    "projects.table.showArchived"
                                }))
                                .on_click(move |_, _, cx| {
                                    toggle_shell
                                        .update(cx, |this, cx| this.toggle_archived_projects(cx));
                                }),
                        ),
                )
            },
        )
        .when_some(view.project_archive_error, |this, error| {
            this.child(
                div()
                    .pb_2()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(error.to_owned()),
            )
        })
        .when(
            !matches!(view.project_transfer, ProjectTransfer::Idle),
            |this| this.child(project_transfer_feedback(view.project_transfer, cx, shell)),
        )
        .child(
            div()
                .id("projects-table-card")
                .test_support()
                .bg(cx.theme().group_box)
                .w_full()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .overflow_hidden()
                .flex()
                .flex_col()
                .when(total_rows == 0, |p| {
                    p.child(
                        div()
                            .min_h(rems(6.25))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .text_color(muted)
                            .when(!archived && view.projects.is_empty(), |empty| {
                                empty.child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().foreground)
                                        .child(control_label("projects.emptyTitle")),
                                )
                            })
                            .child(control_label(if archived {
                                "projects.table.emptyArchived"
                            } else if view.projects.is_empty() {
                                "projects.table.emptyState"
                            } else {
                                "projects.table.emptyCurrent"
                            })),
                    )
                })
                .when(total_rows > 0, |p| {
                    p.child(
                        div()
                            .id("projects-table-scroll")
                            .overflow_x_scroll()
                            .w_full()
                            .child(
                                div()
                                    .min_w(px(620.))
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .child(TableKind::Projects.header(
                                        view.project_table,
                                        ids,
                                        cx,
                                        shell,
                                    ))
                                    .children(rows.iter().enumerate().map(|(ix, row)| {
                                        projects_table_row(
                                            row,
                                            view,
                                            ix + 1 == rows.len(),
                                            cx,
                                            shell,
                                        )
                                    })),
                            ),
                    )
                    .child(TableKind::Projects.footer(
                        view.project_table,
                        total_rows,
                        cx,
                        shell,
                    ))
                }),
        )
}

fn projects_page(
    view: &PageView,
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let total_units: u32 = view
        .wristbands
        .iter()
        .filter(|item| !item.archived)
        .map(|item| item.quantity)
        .sum();
    let summary = div()
        .flex()
        .gap_3()
        .w_full()
        .child(metric_card(
            "projects-card",
            CatalogIcon::FolderKanban,
            control_label("dashboard.projects"),
            view.dashboard.map(|o| o.total_projects),
            view.dashboard.map(|o| match o.active_projects {
                0 => control_label("dashboard.projectsUpToDate"),
                active => control_label_n("dashboard.projectsActive", active),
            }),
            control_label("projects.card.projectsNote"),
            cx,
        ))
        .child(metric_card(
            "wristbands-card",
            CatalogIcon::Ticket,
            control_label("dashboard.wristbands"),
            Some(total_units),
            view.dashboard.map(|o| match o.wristbands_in_progress {
                0 => control_label("projects.card.wristbandsDone"),
                count => control_label_n("projects.card.wristbandsTrend", count),
            }),
            control_label("projects.card.wristbandsNote"),
            cx,
        ))
        .child(metric_card(
            "sheets-card",
            CatalogIcon::Printer,
            control_label("dashboard.sheets"),
            view.dashboard.map(|o| o.total_sheets),
            view.dashboard.map(|o| {
                control_label_n("projects.card.sheetsTrend", o.sheets_exported_last_30_days)
            }),
            control_label("projects.card.sheetsNote"),
            cx,
        ));
    div()
        .id("projects-page")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .p_6()
                .w_full()
                .child(page_heading(
                    "projects",
                    control_label("nav.projectsSection"),
                    control_label("projects.description"),
                    cx,
                ))
                .child(summary)
                .child(projects_chart_card(view, cx, shell))
                .when_some(view.delete_error, |p, error| {
                    p.child(
                        div()
                            .id("delete-error")
                            .test_support()
                            .text_sm()
                            .text_color(cx.theme().danger)
                            .child(error.to_owned()),
                    )
                })
                .child(projects_table_card(view, cx, shell)),
        )
}

fn wristband_status_badge(status: WristbandStatusDto, cx: &App) -> impl IntoElement {
    project_status_badge(
        match status {
            WristbandStatusDto::InProgress => ProjectTableStatus::InProgress,
            WristbandStatusDto::ReadyToExport => ProjectTableStatus::ReadyToExport,
            WristbandStatusDto::Exported => ProjectTableStatus::Exported,
        },
        cx,
    )
}

fn detail_table_toolbar(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let add_shell = shell.clone();
    let add = Button::new("detail-add-wristband")
        .when_some(
            view.page_focus.filter(|f| f.id == "detail-add-wristband"),
            |b, f| b.track_focus(&f.handle),
        )
        .primary()
        .cursor_pointer()
        .icon(CatalogIcon::Plus)
        .label(control_label("projects.addWristband"))
        .on_click(move |_, window, cx| {
            add_shell.update(cx, |this, cx| this.open_wristband_form(window, cx));
        });

    let export = view.open_project.map(|project| {
        let export_shell = shell.clone();
        let export_id = project.id.clone();
        let export_name = suggested_filename(&project.name);
        Button::new("project-export")
            .when_some(
                view.page_focus.filter(|f| f.id == "project-export"),
                |button, f| button.track_focus(&f.handle),
            )
            .outline()
            .label(control_label("projectFile.export"))
            .disabled(view.project_transfer.pending())
            .when(!view.project_transfer.pending(), |button| {
                button.cursor_pointer()
            })
            .on_click(move |_, _, cx| {
                export_shell.update(cx, |this, cx| {
                    this.choose_project_export(export_id.clone(), &export_name, cx)
                })
            })
    });

    let actions = TableKind::Wristbands
        .actions(view.wristband_table, shell)
        .children(export)
        .child(add);

    div().w_full().pb_4().child(
        section_header(
            control_label("projects.wristbands"),
            None,
            actions.flex_wrap(),
            cx,
        )
        .items_center()
        .flex_wrap(),
    )
}

fn detail_table_row(
    item: &WristbandDto,
    view: &PageView,
    last: bool,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let border = cx.theme().border;
    let selected = view.wristband_table.selected.contains(&item.id);
    let hover = cx.theme().muted.opacity(0.5);
    let selected_bg = cx.theme().accent;
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let open_shell = shell.clone();
    let open_id = item.id.clone();
    let ring = cx.theme().ring;

    div()
        .id(SharedString::from(format!("detail-row-{}", item.id)))
        .test_support()
        .flex()
        .items_center()
        .h_10()
        .px_4()
        .gap_3()
        .when(selected, move |this| this.bg(selected_bg))
        .when(!selected, |row| row.hover(move |style| style.bg(hover)))
        .when(!last, move |this| this.border_b_1().border_color(border))
        .child(TableKind::Wristbands.row_checkbox(&item.id, &item.name, selected, shell))
        .child(
            div()
                .id(SharedString::from(format!("detail-row-open-{}", item.id)))
                .cursor_pointer()
                .test_support()
                .focusable()
                .tab_stop(true)
                .when_some(view.page_focus.filter(|f| f.id == item.id), |row, focus| {
                    row.track_focus(&focus.handle)
                })
                .role(gpui_kit::Role::Button)
                .aria_label(SharedString::from(item.name.clone()))
                .flex_1()
                .min_w_0()
                .truncate()
                .text_left()
                .text_size(rems(0.8125))
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .border_t_1()
                .border_b_1()
                .border_color(gpui_kit::transparent_black())
                .focus_visible(move |style| style.border_color(ring))
                .on_click(move |_, _, cx| {
                    open_shell.update(cx, |this, cx| this.open_wristband(open_id.clone(), cx));
                })
                .child(item.name.clone()),
        )
        .when(view.wristband_table.shows(Column::Description), |this| {
            this.child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_left()
                    .text_size(rems(0.8125))
                    .text_color(muted)
                    .child(dash_or(&item.description)),
            )
        })
        .when(view.wristband_table.shows(Column::Category), |this| {
            this.child(
                div()
                    .w(px(140.))
                    .flex_shrink_0()
                    .truncate()
                    .text_left()
                    .text_size(rems(0.8125))
                    .text_color(muted)
                    .child(SharedString::from(item.category.clone())),
            )
        })
        .when(view.wristband_table.shows(Column::Material), |this| {
            this.child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_left()
                    .text_size(rems(0.8125))
                    .text_color(fg)
                    .child(SharedString::from(if item.material.trim().is_empty() {
                        "-".to_owned()
                    } else {
                        item.material.trim().to_owned()
                    })),
            )
        })
        .when(view.wristband_table.shows(Column::Quantity), |this| {
            this.child(
                table_number_cell(
                    SharedString::from(i18n::count_format(Lang::En, f64::from(item.quantity))),
                    px(100.),
                    cx,
                )
                .id(SharedString::from(format!(
                    "detail-row-quantity-{}",
                    item.id
                )))
                .test_support(),
            )
        })
        .when(view.wristband_table.shows(Column::Status), |this| {
            this.child(
                div()
                    .id(SharedString::from(format!("detail-row-status-{}", item.id)))
                    .test_support()
                    .w(px(130.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_start()
                    .when(view.wristband_table.shows(Column::Quantity), |cell| {
                        cell.ml_3()
                    })
                    .child(wristband_status_badge(item.status, cx)),
            )
        })
        .child(wristband_row_menu(item, view, shell))
}

fn detail_table_card(
    view: &PageView,
    items: &[&WristbandDto],
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let total_rows = items.len();
    let visible = view.wristband_table.visible_rows(items);
    let ids = visible.iter().map(|item| item.id.clone()).collect();
    let muted = cx.theme().muted_foreground;
    let archived = view.show_archived_wristbands;
    let has_archived = view.open_project.is_some_and(|project| {
        view.wristbands
            .iter()
            .any(|item| item.project_id == project.id && item.archived)
    });
    let has_any = view.open_project.is_some_and(|project| {
        view.wristbands
            .iter()
            .any(|item| item.project_id == project.id)
    });

    div()
        .id("project-detail-table")
        .flex()
        .flex_col()
        .w_full()
        .child(detail_table_toolbar(view, cx, shell))
        .when(archived || has_archived, |this| {
            let toggle_shell = shell.clone();
            this.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .pb_2()
                    .text_sm()
                    .when(archived, |this| {
                        this.child(control_label("wristband.archived"))
                    })
                    .child(div().flex_1())
                    .child(
                        Button::new("detail-archive-view")
                            .cursor_pointer()
                            .when_some(
                                view.page_focus.filter(|f| f.id == "detail-archive-view"),
                                |button, focus| button.track_focus(&focus.handle),
                            )
                            .ghost()
                            .small()
                            .label(control_label(if archived {
                                "wristband.showCurrent"
                            } else {
                                "wristband.showArchived"
                            }))
                            .on_click(move |_, _, cx| {
                                toggle_shell
                                    .update(cx, |this, cx| this.toggle_archived_wristbands(cx));
                            }),
                    ),
            )
        })
        .when_some(view.wristband_archive_error, |this, error| {
            this.child(
                div()
                    .pb_2()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(error.to_owned()),
            )
        })
        .child(
            div()
                .id("detail-table-card")
                .test_support()
                .bg(cx.theme().group_box)
                .w_full()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .overflow_hidden()
                .flex()
                .flex_col()
                .when(total_rows == 0, |p| {
                    p.child(
                        div()
                            .min_h(rems(6.25))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .text_color(muted)
                            .child(control_label(if archived {
                                "wristband.emptyArchived"
                            } else if has_any {
                                "wristband.emptyCurrent"
                            } else {
                                "projects.detail.noWristbands"
                            })),
                    )
                })
                .when(total_rows > 0, |p| {
                    p.child(
                        div()
                            .id("detail-table-scroll")
                            .overflow_x_scroll()
                            .w_full()
                            .child(
                                div()
                                    .min_w(px(620.))
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .child(TableKind::Wristbands.header(
                                        view.wristband_table,
                                        ids,
                                        cx,
                                        shell,
                                    ))
                                    .children(visible.iter().enumerate().map(|(ix, item)| {
                                        detail_table_row(
                                            item,
                                            view,
                                            ix + 1 == visible.len(),
                                            cx,
                                            shell,
                                        )
                                    })),
                            ),
                    )
                    .child(TableKind::Wristbands.footer(
                        view.wristband_table,
                        total_rows,
                        cx,
                        shell,
                    ))
                }),
        )
}

fn project_detail_page(
    view: &PageView,
    project: &ProjectDto,
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let items: Vec<&WristbandDto> = view
        .wristbands
        .iter()
        .filter(|item| {
            item.project_id == project.id && item.archived == view.show_archived_wristbands
        })
        .collect();
    let total_quantity: u32 = items.iter().map(|item| item.quantity).sum();
    let exported_count = items
        .iter()
        .filter(|item| item.status == WristbandStatusDto::Exported)
        .count();
    let subtitle: SharedString = {
        let mut parts: Vec<&str> = Vec::new();
        if !project.organizer.trim().is_empty() {
            parts.push(project.organizer.trim());
        }
        if !project.description.trim().is_empty() {
            parts.push(project.description.trim());
        }
        if parts.is_empty() {
            control_label("projects.detail.subtitle")
        } else {
            parts.join(" · ").into()
        }
    };
    div()
        .id("project-detail-page")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .p_6()
                .w_full()
                .child(page_heading(
                    "project-detail",
                    project.name.clone().into(),
                    subtitle,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .w_full()
                        .child(metric_card(
                            "detail-wristbands-card",
                            CatalogIcon::Ticket,
                            control_label("dashboard.wristbands"),
                            Some(items.len() as u32),
                            None,
                            control_label(if view.show_archived_wristbands {
                                "projects.detail.archivedDesigns"
                            } else {
                                "projects.detail.designs"
                            }),
                            cx,
                        ))
                        .child(metric_card(
                            "detail-quantity-card",
                            CatalogIcon::Layers,
                            control_label("projects.table.quantity"),
                            Some(total_quantity),
                            None,
                            control_label("projects.detail.quantityNote"),
                            cx,
                        ))
                        .child(metric_card(
                            "detail-exported-card",
                            CatalogIcon::CircleCheck,
                            control_label("projects.status.exported"),
                            Some(exported_count as u32),
                            None,
                            control_label("projects.detail.exportedNote"),
                            cx,
                        )),
                )
                .when(
                    !matches!(view.project_transfer, ProjectTransfer::Idle),
                    |this| this.child(project_transfer_feedback(view.project_transfer, cx, shell)),
                )
                .when_some(view.delete_error, |p, error| {
                    p.child(
                        div()
                            .id("delete-error")
                            .test_support()
                            .text_sm()
                            .text_color(cx.theme().danger)
                            .child(error.to_owned()),
                    )
                })
                .child(detail_table_card(view, &items, cx, shell)),
        )
}

fn detail_value(
    cx: &App,
    label: SharedString,
    value: SharedString,
    last: bool,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_4()
        .py(gpui_kit::rems(0.625))
        .text_sm()
        .when(!last, |row| {
            row.border_b_1().border_color(cx.theme().border)
        })
        .child(
            div()
                .w(gpui_kit::rems(8.75))
                .flex_shrink_0()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(cx.theme().foreground)
                .child(value),
        )
}

fn wristband_detail_page(
    view: &PageView,
    item: &WristbandDto,
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let border = cx.theme().border;
    let subtitle: SharedString = {
        let mut parts: Vec<&str> = Vec::new();
        if !item.category.trim().is_empty() {
            parts.push(item.category.trim());
        }
        if !item.material.trim().is_empty() {
            parts.push(item.material.trim());
        }
        let quantity = control_label_n("gpui.projects.wristbandCount", item.quantity);
        parts.push(quantity.as_ref());
        parts.join(" · ").into()
    };
    let stepper_shell = shell.clone();
    // Controlled from view.wizard_step each render: set_wizard_step's guard
    // can redirect a click, and the group must show the step it landed on.
    let steps = ToggleGroup::new("wizard-steps")
        .outline()
        .single()
        .segmented()
        .children(WizardStep::ALL.iter().enumerate().map(|(ix, step)| {
            let step = *step;
            let is_current = view.wizard_step == step;
            let is_done = !is_current
                && match step {
                    WizardStep::Artwork => view.detail_artwork.is_some(),
                    WizardStep::Data => view
                        .detail_data
                        .is_some_and(|d| d.source.is_some() && d.row_count > 0),
                    WizardStep::Canvas => view.has_saved_layout && !view.canvas_dirty,
                    WizardStep::Preview => false,
                };
            Toggle::new(("wizard-step", ix))
                .cursor_pointer()
                .when(is_done, |toggle| {
                    toggle.child(
                        div()
                            .id(("step-complete", ix))
                            .test_support()
                            .mr_2()
                            .flex_shrink_0()
                            .child(Icon::new(CatalogIcon::Check))
                            .into_any_element(),
                    )
                })
                .label(control_label(step.label_key()))
                .checked(is_current)
        }))
        .on_click(move |states, _, cx| {
            if let Some(ix) = states.iter().position(|state| *state) {
                let step = WizardStep::ALL[ix];
                stepper_shell.update(cx, |this, cx| this.set_wizard_step(step, cx));
            }
        });
    let stepper = div()
        .flex()
        .items_center()
        .gap_2()
        .px_6()
        .py_3()
        .w_full()
        .flex_shrink_0()
        .border_b_1()
        .border_color(border)
        .bg(cx.theme().background)
        .child(steps);

    let (scroll_id, content) = match view.wizard_step {
        WizardStep::Artwork => (
            "wizard-artwork-scroll",
            artwork::render(view, cx, shell).into_any_element(),
        ),
        WizardStep::Data => (
            "wizard-data-scroll",
            data::render(view, cx, shell).into_any_element(),
        ),
        WizardStep::Canvas => (
            "wizard-canvas-scroll",
            canvas::render(view, cx, shell).into_any_element(),
        ),
        WizardStep::Preview => (
            "wizard-preview-scroll",
            printing::render(view, cx, shell).into_any_element(),
        ),
    };
    let step_body = div()
        .id(scroll_id)
        .test_support()
        .flex_1()
        .min_h_0()
        .when(view.wizard_step == WizardStep::Canvas, |this| {
            this.overflow_hidden()
        })
        .when(view.wizard_step != WizardStep::Canvas, |this| {
            this.overflow_y_scroll()
        })
        .w_full()
        .child(
            div()
                .when(view.wizard_step == WizardStep::Canvas, |this| {
                    this.p_0().h_full().flex().flex_col()
                })
                .when(view.wizard_step == WizardStep::Artwork, |this| {
                    this.p_6().h_full().flex().flex_col()
                })
                .when(view.wizard_step == WizardStep::Data, |this| {
                    this.p_6().min_h_full().flex().flex_col()
                })
                .when(view.wizard_step == WizardStep::Preview, |this| {
                    this.p_6().min_h_full().flex().flex_col()
                })
                .child(content),
        );

    div()
        .id("wristband-detail-page")
        .when_some(
            view.page_focus.filter(|f| f.id == "wristband-detail-page"),
            |page, f| page.track_focus(&f.handle),
        )
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .w_full()
        .bg(cx.theme().background)
        .child(
            div()
                .px_6()
                .pt_4()
                .w_full()
                .flex_shrink_0()
                .child(page_heading(
                    "wristband-detail",
                    item.name.clone().into(),
                    subtitle,
                    cx,
                )),
        )
        .child(stepper)
        .child(step_body)
}

struct PageView<'a> {
    records: &'a Entity<records::Records>,
    editing_form: bool,
    compact_projects_chart: bool,
    delete_error: Option<&'a str>,
    page_focus: Option<&'a PageFocus>,
    project_transfer: &'a ProjectTransfer,
    show_archived_projects: bool,
    project_archive_error: Option<&'a str>,
    show_archived_wristbands: bool,
    wristband_archive_error: Option<&'a str>,
    section: SidebarSection,
    theme: ThemeChoice,
    dashboard: Option<&'a DashboardOverview>,
    projects: &'a [ProjectDto],
    range: ChartRange,
    wristbands: &'a [WristbandDto],
    project_table: &'a TableState,
    open_project: Option<&'a ProjectDto>,
    open_wristband: Option<&'a WristbandDto>,
    wristband_table: &'a TableState,
    detail_artwork: Option<&'a ArtworkDto>,
    detail_data: Option<&'a DataDto>,
    detail_rows: &'a [RowDto],
    data_page: usize,
    pending_artwork: Option<&'a PendingArtwork>,
    pending_fit: ArtworkFitDto,
    pending_data: Option<&'a PendingDataImport>,
    artwork_error: Option<&'a str>,
    data_error: Option<&'a str>,
    generator_error: Option<&'static str>,
    data_create_open: bool,
    data_create_kind: DataCreateKind,
    data_create_drafts: &'a [ColumnInput],
    data_column_name_input: &'a Entity<InputState>,
    data_prefix_input: &'a Entity<InputState>,
    data_length_input: &'a Entity<InputState>,
    data_digits_input: &'a Entity<InputState>,
    data_start_input: &'a Entity<InputState>,
    data_value_input: &'a Entity<InputState>,
    canvas_elements: &'a [ElementDto],
    canvas_values: &'a HashMap<String, String>,
    canvas_selected: Option<usize>,
    canvas_selection: Vec<usize>,
    canvas_backdrop: Option<&'a Arc<Image>>,
    canvas_preview: Option<&'a Arc<Image>>,
    canvas_error: Option<&'a str>,
    canvas_locked: bool,
    canvas_dirty: bool,
    has_saved_layout: bool,
    canvas_bounds: &'a Rc<RefCell<Option<Bounds<Pixels>>>>,
    canvas_zoom: f64,
    canvas_pan: (f64, f64),
    canvas_tool: CanvasTool,
    canvas_context: Option<CanvasContext>,
    canvas_panning: bool,
    canvas_dragging: bool,
    canvas_viewport_bounds: &'a Rc<RefCell<Option<Bounds<Pixels>>>>,
    canvas_inspector_space: Pixels,
    canvas_editor_bounds: &'a Rc<RefCell<Option<Bounds<Pixels>>>>,
    canvas_size_input: &'a Entity<InputState>,
    canvas_color_state: &'a Entity<ColorPickerState>,
    canvas_snap_object: bool,
    canvas_snap_guide: bool,
    canvas_snap_page: bool,
    canvas_grid_visible: bool,
    canvas_grid_spacing_mm: f64,
    canvas_snap_x: Option<f64>,
    canvas_snap_y: Option<f64>,
    canvas_rotating: Option<usize>,
    canvas_guides: &'a [GuideDto],
    canvas_guide_draft: Option<GuideDto>,
    canvas_space_held: bool,
    canvas_eyedropper: bool,
    canvas_color_open: bool,
    canvas_color_bounds: &'a Rc<RefCell<Option<Bounds<Pixels>>>>,
    canvas_focus: &'a gpui_kit::FocusHandle,
    canvas_clipboard_empty: bool,
    wizard_step: WizardStep,
    merge_preview: Option<&'a Arc<Image>>,
    preview_sheet: usize,
    print_busy: bool,
    merge_plan: Option<&'a GeneratePlanDto>,
}

fn settings_page(
    view: &PageView,
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let theme = cx.theme();
    div()
        .id("settings-page-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .child(
            div()
                .id("settings-page")
                .test_support()
                .flex()
                .flex_col()
                .gap_4()
                .p_6()
                .w_full()
                .max_w(rems(42.))
                .child(page_heading(
                    "settings",
                    control_label(SidebarSection::Settings.title_key()),
                    control_label("settings.themeText"),
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child(control_label("settings.theme")),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .p_1()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.group_box)
                                .children(
                                    [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark]
                                        .into_iter()
                                        .map(|choice| {
                                            let hover = cx.theme().muted.opacity(0.5);
                                            let row_shell = shell.clone();
                                            let radio_shell = shell.clone();
                                            div()
                                                .id(SharedString::from(format!(
                                                    "settings-theme-{}",
                                                    choice.code()
                                                )))
                                                .test_support()
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .px_3()
                                                .py_3()
                                                .gap_3()
                                                .rounded(theme.radius)
                                                .child(
                                                    Icon::new(theme_icon(choice))
                                                        .text_color(theme.muted_foreground),
                                                )
                                                .when(choice == view.theme, |this| {
                                                    this.bg(cx.theme().accent)
                                                })
                                                .hover(move |style| style.bg(hover))
                                                .on_click(move |_, window, cx| {
                                                    row_shell.update(cx, |s, cx| {
                                                        s.set_theme(choice, window, cx)
                                                    })
                                                })
                                                .child(
                                                    Radio::new(SharedString::from(format!(
                                                        "settings-theme-radio-{}",
                                                        choice.code()
                                                    )))
                                                    .cursor_pointer()
                                                    .label(theme_label(choice))
                                                    .checked(choice == view.theme)
                                                    .on_click(move |_, window, cx| {
                                                        radio_shell.update(cx, |s, cx| {
                                                            s.set_theme(choice, window, cx)
                                                        })
                                                    }),
                                                )
                                        }),
                                ),
                        ),
                ),
        )
}

fn workspace_page(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let page = match (view.section, view.open_project, view.open_wristband) {
        (SidebarSection::Projects, _, Some(band)) => {
            wristband_detail_page(view, band, cx, shell).into_any_element()
        }
        (SidebarSection::Projects, Some(project), _) => {
            project_detail_page(view, project, cx, shell).into_any_element()
        }
        (SidebarSection::Projects, None, None) => projects_page(view, cx, shell).into_any_element(),
        (SidebarSection::Settings, _, _) => settings_page(view, cx, shell).into_any_element(),
        _ => view.records.clone().into_any_element(),
    };
    div()
        .id("app-page")
        .test_support()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .bg(cx.theme().background)
        .child(page)
        .with_animation(
            SharedString::from(format!(
                "stage-{}-{:?}-{}-{}",
                view.section.title_key(),
                view.wizard_step,
                view.open_project.is_some(),
                view.open_wristband.is_some()
            )),
            motion::ease(165),
            |d, t| d.opacity(0.65 + t * 0.35),
        )
}

fn panel_empty(_cx: &App) -> impl IntoElement {
    let body_key = "panel.studio.empty";

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .p(px(24.))
        .child(
            Empty::new().header(
                EmptyHeader::new()
                    .title(EmptyTitle::new().child(control_label("mode.studio")))
                    .description(EmptyDescription::new().child(control_label(body_key))),
            ),
        )
}

impl Shell {
    fn render_project_form(&self, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let background = cx.theme().background;
        let ring = cx.theme().ring;
        let hover = cx.theme().muted.opacity(0.5);
        let cancel_shell = shell.clone();
        let create_shell = shell.clone();
        let organizer_shell = shell.clone();
        let chevron_shell = shell.clone();
        let editing = matches!(self.project_form, Some(ProjectForm::Edit(_)));

        // Fields use the kit default (medium) input; the organizer field
        // adds a combobox dropdown around a surface of the same height.
        let control = |input: &Entity<InputState>| Input::new(input);
        let field = |label: SharedString, required: bool, input: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .w_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_0p5()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(fg)
                        .child(label)
                        .when(required, |label| {
                            label.child(
                                div()
                                    .id("project-name-required-mark")
                                    .test_support()
                                    .text_color(cx.theme().danger)
                                    .child(control_label("projects.panel.requiredMark")),
                            )
                        }),
                )
                .child(
                    div()
                        .id("project-name-field")
                        .test_support()
                        .w_full()
                        .child(control(input)),
                )
        };

        let query = self
            .project_organizer_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let matches: Vec<String> = distinct_organizers(&self.projects)
            .into_iter()
            .filter(|name| query.is_empty() || name.to_lowercase().contains(&query))
            .collect();
        let organizer_panel = div()
            .id("organizer-menu")
            .occlude()
            .absolute()
            .top(rems(2.375))
            .left_0()
            .right_0()
            .max_h(px(240.))
            .overflow_y_scroll()
            .p_1()
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .border_1()
            .border_color(border)
            .rounded(cx.theme().radius)
            .shadow_md()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(matches.iter().enumerate().map(|(ix, name)| {
                let select_shell = shell.clone();
                let value = name.clone();
                div()
                    .id(("organizer-item", ix))
                    .role(gpui_kit::Role::Button)
                    .aria_label(SharedString::from(name.as_str()))
                    .flex()
                    .items_center()
                    .h(px(30.))
                    .px(px(8.))
                    .rounded(cx.theme().radius)
                    .cursor_pointer()
                    .text_sm()
                    .text_color(fg)
                    .hover(move |style| style.bg(hover))
                    .on_click(move |_, window, cx| {
                        select_shell.update(cx, |this, cx| {
                            this.select_organizer(value.clone(), window, cx);
                        });
                    })
                    .child(name.clone())
            }));
        let description_field = div()
            .flex()
            .flex_col()
            .gap_0p5()
            .w_full()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(control_label("projects.panel.description")),
            )
            .child(
                div()
                    .id("project-description-field")
                    .test_support()
                    .w_full()
                    .child(Textarea::new(&self.project_description_input).h(rems(4.75))),
            );
        let organizer_focus = self.project_organizer_input.read(cx).focus_handle(cx);
        let organizer_field = div()
            .flex()
            .flex_col()
            .gap_0p5()
            .w_full()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(control_label("projects.panel.organizer")),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .child(
                        div()
                            .id("project-organizer-field")
                            .test_support()
                            .track_focus(&organizer_focus)
                            .focus_visible(move |style| style.border_color(ring))
                            .w_full()
                            .h_8()
                            .flex()
                            .items_center()
                            .rounded(cx.theme().radius)
                            .border_1()
                            .border_color(cx.theme().input)
                            .bg(cx.theme().input_background())
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                cx.stop_propagation();
                                organizer_shell.update(cx, |this, cx| this.open_organizer_menu(cx));
                            })
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.project_organizer_input)
                                        .appearance(false)
                                        .bordered(false)
                                        .focus_bordered(false),
                                ),
                            )
                            .child(
                                div()
                                    .id("project-organizer-toggle")
                                    .role(gpui_kit::Role::Button)
                                    .aria_label(control_label("projects.panel.organizer"))
                                    .flex()
                                    .items_center()
                                    .h_full()
                                    .px(px(8.))
                                    .cursor_pointer()
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        cx.stop_propagation();
                                        chevron_shell.update(cx, |this, cx| {
                                            this.toggle_organizer_menu(cx);
                                        });
                                    })
                                    .child(
                                        Icon::new(CatalogIcon::ChevronDown)
                                            .xsmall()
                                            .text_color(muted)
                                            .cursor_pointer(),
                                    ),
                            ),
                    )
                    .when(self.organizer_open && !matches.is_empty(), |this| {
                        this.child(deferred(organizer_panel).with_priority(2))
                    }),
            );

        div()
            .id("new-project-form")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_6()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id("project-form-title")
                                    .test_support()
                                    .font_family(crate::theme::display_font())
                                    .text_size(rems(1.125))
                                    .line_height(rems(1.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(fg)
                                    .child(control_label(if editing {
                                        "projects.editTitle"
                                    } else {
                                        "projects.panel.newTitle"
                                    })),
                            )
                            .when(!editing, |this| {
                                this.child(
                                    div()
                                        .id("project-form-description")
                                        .test_support()
                                        .text_xs()
                                        .line_height(rems(1.25))
                                        .text_color(muted)
                                        .child(control_label("projects.panel.newDescription")),
                                )
                            }),
                    )
                    .child(field(
                        control_label("projects.panel.name"),
                        true,
                        &self.project_name_input,
                    ))
                    .child(description_field)
                    .child(organizer_field)
                    .when_some(self.project_form_error.as_deref(), |this, message| {
                        this.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().danger)
                                .child(SharedString::from(message.to_owned())),
                        )
                    })
                    .child(div().flex_1()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .w_full()
                    .px_6()
                    .py_3()
                    .border_t_1()
                    .border_color(border)
                    .bg(background)
                    .child(
                        Button::new("project-form-cancel")
                            .outline()
                            .cursor_pointer()
                            .label(control_label("common.cancel"))
                            .on_click(move |_, _, cx| {
                                cancel_shell.update(cx, |this, cx| this.cancel_project_form(cx));
                            }),
                    )
                    .child(
                        Button::new("project-form-create")
                            .primary()
                            .cursor_pointer()
                            .label(control_label(if editing {
                                "common.save"
                            } else {
                                "projects.panel.create"
                            }))
                            .on_click(move |_, window, cx| {
                                create_shell
                                    .update(cx, |this, cx| this.save_project_from_form(window, cx));
                            }),
                    ),
            )
    }

    fn render_wristband_form(&self, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let ring = cx.theme().ring;
        let hover = cx.theme().muted.opacity(0.5);
        let cancel_shell = shell.clone();
        let create_shell = shell.clone();
        let material_shell = shell.clone();
        let material_chevron_shell = shell.clone();
        let editing = matches!(self.wristband_form, Some(WristbandForm::Edit(_)));

        let control = |input: &Entity<InputState>| Input::new(input);
        let field = |id: &'static str, label: SharedString, input: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .w_full()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(fg)
                        .child(label),
                )
                .child(div().id(id).test_support().w_full().child(control(input)))
        };
        let description_field = div()
            .flex()
            .flex_col()
            .gap_0p5()
            .w_full()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(control_label("projects.panel.description")),
            )
            .child(
                div()
                    .id("wristband-description-field")
                    .test_support()
                    .w_full()
                    .child(Textarea::new(&self.wristband_description_input).h(rems(4.75))),
            );
        let material_query = self
            .wristband_material_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let material_matches: Vec<String> = distinct_materials(&self.wristbands)
            .into_iter()
            .filter(|name| {
                material_query.is_empty() || name.to_lowercase().contains(&material_query)
            })
            .collect();
        let material_panel = div()
            .id("material-menu")
            .occlude()
            .absolute()
            .top(rems(2.375))
            .left_0()
            .right_0()
            .max_h(px(240.))
            .overflow_y_scroll()
            .p_1()
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .border_1()
            .border_color(border)
            .rounded(cx.theme().radius)
            .shadow_md()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(material_matches.iter().enumerate().map(|(ix, name)| {
                let select_shell = shell.clone();
                let value = name.clone();
                div()
                    .id(("material-item", ix))
                    .role(gpui_kit::Role::Button)
                    .aria_label(SharedString::from(name.as_str()))
                    .flex()
                    .items_center()
                    .h(px(30.))
                    .px(px(8.))
                    .rounded(cx.theme().radius)
                    .cursor_pointer()
                    .text_sm()
                    .text_color(fg)
                    .hover(move |style| style.bg(hover))
                    .on_click(move |_, window, cx| {
                        select_shell.update(cx, |this, cx| {
                            this.select_material(value.clone(), window, cx);
                        });
                    })
                    .child(name.clone())
            }));
        let material_focus = self.wristband_material_input.read(cx).focus_handle(cx);
        let material_field = div()
            .flex()
            .flex_col()
            .gap_0p5()
            .w_full()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(control_label("projects.table.material")),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .child(
                        div()
                            .id("wristband-material-field")
                            .test_support()
                            .track_focus(&material_focus)
                            .focus_visible(move |style| style.border_color(ring))
                            .w_full()
                            .h_8()
                            .flex()
                            .items_center()
                            .rounded(cx.theme().radius)
                            .border_1()
                            .border_color(cx.theme().input)
                            .bg(cx.theme().input_background())
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                cx.stop_propagation();
                                material_shell.update(cx, |this, cx| this.open_material_menu(cx));
                            })
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.wristband_material_input)
                                        .appearance(false)
                                        .bordered(false)
                                        .focus_bordered(false),
                                ),
                            )
                            .child(
                                div()
                                    .id("wristband-material-toggle")
                                    .role(gpui_kit::Role::Button)
                                    .aria_label(control_label("projects.table.material"))
                                    .flex()
                                    .items_center()
                                    .h_full()
                                    .px(px(8.))
                                    .cursor_pointer()
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        cx.stop_propagation();
                                        material_chevron_shell
                                            .update(cx, |this, cx| this.toggle_material_menu(cx));
                                    })
                                    .child(
                                        Icon::new(CatalogIcon::ChevronDown)
                                            .xsmall()
                                            .text_color(muted)
                                            .cursor_pointer(),
                                    ),
                            ),
                    )
                    .when(self.material_open && !material_matches.is_empty(), |this| {
                        this.child(deferred(material_panel).with_priority(2))
                    }),
            );

        div()
            .id("new-wristband-form")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_6()
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id("wristband-form-title")
                                    .test_support()
                                    .font_family(crate::theme::display_font())
                                    .text_size(rems(1.125))
                                    .line_height(rems(1.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(fg)
                                    .child(control_label(if editing {
                                        "wristband.editTitle"
                                    } else {
                                        "projects.detail.newWristband"
                                    })),
                            )
                            .child(
                                div()
                                    .id("wristband-form-subtitle")
                                    .test_support()
                                    .text_xs()
                                    .line_height(rems(1.25))
                                    .text_color(muted)
                                    .child(
                                        self.open_project
                                            .as_ref()
                                            .and_then(|id| {
                                                self.projects.iter().find(|p| &p.id == id)
                                            })
                                            .map(|p| p.name.clone())
                                            .unwrap_or_default(),
                                    ),
                            ),
                    )
                    .child(field(
                        "wristband-name-field",
                        control_label("projects.panel.name"),
                        &self.wristband_name_input,
                    ))
                    .child(description_field)
                    .child(field(
                        "wristband-category-field",
                        control_label("error.label.category"),
                        &self.wristband_category_input,
                    ))
                    .child(material_field)
                    .child(field(
                        "wristband-quantity-field",
                        control_label("projects.table.quantity"),
                        &self.wristband_quantity_input,
                    ))
                    .when_some(self.wristband_error.as_deref(), |this, error| {
                        this.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().danger)
                                .child(error.to_owned()),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("wristband-form-cancel")
                                    .outline()
                                    .cursor_pointer()
                                    .label(control_label("common.cancel"))
                                    .on_click(move |_, _, cx| {
                                        cancel_shell
                                            .update(cx, |this, cx| this.cancel_wristband_form(cx));
                                    }),
                            )
                            .child(
                                Button::new("wristband-form-create")
                                    .primary()
                                    .cursor_pointer()
                                    .label(control_label(if editing {
                                        "common.save"
                                    } else {
                                        "projects.detail.createWristband"
                                    }))
                                    .on_click(move |_, window, cx| {
                                        create_shell.update(cx, |this, cx| {
                                            this.save_wristband_from_form(window, cx);
                                        });
                                    }),
                            ),
                    ),
            )
    }

    fn render_panel(&self, width: f32, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
        let body = if self.project_form.is_some() {
            self.render_project_form(cx, shell).into_any_element()
        } else if self.wristband_form.is_some() {
            self.render_wristband_form(cx, shell).into_any_element()
        } else if self.preview_panel_content() {
            self.render_preview_panel(cx, shell).into_any_element()
        } else {
            panel_empty(cx).into_any_element()
        };
        self.panel_frame("app-panel", width, cx, shell, body)
    }

    fn panel_frame(
        &self,
        id: &'static str,
        width: f32,
        cx: &App,
        shell: &Entity<Shell>,
        body: impl IntoElement,
    ) -> impl IntoElement {
        let handle_shell = shell.clone();

        div()
            .id(id)
            .test_support()
            .relative()
            .w(px(width))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(cx.theme().group_box)
            .border_l_1()
            .border_color(cx.theme().border)
            .child(body)
            .child(
                div()
                    .id("panel-resize-handle")
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(10.))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        let x = f32::from(event.position.x);
                        handle_shell.update(cx, |this, cx| this.begin_panel_resize(x, cx));
                    }),
            )
    }
}

fn connection_indicator(cx: &App, overlay: &Entity<TooltipOverlay>) -> impl IntoElement {
    let label = control_label("print.localMode");
    let aria_label = label.clone();
    let color = cx.theme().muted_foreground;
    let bounds: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::new(RefCell::new(None));
    let prepaint_bounds = bounds.clone();
    let hover_bounds = bounds.clone();
    let overlay = overlay.clone();

    div()
        .id("status-connection")
        .aria_label(aria_label)
        .flex()
        .items_center()
        .child(Icon::new(CatalogIcon::HardDrive).xsmall().text_color(color))
        .on_prepaint(move |bounds, _, _| {
            *prepaint_bounds.borrow_mut() = Some(bounds);
        })
        .on_hover(move |hovered, window, cx| {
            overlay.update(cx, |overlay, cx| {
                if *hovered {
                    if let Some(bounds) = *hover_bounds.borrow() {
                        let label = label.clone();
                        overlay.request_show(
                            TooltipRequest::new(bounds, move |window, cx| {
                                Tooltip::new(label.clone()).build(window, cx)
                            })
                            .with_placement(Placement::Top),
                            window,
                            cx,
                        );
                    }
                } else {
                    overlay.request_hide(window, cx);
                }
            });
        })
}

fn dialog_action_button(
    button: Button,
    id: &'static str,
    action: impl gpui_kit::Action,
    window: &mut Window,
    cx: &mut App,
) -> Button {
    let focus = window
        .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    button
        .cursor_pointer()
        .track_focus(&focus)
        .on_click(move |_, window, cx| focus.dispatch_action(&action, window, cx))
}

#[allow(clippy::too_many_arguments)]
fn icon_button(
    cx: &App,
    overlay: &Entity<TooltipOverlay>,
    id: &'static str,
    icon: Icon,
    tooltip: SharedString,
    close: bool,
    corner: Pixels,
    control_area: Option<WindowControlArea>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let bounds: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::new(RefCell::new(None));
    let prepaint_bounds = bounds.clone();
    let hover_bounds = bounds.clone();
    let overlay = overlay.clone();
    let aria_label = tooltip.clone();
    let is_window_control = control_area.is_some();
    let hover_bg = if close {
        cx.theme().danger
    } else {
        cx.theme().secondary_hover
    };
    let hover_fg = if close {
        cx.theme().danger_foreground
    } else {
        cx.theme().secondary_foreground
    };
    let active_bg = if close {
        cx.theme().danger_active
    } else {
        cx.theme().secondary_active
    };

    div()
        .id(id)
        .role(gpui_kit::Role::Button)
        .aria_label(aria_label)
        .test_support()
        .occlude()
        .flex()
        .justify_center()
        .items_center()
        .w(CONTROL_WIDTH)
        .h_full()
        .flex_shrink_0()
        .cursor_pointer()
        .text_color(cx.theme().foreground)
        .when(close, |this| this.rounded_tr(corner))
        .when(
            !is_window_control || cfg!(not(target_os = "windows")),
            |this| {
                this.on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                })
            },
        )
        .when(cfg!(target_os = "windows"), |this| {
            this.when_some(control_area, |this, area| this.window_control_area(area))
        })
        .when(
            !is_window_control || cfg!(not(target_os = "windows")),
            |this| {
                this.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_click(window, cx);
                })
            },
        )
        .when(is_window_control, |this| {
            this.hover(move |style| style.bg(hover_bg).text_color(hover_fg))
                .active(move |style| style.bg(active_bg).text_color(hover_fg))
        })
        .when(!is_window_control, |this| {
            this.hover(move |style| style.bg(cx.theme().muted.opacity(0.5)))
        })
        .on_prepaint(move |bounds, _, _| {
            *prepaint_bounds.borrow_mut() = Some(bounds);
        })
        .on_hover(move |hovered, window, cx| {
            overlay.update(cx, |overlay, cx| {
                if *hovered {
                    if let Some(bounds) = *hover_bounds.borrow() {
                        let tooltip = tooltip.clone();
                        overlay.request_show(
                            TooltipRequest::new(bounds, move |window, cx| {
                                Tooltip::new(tooltip.clone()).build(window, cx)
                            })
                            .with_placement(Placement::Bottom),
                            window,
                            cx,
                        );
                    }
                } else {
                    overlay.request_hide(window, cx);
                }
            });
        })
        .child(icon.cursor_pointer())
}

fn title_bar_separator(_cx: &App) -> impl IntoElement {
    Separator::vertical().h(px(16.)).mx(px(8.))
}

fn nav_button(
    id: &'static str,
    icon: CatalogIcon,
    enabled: bool,
    tooltip: SharedString,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> gpui_kit::AnyElement {
    Button::new(id)
        .ghost()
        .icon(icon)
        .disabled(!enabled)
        .when(enabled, |button| button.cursor_pointer())
        .accessibility_label(tooltip.clone())
        .tooltip(tooltip)
        .on_click(move |_, window, cx| on_click(window, cx))
        .into_any_element()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavSearchHitKind {
    Project,
    Wristband,
}

#[derive(Clone)]
struct NavSearchHit {
    kind: NavSearchHitKind,
    id: String,
    title: String,
    subtitle: String,
}

/// Projects (up to 4) then wristbands matching the query, capped
/// at 8 hits for the nav search dropdown.
fn nav_search_results(
    projects: &[ProjectDto],
    wristbands: &[WristbandDto],
    query: &str,
) -> Vec<NavSearchHit> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for project in projects {
        if hits.len() >= 4 {
            break;
        }
        if project.name.to_lowercase().contains(&needle)
            || project.organizer.to_lowercase().contains(&needle)
            || project.description.to_lowercase().contains(&needle)
        {
            hits.push(NavSearchHit {
                kind: NavSearchHitKind::Project,
                id: project.id.clone(),
                title: project.name.clone(),
                subtitle: project.organizer.trim().to_string(),
            });
        }
    }
    for item in wristbands {
        if hits.len() >= 8 {
            break;
        }
        if item.name.to_lowercase().contains(&needle)
            || item.category.to_lowercase().contains(&needle)
            || item.material.to_lowercase().contains(&needle)
        {
            let project_name = projects
                .iter()
                .find(|project| project.id == item.project_id)
                .map(|project| project.name.clone())
                .unwrap_or_default();
            let subtitle = if project_name.is_empty() {
                item.material.clone()
            } else {
                format!("{project_name} · {}", item.material)
            };
            hits.push(NavSearchHit {
                kind: NavSearchHitKind::Wristband,
                id: item.id.clone(),
                title: item.name.clone(),
                subtitle,
            });
        }
    }
    hits
}

/// Everything the navigation bar renders, assembled per frame.
struct NavBarData {
    can_back: bool,
    can_forward: bool,
    section: SidebarSection,
    project: Option<(String, String)>,
    wristband: Option<(String, String)>,
    search_input: Entity<InputState>,
    search_open: bool,
    search_hits: Vec<NavSearchHit>,
}

// The native editor paints both the placeholder and typed text on the same baseline.
fn search_field(
    input: &Entity<InputState>,
    title: SharedString,
    clear: bool,
    cx: &App,
) -> gpui_kit::Div {
    let focus = input.focus_handle(cx);
    div()
        .flex()
        .items_center()
        .min_w_0()
        .h_8()
        .px(px(10.))
        .gap_2()
        .rounded(crate::theme::RADIUS)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().group_box)
        .on_mouse_down(MouseButton::Left, move |_, w, cx| w.focus(&focus, cx))
        .child(
            div()
                .id("search-icon")
                .test_support()
                .size_4()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(CatalogIcon::Search).size_4()),
        )
        .child(
            div().flex_1().min_w_0().child(
                Input::new(input)
                    .small()
                    .cleanable(clear)
                    .appearance(false)
                    .bordered(false)
                    .focus_bordered(false)
                    .px_0()
                    .text_size(rems(0.8125))
                    .aria_label(title),
            ),
        )
}

/// Project navigation and local search share the Studio title bar.
fn nav_bar(data: &NavBarData, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let fg = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    let border = cx.theme().border;
    let hover_bg = cx.theme().muted.opacity(0.5);
    let back_shell = shell.clone();
    let forward_shell = shell.clone();

    // Breadcrumb segments: (label, click target); `None` is the
    // current page, rendered inert.
    let list_location = NavLocation::root(SidebarSection::Projects);
    let mut crumbs: Vec<(SharedString, Option<NavLocation>)> = Vec::new();
    {
        if data.section != SidebarSection::Projects {
            crumbs.push((control_label(data.section.title_key()), None));
        } else {
            match &data.project {
                None => crumbs.push((control_label(SidebarSection::Projects.title_key()), None)),
                Some((project_id, project_name)) => {
                    crumbs.push((
                        control_label(SidebarSection::Projects.title_key()),
                        Some(list_location.clone()),
                    ));
                    match &data.wristband {
                        None => crumbs.push((SharedString::from(project_name.clone()), None)),
                        Some((_, wristband_name)) => {
                            crumbs.push((
                                SharedString::from(project_name.clone()),
                                Some(NavLocation {
                                    section: SidebarSection::Projects,
                                    project: Some(project_id.clone()),
                                    wristband: None,
                                    wizard_step: WizardStep::Artwork,
                                }),
                            ));
                            crumbs.push((SharedString::from(wristband_name.clone()), None));
                        }
                    }
                }
            }
        }
    }

    let mut crumb_items: Vec<gpui_kit::AnyElement> = Vec::new();
    for (position, (label, target)) in crumbs.iter().enumerate() {
        let ix = position + 1;
        if position > 0 {
            crumb_items.push(
                div()
                    .id(("nav-chevron", ix))
                    .test_support()
                    .flex()
                    .items_center()
                    .h_full()
                    .flex_shrink_0()
                    .child(
                        Icon::new(CatalogIcon::ChevronRight)
                            .small()
                            .text_color(muted),
                    )
                    .into_any_element(),
            );
        }
        let segment = if let Some(location) = target {
            let location = location.clone();
            let shell = shell.clone();
            let button = Button::new(("nav-crumb", ix))
                .cursor_pointer()
                .ghost()
                .min_w_0()
                .h_full()
                .px_1()
                .label(label.clone())
                .when(ix == 1, |b| b.flex_shrink_0())
                .when(ix > 1, |b| b.max_w(relative(0.4)).tooltip(label.clone()))
                .on_click(move |_, _, cx| {
                    shell.update(cx, |s, cx| s.navigate_to(location.clone(), cx))
                });
            button.into_any_element()
        } else {
            div()
                .id(("nav-crumb", ix))
                .test_support()
                .aria_label(label.clone())
                .flex()
                .items_center()
                .h_full()
                .px_1()
                .min_w_0()
                .when(ix > 1, |item| {
                    let label = label.clone();
                    item.tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
                })
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .line_height(relative(1.25))
                        .text_color(fg)
                        .child(label.clone()),
                )
                .into_any_element()
        };
        crumb_items.push(segment);
    }

    let mut hit_rows: Vec<gpui_kit::AnyElement> = Vec::new();
    for (ix, hit) in data.search_hits.iter().enumerate() {
        let hit_shell = shell.clone();
        let hit_clicked = hit.clone();
        let (icon, _) = match hit.kind {
            NavSearchHitKind::Project => (CatalogIcon::FolderKanban, ()),
            NavSearchHitKind::Wristband => (CatalogIcon::Ticket, ()),
        };
        hit_rows.push(
            div()
                .id(("nav-search-hit", ix))
                .role(gpui_kit::Role::Button)
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .py(px(6.))
                .rounded(cx.theme().radius)
                .cursor_pointer()
                .hover(move |style| style.bg(hover_bg))
                .on_click(move |_, _, cx| {
                    hit_shell.update(cx, |this, cx| {
                        this.open_nav_search_hit(hit_clicked.clone(), cx);
                    });
                })
                .child(Icon::new(icon).small().text_color(muted).flex_shrink_0())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .min_w(px(0.))
                        .flex_1()
                        .child(
                            div()
                                .min_w(px(0.))
                                .truncate()
                                .text_sm()
                                .text_color(fg)
                                .child(SharedString::from(hit.title.clone())),
                        )
                        .when(!hit.subtitle.is_empty(), |this| {
                            this.child(
                                div()
                                    .min_w(px(0.))
                                    .truncate()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(SharedString::from(hit.subtitle.clone())),
                            )
                        }),
                )
                .into_any_element(),
        );
    }

    div()
        .flex()
        .items_center()
        .gap_2()
        .h_full()
        .px_3()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .flex_shrink_0()
                .child(nav_button(
                    "nav-back",
                    CatalogIcon::ArrowLeft,
                    data.can_back,
                    control_label("nav.back"),
                    move |_, cx| {
                        back_shell.update(cx, |this, cx| this.go_back_nav(cx));
                    },
                ))
                .child(nav_button(
                    "nav-forward",
                    CatalogIcon::ArrowRight,
                    data.can_forward,
                    control_label("nav.forward"),
                    move |_, cx| {
                        forward_shell.update(cx, |this, cx| this.go_forward_nav(cx));
                    },
                )),
        )
        .child(
            div()
                .id("nav-breadcrumb")
                .window_control_area(WindowControlArea::Drag)
                .test_support()
                .relative()
                .flex()
                .items_center()
                .h_8()
                .p_1()
                .gap_1()
                .flex_1()
                .min_w_0()
                .children(crumb_items),
        )
        .child(
            div()
                .relative()
                .w_64()
                .when(data.wristband.is_some(), |field| {
                    field.max_w(relative(0.28))
                })
                .flex_shrink_0()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    search_field(
                        &data.search_input,
                        control_label("nav.searchLabel"),
                        false,
                        cx,
                    )
                    .id("nav-search")
                    .test_support()
                    .w_full(),
                )
                .when(data.search_open, |this| {
                    this.child(
                        deferred(
                            div()
                                .id("nav-search-results")
                                .occlude()
                                .absolute()
                                .top_full()
                                .mt_1()
                                .right_0()
                                .w(px(320.))
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .p(px(4.))
                                .rounded(cx.theme().radius)
                                .border_1()
                                .border_color(border)
                                .bg(cx.theme().popover)
                                .shadow_md()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .when(data.search_hits.is_empty(), |this| {
                                    this.child(
                                        div()
                                            .px(px(8.))
                                            .py(px(6.))
                                            .text_sm()
                                            .text_color(muted)
                                            .child(control_label("nav.noResults")),
                                    )
                                })
                                .children(hit_rows),
                        )
                        .with_priority(2),
                    )
                }),
        )
}

fn title_bar_brand(
    cx: &App,
    expanded: bool,
    logo: impl IntoElement,
    toggle: impl IntoElement,
) -> impl IntoElement {
    div()
        .id("title-bar-brand")
        .test_support()
        .flex()
        .items_center()
        .flex_shrink_0()
        .h_full()
        .w(SIDE_PANE_WIDTH)
        .pl_5()
        .pr_3()
        .justify_between()
        .when(expanded, |brand| {
            brand
                .bg(cx.theme().sidebar)
                .border_r_1()
                .border_color(cx.theme().border)
        })
        .child(logo)
        .child(toggle)
}

fn title_bar_frame(
    window: &Window,
    cx: &App,
) -> gpui_kit::base::ObservedElement<gpui_kit::Stateful<gpui_kit::Div>> {
    let radii = window_corner_radii(window, cx);
    div()
        .id("title-bar")
        .test_support()
        .flex()
        .items_center()
        .h(TITLE_BAR_H)
        .flex_shrink_0()
        .bg(cx.theme().background)
        .border_b(TITLE_BAR_BORDER_H)
        .border_color(cx.theme().title_bar_border)
        .rounded_tl(radii.top_left)
        .rounded_tr(radii.top_right)
}

fn settings_button(open: impl Fn(&mut App) + 'static) -> impl IntoElement {
    let settings = control_label("nav.settings");
    Button::new("window-settings")
        .cursor_pointer()
        .ghost()
        .w(CONTROL_WIDTH)
        .h(TITLE_BAR_H - TITLE_BAR_BORDER_H)
        .icon(CatalogIcon::Settings)
        .accessibility_label(settings.clone())
        .tooltip(settings)
        .on_click(move |_, _, cx| open(cx))
}

fn title_bar_actions(
    window: &Window,
    cx: &App,
    overlay: &Entity<TooltipOverlay>,
    theme: ThemeChoice,
    shell: &Entity<Shell>,
    panel_open: bool,
    panel_available: bool,
) -> impl IntoElement {
    let corner = window_corner_radii(window, cx).top_right;

    div()
        .flex()
        .items_center()
        .h_full()
        .flex_shrink_0()
        .when(panel_available, |this| {
            this.child({
                let panel_shell = shell.clone();
                icon_button(
                    cx,
                    overlay,
                    "window-panel-toggle",
                    Icon::new(if panel_open {
                        CatalogIcon::PanelRightClose
                    } else {
                        CatalogIcon::PanelRightOpen
                    }),
                    control_label(if panel_open {
                        "panel.hide"
                    } else {
                        "panel.show"
                    }),
                    false,
                    corner,
                    None,
                    move |_, cx| panel_shell.update(cx, |this, cx| this.toggle_panel(cx)),
                )
            })
        })
        .child(appearance_menu(shell, theme))
        .child({
            let settings_shell = shell.clone();
            settings_button(move |cx| {
                settings_shell.update(cx, |s, cx| s.open_section(SidebarSection::Settings, cx))
            })
        })
        .child(window_controls(window, cx, overlay, false))
}

fn window_controls(
    window: &Window,
    cx: &App,
    overlay: &Entity<TooltipOverlay>,
    square: bool,
) -> impl IntoElement {
    let corner = window_corner_radii(window, cx).top_right;
    let (maximize_icon, maximize_label) = if window.is_maximized() {
        (CatalogIcon::WindowRestore, "window.restore")
    } else {
        (CatalogIcon::WindowMaximize, "window.maximize")
    };

    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .h_full()
        .when(square, |d| d.h(CONTROL_WIDTH).gap_1().pr_1())
        .child(title_bar_separator(cx))
        .child(icon_button(
            cx,
            overlay,
            "window-minimize",
            Icon::new(CatalogIcon::WindowMinimize),
            control_label("window.minimize"),
            false,
            corner,
            Some(WindowControlArea::Min),
            |window, _| window.minimize_window(),
        ))
        .child(icon_button(
            cx,
            overlay,
            "window-maximize",
            Icon::new(maximize_icon),
            control_label(maximize_label),
            false,
            corner,
            Some(WindowControlArea::Max),
            |window, _| window.zoom_window(),
        ))
        .child(icon_button(
            cx,
            overlay,
            "window-close",
            Icon::new(CatalogIcon::WindowClose),
            control_label("window.close"),
            true,
            corner,
            Some(WindowControlArea::Close),
            |window, _| window.remove_window(),
        ))
}

#[allow(dead_code)] // wired in as pages return
pub struct Shell {
    marlow: Entity<marlow::Console>,
    mode: AppMode,
    records: Entity<records::Records>,
    delete_failure: Option<deletion::DeleteFailure>,
    service: Service,
    tooltip: Entity<TooltipOverlay>,
    version: SharedString,
    status_context: SharedString,
    settings_path: PathBuf,
    theme: ThemeChoice,
    sidebar_open: bool,
    panel_open: bool,
    section: SidebarSection,
    dashboard: Option<DashboardOverview>,
    chart_range: ChartRange,
    projects: Vec<ProjectDto>,
    wristbands: Vec<WristbandDto>,
    project_table: TableState,
    open_project: Option<String>,
    open_wristband: Option<String>,
    detail_artwork: Option<ArtworkDto>,
    detail_data: Option<DataDto>,
    detail_rows: Vec<RowDto>,
    data_page: usize,
    pending_artwork: Option<PendingArtwork>,
    pending_fit: ArtworkFitDto,
    pending_data: Option<PendingDataImport>,
    artwork_error: Option<String>,
    data_error: Option<String>,
    generator_error: Option<&'static str>,
    data_create_open: bool,
    data_create_kind: DataCreateKind,
    data_create_drafts: Vec<ColumnInput>,
    data_column_name_input: Entity<InputState>,
    data_prefix_input: Entity<InputState>,
    data_length_input: Entity<InputState>,
    data_digits_input: Entity<InputState>,
    data_start_input: Entity<InputState>,
    data_value_input: Entity<InputState>,
    canvas_elements: Vec<ElementDto>,
    canvas_saved: Vec<ElementDto>,
    canvas_drafts: HashMap<String, CanvasDraft>,
    canvas_selected: Option<usize>,
    canvas_extra_selection: Vec<usize>,
    canvas_values: HashMap<String, String>,
    canvas_backdrop: Option<(ArtworkDto, Arc<Image>)>,
    canvas_preview: Option<Arc<Image>>,
    canvas_problems: Vec<MessageDto>,
    canvas_error: Option<String>,
    canvas_panel_width: f32,
    canvas_panel_hidden: bool,
    canvas_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    canvas_drag: Option<CanvasDrag>,
    canvas_x_input: Entity<InputState>,
    canvas_y_input: Entity<InputState>,
    canvas_w_input: Entity<InputState>,
    canvas_size_input: Entity<InputState>,
    canvas_rotation_input: Entity<InputState>,
    _canvas_x_observe: Subscription,
    _canvas_y_observe: Subscription,
    _canvas_w_observe: Subscription,
    _canvas_size_observe: Subscription,
    _canvas_rotation_observe: Subscription,
    _canvas_x_subscribe: Subscription,
    _canvas_y_subscribe: Subscription,
    _canvas_w_subscribe: Subscription,
    _canvas_size_subscribe: Subscription,
    _canvas_rotation_subscribe: Subscription,
    canvas_color_state: Entity<ColorPickerState>,
    _canvas_color_subscribe: Subscription,
    _canvas_key_intercept: Subscription,
    _canvas_focus_out: Subscription,
    _canvas_window_activation: Subscription,
    canvas_previous_cursor_mode: Option<gpui_kit::CursorHideMode>,
    canvas_rotation_mode: Option<usize>,
    canvas_rotate: Option<CanvasRotate>,
    canvas_snap_x: Option<f64>,
    canvas_snap_y: Option<f64>,
    canvas_snap_object: bool,
    canvas_snap_guide: bool,
    canvas_snap_page: bool,
    canvas_grid_visible: bool,
    canvas_grid_spacing_mm: f64,
    canvas_guides: Vec<GuideDto>,
    canvas_saved_guides: Vec<GuideDto>,
    canvas_undo: Vec<(Vec<ElementDto>, Vec<GuideDto>, Option<usize>)>,
    canvas_redo: Vec<(Vec<ElementDto>, Vec<GuideDto>, Option<usize>)>,
    canvas_clipboard: Option<ElementDto>,
    canvas_paste_count: u32,
    canvas_guide_drag: Option<CanvasGuideDrag>,
    canvas_guide_draft: Option<GuideDto>,
    canvas_space_held: bool,
    canvas_eyedropper: bool,
    canvas_color_open: bool,
    canvas_color_undo_done: bool,
    canvas_color_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    canvas_focus: gpui_kit::FocusHandle,
    canvas_zoom: f64,
    canvas_pan_x: f64,
    canvas_pan_y: f64,
    canvas_tool: CanvasTool,
    canvas_context: Option<CanvasContext>,
    canvas_pan_drag: Option<(MouseButton, Point<Pixels>, f64, f64)>,
    canvas_viewport_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    canvas_editor_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    wizard_step: WizardStep,
    merge_preview: Option<Arc<Image>>,
    preview_sheet: usize,
    merge_problems: Vec<MessageDto>,
    page_focus: Option<PageFocus>,
    project_transfer: ProjectTransfer,
    show_archived_projects: bool,
    project_archive_error: Option<String>,
    show_archived_wristbands: bool,
    wristband_archive_error: Option<String>,
    print_outcomes: HashMap<String, Result<String, String>>,
    printing: Option<String>,
    reprint_sheet_input: Entity<InputState>,
    merge_plan: Option<GeneratePlanDto>,
    merge_error: Option<String>,
    nav_back: Vec<NavLocation>,
    nav_forward: Vec<NavLocation>,
    nav_search_input: Entity<InputState>,
    _nav_search_observe: Subscription,
    _nav_search_subscribe: Subscription,
    nav_search_query: String,
    nav_search_open: bool,
    nav_search_pending_clear: bool,
    wristband_table: TableState,
    wristband_name_input: Entity<InputState>,
    wristband_description_input: Entity<TextareaState>,
    wristband_category_input: Entity<InputState>,
    wristband_material_input: Entity<InputState>,
    wristband_quantity_input: Entity<InputState>,
    material_open: bool,
    _material_observe: Subscription,
    wristband_error: Option<String>,
    wristband_form: Option<WristbandForm>,
    project_name_input: Entity<InputState>,
    project_description_input: Entity<TextareaState>,
    project_organizer_input: Entity<InputState>,
    organizer_open: bool,
    _organizer_observe: Subscription,
    project_form: Option<ProjectForm>,
    project_form_error: Option<String>,
    panel_width: f32,
    compact_form: bool,
    peek_sidebar: bool,
    peek_panel: bool,
    peek_since: Option<(PeekSide, Instant)>,
    peek_pointer: (f32, f32),
    peek_viewport: (f32, f32),
    peek_generation: u64,
    panel_resizing: bool,
    panel_resize_start_x: f32,
    panel_resize_start_width: f32,
    _appearance: Subscription,
}

impl Shell {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        service: Service,
        settings_path: PathBuf,
        settings: Settings,
    ) -> Self {
        let appearance = cx.observe_window_appearance(window, |this, window, cx| {
            if this.theme == ThemeChoice::System {
                crate::theme::set_dark(cx, this.theme.is_dark(window.appearance()));
                cx.notify();
            }
        });
        let project_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("gpui.projects.namePlaceholder"))
        });
        let project_description_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(control_label("projects.descriptionPlaceholder"))
        });
        let project_organizer_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(control_label("projects.panel.organizerPlaceholder"))
        });
        let nav_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("nav.searchPlaceholder"))
        });
        let wristband_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("wristband.namePlaceholder"))
        });
        let wristband_description_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(control_label("wristband.descriptionPlaceholder"))
        });
        let wristband_category_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("wristband.categoryPlaceholder"))
        });
        let wristband_material_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("wristband.materialPlaceholder"))
        });
        let wristband_quantity_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("wristband.quantityPlaceholder"))
        });
        let data_column_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("projects.panel.namePlaceholder"))
        });
        let data_prefix_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("projects.detail.prefix"))
        });
        let data_length_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value("8", window, cx);
            input
        });
        let data_digits_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value("6", window, cx);
            input
        });
        let data_start_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value("1", window, cx);
            input
        });
        let data_value_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("projects.detail.value"))
        });
        let canvas_x_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(control_label("canvas.offsetX")));
        let canvas_y_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(control_label("canvas.offsetY")));
        let canvas_w_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(control_label("canvas.width")));
        let canvas_size_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(control_label("canvas.size")));
        let canvas_rotation_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(control_label("canvas.rotation")));
        let canvas_color_state = cx.new(|cx| ColorPickerState::new(window, cx));
        let records = cx.new(|cx| records::Records::new(service.clone(), window, cx));
        let mut this = Self {
            marlow: {
                let parent = cx.entity().downgrade();
                let file = settings_path.with_file_name("marlow-console.json");
                cx.new(|cx| marlow::Console::new(parent, file, window, cx))
            },
            mode: settings.mode,
            records,
            delete_failure: None,
            service,
            tooltip: cx.new(|_| TooltipOverlay::new()),
            version: format!("v{}", env!("CARGO_PKG_VERSION")).into(),
            status_context: control_label(SidebarSection::Projects.title_key()),
            settings_path,
            theme: settings.theme,
            sidebar_open: true,
            panel_open: false,
            section: SidebarSection::Projects,
            dashboard: None,
            chart_range: ChartRange::default(),
            projects: Vec::new(),
            wristbands: Vec::new(),
            project_table: TableState::default(),
            open_project: None,
            open_wristband: None,
            detail_artwork: None,
            detail_data: None,
            detail_rows: Vec::new(),
            data_page: 0,
            pending_artwork: None,
            pending_fit: ArtworkFitDto::Fit,
            pending_data: None,
            artwork_error: None,
            data_error: None,
            generator_error: None,
            data_create_open: false,
            data_create_kind: DataCreateKind::Uid,
            data_create_drafts: Vec::new(),
            data_column_name_input,
            data_prefix_input,
            data_length_input,
            data_digits_input,
            data_start_input,
            data_value_input,
            canvas_elements: Vec::new(),
            canvas_saved: Vec::new(),
            canvas_drafts: HashMap::new(),
            canvas_selected: None,
            canvas_extra_selection: Vec::new(),
            canvas_values: HashMap::new(),
            canvas_backdrop: None,
            canvas_preview: None,
            canvas_problems: Vec::new(),
            canvas_error: None,
            canvas_panel_width: PANEL_MIN_WIDTH,
            canvas_panel_hidden: false,
            canvas_bounds: Rc::new(RefCell::new(None)),
            canvas_drag: None,
            canvas_x_input,
            canvas_y_input,
            canvas_w_input,
            canvas_size_input,
            canvas_rotation_input,
            _canvas_x_observe: Subscription::new(|| {}),
            _canvas_y_observe: Subscription::new(|| {}),
            _canvas_w_observe: Subscription::new(|| {}),
            _canvas_size_observe: Subscription::new(|| {}),
            _canvas_rotation_observe: Subscription::new(|| {}),
            _canvas_x_subscribe: Subscription::new(|| {}),
            _canvas_y_subscribe: Subscription::new(|| {}),
            _canvas_w_subscribe: Subscription::new(|| {}),
            _canvas_size_subscribe: Subscription::new(|| {}),
            _canvas_rotation_subscribe: Subscription::new(|| {}),
            canvas_color_state,
            _canvas_color_subscribe: Subscription::new(|| {}),
            _canvas_key_intercept: Subscription::new(|| {}),
            _canvas_focus_out: Subscription::new(|| {}),
            _canvas_window_activation: Subscription::new(|| {}),
            canvas_previous_cursor_mode: None,
            canvas_rotation_mode: None,
            canvas_rotate: None,
            canvas_snap_x: None,
            canvas_snap_y: None,
            canvas_snap_object: true,
            canvas_snap_guide: true,
            canvas_snap_page: true,
            canvas_grid_visible: false,
            canvas_grid_spacing_mm: 5.0,
            canvas_guides: Vec::new(),
            canvas_saved_guides: Vec::new(),
            canvas_undo: Vec::new(),
            canvas_redo: Vec::new(),
            canvas_clipboard: None,
            canvas_paste_count: 0,
            canvas_guide_drag: None,
            canvas_guide_draft: None,
            canvas_space_held: false,
            canvas_eyedropper: false,
            canvas_color_open: false,
            canvas_color_undo_done: false,
            canvas_color_bounds: Rc::new(RefCell::new(None)),
            canvas_focus: cx.focus_handle(),
            canvas_zoom: 1.0,
            canvas_pan_x: 0.,
            canvas_pan_y: 0.,
            canvas_tool: CanvasTool::Select,
            canvas_context: None,
            canvas_pan_drag: None,
            canvas_viewport_bounds: Rc::new(RefCell::new(None)),
            canvas_editor_bounds: Rc::new(RefCell::new(None)),
            wizard_step: WizardStep::Artwork,
            merge_preview: None,
            preview_sheet: 0,
            merge_problems: Vec::new(),
            merge_plan: None,
            merge_error: None,
            page_focus: None,
            project_transfer: ProjectTransfer::Idle,
            show_archived_projects: false,
            project_archive_error: None,
            show_archived_wristbands: false,
            wristband_archive_error: None,
            print_outcomes: HashMap::new(),
            printing: None,
            reprint_sheet_input: cx.new(|cx| {
                let mut input = InputState::new(window, cx);
                input.set_value("1", window, cx);
                input
            }),
            nav_back: Vec::new(),
            nav_forward: Vec::new(),
            nav_search_input,
            _nav_search_observe: Subscription::new(|| {}),
            _nav_search_subscribe: Subscription::new(|| {}),
            nav_search_query: String::new(),
            nav_search_open: false,
            nav_search_pending_clear: false,
            wristband_table: TableState::default(),
            wristband_name_input,
            wristband_description_input,
            wristband_category_input,
            wristband_material_input,
            wristband_quantity_input,
            material_open: false,
            _material_observe: Subscription::new(|| {}),
            wristband_error: None,
            wristband_form: None,
            project_name_input,
            project_description_input,
            project_organizer_input,
            organizer_open: false,
            _organizer_observe: Subscription::new(|| {}),
            project_form: None,
            project_form_error: None,
            panel_width: PANEL_MAX_WIDTH,
            compact_form: false,
            peek_sidebar: false,
            peek_panel: false,
            peek_since: None,
            peek_pointer: (0., 0.),
            peek_viewport: (0., 0.),
            peek_generation: 0,
            panel_resizing: false,
            panel_resize_start_x: 0.,
            panel_resize_start_width: PANEL_MAX_WIDTH,
            _appearance: appearance,
        };
        let shell = cx.entity().downgrade();
        let sidebar_shell = shell.clone();
        gpui_kit::App::on_action(cx, move |_: &ToggleSidebar, cx| {
            sidebar_shell
                .update(cx, |this, cx| this.toggle_sidebar(cx))
                .ok();
        });
        gpui_kit::App::on_action(cx, move |_: &TogglePanel, cx| {
            shell.update(cx, |this, cx| this.toggle_panel(cx)).ok();
        });
        cx.bind_keys([
            gpui_kit::KeyBinding::new("ctrl-shift-e", ToggleSidebar, None),
            gpui_kit::KeyBinding::new("ctrl-shift-r", TogglePanel, None),
        ]);
        // Canvas keybinds run before other dispatch so they also work when
        // focus sits on a dropdown trigger in the overlay layer, whose
        // event path never crosses the editor. Unhandled strokes propagate.
        let key_shell = cx.entity().downgrade();
        this._canvas_key_intercept = cx.intercept_keystrokes(move |event, window, cx| {
            let Some(shell) = key_shell.upgrade() else {
                return;
            };
            let mut handled = false;
            shell.update(cx, |this, cx| {
                handled = this.mode == AppMode::Studio
                    && this.canvas_keystroke(&event.keystroke.clone(), window, cx);
            });
            if handled {
                cx.stop_propagation();
            }
        });
        // GPUI dispatches keyup along the focused element's path only, so a
        // Space release after focus leaves the editor (e.g. to a dropdown
        // trigger in the overlay layer) never reaches the editor. End the
        // temporary pan when focus leaves the editor subtree or the window
        // deactivates instead of leaving it stuck.
        let canvas_focus = this.canvas_focus.clone();
        this._canvas_focus_out = cx.on_focus_out(&canvas_focus, window, |this, _, _, cx| {
            this.clear_canvas_space_held(cx);
        });
        this._canvas_window_activation =
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() {
                    this.clear_canvas_space_held(cx);
                }
            });
        this._nav_search_observe = cx.observe(&this.nav_search_input, |this, _entity, cx| {
            this.nav_search_query = this.nav_search_input.read(cx).value().trim().to_string();
            this.nav_search_open = !this.nav_search_query.is_empty();
            cx.notify();
        });
        this._nav_search_subscribe =
            cx.subscribe(&this.nav_search_input, |this, _entity, event, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.pick_first_nav_search_hit(cx);
                }
            });
        this._organizer_observe =
            cx.observe(&this.project_organizer_input, |_this, _entity, cx| {
                cx.notify();
            });
        this._material_observe =
            cx.observe(&this.wristband_material_input, |_this, _entity, cx| {
                cx.notify();
            });
        this._canvas_x_observe = cx.observe(&this.canvas_x_input, |this, _entity, cx| {
            this.apply_canvas_inputs(false, cx);
        });
        this._canvas_y_observe = cx.observe(&this.canvas_y_input, |this, _entity, cx| {
            this.apply_canvas_inputs(false, cx);
        });
        this._canvas_w_observe = cx.observe(&this.canvas_w_input, |this, _entity, cx| {
            this.apply_canvas_inputs(false, cx);
        });
        this._canvas_x_subscribe =
            cx.subscribe(&this.canvas_x_input, |this, _entity, event, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    this.apply_canvas_inputs(true, cx);
                }
            });
        this._canvas_y_subscribe =
            cx.subscribe(&this.canvas_y_input, |this, _entity, event, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    this.apply_canvas_inputs(true, cx);
                }
            });
        this._canvas_w_subscribe =
            cx.subscribe(&this.canvas_w_input, |this, _entity, event, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    this.apply_canvas_inputs(true, cx);
                }
            });
        this._canvas_size_observe = cx.observe(&this.canvas_size_input, |this, _entity, cx| {
            this.apply_canvas_size(false, cx);
        });
        this._canvas_rotation_observe =
            cx.observe(&this.canvas_rotation_input, |this, _entity, cx| {
                this.apply_canvas_rotation(false, cx);
            });
        this._canvas_size_subscribe =
            cx.subscribe(&this.canvas_size_input, |this, _entity, event, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    this.apply_canvas_size(true, cx);
                }
            });
        this._canvas_rotation_subscribe =
            cx.subscribe(&this.canvas_rotation_input, |this, _entity, event, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    this.apply_canvas_rotation(true, cx);
                }
            });
        this._canvas_color_subscribe =
            cx.subscribe(&this.canvas_color_state, |this, _entity, event, cx| {
                if let ColorPickerEvent::Change(Some(color)) = event {
                    this.apply_canvas_color(*color, cx);
                }
            });
        this.refresh_overview();
        this
    }

    fn set_theme(&mut self, choice: ThemeChoice, window: &mut Window, cx: &mut Context<Self>) {
        if self.theme == choice {
            return;
        }
        self.theme = choice;
        crate::theme::set_dark(cx, choice.is_dark(window.appearance()));
        self.save_settings();
        cx.notify();
    }

    fn save_settings(&self) {
        Settings {
            mode: self.mode,
            theme: self.theme,
            lang: Lang::En,
        }
        .save(&self.settings_path);
    }

    fn set_mode(&mut self, mode: AppMode, cx: &mut Context<Self>) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.peek_sidebar = false;
        self.peek_panel = false;
        self.peek_since = None;
        self.nav_search_pending_clear = true;
        self.nav_search_query.clear();
        self.nav_search_open = false;
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        self.save_settings();
        cx.notify();
    }

    fn dismiss_menus(&mut self, cx: &mut Context<Self>) {
        self.material_open = false;
        self.organizer_open = false;
        self.nav_search_open = false;
        self.canvas_context = None;
        self.canvas_color_open = false;
        cx.notify();
    }

    fn refresh_overview(&mut self) {
        self.reload_overview();
        self.project_table.page = 0;
        self.project_table.selected.clear();
    }

    fn reload_overview(&mut self) {
        self.dashboard = self.service.dashboard().ok();
        self.projects = self.service.list_projects().unwrap_or_default();
        self.wristbands = self.service.all_wristbands().unwrap_or_default();
    }

    fn toggle_archived_projects(&mut self, cx: &mut Context<Self>) {
        self.show_archived_projects = !self.show_archived_projects;
        self.project_table.page = 0;
        self.project_table.selected.clear();
        self.project_archive_error = None;
        if !self.show_archived_projects && !self.projects.iter().any(|p| p.archived) {
            self.focus_project_list(cx);
        }
        cx.notify();
    }

    fn set_project_archived(&mut self, id: &str, archived: bool, cx: &mut Context<Self>) {
        self.project_archive_error = match self.service.set_project_archived(id, archived) {
            Ok(()) => {
                self.reload_overview();
                self.project_table.selected.remove(id);
                self.focus_project_list(cx);
                None
            }
            Err(error) => Some(i18n::translate_error(&error, Lang::En)),
        };
        cx.notify();
    }

    fn focus_project_list(&mut self, cx: &App) {
        let projects = listed_projects(&self.projects, self.show_archived_projects);
        self.project_table.page = self
            .project_table
            .page
            .min(TableState::last_page(projects.len()));
        let target = self
            .project_table
            .visible_rows(&projects)
            .first()
            .map_or_else(
                || {
                    if self.show_archived_projects || self.projects.iter().any(|p| p.archived) {
                        "projects-archive-view".to_owned()
                    } else {
                        "projects-add".to_owned()
                    }
                },
                |p| p.id.clone(),
            );
        self.page_focus = Some(PageFocus::new(target, cx));
    }

    fn toggle_archived_wristbands(&mut self, cx: &mut Context<Self>) {
        self.show_archived_wristbands = !self.show_archived_wristbands;
        self.wristband_table.page = 0;
        self.wristband_table.selected.clear();
        self.wristband_archive_error = None;
        if !self.show_archived_wristbands
            && !self
                .wristbands
                .iter()
                .any(|w| Some(&w.project_id) == self.open_project.as_ref() && w.archived)
        {
            self.focus_wristband_list(cx);
        }
        cx.notify();
    }

    fn set_wristband_archived(&mut self, id: &str, archived: bool, cx: &mut Context<Self>) {
        self.wristband_archive_error = match self.service.set_wristband_archived(id, archived) {
            Ok(()) => {
                self.reload_overview();
                self.wristband_table.selected.remove(id);
                self.focus_wristband_list(cx);
                None
            }
            Err(error) => Some(i18n::translate_error(&error, Lang::En)),
        };
        cx.notify();
    }

    fn focus_wristband_list(&mut self, cx: &App) {
        let (page, first) = {
            let items = self.detail_filtered();
            let page = self
                .wristband_table
                .page
                .min(TableState::last_page(items.len()));
            let first = self
                .wristband_table
                .visible_rows(&items)
                .first()
                .map(|w| w.id.clone());
            (page, first)
        };
        self.wristband_table.page = page;
        let target = first.unwrap_or_else(|| {
            if self.show_archived_wristbands
                || self
                    .wristbands
                    .iter()
                    .any(|w| Some(&w.project_id) == self.open_project.as_ref() && w.archived)
            {
                "detail-archive-view".to_owned()
            } else {
                "detail-add-wristband".to_owned()
            }
        });
        self.page_focus = Some(PageFocus::new(target, cx));
    }

    fn reveal_project_row(&mut self, id: &str) -> bool {
        let projects = listed_projects(&self.projects, self.show_archived_projects);
        if let Some(index) = projects.iter().position(|project| project.id == id) {
            self.project_table.page = TableState::last_page(index + 1);
            true
        } else {
            false
        }
    }

    fn set_dashboard_range(&mut self, range: ChartRange, cx: &mut Context<Self>) {
        if self.chart_range == range {
            return;
        }
        self.chart_range = range;
        self.project_table.page = 0;
        self.project_table.selected.clear();
        cx.notify();
    }

    fn detail_filtered(&self) -> Vec<&WristbandDto> {
        let Some(project_id) = self.open_project.as_deref() else {
            return Vec::new();
        };
        self.wristbands
            .iter()
            .filter(|item| {
                item.project_id == project_id && item.archived == self.show_archived_wristbands
            })
            .collect()
    }

    fn open_wristband_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_wristband_form_with(None, window, cx);
    }

    fn open_edit_wristband_form(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.wristbands.iter().find(|w| w.id == id).cloned() {
            self.open_wristband_form_with(Some(item), window, cx);
        }
    }

    fn open_wristband_form_with(
        &mut self,
        item: Option<WristbandDto>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open_project.is_none() {
            return;
        }
        self.project_form = None;
        self.project_form_error = None;
        self.panel_open = true;
        self.wristband_form = Some(match &item {
            Some(item) => WristbandForm::Edit(item.id.clone()),
            None => WristbandForm::New,
        });
        self.wristband_error = None;
        self.material_open = false;
        let (name, description, category, material, quantity) = match &item {
            Some(item) => (
                item.name.clone(),
                item.description.clone(),
                item.category.clone(),
                item.material.clone(),
                item.quantity.to_string(),
            ),
            None => (
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ),
        };
        self.wristband_name_input
            .update(cx, |state, cx| state.set_value(name, window, cx));
        self.wristband_description_input
            .update(cx, |state, cx| state.set_value(description, window, cx));
        self.wristband_category_input
            .update(cx, |state, cx| state.set_value(category, window, cx));
        self.wristband_material_input
            .update(cx, |state, cx| state.set_value(material, window, cx));
        self.wristband_quantity_input
            .update(cx, |state, cx| state.set_value(quantity, window, cx));
        let handle = self.wristband_name_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn cancel_wristband_form(&mut self, cx: &mut Context<Self>) {
        let target = match self.wristband_form.take() {
            Some(WristbandForm::Edit(id)) => wristband_menu_id(&id),
            Some(WristbandForm::New) => "detail-add-wristband".to_owned(),
            None => "detail-add-wristband".to_owned(),
        };
        self.page_focus = Some(PageFocus::new(target, cx));
        self.wristband_error = None;
        self.material_open = false;
        self.close_panel();
        cx.notify();
    }

    fn save_wristband_from_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.wristband_form.clone() else {
            return;
        };
        let Some(project_id) = self.open_project.clone() else {
            return;
        };
        let name = self
            .wristband_name_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if name.is_empty() {
            self.wristband_error = Some(control_label("projects.panel.nameRequired").to_string());
            let handle = self.wristband_name_input.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
            cx.notify();
            return;
        }
        let category = self
            .wristband_category_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if category.is_empty() {
            self.wristband_error =
                Some(control_label("projects.detail.categoryRequired").to_string());
            cx.notify();
            return;
        }
        let material = self
            .wristband_material_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if material.is_empty() {
            self.wristband_error =
                Some(control_label("projects.detail.materialRequired").to_string());
            cx.notify();
            return;
        }
        let quantity_text = self
            .wristband_quantity_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let Ok(quantity) = quantity_text.parse::<u32>() else {
            self.wristband_error =
                Some(control_label("projects.detail.quantityInvalid").to_string());
            cx.notify();
            return;
        };
        if quantity == 0 {
            self.wristband_error =
                Some(control_label("projects.detail.quantityInvalid").to_string());
            cx.notify();
            return;
        }
        let description = self
            .wristband_description_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let input = WristbandInput {
            name,
            description,
            category,
            material,
            quantity,
            // Position choice is not offered yet; default to Left.
            security_cut: SecurityCutDto::Left,
        };
        let result = match &form {
            WristbandForm::New => self
                .service
                .create_wristband(&project_id, input)
                .map(|_| ()),
            WristbandForm::Edit(id) => self.service.update_wristband(id, input).map(|_| ()),
        };
        match result {
            Ok(()) => {
                let editing = matches!(form, WristbandForm::Edit(_));
                self.cancel_wristband_form(cx);
                if editing {
                    self.reload_overview();
                    let total = self.detail_filtered().len();
                    self.wristband_table.page =
                        self.wristband_table.page.min(TableState::last_page(total));
                } else {
                    self.show_archived_wristbands = false;
                    self.refresh_overview();
                    let total = self.detail_filtered().len();
                    self.wristband_table.page =
                        self.wristband_table.page.min(TableState::last_page(total));
                }
            }
            Err(error) => {
                self.wristband_error = Some(i18n::translate_error(&error, Lang::En));
            }
        }
        cx.notify();
    }

    fn open_wristband(&mut self, id: String, cx: &mut Context<Self>) {
        let before = self.nav_location();
        let Some((item_id, item_name, project_id)) = self
            .wristbands
            .iter()
            .find(|w| w.id == id)
            .map(|w| (w.id.clone(), w.name.clone(), w.project_id.clone()))
        else {
            return;
        };
        self.page_focus = Some(PageFocus::new("wristband-detail-page", cx));
        self.leave_wristband();
        self.open_project = Some(project_id);
        self.section = SidebarSection::Projects;
        self.open_wristband = Some(id);
        self.load_wristband_detail();
        self.wizard_step = if self.detail_artwork.is_none() {
            WizardStep::Artwork
        } else if self
            .detail_data
            .as_ref()
            .and_then(|data| data.source)
            .is_none()
        {
            WizardStep::Data
        } else {
            WizardStep::Canvas
        };
        self.wristband_table.selected.clear();
        self.wristband_table.selected.insert(item_id);
        self.status_context = item_name.into();
        self.commit_nav_history(before);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn leave_wristband(&mut self) {
        if let Some(id) = self.open_wristband.take()
            && !self.canvas_locked()
            && self.canvas_dirty()
        {
            self.canvas_drafts.insert(
                id,
                CanvasDraft {
                    saved: std::mem::take(&mut self.canvas_saved),
                    elements: std::mem::take(&mut self.canvas_elements),
                    saved_guides: std::mem::take(&mut self.canvas_saved_guides),
                    guides: std::mem::take(&mut self.canvas_guides),
                },
            );
        }
        self.clear_wristband_detail();
    }

    fn clear_wristband_detail(&mut self) {
        self.detail_artwork = None;
        self.detail_data = None;
        self.detail_rows.clear();
        self.data_page = 0;
        self.pending_artwork = None;
        self.pending_data = None;
        self.artwork_error = None;
        self.data_error = None;
        self.data_create_open = false;
        self.data_create_drafts.clear();
        self.canvas_elements.clear();
        self.canvas_saved.clear();
        self.canvas_guides.clear();
        self.canvas_saved_guides.clear();
        self.canvas_undo.clear();
        self.canvas_redo.clear();
        self.canvas_clipboard = None;
        self.canvas_paste_count = 0;
        self.canvas_guide_drag = None;
        self.canvas_guide_draft = None;
        self.canvas_space_held = false;
        self.canvas_eyedropper = false;
        self.canvas_color_open = false;
        self.canvas_rotation_mode = None;
        self.canvas_extra_selection.clear();
        self.canvas_selected = None;
        self.canvas_values.clear();
        self.canvas_backdrop = None;
        self.canvas_preview = None;
        self.canvas_problems.clear();
        self.canvas_error = None;
        self.canvas_panel_width = PANEL_MIN_WIDTH;
        self.canvas_panel_hidden = false;
        self.canvas_drag = None;
        self.canvas_rotate = None;
        self.canvas_snap_x = None;
        self.canvas_snap_y = None;
        self.canvas_zoom = 1.0;
        self.canvas_pan_x = 0.0;
        self.canvas_pan_y = 0.0;
        self.canvas_tool = CanvasTool::Select;
        self.canvas_context = None;
        self.canvas_pan_drag = None;
        self.wizard_step = WizardStep::Artwork;
        self.merge_preview = None;
        self.preview_sheet = 0;
        self.merge_problems.clear();
        self.merge_plan = None;
        self.merge_error = None;
    }

    fn load_wristband_detail(&mut self) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        self.detail_artwork = self.service.get_artwork(&id).ok().flatten();
        self.detail_data = self.service.data(&id).ok();
        self.pending_artwork = None;
        self.pending_data = None;
        self.artwork_error = None;
        self.data_error = None;
        self.data_create_open = false;
        self.data_create_drafts.clear();
        let layout = self.service.canvas_layout(&id).ok();
        self.canvas_elements = layout
            .as_ref()
            .map(|layout| layout.elements.clone())
            .unwrap_or_default();
        self.canvas_saved = self.canvas_elements.clone();
        self.canvas_guides = layout.map(|layout| layout.guides).unwrap_or_default();
        self.canvas_saved_guides = self.canvas_guides.clone();
        if let Some(draft) = self.canvas_drafts.remove(&id)
            && !self.canvas_locked()
            && draft.saved == self.canvas_saved
            && draft.saved_guides == self.canvas_saved_guides
        {
            self.canvas_elements = draft.elements;
            self.canvas_guides = draft.guides;
        }
        self.canvas_undo.clear();
        self.canvas_redo.clear();
        self.canvas_clipboard = None;
        self.canvas_paste_count = 0;
        self.canvas_guide_drag = None;
        self.canvas_guide_draft = None;
        self.canvas_space_held = false;
        self.canvas_eyedropper = false;
        self.canvas_color_open = false;
        self.preview_sheet = 0;
        self.canvas_rotation_mode = None;
        self.canvas_extra_selection.clear();
        self.canvas_selected = None;
        self.canvas_problems.clear();
        self.canvas_error = None;
        self.canvas_panel_width = PANEL_MIN_WIDTH;
        self.canvas_panel_hidden = false;
        self.canvas_drag = None;
        self.canvas_zoom = 1.0;
        self.canvas_pan_x = 0.0;
        self.canvas_pan_y = 0.0;
        self.canvas_tool = CanvasTool::Select;
        self.canvas_context = None;
        self.canvas_pan_drag = None;
        self.refresh_canvas_preview();
        self.load_wristband_rows();
    }

    fn choose_wristband_file(&self, kind: WristbandFile, cx: &mut Context<Self>) {
        let Some(wristband_id) = self.open_wristband.clone() else {
            return;
        };
        if self.canvas_locked() {
            return;
        }
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let result = picker.await;
            this.update(cx, |s, cx| {
                if s.open_wristband.as_ref() != Some(&wristband_id) || s.canvas_locked() {
                    return;
                }
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first() {
                            let path = path.to_string_lossy().into_owned();
                            match kind {
                                WristbandFile::Artwork => s.handle_artwork_path(path, cx),
                                WristbandFile::Data => s.handle_data_path(path, cx),
                            }
                        }
                    }
                    Ok(Ok(None)) => {}
                    _ => {
                        let message = Some(control_label("common.filePickerError").to_string());
                        match kind {
                            WristbandFile::Artwork => s.artwork_error = message,
                            WristbandFile::Data => s.data_error = message,
                        }
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn nav_location(&self) -> NavLocation {
        NavLocation {
            section: self.section,
            project: self.open_project.clone(),
            wristband: self.open_wristband.clone(),
            wizard_step: self.wizard_step,
        }
    }

    /// A new navigation clears Forward. Wizard steps stay within the current page.
    fn commit_nav_history(&mut self, before: NavLocation) {
        let after = self.nav_location();
        if after == before {
            return;
        }
        self.nav_back.push(before);
        if self.nav_back.len() > 50 {
            self.nav_back.remove(0);
        }
        self.nav_forward.clear();
    }

    fn go_back_nav(&mut self, cx: &mut Context<Self>) {
        let Some(location) = self.nav_back.pop() else {
            return;
        };
        let current = self.nav_location();
        let restore_project = (location.section == SidebarSection::Projects
            && location.project.is_none())
        .then(|| current.project.clone())
        .flatten();
        if location.section == SidebarSection::Projects && location.wristband.is_none() {
            let row = if location.project.is_none() {
                current.project.as_ref()
            } else if location.project == current.project {
                current.wristband.as_ref()
            } else {
                None
            };
            self.page_focus = row.map(|id| PageFocus::new(id.clone(), cx));
        }
        self.nav_forward.push(current);
        self.apply_nav_location(location, cx);
        if let Some(id) = restore_project
            && !self.reveal_project_row(&id)
        {
            self.focus_project_list(cx);
        }
    }

    fn go_forward_nav(&mut self, cx: &mut Context<Self>) {
        let Some(location) = self.nav_forward.pop() else {
            return;
        };
        let current = self.nav_location();
        self.nav_back.push(current);
        self.apply_nav_location(location, cx);
    }

    /// Breadcrumb/search jump: like a fresh navigation, the
    /// current stop goes on the Back stack and Forward clears.
    fn navigate_to(&mut self, location: NavLocation, cx: &mut Context<Self>) {
        if location == self.nav_location() {
            return;
        }
        let current = self.nav_location();
        self.nav_back.push(current);
        if self.nav_back.len() > 50 {
            self.nav_back.remove(0);
        }
        self.nav_forward.clear();
        self.apply_nav_location(location, cx);
    }

    fn search_hits(&self, query: &str) -> Vec<NavSearchHit> {
        nav_search_results(&self.projects, &self.wristbands, query)
    }

    fn pick_first_nav_search_hit(&mut self, cx: &mut Context<Self>) {
        let query = self.nav_search_input.read(cx).value();
        let hits = self.search_hits(&query);
        if let Some(hit) = hits.into_iter().next() {
            self.open_nav_search_hit(hit, cx);
        }
    }

    fn open_nav_search_hit(&mut self, hit: NavSearchHit, cx: &mut Context<Self>) {
        self.nav_search_pending_clear = true;
        self.nav_search_query.clear();
        self.nav_search_open = false;
        match hit.kind {
            NavSearchHitKind::Project => self.open_project(hit.id, cx),
            NavSearchHitKind::Wristband => self.open_wristband(hit.id, cx),
        }
    }

    fn apply_nav_location(&mut self, mut location: NavLocation, cx: &mut Context<Self>) {
        let was_canvas = self.canvas_panel_content();
        // Drop stops whose project or wristband was deleted since
        // the stop was recorded.
        if let Some(project_id) = location.project.clone()
            && !self.projects.iter().any(|project| project.id == project_id)
        {
            location.project = None;
            location.wristband = None;
            location.section = SidebarSection::Projects;
        }
        if let Some(wristband_id) = location.wristband.clone() {
            match self.wristbands.iter().find(|item| item.id == wristband_id) {
                Some(item) if self.projects.iter().any(|p| p.id == item.project_id) => {
                    location.project = Some(item.project_id.clone());
                    location.section = SidebarSection::Projects;
                }
                _ => location.wristband = None,
            }
        }

        let project_changed = self.open_project != location.project;
        self.section = location.section;
        self.records
            .update(cx, |r, cx| r.open(location.section, cx));
        self.open_project = location.project.clone();

        if let Some(wristband_id) = location.wristband.clone() {
            if self.open_wristband.as_deref() != Some(wristband_id.as_str()) {
                self.leave_wristband();
                self.open_wristband = Some(wristband_id.clone());
                self.load_wristband_detail();
                self.wristband_table.selected.clear();
                self.wristband_table.selected.insert(wristband_id);
            }
            self.wizard_step = location.wizard_step;
            if self.wizard_step == WizardStep::Preview {
                if !self.canvas_dirty() {
                    self.refresh_merge_preview();
                } else {
                    self.wizard_step = WizardStep::Canvas;
                }
            }
        } else if self.open_wristband.is_some() {
            self.leave_wristband();
        }

        if project_changed || location.project.is_none() {
            self.clear_wristband_form();
            self.show_archived_wristbands = false;
            self.wristband_archive_error = None;
        }

        self.status_context = if let Some(item) = location
            .wristband
            .as_ref()
            .and_then(|id| self.wristbands.iter().find(|item| &item.id == id))
        {
            item.name.clone().into()
        } else if let Some(project) = location
            .project
            .as_ref()
            .and_then(|id| self.projects.iter().find(|project| &project.id == id))
        {
            project.name.clone().into()
        } else {
            control_label(location.section.title_key())
        };

        if location.project.is_none() && location.section == SidebarSection::Projects {
            self.refresh_overview();
        }
        if was_canvas && !self.canvas_panel_content() {
            self.leave_canvas();
        }
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn set_wizard_step(&mut self, step: WizardStep, cx: &mut Context<Self>) {
        if step != WizardStep::Artwork && self.pending_artwork.is_some() {
            self.artwork_error
                .get_or_insert_with(|| control_label("gpui.artwork.saveBeforeLeaving").to_string());
            cx.notify();
            return;
        }
        let leaving_canvas = self.wizard_step == WizardStep::Canvas && step != WizardStep::Canvas;
        let leaving_preview =
            self.wizard_step == WizardStep::Preview && step != WizardStep::Preview;
        if step == WizardStep::Preview {
            if self.pending_data.is_some() {
                self.confirm_import_data(cx);
                if self.pending_data.is_some() {
                    self.wizard_step = WizardStep::Data;
                    if leaving_canvas {
                        self.leave_canvas();
                    }
                    cx.notify();
                    return;
                }
            }
            if self.canvas_dirty() {
                self.save_canvas_layout(cx);
                if self.canvas_dirty() {
                    self.wizard_step = WizardStep::Canvas;
                    cx.notify();
                    return;
                }
            }
            self.refresh_merge_preview();
        }
        self.wizard_step = step;
        if leaving_canvas {
            self.leave_canvas();
        }
        if step == WizardStep::Preview {
            self.panel_open = true;
        }
        if leaving_preview && self.project_form.is_none() && self.wristband_form.is_none() {
            self.close_panel();
        }
        cx.notify();
    }

    fn choose_project_import(&mut self, cx: &mut Context<Self>) {
        if self.project_transfer.pending() {
            return;
        }
        self.project_transfer = ProjectTransfer::Busy("projectFile.reading");
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(control_label("projectFile.import")),
        });
        let service = self.service.clone();
        cx.spawn(async move |this, cx| {
            let next = match picker.await {
                Ok(Ok(paths)) => match paths.and_then(|paths| paths.into_iter().next()) {
                    Some(path) if is_project_file(&path) => {
                        cx.background_executor()
                            .spawn(async move {
                                match service.inspect_project(&path.to_string_lossy()) {
                                    Ok(summary) => ProjectTransfer::Review(path, summary),
                                    Err(error) => ProjectTransfer::Finished(Err(
                                        i18n::translate_error(&error, Lang::En),
                                    )),
                                }
                            })
                            .await
                    }
                    Some(_) => ProjectTransfer::Finished(Err(control_label(
                        "projectFile.extension",
                    )
                    .to_string())),
                    None => ProjectTransfer::Idle,
                },
                _ => ProjectTransfer::Finished(Err(
                    control_label("common.filePickerError").to_string()
                )),
            };
            this.update(cx, |this, cx| {
                this.project_transfer = next;
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn confirm_project_import(&mut self, cx: &mut Context<Self>) {
        let ProjectTransfer::Review(path, summary) = &self.project_transfer else {
            return;
        };
        let path = path.clone();
        let replace = summary.exists;
        let service = self.service.clone();
        self.project_transfer = ProjectTransfer::Busy("projectFile.importing");
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.import_project(&path.to_string_lossy(), replace) })
                .await;
            this.update(cx, |this, cx| {
                let outcome = result
                    .map(|imported| {
                        this.leave_wristband();
                        for band in this
                            .wristbands
                            .iter()
                            .filter(|b| b.project_id == imported.project_id)
                        {
                            this.print_outcomes.remove(&band.id);
                            this.canvas_drafts.remove(&band.id);
                        }
                        this.refresh_overview();
                        this.open_project(imported.project_id, cx);
                        let mut message = control_label("projects.imported").to_string();
                        if imported.shared_codes > 0 {
                            message.push(' ');
                            message.push_str(&i18n::translate(
                                Lang::En,
                                "projects.sharedCodes",
                                &[("count", i18n::P::N(imported.shared_codes.into()))],
                            ));
                        }
                        message
                    })
                    .map_err(|error| i18n::translate_error(&error, Lang::En));
                this.project_transfer = ProjectTransfer::Finished(outcome);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn choose_project_export(&mut self, id: String, suggested_name: &str, cx: &mut Context<Self>) {
        if self.project_transfer.pending() {
            return;
        }
        self.project_transfer = ProjectTransfer::Busy("projectFile.exporting");
        let picker = cx.prompt_for_new_path(Path::new("."), Some(suggested_name));
        let service = self.service.clone();
        cx.spawn(async move |this, cx| {
            let next = match picker.await {
                Ok(Ok(Some(path))) if is_project_file(&path) => {
                    let result = cx
                        .background_executor()
                        .spawn(async move { service.export_project(&id, &path.to_string_lossy()) })
                        .await;
                    ProjectTransfer::Finished(
                        result
                            .map(|file| {
                                control_label_with("projectFile.exportDone", "path", &file.path)
                                    .to_string()
                            })
                            .map_err(|error| i18n::translate_error(&error, Lang::En)),
                    )
                }
                Ok(Ok(Some(_))) => ProjectTransfer::Finished(Err(control_label(
                    "projectFile.extension",
                )
                .to_string())),
                Ok(Ok(None)) => ProjectTransfer::Idle,
                _ => ProjectTransfer::Finished(Err(
                    control_label("common.filePickerError").to_string()
                )),
            };
            this.update(cx, |this, cx| {
                this.project_transfer = next;
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn open_project(&mut self, id: String, cx: &mut Context<Self>) {
        let before = self.nav_location();
        let Some((project_id, project_name)) = self
            .projects
            .iter()
            .find(|p| p.id == id)
            .map(|p| (p.id.clone(), p.name.clone()))
        else {
            return;
        };
        self.page_focus = Some(PageFocus::new("project-export", cx));
        self.peek_sidebar = false;
        self.show_archived_wristbands = false;
        self.wristband_archive_error = None;
        self.open_project = Some(id);
        self.leave_wristband();
        self.section = SidebarSection::Projects;
        self.project_table.selected.clear();
        self.project_table.selected.insert(project_id);
        self.status_context = project_name.into();
        self.commit_nav_history(before);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn open_section(&mut self, section: SidebarSection, cx: &mut Context<Self>) {
        let before = self.nav_location();
        self.open_project = None;
        self.leave_wristband();
        self.clear_wristband_form();
        if section == SidebarSection::Projects {
            self.refresh_overview();
            self.show_archived_projects = false;
            self.project_archive_error = None;
            self.show_archived_wristbands = false;
            self.wristband_archive_error = None;
        }
        self.peek_sidebar = false;
        self.section = section;
        self.project_form = None;
        self.records.update(cx, |r, cx| r.open(section, cx));
        self.status_context = control_label(section.title_key());
        self.commit_nav_history(before);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn open_new_project_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_project_form(None, window, cx);
    }

    fn open_edit_project_form(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(project) = self.projects.iter().find(|p| p.id == id).cloned() {
            self.open_project_form(Some(project), window, cx);
        }
    }

    fn open_project_form(
        &mut self,
        project: Option<ProjectDto>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let form = project.as_ref().map_or(ProjectForm::New, |project| {
            ProjectForm::Edit(project.id.clone())
        });
        if self.project_form.as_ref() == Some(&form) && self.panel_open {
            window.focus(&self.project_name_input.focus_handle(cx), cx);
            return;
        }
        self.panel_open = true;
        self.project_form = Some(form);
        self.wristband_form = None;
        self.wristband_error = None;
        self.project_form_error = None;
        let (name, description, organizer) = project
            .map(|p| (p.name, p.description, p.organizer))
            .unwrap_or_default();
        self.project_name_input
            .update(cx, |state, cx| state.set_value(name, window, cx));
        self.project_description_input
            .update(cx, |state, cx| state.set_value(description, window, cx));
        self.project_organizer_input
            .update(cx, |state, cx| state.set_value(organizer, window, cx));
        self.organizer_open = false;
        let handle = self.project_name_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn cancel_project_form(&mut self, cx: &mut Context<Self>) {
        match self.project_form.take() {
            Some(ProjectForm::Edit(id)) if self.reveal_project_row(&id) => {
                self.page_focus = Some(PageFocus::new(project_menu_id(&id), cx));
            }
            Some(ProjectForm::New) => self.page_focus = Some(PageFocus::new("projects-add", cx)),
            _ => self.focus_project_list(cx),
        }
        self.project_form_error = None;
        self.organizer_open = false;
        self.close_panel();
        cx.notify();
    }

    fn open_organizer_menu(&mut self, cx: &mut Context<Self>) {
        self.organizer_open = true;
        cx.notify();
    }

    fn toggle_organizer_menu(&mut self, cx: &mut Context<Self>) {
        self.organizer_open = !self.organizer_open;
        cx.notify();
    }

    fn open_material_menu(&mut self, cx: &mut Context<Self>) {
        self.material_open = true;
        cx.notify();
    }

    fn toggle_material_menu(&mut self, cx: &mut Context<Self>) {
        self.material_open = !self.material_open;
        cx.notify();
    }

    fn select_material(&mut self, value: String, window: &mut Window, cx: &mut Context<Self>) {
        self.wristband_material_input
            .update(cx, |state, cx| state.set_value(value, window, cx));
        self.material_open = false;
        cx.notify();
    }

    fn select_organizer(&mut self, value: String, window: &mut Window, cx: &mut Context<Self>) {
        self.project_organizer_input
            .update(cx, |state, cx| state.set_value(value, window, cx));
        self.organizer_open = false;
        cx.notify();
    }

    fn save_project_from_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.project_form else {
            return;
        };
        let name = self.project_name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.project_form_error =
                Some(control_label("projects.panel.nameRequired").to_string());
            let handle = self.project_name_input.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
            cx.notify();
            return;
        }
        let description = self
            .project_description_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let organizer = self
            .project_organizer_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let result = match form {
            ProjectForm::New => self.service.create_project(name, description, organizer),
            ProjectForm::Edit(id) => self.service.update_project(
                id,
                ProjectInput {
                    name,
                    description,
                    organizer,
                },
            ),
        };
        match result {
            Ok(project) => {
                if matches!(form, ProjectForm::New) {
                    self.show_archived_projects = false;
                    self.refresh_overview();
                    self.project_table.selected.insert(project.id);
                } else {
                    self.reload_overview();
                }
                self.cancel_project_form(cx);
                self.status_context = project.name.into();
            }
            Err(error) => {
                if let kemxtri_host::error::CommandError::Validation { field, .. } = &error {
                    let handle = match field.as_str() {
                        "name" => self.project_name_input.read(cx).focus_handle(cx),
                        "organizer" => self.project_organizer_input.read(cx).focus_handle(cx),
                        "description" => self.project_description_input.read(cx).focus_handle(cx),
                        _ => self.project_name_input.read(cx).focus_handle(cx),
                    };
                    window.focus(&handle, cx);
                }
                self.project_form_error = Some(i18n::translate_error(&error, Lang::En));
            }
        }
        cx.notify();
    }

    fn track_edge_hover(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) {
        let mut changed = false;
        self.peek_pointer = (x, y);
        self.peek_viewport = (width, height);
        let in_workspace = y >= f32::from(TITLE_BAR_H) && y <= height - f32::from(STATUS_BAR_H);
        if self.sidebar_open && !self.compact_form {
            if self.peek_sidebar {
                self.peek_sidebar = false;
                changed = true;
            }
            if matches!(self.peek_since, Some((PeekSide::Sidebar, _))) {
                self.peek_since = None;
            }
        } else if self.peek_sidebar {
            if x >= f32::from(SIDE_PANE_WIDTH) {
                self.peek_sidebar = false;
                changed = true;
            }
        } else if in_workspace && x <= 20. {
            match self.peek_since {
                Some((PeekSide::Sidebar, since)) if since.elapsed() >= PEEK_DELAY => {
                    self.peek_since = None;
                    self.peek_sidebar = true;
                    changed = true;
                }
                Some((PeekSide::Sidebar, _)) => {}
                _ => self.arm_peek_timer(PeekSide::Sidebar, cx),
            }
        } else if matches!(self.peek_since, Some((PeekSide::Sidebar, _))) {
            self.peek_since = None;
        }
        if self.panel_open {
            if self.peek_panel {
                self.peek_panel = false;
                changed = true;
            }
            if matches!(self.peek_since, Some((PeekSide::Panel, _))) {
                self.peek_since = None;
            }
        } else if self.peek_panel {
            if x <= width - self.panel_width || !self.panel_has_content() {
                self.peek_panel = false;
                changed = true;
            }
        } else if in_workspace && x >= width - 20. && self.panel_has_content() {
            match self.peek_since {
                Some((PeekSide::Panel, since)) if since.elapsed() >= PEEK_DELAY => {
                    self.peek_since = None;
                    self.peek_panel = true;
                    changed = true;
                }
                Some((PeekSide::Panel, _)) => {}
                _ => self.arm_peek_timer(PeekSide::Panel, cx),
            }
        } else if matches!(self.peek_since, Some((PeekSide::Panel, _))) {
            self.peek_since = None;
        }
        if changed {
            cx.notify();
        }
    }

    /// Starts the dwell timer for a peek pane; if the pointer is
    /// still on the edge when it elapses, the pane opens even if
    /// the pointer stopped moving.
    fn arm_peek_timer(&mut self, side: PeekSide, cx: &mut Context<Self>) {
        self.peek_generation = self.peek_generation.wrapping_add(1);
        let generation = self.peek_generation;
        self.peek_since = Some((side, Instant::now()));
        if cfg!(test) {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PEEK_DELAY).await;
            this.update(cx, |this, cx| this.try_open_peek(side, generation, cx))
                .ok();
        })
        .detach();
    }

    fn try_open_peek(&mut self, side: PeekSide, generation: u64, cx: &mut Context<Self>) {
        if generation != self.peek_generation {
            return;
        }
        let Some((pending, since)) = self.peek_since else {
            return;
        };
        if pending != side || since.elapsed() < PEEK_DELAY {
            return;
        }
        let (x, y) = self.peek_pointer;
        let (width, height) = self.peek_viewport;
        let in_workspace = y >= f32::from(TITLE_BAR_H) && y <= height - f32::from(STATUS_BAR_H);
        if !in_workspace {
            return;
        }
        match side {
            PeekSide::Sidebar if !self.sidebar_open && x <= 20. => {
                self.peek_since = None;
                self.peek_sidebar = true;
                cx.notify();
            }
            PeekSide::Panel if !self.panel_open && x >= width - 20. && self.panel_has_content() => {
                self.peek_since = None;
                self.peek_panel = true;
                cx.notify();
            }
            _ => {}
        }
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        if self.mode == AppMode::Console {
            self.marlow
                .update(cx, |console, cx| console.toggle_sidebar(cx));
            return;
        }
        if self.compact_form {
            self.peek_sidebar = !self.peek_sidebar;
            cx.notify();
            return;
        }
        self.sidebar_open = !self.sidebar_open;
        self.peek_sidebar = false;
        self.peek_since = None;
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn begin_panel_resize(&mut self, x: f32, _cx: &mut Context<Self>) {
        self.panel_resizing = true;
        self.panel_resize_start_x = x;
        self.panel_resize_start_width = *self.active_panel_width();
    }

    fn active_panel_width(&mut self) -> &mut f32 {
        if self.canvas_panel_content() {
            &mut self.canvas_panel_width
        } else {
            &mut self.panel_width
        }
    }

    fn resize_panel_to(&mut self, x: f32, cx: &mut Context<Self>) {
        if !self.panel_resizing {
            return;
        }
        let raw = self.panel_resize_start_width + (self.panel_resize_start_x - x);
        let clamped = raw.clamp(PANEL_MIN_WIDTH, PANEL_MAX_WIDTH);
        let width = self.active_panel_width();
        if clamped != *width {
            *width = clamped;
            cx.notify();
        }
    }

    fn end_panel_resize(&mut self, cx: &mut Context<Self>) {
        if self.panel_resizing {
            self.panel_resizing = false;
            let width = self.active_panel_width();
            *width = snap_panel_width(*width);
            cx.notify();
        }
    }

    /// Content controlled by the title-bar toggle and edge peek.
    fn panel_has_content(&self) -> bool {
        self.mode == AppMode::Studio
            && (self.project_form.is_some()
                || self.wristband_form.is_some()
                || self.preview_panel_content())
    }

    fn preview_panel_content(&self) -> bool {
        self.project_form.is_none()
            && self.wristband_form.is_none()
            && self.wizard_step == WizardStep::Preview
            && self.open_wristband.is_some()
    }

    fn canvas_panel_content(&self) -> bool {
        self.mode == AppMode::Studio
            && self.project_form.is_none()
            && self.wristband_form.is_none()
            && self.wizard_step == WizardStep::Canvas
            && self.open_wristband.is_some()
    }

    fn leave_canvas(&mut self) {
        self.canvas_panel_width = PANEL_MIN_WIDTH;
        self.canvas_panel_hidden = false;
        self.panel_resizing = false;
        self.canvas_space_held = false;
        self.canvas_pan_drag = None;
    }

    fn close_panel(&mut self) {
        if self.panel_open {
            self.panel_open = false;
        }
    }

    fn clear_wristband_form(&mut self) {
        if self.wristband_form.is_some() {
            self.wristband_form = None;
            self.wristband_error = None;
            self.material_open = false;
            self.close_panel();
        }
    }

    fn toggle_panel(&mut self, cx: &mut Context<Self>) {
        if self.canvas_panel_content() {
            self.canvas_panel_hidden = !self.canvas_panel_hidden;
            self.panel_resizing = false;
            self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
            cx.notify();
            return;
        }
        if !self.panel_has_content() {
            return;
        }
        self.panel_open = !self.panel_open;
        self.peek_panel = false;
        self.peek_since = None;
        if !self.panel_open {
            self.project_form = None;
            self.project_form_error = None;
            self.wristband_form = None;
            self.wristband_error = None;
            self.material_open = false;
        }
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    /// Lets the current page replace the contextual status message.
    #[allow(dead_code)]
    pub fn set_status_context(&mut self, context: impl Into<SharedString>, cx: &mut Context<Self>) {
        let context = context.into();
        if self.status_context != context {
            self.status_context = context;
            cx.notify();
        }
    }
}

impl Shell {
    fn status_bar(&self, cx: &App) -> impl IntoElement + use<> {
        let context = match self.mode {
            AppMode::Console => control_label("console.status"),
            AppMode::Studio => format!(
                "{} · {}",
                control_label("studio.status"),
                self.status_context
            )
            .into(),
        };
        div()
            .id("status-bar")
            .test_support()
            .w_full()
            .flex_shrink_0()
            .h(if self.mode == AppMode::Console {
                marlow::STATUS_HEIGHT
            } else {
                STATUS_BAR_H
            })
            .child(
                StatusBar::new()
                    .size_full()
                    .bg(cx.theme().background)
                    .border_color(cx.theme().title_bar_border)
                    .px(px(20.))
                    .left(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(connection_indicator(cx, &self.tooltip))
                            .child(div().truncate().child(context)),
                    )
                    .right(self.version.clone()),
            )
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let console = self.mode == AppMode::Console;
        let section = self.section;
        if !console
            && let Some(target) = &mut self.page_focus
            && std::mem::take(&mut target.pending)
        {
            window.focus(&target.handle, cx);
        }
        let shell = cx.entity();

        let move_shell = shell.clone();
        let up_shell = shell.clone();
        let dismiss_shell = shell.clone();
        let viewport_width = f32::from(window.viewport_size().width);
        let form_open = self.panel_open && self.panel_has_content();
        let canvas_inspector = self.canvas_panel_content();
        // GPUI hides the cursor before dispatching each repeated Space key.
        // Keep it visible throughout Canvas, then restore the app's policy.
        if canvas_inspector && self.canvas_previous_cursor_mode.is_none() {
            self.canvas_previous_cursor_mode = Some(cx.cursor_hide_mode());
            cx.set_cursor_hide_mode(gpui_kit::CursorHideMode::Never);
        } else if !canvas_inspector && let Some(mode) = self.canvas_previous_cursor_mode.take() {
            cx.set_cursor_hide_mode(mode);
        }
        if console {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .child(div().flex_1().min_h_0().child(self.marlow.clone()))
                .child(self.status_bar(cx))
                .child(self.tooltip.clone());
        }
        let compact_form = (form_open || canvas_inspector) && viewport_width < 1280.;
        self.compact_form = compact_form;
        let width_limit = (viewport_width * 0.42).max(PANEL_MIN_WIDTH);
        let inspector_width = self.canvas_panel_width.min(width_limit);
        let panel_width = self.panel_width.min(width_limit);
        let sidebar_expanded = self.sidebar_open && !compact_form;
        let panel_to = if form_open { panel_width } else { 0. };
        let peek_panel_width = panel_width;
        // GPUI has no backdrop blur; a translucent veil over the page is the
        // supported stand-in while a peek pane floats above it.
        let panel_peeking = self.peek_panel && !self.panel_open && self.panel_has_content();
        let peek_active =
            (self.peek_sidebar && (!self.sidebar_open || compact_form)) || panel_peeking;
        let peek_scrim = cx.theme().background.opacity(0.62);
        if self.nav_search_pending_clear {
            self.nav_search_pending_clear = false;
            self.nav_search_input
                .update(cx, |state, cx| state.set_value("", window, cx));
        }
        let nav_bar_data = NavBarData {
            can_back: !self.nav_back.is_empty(),
            can_forward: !self.nav_forward.is_empty(),
            section,
            project: self
                .open_project
                .as_ref()
                .and_then(|id| self.projects.iter().find(|p| &p.id == id))
                .map(|project| (project.id.clone(), project.name.clone())),
            wristband: self
                .open_wristband
                .as_ref()
                .and_then(|id| self.wristbands.iter().find(|w| &w.id == id))
                .map(|item| (item.id.clone(), item.name.clone())),
            search_input: self.nav_search_input.clone(),
            search_open: self.nav_search_open,
            search_hits: self.search_hits(&self.nav_search_query),
        };
        let page = PageView {
            records: &self.records,
            editing_form: self.project_form.is_some() || self.wristband_form.is_some(),
            delete_error: self
                .delete_failure
                .as_ref()
                .filter(|f| f.project == self.open_project)
                .map(|f| f.message.as_str()),
            compact_projects_chart: window.viewport_size().height < cx.theme().font_size * 48.,
            page_focus: self.page_focus.as_ref(),
            project_transfer: &self.project_transfer,
            show_archived_projects: self.show_archived_projects,
            project_archive_error: self.project_archive_error.as_deref(),
            show_archived_wristbands: self.show_archived_wristbands,
            wristband_archive_error: self.wristband_archive_error.as_deref(),
            section,
            theme: self.theme,
            dashboard: self.dashboard.as_ref(),
            projects: &self.projects,
            range: self.chart_range,
            wristbands: &self.wristbands,
            project_table: &self.project_table,
            open_project: self
                .open_project
                .as_ref()
                .and_then(|id| self.projects.iter().find(|p| &p.id == id)),
            open_wristband: self
                .open_wristband
                .as_ref()
                .and_then(|id| self.wristbands.iter().find(|w| &w.id == id)),
            wristband_table: &self.wristband_table,
            detail_artwork: self.detail_artwork.as_ref(),
            detail_data: self.detail_data.as_ref(),
            detail_rows: &self.detail_rows,
            data_page: self.data_page,
            pending_artwork: self.pending_artwork.as_ref(),
            pending_fit: self.pending_fit,
            pending_data: self.pending_data.as_ref(),
            artwork_error: self.artwork_error.as_deref(),
            data_error: self.data_error.as_deref(),
            generator_error: self.generator_error,
            data_create_open: self.data_create_open,
            data_create_kind: self.data_create_kind,
            data_create_drafts: &self.data_create_drafts,
            data_column_name_input: &self.data_column_name_input,
            data_prefix_input: &self.data_prefix_input,
            data_length_input: &self.data_length_input,
            data_digits_input: &self.data_digits_input,
            data_start_input: &self.data_start_input,
            data_value_input: &self.data_value_input,
            canvas_elements: &self.canvas_elements,
            canvas_values: &self.canvas_values,
            canvas_selected: self.canvas_selected,
            canvas_selection: self.canvas_selection_indices(),
            canvas_backdrop: self.canvas_backdrop.as_ref().map(|(_, image)| image),
            canvas_preview: self.canvas_preview.as_ref(),
            canvas_error: self.canvas_error.as_deref(),
            canvas_locked: self
                .detail_data
                .as_ref()
                .map(|data| data.locked)
                .unwrap_or(false),
            canvas_dirty: self.canvas_dirty(),
            has_saved_layout: !self.canvas_saved.is_empty(),
            canvas_bounds: &self.canvas_bounds,
            canvas_zoom: self.canvas_zoom,
            canvas_pan: (self.canvas_pan_x, self.canvas_pan_y),
            canvas_tool: self.canvas_tool,
            canvas_context: self.canvas_context,
            canvas_panning: self.canvas_pan_drag.is_some(),
            canvas_dragging: self.canvas_drag.is_some(),
            canvas_viewport_bounds: &self.canvas_viewport_bounds,
            canvas_inspector_space: px(if canvas_inspector && self.canvas_panel_hidden {
                inspector_width
            } else {
                0.
            }),
            canvas_editor_bounds: &self.canvas_editor_bounds,
            canvas_size_input: &self.canvas_size_input,
            canvas_color_state: &self.canvas_color_state,
            canvas_snap_object: self.canvas_snap_object,
            canvas_snap_guide: self.canvas_snap_guide,
            canvas_snap_page: self.canvas_snap_page,
            canvas_grid_visible: self.canvas_grid_visible,
            canvas_grid_spacing_mm: self.canvas_grid_spacing_mm,
            canvas_snap_x: self.canvas_snap_x,
            canvas_snap_y: self.canvas_snap_y,
            canvas_rotating: self.canvas_rotation_mode,
            canvas_guides: &self.canvas_guides,
            canvas_guide_draft: self.canvas_guide_draft,
            canvas_space_held: self.canvas_space_held,
            canvas_eyedropper: self.canvas_eyedropper,
            canvas_color_open: self.canvas_color_open,
            canvas_color_bounds: &self.canvas_color_bounds,
            canvas_focus: &self.canvas_focus,
            canvas_clipboard_empty: self.canvas_clipboard.is_none(),
            wizard_step: self.wizard_step,
            merge_preview: self.merge_preview.as_ref(),
            preview_sheet: self.preview_sheet,
            print_busy: self.printing.is_some(),
            merge_plan: self.merge_plan.as_ref(),
        };
        let sidebar_visible = sidebar_expanded || self.peek_sidebar;
        let (glyph, hint) = sidebar_toggle(sidebar_visible);
        let sidebar_shell = shell.clone();

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .on_mouse_move(move |event, window, cx| {
                let x = f32::from(event.position.x);
                let y = f32::from(event.position.y);
                let position = event.position;
                let viewport = window.viewport_size();
                let width = f32::from(viewport.width);
                let height = f32::from(viewport.height);
                move_shell.update(cx, |this, cx| {
                    this.resize_panel_to(x, cx);
                    this.drag_canvas_to(position, event.modifiers.shift, cx);
                    this.rotate_canvas_to(position, cx);
                    this.pan_canvas_to(position, cx);
                    this.drag_canvas_guide_to(position, cx);
                    this.track_edge_hover(x, y, width, height, cx);
                });
            })
            .on_mouse_up(MouseButton::Left, move |event, window, cx| {
                let position = event.position;
                up_shell.update(cx, |this, cx| {
                    this.end_panel_resize(cx);
                    this.end_canvas_drag(window, cx);
                    this.end_canvas_rotate(window, cx);
                    this.end_canvas_pan(MouseButton::Left, cx);
                    this.end_canvas_guide_drag(position, cx);
                });
            })
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|this, _, _, cx| {
                    this.end_canvas_pan(MouseButton::Middle, cx);
                }),
            )
            .on_mouse_down(MouseButton::Left, move |_, _window, cx| {
                dismiss_shell.update(cx, |this, cx| this.dismiss_menus(cx));
            })
            .child(
                title_bar_frame(window, cx)
                    .child(title_bar_brand(
                        cx,
                        sidebar_expanded,
                        div()
                            .id("title-bar-drag")
                            .h_full()
                            .flex()
                            .flex_1()
                            .items_center()
                            .window_control_area(WindowControlArea::Drag)
                            .child(brand_logo("title-bar-wordmark", cx.theme().foreground)),
                        Button::new("window-sidebar-toggle")
                            .ghost()
                            .size_8()
                            .icon(glyph)
                            .accessibility_label(hint.clone())
                            .tooltip(hint)
                            .cursor_pointer()
                            .on_click(move |_, _, cx| {
                                sidebar_shell.update(cx, |s, cx| s.toggle_sidebar(cx))
                            }),
                    ))
                    .child(nav_bar(&nav_bar_data, cx, &shell))
                    .child(title_bar_actions(
                        window,
                        cx,
                        &self.tooltip,
                        self.theme,
                        &shell,
                        form_open || (canvas_inspector && !self.canvas_panel_hidden),
                        self.panel_has_content() || canvas_inspector,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        div()
                            .id("sidebar-pane")
                            .test_support()
                            .h_full()
                            .flex_shrink_0()
                            .overflow_hidden()
                            .child(workspace_sidebar(
                                &page,
                                cx,
                                &shell,
                                "app-sidebar",
                                !sidebar_expanded,
                            )),
                    )
                    .child(workspace_page(&page, cx, &shell))
                    .when(canvas_inspector && !self.canvas_panel_hidden, |workspace| {
                        workspace.child(self.panel_frame(
                            "canvas-inspector",
                            inspector_width,
                            cx,
                            &shell,
                            self.render_canvas_panel(cx, &shell),
                        ))
                    })
                    .child(
                        div()
                            .id("panel-pane")
                            .test_support()
                            .h_full()
                            .flex_shrink_0()
                            .overflow_hidden()
                            .w(px(panel_to))
                            .when(form_open, |pane| {
                                pane.child(self.render_panel(panel_width, cx, &shell))
                            })
                            .with_animation(
                                if form_open {
                                    "open-panel"
                                } else {
                                    "closed-panel"
                                },
                                motion::ease(175),
                                |d, t| d.opacity(0.55 + 0.45 * t),
                            ),
                    ),
            )
            .child(self.status_bar(cx))
            .when(peek_active, |this| {
                this.child(
                    deferred(
                        div()
                            .id("peek-scrim")
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(TITLE_BAR_H)
                            .bottom(STATUS_BAR_H)
                            .bg(peek_scrim),
                    )
                    .with_priority(2),
                )
            })
            .when(
                self.peek_sidebar && (!self.sidebar_open || compact_form),
                |this| {
                    this.child(
                        deferred(
                            div()
                                .id("peek-sidebar-pane")
                                .test_support()
                                .absolute()
                                .left_0()
                                .top(TITLE_BAR_H)
                                .bottom(STATUS_BAR_H)
                                .w(SIDE_PANE_WIDTH)
                                .overflow_hidden()
                                .child(workspace_sidebar(
                                    &page,
                                    cx,
                                    &shell,
                                    "app-sidebar-peek",
                                    false,
                                )),
                        )
                        .with_priority(3),
                    )
                },
            )
            .when(panel_peeking, |this| {
                this.child(
                    deferred(
                        div()
                            .absolute()
                            .right_0()
                            .top(TITLE_BAR_H)
                            .bottom(STATUS_BAR_H)
                            .w(px(peek_panel_width))
                            .overflow_hidden()
                            .child(self.render_panel(panel_width, cx, &shell)),
                    )
                    .with_priority(3),
                )
            })
            .child(self.tooltip.clone())
    }
}

#[cfg(test)]
mod tests;
