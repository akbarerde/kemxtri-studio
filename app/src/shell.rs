//! GPUI shell — window chrome and the three-part workspace layout.
//!
//! Top: 40px custom title bar (KEMXTRI wordmark, update/notifications/
//! account actions, and native Windows caption controls). Middle: clean
//! three-region workspace (`Sidebar | Page | Panel`) where Sidebar holds
//! its hide button in the top-right corner, Panel holds its hide button
//! in the top-left corner, and Page fills the remaining flat surface
//! without a card wrapper (showing restore buttons in its top corners
//! whenever Sidebar or Panel is hidden). Bottom: StatusBar with local workspace status and app version.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::base::{Placement, TestSupportExt as _, TooltipOverlay, TooltipRequest};
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::{
    Button, ButtonVariants as _, Toggle, ToggleGroup, ToggleVariants as _,
};
use gpui_kit::component::chart::AreaChart;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::empty::{
    Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle,
};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::separator::Separator;
use gpui_kit::component::{
    ActiveTheme as _, ElementExt as _, Icon, Sizable as _, status_bar::StatusBar, tooltip::Tooltip,
    window_corner_radii,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, App, AppContext as _, Bounds, Context, CursorStyle, ElementId,
    Entity, ExternalPaths, Focusable as _, FontWeight, Hsla, Image, ImageFormat, ImageSource,
    InteractiveElement as _, IntoElement, MouseButton, ObjectFit, ParentElement as _,
    PathPromptOptions, Pixels, Point, Render, ScrollDelta, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Subscription, Window,
    WindowControlArea, deferred, div, ease_out_quint, img, px, relative, svg,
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
use kemxtri_merge::{ElementDto, ElementKindDto};
use kemxtri_projects::{
    ProjectDto, SecurityCutDto, WristbandDto, WristbandInput, WristbandStatusDto,
};

use crate::i18n::{self, Lang};
use crate::service::Service;
use crate::settings::{Settings, ThemeChoice};

/// The brand wordmark's native aspect from `brand/logo.svg`
/// (viewBox 3027.006 × 512); every rendering derives its other
/// dimension from this so the glyphs are never stretched.
const LOGO_ASPECT: f32 = 3027.006 / 512.;
/// The wordmark at 14px tall in the title bar.
const BRAND_SIZE: (Pixels, Pixels) = (px(14. * LOGO_ASPECT), px(14.));
/// Title bar height (a touch taller than the Kit 34px metric).
const TITLE_BAR_H: Pixels = px(40.);
/// Height of the Back/Forward navigation bar under the title bar.
const NAV_BAR_H: Pixels = px(48.);
const CONTROL_WIDTH: Pixels = px(32.);
const SIDE_PANE_WIDTH: Pixels = px(256.);
const PANEL_MIN_WIDTH: f32 = 256.;
const PANEL_MAX_WIDTH: f32 = 512.;
const PANEL_STEP: f32 = 64.;
const SPLASH_DURATION: Duration = Duration::from_millis(2400);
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

fn fade_in(
    element: gpui_kit::Stateful<gpui_kit::Div>,
    id: impl Into<ElementId>,
) -> impl IntoElement {
    element.with_animation(
        id,
        Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()),
        |this, delta| this.opacity(delta),
    )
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
}

impl SidebarSection {
    fn title_key(self) -> &'static str {
        match self {
            Self::Projects => "nav.projectsSection",
            Self::CodeRegistry => "nav.codeRegistry",
            Self::History => "nav.history",
        }
    }

    fn description_key(self) -> &'static str {
        match self {
            Self::Projects => "projects.description",
            Self::CodeRegistry => "registry.description",
            Self::History => "history.description",
        }
    }

    fn icon(self) -> CatalogIcon {
        match self {
            Self::Projects => CatalogIcon::FolderKanban,
            Self::CodeRegistry => CatalogIcon::DatabaseSearch,
            Self::History => CatalogIcon::Clock,
        }
    }

    const NAVIGATION: [Self; 2] = [Self::CodeRegistry, Self::History];
}

/// Mode the workspace presents, chosen from the Sidebar header.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum WorkspaceMode {
    #[default]
    Team,
    Console,
    Studio,
}

impl WorkspaceMode {
    fn label_key(self) -> &'static str {
        match self {
            Self::Team => "mode.team",
            Self::Console => "mode.console",
            Self::Studio => "mode.studio",
        }
    }

    fn icon(self) -> CatalogIcon {
        match self {
            Self::Team => CatalogIcon::Users,
            Self::Console => CatalogIcon::SquareTerminal,
            Self::Studio => CatalogIcon::PanelsTopLeft,
        }
    }

    const ALL: [Self; 3] = [Self::Team, Self::Console, Self::Studio];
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TableColumn {
    Organizer,
    Material,
    Quantity,
    Status,
}

impl TableColumn {
    fn label_key(self) -> &'static str {
        match self {
            Self::Organizer => "projects.table.organizer",
            Self::Material => "projects.table.material",
            Self::Quantity => "projects.table.quantity",
            Self::Status => "projects.table.status",
        }
    }

    const ALL: [Self; 4] = [
        Self::Organizer,
        Self::Material,
        Self::Quantity,
        Self::Status,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DetailColumn {
    Description,
    Category,
    Material,
    Quantity,
    Status,
}

impl DetailColumn {
    fn label_key(self) -> &'static str {
        match self {
            Self::Description => "projects.panel.description",
            Self::Category => "error.label.category",
            Self::Material => "projects.table.material",
            Self::Quantity => "projects.table.quantity",
            Self::Status => "projects.table.status",
        }
    }

    const ALL: [Self; 5] = [
        Self::Description,
        Self::Category,
        Self::Material,
        Self::Quantity,
        Self::Status,
    ];
}

#[derive(Clone)]
struct PendingArtwork {
    path: String,
    info: ArtworkFileDto,
    /// Decoded raster preview for PNG/JPEG files; PDFs have none.
    image: Option<Arc<Image>>,
}

/// An in-progress drag of canvas elements (mm positions at drag start).
struct CanvasDrag {
    indices: Vec<usize>,
    start: Point<Pixels>,
    orig: Vec<(f64, f64)>,
}

/// One stop in the Back/Forward history: the page shown, plus the
/// wizard step when the stop is a wristband page.
#[derive(Clone, PartialEq, Eq)]
struct NavLocation {
    section: SidebarSection,
    mode: WorkspaceMode,
    project: Option<String>,
    wristband: Option<String>,
    wizard_step: WizardStep,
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

    fn index(self) -> usize {
        match self {
            Self::Artwork => 0,
            Self::Data => 1,
            Self::Canvas => 2,
            Self::Preview => 3,
        }
    }

    fn label_key(self) -> &'static str {
        match self {
            Self::Artwork => "projects.detail.artwork",
            Self::Data => "projects.detail.data",
            Self::Canvas => "canvas.canvas",
            Self::Preview => "wizard.previewMerge",
        }
    }

    fn prev(self) -> Option<Self> {
        self.index().checked_sub(1).map(|index| Self::ALL[index])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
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
}

const CANVAS_VIEWPORT_H: f64 = 360.0;
const CANVAS_FIT_PAD: f64 = 96.0;
const CANVAS_ACTUAL_WIDTH_PX: f64 = 850.0;

fn canvas_round_mm(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn canvas_fmt_mm(value: f64) -> String {
    let rounded = canvas_round_mm(value);
    if rounded == rounded.trunc() {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded:.1}")
    }
}

#[derive(Clone)]
struct PendingDataImport {
    path: String,
    preview: TablePreviewDto,
    has_header: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DataCreateKind {
    Uid,
    Sequential,
    Static,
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

fn notifications_menu(
    open: bool,
    cx: &App,
    overlay: &Entity<TooltipOverlay>,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let toggle_shell = shell.clone();
    let trigger = icon_button(
        cx,
        overlay,
        "window-notifications",
        Icon::new(CatalogIcon::Bell).small(),
        control_label("window.notifications"),
        false,
        px(0.),
        None,
        move |_, cx| {
            toggle_shell.update(cx, |this, cx| this.toggle_notifications(cx));
        },
    );

    div()
        .relative()
        .w(CONTROL_WIDTH)
        .h(TITLE_BAR_H)
        .flex_shrink_0()
        .child(trigger)
        .when(open, |this| {
            this.child(
                deferred(fade_in(notifications_panel(cx), "notifications-menu-fade"))
                    .with_priority(2),
            )
        })
}

fn notifications_panel(cx: &App) -> gpui_kit::Stateful<gpui_kit::Div> {
    let muted = cx.theme().muted_foreground;

    div()
        .id("notifications-menu")
        .absolute()
        .top(TITLE_BAR_H + NAV_BAR_H)
        .right_0()
        .w(px(320.))
        .p_1()
        .flex_col()
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius)
        .shadow_md()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .px(px(8.))
                .py(px(6.))
                .text_sm()
                .child(control_label("window.notifications")),
        )
        .child(Separator::horizontal().mx(px(4.)))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.))
                .px(px(16.))
                .py(px(24.))
                .text_center()
                .child(Icon::new(CatalogIcon::BellOff).large().text_color(muted))
                .child(
                    div()
                        .text_sm()
                        .child(control_label("notifications.emptyTitle")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(control_label("notifications.emptyBody")),
                ),
        )
}

fn avatar_menu(
    open: bool,
    cx: &App,
    overlay: &Entity<TooltipOverlay>,
    shell: &Entity<Shell>,
    theme: ThemeChoice,
) -> impl IntoElement {
    let toggle_shell = shell.clone();
    let trigger = icon_button(
        cx,
        overlay,
        "window-avatar",
        Icon::new(CatalogIcon::CircleUserRound).small(),
        control_label("window.account"),
        false,
        px(0.),
        None,
        move |_, cx| {
            toggle_shell.update(cx, |this, cx| this.toggle_avatar_menu(cx));
        },
    );

    div()
        .relative()
        .w(CONTROL_WIDTH)
        .h(TITLE_BAR_H)
        .flex_shrink_0()
        .child(trigger)
        .when(open, |this| {
            this.child(
                deferred(fade_in(avatar_panel(cx, shell, theme), "avatar-menu-fade"))
                    .with_priority(2),
            )
        })
}

fn avatar_row(
    id: &'static str,
    icon: CatalogIcon,
    label: SharedString,
    cx: &App,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover = cx.theme().secondary_hover;
    let fg = cx.theme().foreground;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .h(px(30.))
        .px(px(8.))
        .rounded(px(6.))
        .cursor_pointer()
        .text_sm()
        .hover(move |style| style.bg(hover))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(Icon::new(icon).small().text_color(fg).cursor_pointer())
        .child(div().cursor_pointer().child(label))
}

fn theme_group(shell: &Entity<Shell>, theme: ThemeChoice, _cx: &App) -> impl IntoElement {
    let shell = shell.clone();
    div().cursor_pointer().w_full().child(
        ToggleGroup::new("theme-group")
            .outline()
            .single()
            .segmented()
            .small()
            .h(px(30.))
            .cursor_pointer()
            .w_full()
            .children(
                [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark]
                    .into_iter()
                    .enumerate()
                    .map(|(ix, choice)| {
                        Toggle::new(("theme-group", ix))
                            .flex_1()
                            .h(px(30.))
                            .cursor_pointer()
                            .when(ix == 0, |this| this.rounded_tl(px(6.)).rounded_bl(px(6.)))
                            .when(ix == 2, |this| this.rounded_tr(px(6.)).rounded_br(px(6.)))
                            .icon(Icon::new(theme_icon(choice)))
                            .label(theme_label(choice))
                            .checked(theme == choice)
                    }),
            )
            .on_click(move |states, window, cx| {
                if let Some(ix) = states.iter().position(|state| *state) {
                    let choice = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark][ix];
                    shell.update(cx, |this, cx| this.set_theme(choice, window, cx));
                }
            }),
    )
}

fn avatar_panel(
    cx: &App,
    shell: &Entity<Shell>,
    theme: ThemeChoice,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let account_shell = shell.clone();
    let account = avatar_row(
        "avatar-account",
        CatalogIcon::CircleUserRound,
        control_label("window.account"),
        cx,
        move |_, cx| account_shell.update(cx, |this, cx| this.dismiss_menus(cx)),
    );
    let help_shell = shell.clone();
    let help = avatar_row(
        "avatar-help",
        CatalogIcon::CircleQuestionMark,
        control_label("nav.help"),
        cx,
        move |_, cx| help_shell.update(cx, |this, cx| this.dismiss_menus(cx)),
    );
    let settings_shell = shell.clone();
    let settings = avatar_row(
        "avatar-settings",
        CatalogIcon::Settings,
        control_label("nav.settings"),
        cx,
        move |_, cx| settings_shell.update(cx, |this, cx| this.dismiss_menus(cx)),
    );

    div()
        .id("avatar-menu")
        .absolute()
        .top(TITLE_BAR_H + NAV_BAR_H)
        .right_0()
        .w(px(228.))
        .p_1()
        .flex_col()
        .gap(px(2.))
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius)
        .shadow_md()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(account)
        .child(settings)
        .child(help)
        .child(
            div()
                .px(px(8.))
                .pt(px(8.))
                .pb(px(4.))
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(control_label("settings.theme")),
        )
        .child(theme_group(shell, theme, cx))
}

fn sidebar_nav_item(section: SidebarSection, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let shell = shell.clone();
    let label = control_label(section.title_key());
    let id = match section {
        SidebarSection::Projects => "sidebar-projects",
        SidebarSection::CodeRegistry => "sidebar-code-registry",
        SidebarSection::History => "sidebar-history",
    };
    let fg = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    let hover_bg = cx.theme().secondary_hover;

    div()
        .id(id)
        .role(gpui_kit::Role::Button)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(32.))
        .w_full()
        .flex_shrink_0()
        .px(px(8.))
        .rounded(px(6.))
        .cursor_pointer()
        .text_sm()
        .text_color(muted)
        .hover(move |style| style.bg(hover_bg).text_color(fg))
        .on_click(move |_, _, cx| {
            shell.update(cx, |this, cx| this.open_section(section, cx));
        })
        .child(Icon::new(section.icon()).small().cursor_pointer())
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .cursor_pointer()
                .child(label),
        )
}

fn sidebar_mode_empty(body_key: &str, cx: &App) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    div()
        .px(px(8.))
        .pt(px(8.))
        .text_sm()
        .text_color(muted)
        .child(control_label(body_key))
}

fn sidebar_recent_item(
    project: &ProjectDto,
    last: bool,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let shell = shell.clone();
    let id = project.id.clone();
    let name: SharedString = project.name.clone().into();
    let label = name.clone();
    let muted = cx.theme().muted_foreground;
    let hover = cx.theme().secondary_hover;
    let fg = cx.theme().foreground;
    let border = cx.theme().border;
    let date: SharedString = i18n::day_month(project.updated_at_ms, Lang::En).into();

    div()
        .id(SharedString::from(format!("sidebar-recent-{}", project.id)))
        .role(gpui_kit::Role::Button)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(32.))
        .w_full()
        .flex_shrink_0()
        .px(px(8.))
        .rounded(px(6.))
        .cursor_pointer()
        .text_sm()
        .text_color(muted)
        .hover(move |style| style.bg(hover).text_color(fg))
        .on_click(move |_, _, cx| {
            shell.update(cx, |this, cx| {
                this.open_recent_project(id.clone(), name.clone(), cx);
            });
        })
        .child(
            div()
                .relative()
                .w(px(14.))
                .h_full()
                .flex_shrink_0()
                .when(!last, |this| {
                    this.child(
                        div()
                            .absolute()
                            .left(px(7.))
                            .top_0()
                            .bottom_0()
                            .w(px(1.))
                            .bg(border),
                    )
                })
                .when(last, |this| {
                    this.child(
                        div()
                            .absolute()
                            .left(px(7.))
                            .top_0()
                            .h(px(16.))
                            .w(px(1.))
                            .bg(border),
                    )
                })
                .child(
                    div()
                        .absolute()
                        .left(px(7.))
                        .top(px(15.))
                        .w(px(7.))
                        .h(px(1.))
                        .bg(border),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .cursor_pointer()
                .child(label),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_xs()
                .text_color(muted)
                .child(date),
        )
}

fn workspace_sidebar(
    _section: SidebarSection,
    mode: WorkspaceMode,
    projects: &[ProjectDto],
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let shell = shell.clone();
    let muted = cx.theme().muted_foreground;
    let mut recent: Vec<&ProjectDto> = projects.iter().collect();
    recent.sort_by(|a, b| b.updated_at_ms.total_cmp(&a.updated_at_ms));
    recent.truncate(5);

    div()
        .id("app-sidebar")
        .w(SIDE_PANE_WIDTH)
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(cx.theme().background)
        .border_r_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .id("sidebar-nav")
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .p(px(8.))
                .when(mode == WorkspaceMode::Studio, move |this| {
                    this.child(sidebar_nav_item(SidebarSection::Projects, cx, &shell))
                        .children(
                            SidebarSection::NAVIGATION
                                .into_iter()
                                .map(|item| sidebar_nav_item(item, cx, &shell)),
                        )
                        .child(
                            div()
                                .px(px(8.))
                                .py(px(8.))
                                .text_xs()
                                .text_color(muted)
                                .child(control_label("sidebar.recent")),
                        )
                        .children(recent.iter().copied().enumerate().map(|(ix, project)| {
                            sidebar_recent_item(project, ix + 1 == recent.len(), cx, &shell)
                        }))
                })
                .when(mode == WorkspaceMode::Team, |this| {
                    this.child(sidebar_mode_empty("team.sidebar.empty", cx))
                })
                .when(mode == WorkspaceMode::Console, |this| {
                    this.child(sidebar_mode_empty("console.sidebar.empty", cx))
                }),
        )
}

fn mode_option(
    mode: WorkspaceMode,
    selected: bool,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let shell = shell.clone();
    let label = control_label(mode.label_key());
    let id = match mode {
        WorkspaceMode::Team => "mode-team",
        WorkspaceMode::Console => "mode-console",
        WorkspaceMode::Studio => "mode-studio",
    };
    let hover = cx.theme().secondary_hover;
    let selected_bg = cx.theme().secondary_active;
    let fg = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;

    div()
        .id(id)
        .role(gpui_kit::Role::Button)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .gap_2()
        .h(px(30.))
        .px(px(8.))
        .rounded(px(6.))
        .cursor_pointer()
        .text_sm()
        .text_color(if selected { fg } else { muted })
        .when(selected, move |this| this.bg(selected_bg))
        .hover(move |style| style.bg(hover).text_color(fg))
        .on_click(move |_, _, cx| {
            shell.update(cx, |this, cx| this.set_mode(mode, cx));
        })
        .child(div().flex_1().cursor_pointer().child(label))
        .when(selected, |this| {
            this.child(Icon::new(CatalogIcon::Check).xsmall().cursor_pointer())
        })
}

fn mode_menu(
    mode: WorkspaceMode,
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id("mode-menu")
        .occlude()
        .absolute()
        .top(TITLE_BAR_H + NAV_BAR_H)
        .left_0()
        .w(px(200.))
        .p_1()
        .flex_col()
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius)
        .shadow_md()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(
            WorkspaceMode::ALL
                .into_iter()
                .map(|item| mode_option(item, mode == item, cx, shell)),
        )
}

fn mode_select(
    mode: WorkspaceMode,
    open: bool,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let toggle_shell = shell.clone();
    let fg = cx.theme().foreground;
    let badge_bg = cx.theme().secondary;
    let hover_bg = cx.theme().secondary_hover;
    let active_bg = cx.theme().secondary_active;
    let label = control_label(mode.label_key());
    let aria_label: SharedString = format!("{}: {}", control_label("mode.label"), label).into();

    div()
        .relative()
        .flex()
        .items_center()
        .h(TITLE_BAR_H)
        .flex_shrink_0()
        .child(
            div()
                .id("mode-select")
                .role(gpui_kit::Role::Button)
                .aria_label(aria_label)
                .flex()
                .items_center()
                .h(px(18.))
                .px(px(8.))
                .rounded(px(999.))
                .cursor_pointer()
                .text_xs()
                .text_color(fg)
                .bg(if open { active_bg } else { badge_bg })
                .when(!open, move |this| {
                    this.hover(move |style| style.bg(hover_bg))
                })
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                })
                .on_click(move |_, _, cx| {
                    toggle_shell.update(cx, |this, cx| this.toggle_mode_menu(cx));
                })
                .child(div().cursor_pointer().child(label)),
        )
        .when(open, |this| {
            this.child(
                deferred(fade_in(mode_menu(mode, cx, shell), "mode-menu-fade")).with_priority(2),
            )
        })
}

fn section_header(
    title: SharedString,
    description: SharedString,
    action: impl IntoElement,
    cx: &App,
) -> impl IntoElement {
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(16.))
        .w_full()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .min_w(px(0.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(description),
                ),
        )
        .child(action)
}

struct MetricCardData {
    id: &'static str,
    label: SharedString,
    value: u32,
    badge: SharedString,
    badge_up: bool,
    trend: SharedString,
    note: SharedString,
}

fn rate_percent(current: f64, previous: f64) -> f64 {
    if previous == 0.0 {
        if current == 0.0 { 0.0 } else { 100.0 }
    } else {
        (current - previous) / previous * 100.0
    }
}

fn rate_badge(current: f64, previous: f64) -> (SharedString, bool) {
    let rate = rate_percent(current, previous);
    let text = format!(
        "{}{}%",
        if rate >= 0.0 { "+" } else { "-" },
        i18n::format_fixed(Lang::En, rate.abs(), 1)
    );
    (text.into(), rate >= 0.0)
}

fn metric_card(card: &MetricCardData, cx: &App) -> impl IntoElement {
    let border = cx.theme().border;
    let fg = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    let badge_bg = cx.theme().secondary;

    div()
        .id(card.id)
        .flex()
        .flex_col()
        .p(px(20.))
        .flex_1()
        .min_w_0()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(border)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .min_w(px(0.))
                        .truncate()
                        .text_sm()
                        .text_color(muted)
                        .child(card.label.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .h(px(22.))
                        .px(px(8.))
                        .flex_shrink_0()
                        .rounded(px(999.))
                        .border_1()
                        .border_color(border)
                        .bg(badge_bg)
                        .text_xs()
                        .text_color(muted)
                        .child(
                            Icon::new(if card.badge_up {
                                CatalogIcon::ArrowUpRight
                            } else {
                                CatalogIcon::ArrowDownRight
                            })
                            .xsmall(),
                        )
                        .child(card.badge.clone()),
                ),
        )
        .child(
            div()
                .mt(px(10.))
                .text_3xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .child(i18n::count_format(Lang::En, card.value as f64)),
        )
        .child(
            div()
                .mt(px(16.))
                .min_w(px(0.))
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .child(card.trend.clone()),
        )
        .child(
            div()
                .mt(px(6.))
                .text_xs()
                .text_color(muted)
                .child(card.note.clone()),
        )
}

fn chart_range_tabs(selected: ChartRange, _cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let shell = shell.clone();
    div().cursor_pointer().child(
        ToggleGroup::new("dashboard-range")
            .outline()
            .single()
            .segmented()
            .small()
            .h(px(28.))
            .w(px(252.))
            .cursor_pointer()
            .children(ChartRange::ALL.into_iter().enumerate().map(|(ix, range)| {
                Toggle::new(("dashboard-range", ix))
                    .flex_1()
                    .h(px(28.))
                    .cursor_pointer()
                    .when(ix == 0, |this| this.rounded_tl(px(6.)).rounded_bl(px(6.)))
                    .when(ix == 2, |this| this.rounded_tr(px(6.)).rounded_br(px(6.)))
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

const MATERIAL_COLORS_DARK: [u32; 5] = [0xe4e4e7, 0x60a5fa, 0xfbbf24, 0x4ade80, 0xf472b6];
const MATERIAL_COLORS_LIGHT: [u32; 5] = [0x27272a, 0x2563eb, 0xd97706, 0x16a34a, 0xdb2777];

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
    dark: bool,
) -> (Vec<MaterialSeriesInfo>, Vec<MaterialDay>, f64) {
    let palette = if dark {
        MATERIAL_COLORS_DARK
    } else {
        MATERIAL_COLORS_LIGHT
    };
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
        .map(|(index, (name, _))| MaterialSeriesInfo {
            name: name.clone().into(),
            color: gpui_kit::rgb(palette[index % palette.len()]).into(),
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
            .fill(color.opacity(0.06))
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
        .grid_dashed(true)
        .tooltip_value(|_, _, value| i18n::count_format(Lang::En, value).into())
        .accessibility_label(control_label("projects.chart.title"))
}

fn projects_chart_card(
    data: Option<&DashboardOverview>,
    range: ChartRange,
    series: &[MaterialSeriesInfo],
    days: &[MaterialDay],
    max: f64,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let fg = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    let range_label = control_label(range.label_key()).to_lowercase();
    let subtitle = control_label_with("projects.chart.subtitle", "range", &range_label);
    let empty = series.is_empty() || days.is_empty() || max <= 0.0;

    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(20.))
        .w_full()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .child(section_header(
            control_label("projects.chart.title"),
            subtitle,
            chart_range_tabs(range, cx, shell),
            cx,
        ))
        .when(!empty, |this| {
            this.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(16.))
                    .children(series.iter().map(|info| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(div().size(px(8.)).rounded(px(999.)).bg(info.color))
                            .child(div().text_xs().text_color(muted).child(info.name.clone()))
                    })),
            )
        })
        .child(
            div()
                .w_full()
                .h(px(240.))
                .when(empty, |this| {
                    this.flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(6.))
                        .when(data.is_some(), |this| {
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
                        .when(data.is_none(), |this| {
                            this.text_sm()
                                .text_color(muted)
                                .child(control_label("projects.chart.unavailable"))
                        })
                })
                .when(!empty, |this| this.child(material_chart(series, days, max))),
        )
}

/// Synthesizes the short startup sound — one soft crystal ping with
/// a quiet octave harmonic and a gentle sub swell — as mono
/// samples at 44.1 kHz.
fn startup_samples() -> Vec<f32> {
    const SR: u32 = 44_100;
    const DUR: f32 = 1.6;
    const TAU: f32 = std::f32::consts::TAU;
    let count = (SR as f32 * DUR) as usize;
    let mut samples: Vec<f32> = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f32 / SR as f32;
        let attack = (t / 0.015).min(1.);
        let ping = (t * 880. * TAU).sin() * (-t * 2.6).exp();
        let harm = (t * 1760. * TAU).sin() * (-t * 4.5).exp();
        let sub = (t * 220. * TAU).sin() * (-t * 1.8).exp() * (t / 0.25).min(1.);
        let fade_out = ((DUR - t) / 0.3).clamp(0., 1.);
        let v = (ping * 0.45 + harm * 0.13 + sub * 0.10) * attack * fade_out;
        samples.push(v.clamp(-1., 1.));
    }
    samples
}

/// Plays the synthesized chime on a background thread; failures are
/// silent (sound is decoration, never a startup blocker).
fn play_startup_sound() {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    let samples = std::sync::Arc::new(startup_samples());
    std::thread::spawn(move || {
        let Some(device) = cpal::default_host().default_output_device() else {
            return;
        };
        let Ok(config) = device.default_output_config() else {
            return;
        };
        let rate = usize::max(config.sample_rate().0 as usize, 1);
        let channels = usize::max(config.channels() as usize, 1);
        let cursor = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let callback_samples = samples.clone();
        let callback_cursor = cursor.clone();
        let stream = device.build_output_stream(
            &config.config(),
            move |data: &mut [f32], _| {
                for frame in data.chunks_mut(channels) {
                    let index = callback_cursor.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
                        * 44_100
                        / rate;
                    frame.fill(callback_samples.get(index).copied().unwrap_or(0.));
                }
            },
            |_| {},
            None,
        );
        let Ok(stream) = stream else {
            return;
        };
        if stream.play().is_ok() {
            std::thread::sleep(Duration::from_millis(2_300));
        }
    });
}

fn distinct_materials(wristbands: &[WristbandDto]) -> Vec<String> {
    let mut names: Vec<String> = wristbands
        .iter()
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

fn project_table_rows(
    projects: &[ProjectDto],
    wristbands: &[WristbandDto],
) -> Vec<ProjectTableRow> {
    let mut rows: Vec<&ProjectDto> = projects.iter().collect();
    rows.sort_by(|a, b| b.updated_at_ms.total_cmp(&a.updated_at_ms));
    rows.into_iter()
        .map(|project| {
            let items: Vec<&WristbandDto> = wristbands
                .iter()
                .filter(|item| item.project_id == project.id)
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

fn table_checkbox(checked: bool, cx: &App) -> impl IntoElement {
    let border = cx.theme().border;
    let primary = cx.theme().primary;
    let primary_fg = cx.theme().primary_foreground;

    div()
        .size(px(16.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(if checked { primary } else { border })
        .when(checked, move |this| {
            this.bg(primary).child(
                Icon::new(CatalogIcon::Check)
                    .xsmall()
                    .text_color(primary_fg),
            )
        })
}

fn project_status_badge(status: ProjectTableStatus, cx: &App) -> impl IntoElement {
    let color = match status {
        ProjectTableStatus::Exported => cx.theme().success,
        ProjectTableStatus::InProgress => cx.theme().warning,
        ProjectTableStatus::ReadyToExport => cx.theme().primary,
        ProjectTableStatus::Empty => cx.theme().muted_foreground,
    };

    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_xs()
        .text_color(cx.theme().foreground)
        .child(div().size(px(6.)).rounded(px(999.)).bg(color))
        .child(control_label(status.label_key()))
}

fn table_header_cell(label: SharedString, width: Option<Pixels>, cx: &App) -> impl IntoElement {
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

fn table_number_cell(value: SharedString, width: Pixels, cx: &App) -> impl IntoElement {
    div()
        .w(width)
        .flex_shrink_0()
        .flex()
        .justify_start()
        .text_left()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().foreground)
        .child(value)
}

fn table_page_button(
    id: &'static str,
    icon: CatalogIcon,
    enabled: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    _cx: &App,
) -> impl IntoElement {
    Button::new(id)
        .small()
        .h(px(28.))
        .w(px(28.))
        .rounded(px(6.))
        .icon(icon)
        .disabled(!enabled)
        .when(enabled, |this| this.cursor_pointer())
        .on_click(move |_, window, cx| on_click(window, cx))
}

fn table_columns_menu(
    show: [bool; 4],
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = cx.theme().secondary_hover;
    let fg = cx.theme().foreground;

    div()
        .id("projects-columns-menu")
        .occlude()
        .absolute()
        .top(px(34.))
        .right_0()
        .w(px(200.))
        .p_1()
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius)
        .shadow_md()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(
            TableColumn::ALL
                .into_iter()
                .enumerate()
                .map(|(ix, column)| {
                    let toggle_shell = shell.clone();
                    div()
                        .id(("projects-column-toggle", ix))
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label(column.label_key()))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(fg)
                        .hover(move |style| style.bg(hover))
                        .on_click(move |_, _, cx| {
                            toggle_shell.update(cx, |this, cx| {
                                this.toggle_table_column(column, cx);
                            });
                        })
                        .child(table_checkbox(show[ix], cx))
                        .child(control_label(column.label_key()))
                }),
        )
}

fn projects_table_toolbar(
    view: &ProjectsTableView,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let selected = view.selected.len();
    let confirm_delete = view.confirm_delete;
    let add_shell = shell.clone();
    let delete_shell = shell.clone();
    let columns_shell = shell.clone();

    let delete_label = control_label(if confirm_delete {
        "projects.table.confirmDelete"
    } else {
        "projects.table.delete"
    });
    let delete = Button::new("projects-delete")
        .small()
        .h(px(28.))
        .rounded(px(6.))
        .cursor_pointer()
        .icon(CatalogIcon::Trash)
        .label(delete_label)
        .when(confirm_delete, |this| this.danger())
        .when(!confirm_delete, |this| this.danger().outline())
        .on_click(move |_, _, cx| {
            delete_shell.update(cx, |this, cx| this.delete_selected(cx));
        });

    let add = Button::new("projects-add")
        .primary()
        .small()
        .h(px(28.))
        .rounded(px(6.))
        .cursor_pointer()
        .icon(CatalogIcon::Plus)
        .label(control_label("projects.table.newProject"))
        .on_click(move |_, window, cx| {
            add_shell.update(cx, |this, cx| this.open_new_project_form(window, cx));
        });

    let customize = div()
        .relative()
        .child(
            div()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    Button::new("projects-customize-columns")
                        .outline()
                        .small()
                        .h(px(28.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .icon(CatalogIcon::Columns3)
                        .label(control_label("projects.table.customize"))
                        .dropdown_caret(true)
                        .on_click(move |_, _, cx| {
                            columns_shell.update(cx, |this, cx| this.toggle_table_columns(cx));
                        }),
                ),
        )
        .when(view.columns_open, |this| {
            this.child(
                deferred(fade_in(
                    table_columns_menu(
                        [
                            view.show_organizer,
                            view.show_material,
                            view.show_quantity,
                            view.show_status,
                        ],
                        cx,
                        shell,
                    ),
                    "columns-menu-fade",
                ))
                .with_priority(2),
            )
        });

    let actions = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(customize)
        .when(selected > 0, move |this| this.child(delete))
        .child({
            let shell = shell.clone();
            Button::new("project-import")
                .small()
                .outline()
                .label(control_label("projectFile.import"))
                .disabled(view.transfer.pending())
                .on_click(move |_, _, cx| shell.update(cx, Shell::choose_project_import))
        })
        .child(add);

    div().w_full().pb(px(16.)).child(section_header(
        control_label("projects.table.title"),
        control_label("projects.table.description"),
        actions,
        cx,
    ))
}

fn projects_table_header(
    all_selected: bool,
    visible_ids: &[String],
    show: [bool; 4],
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let ids = visible_ids.to_vec();
    let select_shell = shell.clone();

    div()
        .flex()
        .items_center()
        .h(px(44.))
        .px(px(16.))
        .gap(px(12.))
        .bg(cx.theme().secondary)
        .border_b_1()
        .border_color(cx.theme().border)
        .child(div().w(px(16.)).flex_shrink_0())
        .child(
            div()
                .id("projects-select-page")
                .role(gpui_kit::Role::Button)
                .aria_label(control_label("table.selectAll"))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    select_shell.update(cx, |this, cx| this.toggle_table_page(&ids, cx));
                })
                .child(table_checkbox(all_selected, cx)),
        )
        .child(table_header_cell(
            control_label("projects.table.project"),
            None,
            cx,
        ))
        .when(show[0], |this| {
            this.child(table_header_cell(
                control_label("projects.table.organizer"),
                None,
                cx,
            ))
        })
        .when(show[1], |this| {
            this.child(table_header_cell(
                control_label("projects.table.material"),
                None,
                cx,
            ))
        })
        .when(show[2], |this| {
            this.child(table_header_cell(
                control_label("projects.table.quantity"),
                Some(px(100.)),
                cx,
            ))
        })
        .when(show[3], |this| {
            this.child(table_header_cell(
                control_label("projects.table.status"),
                Some(px(130.)),
                cx,
            ))
        })
        .child(div().w(px(32.)).flex_shrink_0())
}

fn projects_table_row(
    row: &ProjectTableRow,
    table: &ProjectsTableView,
    last: bool,
    show: [bool; 4],
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let border = cx.theme().border;
    let hover = cx.theme().secondary_hover;
    let selected_bg = cx.theme().secondary_active;
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let selected = table.selected.contains(&row.id);
    let action_open = table.action_menu == Some(row.id.as_str());
    let row_id = row.id.clone();
    let menu_id = row.id.clone();
    let menu_row_id = row.id.clone();
    let toggle_shell = shell.clone();
    let menu_shell = shell.clone();
    let open_shell = shell.clone();
    let open_id = row.id.clone();

    div()
        .id(SharedString::from(format!("projects-row-{}", row.id)))
        .flex()
        .items_center()
        .h(px(52.))
        .px(px(16.))
        .gap(px(12.))
        .when(selected, move |this| this.bg(selected_bg))
        .hover(move |style| style.bg(hover))
        .when(!last, move |this| this.border_b_1().border_color(border))
        .child(
            div()
                .w(px(16.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .child(
                    Icon::new(CatalogIcon::GripVertical)
                        .xsmall()
                        .text_color(muted),
                ),
        )
        .child(
            Checkbox::new(SharedString::from(format!("projects-row-check-{}", row.id)))
                .small()
                .accessibility_label(control_label_with(
                    "print.selectRow",
                    "name",
                    row.name.as_ref(),
                ))
                .checked(selected)
                .on_click(move |_, _, cx| {
                    toggle_shell.update(cx, |this, cx| this.toggle_table_row(row_id.clone(), cx));
                }),
        )
        .child(
            Button::new(SharedString::from(format!("projects-row-open-{}", row.id)))
                .when_some(
                    table.page_focus.filter(|f| f.id == row.id),
                    |button, focus| button.track_focus(&focus.handle),
                )
                .ghost()
                .small()
                .flex_1()
                .min_w(px(0.))
                .justify_start()
                .label(row.name.clone())
                .on_click(move |_, _, cx| {
                    open_shell.update(cx, |this, cx| this.open_project(open_id.clone(), cx));
                }),
        )
        .when(show[0], |this| {
            this.child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_left()
                    .text_sm()
                    .text_color(muted)
                    .child(row.organizer.clone()),
            )
        })
        .when(show[1], |this| {
            this.child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_left()
                    .text_sm()
                    .text_color(cx.theme().foreground)
                    .child(row.material.clone()),
            )
        })
        .when(show[2], |this| {
            this.child(table_number_cell(row.quantity.clone(), px(100.), cx))
        })
        .when(show[3], |this| {
            this.child(
                div()
                    .w(px(130.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_start()
                    .child(project_status_badge(row.status, cx)),
            )
        })
        .child(
            div()
                .relative()
                .w(px(32.))
                .flex_shrink_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .id(SharedString::from(format!("projects-row-menu-{}", row.id)))
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label("projects.table.rowActions"))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_color(muted)
                        .hover(move |style| style.bg(hover).text_color(fg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            menu_shell.update(cx, |this, cx| {
                                this.toggle_table_action_menu(menu_id.clone(), cx);
                            });
                        })
                        .child(
                            Icon::new(CatalogIcon::EllipsisVertical)
                                .xsmall()
                                .cursor_pointer(),
                        ),
                )
                .when(action_open, |this| {
                    this.child(
                        deferred(fade_in(
                            projects_row_menu(menu_row_id.clone(), cx, shell),
                            "row-menu-fade",
                        ))
                        .with_priority(2),
                    )
                }),
        )
}

fn projects_row_menu(
    project_id: String,
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = cx.theme().secondary_hover;
    let danger = cx.theme().danger;
    let muted = cx.theme().muted_foreground;
    let border = cx.theme().border;
    let arm_shell = shell.clone();
    let soon = control_label("projects.table.soon");

    let unavailable = |icon: CatalogIcon, label: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(30.))
            .px(px(8.))
            .rounded(px(6.))
            .text_sm()
            .text_color(muted)
            .child(Icon::new(icon).xsmall())
            .child(div().flex_1().child(control_label(label)))
            .child(div().text_xs().text_color(muted).child(soon.clone()))
    };

    div()
        .id("projects-row-menu")
        .occlude()
        .absolute()
        .top(px(34.))
        .right_0()
        .w(px(190.))
        .p_1()
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .border_1()
        .border_color(border)
        .rounded(cx.theme().radius)
        .shadow_md()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(unavailable(CatalogIcon::Pencil, "projects.table.edit"))
        .child(unavailable(CatalogIcon::Archive, "projects.table.archive"))
        .child(Separator::horizontal().my(px(4.)))
        .child(
            div()
                .id("projects-row-delete")
                .role(gpui_kit::Role::Button)
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(30.))
                .px(px(8.))
                .rounded(px(6.))
                .cursor_pointer()
                .text_sm()
                .text_color(danger)
                .hover(move |style| style.bg(hover))
                .on_click(move |_, _, cx| {
                    arm_shell.update(cx, |this, cx| {
                        this.arm_project_delete(project_id.clone(), cx);
                    });
                })
                .child(Icon::new(CatalogIcon::Trash).xsmall().cursor_pointer())
                .child(control_label("projects.table.delete")),
        )
}

fn projects_table_footer(
    selected: usize,
    total: usize,
    page: usize,
    pages: usize,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let border = cx.theme().border;
    let muted = cx.theme().muted_foreground;
    let selected_label = i18n::translate(
        Lang::En,
        "table.selected",
        &[
            ("selected", i18n::P::N(selected as f64)),
            ("total", i18n::P::N(total as f64)),
        ],
    );
    let page_label = i18n::translate(
        Lang::En,
        "table.page",
        &[
            ("page", i18n::P::N((page + 1) as f64)),
            ("pages", i18n::P::N(pages as f64)),
        ],
    );
    let first_shell = shell.clone();
    let prev_shell = shell.clone();
    let next_shell = shell.clone();
    let last_shell = shell.clone();

    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .px(px(16.))
        .py(px(10.))
        .w_full()
        .border_t_1()
        .border_color(border)
        .child(div().text_xs().text_color(muted).child(selected_label))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(control_label("table.rowsPerPage")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .h(px(28.))
                                .px(px(8.))
                                .rounded(px(6.))
                                .border_1()
                                .border_color(border)
                                .text_xs()
                                .text_color(cx.theme().foreground)
                                .child("10")
                                .child(
                                    Icon::new(CatalogIcon::ChevronDown)
                                        .xsmall()
                                        .text_color(muted),
                                ),
                        ),
                )
                .child(div().text_xs().text_color(muted).child(page_label))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(table_page_button(
                            "dashboard-page-first",
                            CatalogIcon::ChevronsLeft,
                            page > 0,
                            move |_, cx| {
                                first_shell.update(cx, |this, cx| this.set_table_page(0, cx));
                            },
                            cx,
                        ))
                        .child(table_page_button(
                            "dashboard-page-prev",
                            CatalogIcon::ChevronLeft,
                            page > 0,
                            move |_, cx| {
                                prev_shell.update(cx, |this, cx| {
                                    this.set_table_page(page.saturating_sub(1), cx);
                                });
                            },
                            cx,
                        ))
                        .child(table_page_button(
                            "dashboard-page-next",
                            CatalogIcon::ChevronRight,
                            page + 1 < pages,
                            move |_, cx| {
                                next_shell.update(cx, |this, cx| {
                                    this.set_table_page((page + 1).min(pages - 1), cx);
                                });
                            },
                            cx,
                        ))
                        .child(table_page_button(
                            "dashboard-page-last",
                            CatalogIcon::ChevronsRight,
                            page + 1 < pages,
                            move |_, cx| {
                                last_shell.update(cx, |this, cx| {
                                    this.set_table_page(pages - 1, cx);
                                });
                            },
                            cx,
                        )),
                ),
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
            handle: cx.focus_handle(),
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
                                .small()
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
                                .small()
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

struct ProjectsTableView<'a> {
    page_focus: Option<&'a PageFocus>,
    transfer: &'a ProjectTransfer,
    projects: &'a [ProjectDto],
    wristbands: &'a [WristbandDto],
    page: usize,
    selected: &'a HashSet<String>,
    confirm_delete: bool,
    action_menu: Option<&'a str>,
    columns_open: bool,
    show_organizer: bool,
    show_material: bool,
    show_quantity: bool,
    show_status: bool,
}

fn projects_table_card(
    view: &ProjectsTableView,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let rows = project_table_rows(view.projects, view.wristbands);
    let total_rows = rows.len();
    let pages = total_rows.div_ceil(10).max(1);
    let page = view.page.min(pages - 1);
    let start = page * 10;
    let end = (start + 10).min(total_rows);
    let visible = &rows[start..end];
    let visible_ids: Vec<String> = visible.iter().map(|row| row.id.clone()).collect();
    let all_selected =
        !visible.is_empty() && visible.iter().all(|row| view.selected.contains(&row.id));
    let selected = view.selected.len();
    let muted = cx.theme().muted_foreground;
    let show = [
        view.show_organizer,
        view.show_material,
        view.show_quantity,
        view.show_status,
    ];

    div()
        .id("projects-table")
        .flex()
        .flex_col()
        .w_full()
        .child(projects_table_toolbar(view, cx, shell))
        .when(!matches!(view.transfer, ProjectTransfer::Idle), |this| {
            this.child(project_transfer_feedback(view.transfer, cx, shell))
        })
        .child(
            div()
                .w_full()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .child(projects_table_header(
                            all_selected,
                            &visible_ids,
                            show,
                            cx,
                            shell,
                        ))
                        .when(total_rows == 0, |this| {
                            this.child(
                                div()
                                    .h(px(120.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(control_label("projects.table.emptyState")),
                            )
                        })
                        .children(visible.iter().enumerate().map(|(ix, row)| {
                            projects_table_row(row, view, ix + 1 == visible.len(), show, cx, shell)
                        })),
                )
                .child(projects_table_footer(
                    selected, total_rows, page, pages, cx, shell,
                )),
        )
}

fn projects_page(
    view: &PageView,
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let (total_projects, sheets, active, in_progress) = match view.dashboard {
        Some(overview) => (
            overview.total_projects,
            overview.total_sheets,
            overview.active_projects,
            overview.wristbands_in_progress,
        ),
        None => (0, 0, 0, 0),
    };
    let total_units: u32 = view.wristbands.iter().map(|item| item.quantity).sum();
    let (series, days, max) = match view.dashboard {
        Some(overview) => material_series(
            overview,
            view.range,
            cx.theme().mode == gpui_kit::component::theme::ThemeMode::Dark,
        ),
        None => (Vec::new(), Vec::new(), 0.0),
    };
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0);
    let day_ms = 86_400_000.0;
    let current_start = now_ms - 30.0 * day_ms;
    let previous_start = now_ms - 60.0 * day_ms;
    let projects_current = view
        .projects
        .iter()
        .filter(|project| project.created_at_ms >= current_start)
        .count() as f64;
    let projects_previous = view
        .projects
        .iter()
        .filter(|project| {
            project.created_at_ms >= previous_start && project.created_at_ms < current_start
        })
        .count() as f64;
    let (projects_badge, projects_badge_up) = rate_badge(projects_current, projects_previous);
    let wristbands_current: f64 = view
        .wristbands
        .iter()
        .filter(|item| item.created_at_ms >= current_start)
        .map(|item| item.quantity as f64)
        .sum();
    let wristbands_previous: f64 = view
        .wristbands
        .iter()
        .filter(|item| item.created_at_ms >= previous_start && item.created_at_ms < current_start)
        .map(|item| item.quantity as f64)
        .sum();
    let (wristbands_badge, wristbands_badge_up) =
        rate_badge(wristbands_current, wristbands_previous);
    let (sheets_current, sheets_previous) = match view.dashboard {
        Some(overview) => {
            let today = kemxtri_host::startup::local_now().date();
            let key = |offset: i64| {
                let date = today
                    .checked_sub(time::Duration::days(offset))
                    .unwrap_or(today);
                format!(
                    "{:04}-{:02}-{:02}",
                    date.year(),
                    u8::from(date.month()),
                    date.day()
                )
            };
            let current_key = key(29);
            let previous_key = key(59);
            let current: u32 = overview
                .exports_per_day
                .iter()
                .filter(|day| day.date >= current_key)
                .map(|day| day.sheets)
                .sum();
            let previous: u32 = overview
                .exports_per_day
                .iter()
                .filter(|day| day.date >= previous_key && day.date < current_key)
                .map(|day| day.sheets)
                .sum();
            (current as f64, previous as f64)
        }
        None => (0.0, 0.0),
    };
    let (sheets_badge, sheets_badge_up) = rate_badge(sheets_current, sheets_previous);
    let projects_trend = if active == 0 {
        control_label("dashboard.projectsUpToDate")
    } else {
        control_label_n("dashboard.projectsActive", active)
    };
    let sheets_trend = if sheets == 0 {
        control_label("projects.card.sheetsNone")
    } else {
        control_label_n("projects.card.sheetsTrend", sheets)
    };
    let wristbands_trend = if in_progress == 0 {
        control_label("projects.card.wristbandsDone")
    } else {
        control_label_n("projects.card.wristbandsTrend", in_progress)
    };
    let cards = [
        MetricCardData {
            id: "projects-card",
            label: control_label("dashboard.projects"),
            value: total_projects,
            badge: projects_badge,
            badge_up: projects_badge_up,
            trend: projects_trend,
            note: control_label("projects.card.projectsNote"),
        },
        MetricCardData {
            id: "wristbands-card",
            label: control_label("dashboard.wristbands"),
            value: total_units,
            badge: wristbands_badge,
            badge_up: wristbands_badge_up,
            trend: wristbands_trend,
            note: control_label("projects.card.wristbandsNote"),
        },
        MetricCardData {
            id: "sheets-card",
            label: control_label("dashboard.sheets"),
            value: sheets,
            badge: sheets_badge,
            badge_up: sheets_badge_up,
            trend: sheets_trend,
            note: control_label("projects.card.sheetsNote"),
        },
    ];
    let table = ProjectsTableView {
        page_focus: view.page_focus,
        transfer: view.project_transfer,
        projects: view.projects,
        wristbands: view.wristbands,
        page: view.table_page,
        selected: view.table_selected,
        confirm_delete: view.table_confirm_delete,
        action_menu: view.table_action_menu,
        columns_open: view.table_columns_open,
        show_organizer: view.show_organizer,
        show_material: view.show_material,
        show_quantity: view.show_quantity,
        show_status: view.show_status,
    };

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
                .gap(px(16.))
                .p(px(24.))
                .w_full()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child(control_label("nav.projectsSection")),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(control_label("projects.description")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(16.))
                        .w_full()
                        .children(cards.iter().map(|card| metric_card(card, cx))),
                )
                .child(projects_chart_card(
                    view.dashboard,
                    view.range,
                    &series,
                    &days,
                    max,
                    cx,
                    shell,
                ))
                .child(projects_table_card(&table, cx, shell)),
        )
}

struct DetailTableView<'a> {
    page_focus: Option<&'a PageFocus>,
    items: Vec<&'a WristbandDto>,
    page: usize,
    selected: &'a HashSet<String>,
    confirm_delete: bool,
    action_menu: Option<&'a str>,
    columns_open: bool,
    show_description: bool,
    show_category: bool,
    show_material: bool,
    show_quantity: bool,
    show_status: bool,
}

fn detail_stat_card(
    id: &'static str,
    label: SharedString,
    value: u32,
    note: SharedString,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let border = cx.theme().border;
    let fg = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;

    div()
        .id(id)
        .flex()
        .flex_col()
        .p(px(20.))
        .flex_1()
        .min_w(px(0.))
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(border)
        .child(div().text_sm().text_color(muted).child(label))
        .child(
            div()
                .mt(px(10.))
                .text_3xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .child(i18n::count_format(Lang::En, f64::from(value))),
        )
        .child(
            div()
                .mt(px(16.))
                .min_w(px(0.))
                .truncate()
                .text_sm()
                .text_color(muted)
                .child(note),
        )
}

fn detail_columns_menu(
    show: [bool; 5],
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = cx.theme().secondary_hover;
    let fg = cx.theme().foreground;

    div()
        .id("detail-columns-menu")
        .occlude()
        .absolute()
        .top(px(34.))
        .right_0()
        .w(px(200.))
        .p_1()
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius)
        .shadow_md()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(
            DetailColumn::ALL
                .into_iter()
                .enumerate()
                .map(|(ix, column)| {
                    let toggle_shell = shell.clone();
                    div()
                        .id(("detail-column-toggle", ix))
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label(column.label_key()))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(fg)
                        .hover(move |style| style.bg(hover))
                        .on_click(move |_, _, cx| {
                            toggle_shell
                                .update(cx, |this, cx| this.toggle_detail_column(column, cx));
                        })
                        .child(table_checkbox(show[ix], cx))
                        .child(control_label(column.label_key()))
                }),
        )
}

fn wristband_status_badge(status: WristbandStatusDto, cx: &App) -> impl IntoElement {
    let (color, key) = match status {
        WristbandStatusDto::InProgress => (cx.theme().warning, "projects.status.inProgress"),
        WristbandStatusDto::ReadyToExport => (cx.theme().primary, "projects.status.readyToExport"),
        WristbandStatusDto::Exported => (cx.theme().success, "projects.status.exported"),
    };

    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_xs()
        .text_color(cx.theme().foreground)
        .child(div().size(px(6.)).rounded(px(999.)).bg(color))
        .child(control_label(key))
}

fn detail_table_toolbar(
    view: &DetailTableView,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let selected = view.selected.len();
    let confirm_delete = view.confirm_delete;
    let add_shell = shell.clone();
    let delete_shell = shell.clone();
    let columns_shell = shell.clone();

    let delete_label = control_label(if confirm_delete {
        "projects.table.confirmDelete"
    } else {
        "projects.table.delete"
    });
    let delete = Button::new("detail-delete")
        .small()
        .h(px(28.))
        .rounded(px(6.))
        .cursor_pointer()
        .icon(CatalogIcon::Trash)
        .label(delete_label)
        .when(confirm_delete, |this| this.danger())
        .when(!confirm_delete, |this| this.danger().outline())
        .on_click(move |_, _, cx| {
            delete_shell.update(cx, |this, cx| this.delete_detail_selected(cx));
        });

    let add = Button::new("detail-add-wristband")
        .primary()
        .small()
        .h(px(28.))
        .rounded(px(6.))
        .cursor_pointer()
        .icon(CatalogIcon::Plus)
        .label(control_label("projects.detail.newWristband"))
        .on_click(move |_, window, cx| {
            add_shell.update(cx, |this, cx| this.open_wristband_form(window, cx));
        });

    let customize = div()
        .relative()
        .child(
            div()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    Button::new("detail-customize-columns")
                        .outline()
                        .small()
                        .h(px(28.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .icon(CatalogIcon::Columns3)
                        .label(control_label("projects.table.customize"))
                        .dropdown_caret(true)
                        .on_click(move |_, _, cx| {
                            columns_shell.update(cx, |this, cx| this.toggle_detail_columns(cx));
                        }),
                ),
        )
        .when(view.columns_open, |this| {
            this.child(
                deferred(fade_in(
                    detail_columns_menu(
                        [
                            view.show_description,
                            view.show_category,
                            view.show_material,
                            view.show_quantity,
                            view.show_status,
                        ],
                        cx,
                        shell,
                    ),
                    "detail-columns-menu-fade",
                ))
                .with_priority(2),
            )
        });

    let actions = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(customize)
        .when(selected > 0, move |this| this.child(delete))
        .child(add);

    div().w_full().pb(px(16.)).child(section_header(
        control_label("projects.chart.title"),
        control_label("projects.detail.wristbandsDesc"),
        actions,
        cx,
    ))
}

fn detail_table_header(
    all_selected: bool,
    visible_ids: &[String],
    show: [bool; 5],
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let ids = visible_ids.to_vec();
    let select_shell = shell.clone();

    div()
        .flex()
        .items_center()
        .h(px(44.))
        .px(px(16.))
        .gap(px(12.))
        .bg(cx.theme().secondary)
        .border_b_1()
        .border_color(cx.theme().border)
        .child(div().w(px(16.)).flex_shrink_0())
        .child(
            div()
                .id("detail-select-page")
                .role(gpui_kit::Role::Button)
                .aria_label(control_label("table.selectAll"))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    select_shell.update(cx, |this, cx| this.toggle_detail_page(&ids, cx));
                })
                .child(table_checkbox(all_selected, cx)),
        )
        .child(table_header_cell(
            control_label("projects.panel.name"),
            None,
            cx,
        ))
        .when(show[0], |this| {
            this.child(table_header_cell(
                control_label("projects.panel.description"),
                None,
                cx,
            ))
        })
        .when(show[1], |this| {
            this.child(table_header_cell(
                control_label("error.label.category"),
                Some(px(140.)),
                cx,
            ))
        })
        .when(show[2], |this| {
            this.child(table_header_cell(
                control_label("projects.table.material"),
                None,
                cx,
            ))
        })
        .when(show[3], |this| {
            this.child(table_header_cell(
                control_label("projects.table.quantity"),
                Some(px(100.)),
                cx,
            ))
        })
        .when(show[4], |this| {
            this.child(table_header_cell(
                control_label("projects.table.status"),
                Some(px(130.)),
                cx,
            ))
        })
        .child(div().w(px(32.)).flex_shrink_0())
}

fn detail_table_row(
    item: &WristbandDto,
    table: &DetailTableView,
    last: bool,
    show: [bool; 5],
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let border = cx.theme().border;
    let hover = cx.theme().secondary_hover;
    let selected_bg = cx.theme().secondary_active;
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let toggle_shell = shell.clone();
    let menu_shell = shell.clone();
    let open_shell = shell.clone();
    let selected = table.selected.contains(&item.id);
    let action_open = table.action_menu == Some(item.id.as_str());
    let open_id = item.id.clone();
    let row_id = item.id.clone();
    let menu_id = item.id.clone();
    let menu_row_id = item.id.clone();

    div()
        .id(SharedString::from(format!("detail-row-{}", item.id)))
        .flex()
        .items_center()
        .h(px(52.))
        .px(px(16.))
        .gap(px(12.))
        .when(selected, move |this| this.bg(selected_bg))
        .hover(move |style| style.bg(hover))
        .when(!last, move |this| this.border_b_1().border_color(border))
        .child(
            div()
                .w(px(16.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .child(
                    Icon::new(CatalogIcon::GripVertical)
                        .xsmall()
                        .text_color(muted),
                ),
        )
        .child(
            Checkbox::new(SharedString::from(format!("detail-row-check-{}", item.id)))
                .small()
                .accessibility_label(control_label_with(
                    "print.selectRow",
                    "name",
                    item.name.as_ref(),
                ))
                .checked(selected)
                .on_click(move |_, _, cx| {
                    toggle_shell.update(cx, |this, cx| this.toggle_detail_row(row_id.clone(), cx));
                }),
        )
        .child(
            Button::new(SharedString::from(format!("detail-row-open-{}", item.id)))
                .when_some(
                    table.page_focus.filter(|f| f.id == item.id),
                    |button, focus| button.track_focus(&focus.handle),
                )
                .ghost()
                .small()
                .flex_1()
                .min_w(px(0.))
                .justify_start()
                .label(SharedString::from(item.name.clone()))
                .on_click(move |_, _, cx| {
                    open_shell.update(cx, |this, cx| this.open_wristband(open_id.clone(), cx));
                }),
        )
        .when(show[0], |this| {
            this.child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_left()
                    .text_sm()
                    .text_color(muted)
                    .child(dash_or(&item.description)),
            )
        })
        .when(show[1], |this| {
            this.child(
                div()
                    .w(px(140.))
                    .flex_shrink_0()
                    .truncate()
                    .text_left()
                    .text_sm()
                    .text_color(muted)
                    .child(SharedString::from(item.category.clone())),
            )
        })
        .when(show[2], |this| {
            this.child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_left()
                    .text_sm()
                    .text_color(fg)
                    .child(SharedString::from(if item.material.trim().is_empty() {
                        "-".to_owned()
                    } else {
                        item.material.trim().to_owned()
                    })),
            )
        })
        .when(show[3], |this| {
            this.child(table_number_cell(
                SharedString::from(i18n::count_format(Lang::En, f64::from(item.quantity))),
                px(100.),
                cx,
            ))
        })
        .when(show[4], |this| {
            this.child(
                div()
                    .w(px(130.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_start()
                    .child(wristband_status_badge(item.status, cx)),
            )
        })
        .child(
            div()
                .relative()
                .w(px(32.))
                .flex_shrink_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .id(SharedString::from(format!("detail-row-menu-{}", item.id)))
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label("projects.table.rowActions"))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_color(muted)
                        .hover(move |style| style.bg(hover).text_color(fg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            menu_shell.update(cx, |this, cx| {
                                this.toggle_detail_action_menu(menu_id.clone(), cx);
                            });
                        })
                        .child(
                            Icon::new(CatalogIcon::EllipsisVertical)
                                .xsmall()
                                .cursor_pointer(),
                        ),
                )
                .when(action_open, |this| {
                    this.child(
                        deferred(fade_in(
                            detail_row_menu(menu_row_id.clone(), cx, shell),
                            "detail-row-menu-fade",
                        ))
                        .with_priority(2),
                    )
                }),
        )
}

fn detail_row_menu(
    wristband_id: String,
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = cx.theme().secondary_hover;
    let danger = cx.theme().danger;
    let muted = cx.theme().muted_foreground;
    let border = cx.theme().border;
    let arm_shell = shell.clone();
    let soon = control_label("projects.table.soon");

    let unavailable = |icon: CatalogIcon, label: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(30.))
            .px(px(8.))
            .rounded(px(6.))
            .text_sm()
            .text_color(muted)
            .child(Icon::new(icon).xsmall())
            .child(div().flex_1().child(control_label(label)))
            .child(div().text_xs().text_color(muted).child(soon.clone()))
    };

    div()
        .id("detail-row-menu")
        .occlude()
        .absolute()
        .top(px(34.))
        .right_0()
        .w(px(190.))
        .p_1()
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .border_1()
        .border_color(border)
        .rounded(cx.theme().radius)
        .shadow_md()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(unavailable(CatalogIcon::Pencil, "projects.table.edit"))
        .child(unavailable(CatalogIcon::Archive, "projects.table.archive"))
        .child(Separator::horizontal().my(px(4.)))
        .child(
            div()
                .id("detail-row-delete")
                .role(gpui_kit::Role::Button)
                .aria_label(control_label("projects.table.delete"))
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(30.))
                .px(px(8.))
                .rounded(px(6.))
                .cursor_pointer()
                .text_sm()
                .text_color(danger)
                .hover(move |style| style.bg(hover))
                .on_click(move |_, _, cx| {
                    arm_shell.update(cx, |this, cx| {
                        this.arm_detail_delete(wristband_id.clone(), cx)
                    });
                })
                .child(Icon::new(CatalogIcon::Trash).xsmall().cursor_pointer())
                .child(control_label("projects.table.delete")),
        )
}

fn detail_table_footer(
    selected: usize,
    total: usize,
    page: usize,
    pages: usize,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let border = cx.theme().border;
    let muted = cx.theme().muted_foreground;
    let selected_label = i18n::translate(
        Lang::En,
        "table.selected",
        &[
            ("selected", i18n::P::N(selected as f64)),
            ("total", i18n::P::N(total as f64)),
        ],
    );
    let page_label = i18n::translate(
        Lang::En,
        "table.page",
        &[
            ("page", i18n::P::N((page + 1) as f64)),
            ("pages", i18n::P::N(pages as f64)),
        ],
    );
    let first_shell = shell.clone();
    let prev_shell = shell.clone();
    let next_shell = shell.clone();
    let last_shell = shell.clone();

    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .px(px(16.))
        .py(px(10.))
        .w_full()
        .border_t_1()
        .border_color(border)
        .child(div().text_xs().text_color(muted).child(selected_label))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(control_label("table.rowsPerPage")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .h(px(28.))
                                .px(px(8.))
                                .rounded(px(6.))
                                .border_1()
                                .border_color(border)
                                .text_xs()
                                .text_color(cx.theme().foreground)
                                .child("10")
                                .child(
                                    Icon::new(CatalogIcon::ChevronDown)
                                        .xsmall()
                                        .text_color(muted),
                                ),
                        ),
                )
                .child(div().text_xs().text_color(muted).child(page_label))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(table_page_button(
                            "detail-page-first",
                            CatalogIcon::ChevronsLeft,
                            page > 0,
                            move |_, cx| {
                                first_shell.update(cx, |this, cx| this.detail_set_page(0, cx));
                            },
                            cx,
                        ))
                        .child(table_page_button(
                            "detail-page-prev",
                            CatalogIcon::ChevronLeft,
                            page > 0,
                            move |_, cx| {
                                prev_shell.update(cx, |this, cx| {
                                    this.detail_set_page(page.saturating_sub(1), cx);
                                });
                            },
                            cx,
                        ))
                        .child(table_page_button(
                            "detail-page-next",
                            CatalogIcon::ChevronRight,
                            page + 1 < pages,
                            move |_, cx| {
                                next_shell.update(cx, |this, cx| {
                                    this.detail_set_page((page + 1).min(pages - 1), cx);
                                });
                            },
                            cx,
                        ))
                        .child(table_page_button(
                            "detail-page-last",
                            CatalogIcon::ChevronsRight,
                            page + 1 < pages,
                            move |_, cx| {
                                last_shell.update(cx, |this, cx| {
                                    this.detail_set_page(pages - 1, cx);
                                });
                            },
                            cx,
                        )),
                ),
        )
}

fn detail_table_card(view: &DetailTableView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let total_rows = view.items.len();
    let pages = total_rows.div_ceil(10).max(1);
    let page = view.page.min(pages - 1);
    let start = page * 10;
    let end = (start + 10).min(total_rows);
    let visible = &view.items[start..end];
    let visible_ids: Vec<String> = visible.iter().map(|item| item.id.clone()).collect();
    let all_selected =
        !visible.is_empty() && visible.iter().all(|item| view.selected.contains(&item.id));
    let selected = view.selected.len();
    let muted = cx.theme().muted_foreground;
    let show = [
        view.show_description,
        view.show_category,
        view.show_material,
        view.show_quantity,
        view.show_status,
    ];

    div()
        .id("project-detail-table")
        .flex()
        .flex_col()
        .w_full()
        .child(detail_table_toolbar(view, cx, shell))
        .child(
            div()
                .w_full()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(detail_table_header(
                    all_selected,
                    &visible_ids,
                    show,
                    cx,
                    shell,
                ))
                .when(total_rows == 0, |this| {
                    this.child(
                        div()
                            .h(px(120.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .text_color(muted)
                            .child(control_label("projects.detail.noWristbands")),
                    )
                })
                .children(visible.iter().enumerate().map(|(ix, item)| {
                    detail_table_row(item, view, ix + 1 == visible.len(), show, cx, shell)
                }))
                .child(detail_table_footer(
                    selected, total_rows, page, pages, cx, shell,
                )),
        )
}

fn project_detail_page(
    view: &PageView,
    project: &ProjectDto,
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let items: Vec<&WristbandDto> = view
        .wristbands
        .iter()
        .filter(|item| item.project_id == project.id)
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
            "-".into()
        } else {
            parts.join(" · ").into()
        }
    };
    let export_shell = shell.clone();
    let export_id = project.id.clone();
    let export_name = suggested_filename(&project.name);
    let dview = DetailTableView {
        page_focus: view.page_focus,
        items: items.clone(),
        page: view.detail_page,
        selected: view.detail_selected,
        confirm_delete: view.detail_confirm_delete,
        action_menu: view.detail_action_menu,
        columns_open: view.detail_columns_open,
        show_description: view.detail_show_description,
        show_category: view.detail_show_category,
        show_material: view.detail_show_material,
        show_quantity: view.detail_show_quantity,
        show_status: view.detail_show_status,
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
                .gap(px(16.))
                .p(px(24.))
                .w_full()
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap(px(16.))
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .text_2xl()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(fg)
                                        .child(project.name.clone()),
                                )
                                .child(div().text_sm().text_color(muted).child(subtitle)),
                        )
                        .child(
                            Button::new("project-export")
                                .when_some(
                                    view.page_focus.filter(|f| f.id == "project-export"),
                                    |button, f| button.track_focus(&f.handle),
                                )
                                .small()
                                .outline()
                                .label(control_label("projectFile.export"))
                                .disabled(view.project_transfer.pending())
                                .on_click(move |_, _, cx| {
                                    export_shell.update(cx, |this, cx| {
                                        this.choose_project_export(
                                            export_id.clone(),
                                            &export_name,
                                            cx,
                                        )
                                    })
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(16.))
                        .w_full()
                        .child(detail_stat_card(
                            "detail-wristbands-card",
                            control_label("dashboard.wristbands"),
                            items.len() as u32,
                            dash_or(&project.organizer),
                            cx,
                        ))
                        .child(detail_stat_card(
                            "detail-quantity-card",
                            control_label("projects.table.quantity"),
                            total_quantity,
                            control_label("projects.detail.quantityNote"),
                            cx,
                        ))
                        .child(detail_stat_card(
                            "detail-exported-card",
                            control_label("projects.status.exported"),
                            exported_count as u32,
                            control_label("projects.detail.exportedNote"),
                            cx,
                        )),
                )
                .when(
                    !matches!(view.project_transfer, ProjectTransfer::Idle),
                    |this| this.child(project_transfer_feedback(view.project_transfer, cx, shell)),
                )
                .child(detail_table_card(&dview, cx, shell)),
        )
}

fn artwork_kind_label(kind: ArtworkKindDto) -> &'static str {
    match kind {
        ArtworkKindDto::Pdf => "PDF",
        ArtworkKindDto::Png => "PNG",
        ArtworkKindDto::Jpeg => "JPEG",
    }
}

fn artwork_dimensions(
    width_px: Option<u32>,
    height_px: Option<u32>,
    width_mm: Option<f64>,
    height_mm: Option<f64>,
) -> String {
    if let (Some(w), Some(h)) = (width_px, height_px) {
        format!(
            "{} × {} px",
            i18n::count_format(Lang::En, f64::from(w)),
            i18n::count_format(Lang::En, f64::from(h))
        )
    } else if let (Some(w), Some(h)) = (width_mm, height_mm) {
        format!(
            "{} × {} mm",
            i18n::format_fixed(Lang::En, w, 1),
            i18n::format_fixed(Lang::En, h, 1)
        )
    } else {
        "-".to_owned()
    }
}

fn wristband_canvas_section(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let border = cx.theme().border;
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let primary = cx.theme().primary;
    let paper: Hsla = gpui_kit::rgb(0xffffff).into();
    let ink: Hsla = gpui_kit::rgb(0x18181b).into();
    let locked = view.canvas_locked;
    let choose_shell = shell.clone();
    let remove_shell = shell.clone();
    let import_shell = shell.clone();
    let cancel_shell = shell.clone();
    let drop_shell = shell.clone();
    let zone_choose_shell = shell.clone();
    let fit_imported_shell = shell.clone();
    let save_shell = shell.clone();
    let add_toggle_shell = shell.clone();
    let delete_shell = shell.clone();

    let meta_row = |label: SharedString, value: SharedString, last: bool| {
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .px(px(0.))
            .py(px(10.))
            .when(!last, |this| this.border_b_1().border_color(border))
            .child(
                div()
                    .w(px(140.))
                    .flex_shrink_0()
                    .text_sm()
                    .text_color(muted)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_sm()
                    .text_color(fg)
                    .child(value),
            )
    };

    let imported_fit_group = view
        .detail_artwork
        .filter(|_| view.pending_artwork.is_none())
        .map(|artwork| {
            let fits = [
                ArtworkFitDto::Exact,
                ArtworkFitDto::Fill,
                ArtworkFitDto::Fit,
            ];
            let fit_labels = [
                "projects.detail.fitExact",
                "projects.detail.fitFill",
                "projects.detail.fitFit",
            ];
            let current = artwork.fit;
            let fit_imported_shell = fit_imported_shell.clone();
            div().cursor_pointer().child(
                ToggleGroup::new("wristband-fit-imported")
                    .outline()
                    .single()
                    .segmented()
                    .small()
                    .h(px(28.))
                    .w(px(168.))
                    .cursor_pointer()
                    .children((0..3).map(move |ix| {
                        let toggle_enabled = current != ArtworkFitDto::Exact && ix > 0;
                        Toggle::new(("wristband-fit-imported-option", ix))
                            .flex_1()
                            .h(px(28.))
                            .label(control_label(fit_labels[ix]))
                            .checked(current == fits[ix])
                            .disabled(!toggle_enabled)
                            .when(toggle_enabled, |this| this.cursor_pointer())
                            .when(ix == 0, |this| this.rounded_tl(px(6.)).rounded_bl(px(6.)))
                            .when(ix == 2, |this| this.rounded_tr(px(6.)).rounded_br(px(6.)))
                    }))
                    .on_click(move |states, _, cx| {
                        if let Some(ix) = states.iter().position(|state| *state) {
                            let fit = fits[ix];
                            fit_imported_shell
                                .update(cx, |this, cx| this.set_imported_fit(fit, cx));
                        }
                    }),
            )
        });

    let mut header_actions = div().flex().items_center().gap(px(8.));
    if view.pending_artwork.is_none() {
        if let Some(group) = imported_fit_group {
            header_actions = header_actions.child(group);
        }
        header_actions = header_actions.child(
            Button::new("wristband-artwork-choose")
                .outline()
                .small()
                .h(px(28.))
                .rounded(px(6.))
                .cursor_pointer()
                .icon(CatalogIcon::FileUp)
                .label(control_label(if view.detail_artwork.is_some() {
                    "projects.detail.changeFile"
                } else {
                    "projects.detail.chooseFile"
                }))
                .on_click(move |_, _, cx| {
                    choose_shell.update(cx, |this, cx| this.choose_artwork_file(cx));
                }),
        );
        if view.detail_artwork.is_some() {
            header_actions = header_actions.child(
                Button::new("wristband-artwork-remove")
                    .danger()
                    .outline()
                    .small()
                    .h(px(28.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .icon(CatalogIcon::Trash)
                    .label(control_label("projects.detail.removeArtwork"))
                    .on_click(move |_, _, cx| {
                        remove_shell.update(cx, |this, cx| this.remove_artwork(cx));
                    }),
            );
        }
    }
    header_actions = header_actions.child(
        Button::new("wristband-canvas-save")
            .primary()
            .small()
            .h(px(28.))
            .rounded(px(6.))
            .when(!locked && view.canvas_dirty, |this| this.cursor_pointer())
            .label(control_label("canvas.saveLayout"))
            .disabled(locked || !view.canvas_dirty)
            .on_click(move |_, _, cx| {
                save_shell.update(cx, |this, cx| this.save_canvas_layout(cx));
            }),
    );
    let pending_controls = if let Some(pending) = view.pending_artwork {
        let fits = [
            ArtworkFitDto::Exact,
            ArtworkFitDto::Fill,
            ArtworkFitDto::Fit,
        ];
        let fit_labels = [
            "projects.detail.fitExact",
            "projects.detail.fitFill",
            "projects.detail.fitFit",
        ];
        let fit_enabled = [pending.info.exact, true, true];
        let fit_group_shell = shell.clone();
        let fit_group = div().cursor_pointer().w_full().child(
            ToggleGroup::new("wristband-fit")
                .outline()
                .single()
                .segmented()
                .small()
                .h(px(28.))
                .cursor_pointer()
                .w_full()
                .children((0..3).map(|ix| {
                    Toggle::new(("wristband-fit-option", ix))
                        .flex_1()
                        .h(px(28.))
                        .label(control_label(fit_labels[ix]))
                        .checked(view.pending_fit == fits[ix])
                        .disabled(!fit_enabled[ix])
                        .when(fit_enabled[ix], |this| this.cursor_pointer())
                        .when(ix == 0, |this| this.rounded_tl(px(6.)).rounded_bl(px(6.)))
                        .when(ix == 2, |this| this.rounded_tr(px(6.)).rounded_br(px(6.)))
                }))
                .on_click(move |states, _, cx| {
                    if let Some(ix) = states.iter().position(|state| *state) {
                        let fit = fits[ix];
                        fit_group_shell.update(cx, |this, cx| this.set_pending_fit(fit, cx));
                    }
                }),
        );
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(SharedString::from(pending.info.file_name.clone())),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(SharedString::from(format!(
                        "{} · {}",
                        artwork_kind_label(pending.info.kind),
                        artwork_dimensions(
                            pending.info.width_px,
                            pending.info.height_px,
                            pending.info.width_mm,
                            pending.info.height_mm,
                        )
                    ))),
            )
            .child(fit_group)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        Button::new("wristband-artwork-cancel")
                            .outline()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .label(control_label("common.cancel"))
                            .on_click(move |_, _, cx| {
                                cancel_shell.update(cx, |this, cx| this.cancel_pending_artwork(cx));
                            }),
                    )
                    .child(
                        Button::new("wristband-artwork-import")
                            .primary()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .label(control_label("projects.detail.import"))
                            .on_click(move |_, _, cx| {
                                import_shell.update(cx, |this, cx| {
                                    this.confirm_import_artwork(cx);
                                });
                            }),
                    ),
            )
    } else {
        div()
    };

    let (vw, vh) = match &*view.canvas_viewport_bounds.borrow() {
        Some(bounds) => (f64::from(bounds.size.width), f64::from(bounds.size.height)),
        None => (1200.0, CANVAS_VIEWPORT_H),
    };
    let fit_w = (vw - CANVAS_FIT_PAD).max(200.0);
    let strip_w = fit_w * view.canvas_zoom;
    let strip_h = strip_w * 20.0 / 225.0;
    let strip_left = (vw - strip_w) / 2.0 + view.canvas_pan.0;
    let strip_top = (vh - strip_h) / 2.0 + view.canvas_pan.1;
    let show_strip = view.pending_artwork.is_some() || view.canvas_preview.is_some();
    let zoom_pct = (strip_w / CANVAS_ACTUAL_WIDTH_PX * 100.0).round() as i64;
    let viewport_cell = view.canvas_viewport_bounds.clone();
    let editor_cell = view.canvas_editor_bounds.clone();
    let canvas_tool = view.canvas_tool;
    let tool_select_shell = shell.clone();
    let tool_hand_shell = shell.clone();
    let zoom_out_shell = shell.clone();
    let zoom_in_shell = shell.clone();
    let fit_view_shell = shell.clone();
    let actual_view_shell = shell.clone();
    let viewport_shell = shell.clone();
    let ctx_shell = shell.clone();
    let wheel_shell = shell.clone();

    let toolbar = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .w_full()
        .child(
            Button::new("canvas-tool-select")
                .small()
                .h(px(28.))
                .w(px(28.))
                .rounded(px(6.))
                .cursor_pointer()
                .when(view.canvas_tool == CanvasTool::Select, |this| {
                    this.primary()
                })
                .when(view.canvas_tool != CanvasTool::Select, |this| {
                    this.outline()
                })
                .icon(CatalogIcon::MousePointer2)
                .on_click(move |_, _, cx| {
                    tool_select_shell
                        .update(cx, |this, cx| this.set_canvas_tool(CanvasTool::Select, cx));
                }),
        )
        .child(
            Button::new("canvas-tool-hand")
                .small()
                .h(px(28.))
                .w(px(28.))
                .rounded(px(6.))
                .cursor_pointer()
                .when(view.canvas_tool == CanvasTool::Hand, |this| this.primary())
                .when(view.canvas_tool != CanvasTool::Hand, |this| this.outline())
                .icon(CatalogIcon::Hand)
                .on_click(move |_, _, cx| {
                    tool_hand_shell
                        .update(cx, |this, cx| this.set_canvas_tool(CanvasTool::Hand, cx));
                }),
        )
        .child(div().flex_1())
        .child(
            Button::new("canvas-zoom-out")
                .outline()
                .small()
                .h(px(28.))
                .w(px(28.))
                .rounded(px(6.))
                .cursor_pointer()
                .icon(CatalogIcon::Minus)
                .on_click(move |_, _, cx| {
                    zoom_out_shell.update(cx, |this, cx| this.zoom_canvas_by(1.0 / 1.25, cx));
                }),
        )
        .child(
            div()
                .w(px(52.))
                .text_center()
                .text_sm()
                .text_color(fg)
                .child(SharedString::from(format!("{zoom_pct}%"))),
        )
        .child(
            Button::new("canvas-zoom-in")
                .outline()
                .small()
                .h(px(28.))
                .w(px(28.))
                .rounded(px(6.))
                .cursor_pointer()
                .icon(CatalogIcon::Plus)
                .on_click(move |_, _, cx| {
                    zoom_in_shell.update(cx, |this, cx| this.zoom_canvas_by(1.25, cx));
                }),
        )
        .child(
            Button::new("canvas-fit-view")
                .outline()
                .small()
                .h(px(28.))
                .rounded(px(6.))
                .cursor_pointer()
                .label(control_label("canvas.fitView"))
                .on_click(move |_, _, cx| {
                    fit_view_shell.update(cx, |this, cx| this.fit_canvas_view(cx));
                }),
        )
        .child(
            Button::new("canvas-actual-size")
                .outline()
                .small()
                .h(px(28.))
                .rounded(px(6.))
                .cursor_pointer()
                .label(SharedString::from("100%"))
                .on_click(move |_, _, cx| {
                    actual_view_shell.update(cx, |this, cx| this.actual_canvas_view(cx));
                }),
        );

    let rulers = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(20.))
                .bg(cx.theme().background)
                .border_b_1()
                .border_color(border)
                .children((0..=9).map(|i| {
                    let mm = i as f64 * 25.0;
                    let x = strip_left + mm * strip_w / 225.0;
                    div()
                        .absolute()
                        .left(px(x as f32))
                        .top_0()
                        .w(px(1.))
                        .h(if i % 2 == 0 { px(10.) } else { px(6.) })
                        .bg(border)
                }))
                .children((0..=9).filter(|i| i % 2 == 0 || *i == 9).map(|i| {
                    let mm = i as f64 * 25.0;
                    let x = strip_left + mm * strip_w / 225.0;
                    div()
                        .absolute()
                        .left(px((x + 3.0) as f32))
                        .top(px(9.))
                        .text_xs()
                        .text_color(muted)
                        .child(SharedString::from(format!("{}", mm as i64)))
                })),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(px(20.))
                .bg(cx.theme().background)
                .border_r_1()
                .border_color(border)
                .children((0..=4).map(|i| {
                    let mm = i as f64 * 5.0;
                    let y = strip_top + mm * strip_w / 225.0;
                    div()
                        .absolute()
                        .top(px(y as f32))
                        .left_0()
                        .h(px(1.))
                        .w(if i % 2 == 0 { px(10.) } else { px(6.) })
                        .bg(border)
                })),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w(px(20.))
                .h(px(20.))
                .bg(cx.theme().background)
                .border_r_1()
                .border_b_1()
                .border_color(border),
        );

    let hover_bg = cx.theme().secondary_hover;
    let canvas_content = if let Some(pending) = view.pending_artwork {
        if let Some(image) = &pending.image {
            div()
                .id("wristband-canvas-pending")
                .absolute()
                .left(px(strip_left as f32))
                .top(px(strip_top as f32))
                .w(px(strip_w as f32))
                .h(px(strip_h as f32))
                .bg(paper)
                .shadow_md()
                .overflow_hidden()
                .child(
                    img(ImageSource::Image(image.clone()))
                        .w_full()
                        .h_full()
                        .object_fit(match view.pending_fit {
                            ArtworkFitDto::Exact => ObjectFit::Fill,
                            ArtworkFitDto::Fill => ObjectFit::Cover,
                            ArtworkFitDto::Fit => ObjectFit::Contain,
                        }),
                )
        } else {
            div()
                .id("wristband-canvas-pending")
                .absolute()
                .left(px(strip_left as f32))
                .top(px(strip_top as f32))
                .w(px(strip_w as f32))
                .h(px(strip_h as f32))
                .rounded(px(4.))
                .bg(paper)
                .shadow_md()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink)
                        .child(SharedString::from(pending.info.file_name.clone())),
                )
        }
    } else if let Some(image) = view.canvas_preview {
        let bounds_cell = view.canvas_bounds.clone();
        let selected_group = view
            .canvas_selected
            .and_then(|ix| view.canvas_elements.get(ix))
            .and_then(|element| element.group.clone());
        div()
            .id("wristband-canvas-strip")
            .absolute()
            .left(px(strip_left as f32))
            .top(px(strip_top as f32))
            .w(px(strip_w as f32))
            .h(px(strip_h as f32))
            .bg(paper)
            .shadow_md()
            .overflow_hidden()
            .on_prepaint(move |bounds, _, _| {
                *bounds_cell.borrow_mut() = Some(bounds);
            })
            .child(
                img(ImageSource::Image(image.clone()))
                    .w_full()
                    .h_full()
                    .object_fit(ObjectFit::Fill),
            )
            .children(
                view.canvas_elements
                    .iter()
                    .enumerate()
                    .map(|(ix, element)| {
                        let selected = view.canvas_selected == Some(ix)
                            || (selected_group.is_some() && element.group == selected_group);
                        let drag_shell = shell.clone();
                        let select_shell = shell.clone();
                        let ctx_shell = shell.clone();
                        div()
                            .id(("canvas-element", ix))
                            .role(gpui_kit::Role::Button)
                            .aria_label(SharedString::from(element.column.clone()))
                            .absolute()
                            .left(relative((element.x_mm / 225.0) as f32))
                            .top(relative((element.y_mm / 20.0) as f32))
                            .w(relative((element.width_mm / 225.0) as f32))
                            .h(relative((element.height_mm / 20.0) as f32))
                            .border_1()
                            .border_color(if selected {
                                primary
                            } else {
                                cx.theme().transparent
                            })
                            .bg(if selected {
                                primary.opacity(0.12)
                            } else {
                                cx.theme().transparent
                            })
                            .when(!locked && view.canvas_tool == CanvasTool::Select, |this| {
                                this.cursor_pointer()
                            })
                            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                                window.prevent_default();
                                cx.stop_propagation();
                                if canvas_tool == CanvasTool::Hand {
                                    drag_shell.update(cx, |this, cx| {
                                        this.begin_canvas_pan(event.position, cx);
                                    });
                                } else {
                                    drag_shell.update(cx, |this, cx| {
                                        this.begin_canvas_drag(ix, event.position, window, cx);
                                    });
                                }
                            })
                            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                                window.prevent_default();
                                cx.stop_propagation();
                                ctx_shell.update(cx, |this, cx| {
                                    this.open_canvas_context(Some(ix), event.position, window, cx);
                                });
                            })
                            .on_click(move |_, window, cx| {
                                select_shell.update(cx, |this, cx| {
                                    this.select_canvas_element(ix, window, cx);
                                });
                            })
                    }),
            )
    } else {
        div()
            .id("wristband-canvas-empty")
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .w_full()
            .h_full()
            .child(
                Icon::new(CatalogIcon::ImagePlus)
                    .size(px(28.))
                    .text_color(muted),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(control_label("projects.detail.dropArtwork")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(control_label("projects.detail.or")),
            )
            .child(
                div()
                    .id("wristband-artwork-choose-zone")
                    .role(gpui_kit::Role::Button)
                    .aria_label(control_label("projects.detail.chooseFile"))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border)
                    .bg(cx.theme().background)
                    .cursor_pointer()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .hover(move |style| style.bg(hover_bg))
                    .on_click(move |_, _, cx| {
                        zone_choose_shell.update(cx, |this, cx| this.choose_artwork_file(cx));
                    })
                    .child(Icon::new(CatalogIcon::FileUp).xsmall().cursor_pointer())
                    .child(control_label("projects.detail.chooseFile")),
            )
    };

    let meta_rows = if let Some(artwork) = view.detail_artwork {
        div()
            .flex()
            .flex_col()
            .child(meta_row(
                control_label("projects.detail.fileSize"),
                SharedString::from(format!(
                    "{} B",
                    i18n::count_format(Lang::En, f64::from(artwork.byte_size))
                )),
                false,
            ))
            .child(meta_row(
                control_label("projects.detail.dimensions"),
                SharedString::from(artwork_dimensions(
                    artwork.width_px,
                    artwork.height_px,
                    artwork.width_mm,
                    artwork.height_mm,
                )),
                false,
            ))
            .child(meta_row(
                control_label("projects.detail.importedAt"),
                i18n::day_month(artwork.imported_at_ms, Lang::En).into(),
                false,
            ))
            .child(meta_row(
                SharedString::from(artwork_kind_label(artwork.kind)),
                SharedString::from(artwork.file_name.clone()),
                true,
            ))
    } else {
        div()
    };

    let field = |label: SharedString, input: &Entity<InputState>| {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(div().text_xs().text_color(muted).child(label))
            .child(
                div()
                    .w(px(90.))
                    .h(px(28.))
                    .flex_shrink_0()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border)
                    .bg(cx.theme().background)
                    .child(
                        Input::new(input)
                            .small()
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false)
                            .disabled(locked),
                    ),
            )
    };

    let has_columns = view
        .detail_data
        .map(|data| !data.columns.is_empty())
        .unwrap_or(false);
    let elements_bar = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .w_full()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .w_full()
                .children(
                    view.canvas_elements
                        .iter()
                        .enumerate()
                        .map(|(ix, element)| {
                            let chip_shell = shell.clone();
                            let selected = view.canvas_selected == Some(ix);
                            let button = Button::new(("canvas-element-chip", ix))
                                .small()
                                .h(px(28.))
                                .rounded(px(6.))
                                .when(!locked, |this| this.cursor_pointer())
                                .label(i18n::translate(
                                    Lang::En,
                                    "print.canvasItem",
                                    &[
                                        ("index", i18n::P::N((ix + 1) as f64)),
                                        ("column", i18n::P::S(&element.column)),
                                        (
                                            "kind",
                                            i18n::P::S(&control_label(match element.kind {
                                                ElementKindDto::Qr { .. } => "print.qr",
                                                ElementKindDto::Text { .. } => "print.text",
                                            })),
                                        ),
                                    ],
                                ))
                                .disabled(locked)
                                .on_click(move |_, window, cx| {
                                    chip_shell.update(cx, |this, cx| {
                                        this.select_canvas_element(ix, window, cx);
                                    });
                                });
                            if selected {
                                button.primary()
                            } else {
                                button.outline()
                            }
                        }),
                )
                .when(view.canvas_elements.is_empty(), |this| {
                    this.child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(control_label("canvas.noObjects")),
                    )
                })
                .child(
                    div()
                        .relative()
                        .child(
                            div()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .child(
                                    Button::new("canvas-add-element")
                                        .outline()
                                        .small()
                                        .h(px(28.))
                                        .rounded(px(6.))
                                        .when(!locked && view.canvas_elements.len() < 20, |this| {
                                            this.cursor_pointer()
                                        })
                                        .icon(CatalogIcon::Plus)
                                        .label(control_label("canvas.add"))
                                        .disabled(locked || view.canvas_elements.len() >= 20)
                                        .on_click(move |_, _, cx| {
                                            add_toggle_shell
                                                .update(cx, |this, cx| this.toggle_canvas_add(cx));
                                        }),
                                ),
                        )
                        .when(view.canvas_add_open && !locked, |this| {
                            this.child(
                                deferred(fade_in(
                                    div()
                                        .id("canvas-add-menu")
                                        .occlude()
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .absolute()
                                        .top(px(34.))
                                        .left_0()
                                        .w(px(220.))
                                        .rounded(cx.theme().radius)
                                        .border_1()
                                        .border_color(border)
                                        .bg(cx.theme().popover)
                                        .p_1()
                                        .flex()
                                        .flex_col()
                                        .children(
                                            view.detail_data
                                                .map(|data| data.columns.as_slice())
                                                .unwrap_or(&[])
                                                .iter()
                                                .map(|column| {
                                                    let name = &column.name;
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .truncate()
                                                                .child(name.clone()),
                                                        )
                                                        .children(
                                                            [
                                                                (
                                                                    PresetDto::StaticText,
                                                                    "print.text",
                                                                ),
                                                                (PresetDto::QrPanel, "print.qr"),
                                                            ]
                                                            .into_iter()
                                                            .map(|(preset, key)| {
                                                                let shell = shell.clone();
                                                                let name = name.clone();
                                                                Button::new(SharedString::from(
                                                                    format!(
                                                                        "canvas-add-{key}-{name}"
                                                                    ),
                                                                ))
                                                                .small()
                                                                .ghost()
                                                                .label(control_label(key))
                                                                .on_click(move |_, window, cx| {
                                                                    shell.update(cx, |this, cx| {
                                                                        this.add_canvas_element(
                                                                            name.clone(),
                                                                            preset,
                                                                            window,
                                                                            cx,
                                                                        )
                                                                    })
                                                                })
                                                            }),
                                                        )
                                                }),
                                        ),
                                    "canvas-add-menu-fade",
                                ))
                                .with_priority(2),
                            )
                        }),
                )
                .when(view.canvas_selected.is_some(), |this| {
                    this.child(
                        Button::new("canvas-delete-element")
                            .danger()
                            .outline()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .when(!locked, |this| this.cursor_pointer())
                            .icon(CatalogIcon::Trash)
                            .label(control_label("projects.table.delete"))
                            .disabled(locked)
                            .on_click(move |_, window, cx| {
                                delete_shell.update(cx, |this, cx| {
                                    this.delete_canvas_element(window, cx);
                                });
                            }),
                    )
                }),
        )
        .when(view.canvas_selected.is_some() && !locked, |this| {
            this.child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(12.))
                    .child(field(control_label("canvas.offsetX"), view.canvas_x_input))
                    .child(field(control_label("canvas.offsetY"), view.canvas_y_input))
                    .child(field(control_label("canvas.width"), view.canvas_w_input)),
            )
        })
        .when(!view.canvas_problems.is_empty(), |this| {
            this.child(div().flex().flex_col().gap(px(2.)).children(
                view.canvas_problems.iter().take(3).map(|problem| {
                    div()
                        .text_xs()
                        .text_color(cx.theme().danger)
                        .child(SharedString::from(i18n::translate_message(
                            problem,
                            Lang::En,
                        )))
                }),
            ))
        });

    div()
        .id("wristband-canvas-editor")
        .relative()
        .flex()
        .flex_col()
        .gap(px(12.))
        .w_full()
        .on_prepaint(move |bounds, _, _| {
            *editor_cell.borrow_mut() = Some(bounds);
        })
        .on_drop::<ExternalPaths>(move |paths, _, cx| {
            if let Some(path) = paths.0.first() {
                let path = path.to_string_lossy().into_owned();
                drop_shell.update(cx, |this, cx| this.handle_artwork_path(path, cx));
            }
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(fg)
                        .child(control_label("canvas.canvas")),
                )
                .child(header_actions),
        )
        .when(view.artwork_error.is_some(), |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(control_label(
                        view.artwork_error.expect("artwork error present"),
                    )),
            )
        })
        .when(view.canvas_error.is_some(), |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(SharedString::from(
                        view.canvas_error.expect("canvas error present").to_owned(),
                    )),
            )
        })
        .child(toolbar)
        .child(
            div()
                .id("wristband-canvas-viewport")
                .relative()
                .w_full()
                .h(px(CANVAS_VIEWPORT_H as f32))
                .overflow_hidden()
                .bg(cx.theme().secondary)
                .cursor(if view.canvas_panning {
                    CursorStyle::ClosedHand
                } else if canvas_tool == CanvasTool::Hand {
                    CursorStyle::OpenHand
                } else {
                    CursorStyle::Arrow
                })
                .on_prepaint(move |bounds, _, _| {
                    *viewport_cell.borrow_mut() = Some(bounds);
                })
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    window.prevent_default();
                    if canvas_tool == CanvasTool::Hand {
                        let position = event.position;
                        viewport_shell.update(cx, |this, cx| {
                            this.begin_canvas_pan(position, cx);
                        });
                    } else {
                        viewport_shell.update(cx, |this, cx| {
                            this.deselect_canvas(window, cx);
                        });
                    }
                })
                .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    ctx_shell.update(cx, |this, cx| {
                        this.open_canvas_context(None, event.position, window, cx);
                    });
                })
                .on_scroll(move |event, _window, cx| {
                    let (dx, dy) = match event.delta {
                        ScrollDelta::Pixels(point) => (f64::from(point.x), f64::from(point.y)),
                        ScrollDelta::Lines(point) => {
                            (f64::from(point.x) * 32.0, f64::from(point.y) * 32.0)
                        }
                    };
                    if event.modifiers.control || event.modifiers.platform {
                        let factor = if dy < 0.0 { 1.1 } else { 1.0 / 1.1 };
                        let position = event.position;
                        wheel_shell.update(cx, |this, cx| {
                            this.canvas_zoom_at(position, factor, cx);
                        });
                        cx.stop_propagation();
                    } else if event.modifiers.shift {
                        let delta = if dx != 0.0 { dx } else { dy };
                        wheel_shell.update(cx, |this, cx| {
                            this.pan_canvas_by(delta, 0.0, cx);
                        });
                        cx.stop_propagation();
                    }
                })
                .when(show_strip, |this| this.child(rulers))
                .child(canvas_content),
        )
        .when(view.pending_artwork.is_some(), |this| {
            this.child(pending_controls)
        })
        .when(
            view.detail_artwork.is_some() && view.pending_artwork.is_none(),
            |this| this.child(meta_rows),
        )
        .when(has_columns && view.pending_artwork.is_none(), |this| {
            this.child(elements_bar)
        })
        .when(view.canvas_context.is_some(), |this| {
            let ctx = view.canvas_context.expect("canvas context present");
            let mut items: Vec<gpui_kit::AnyElement> = Vec::new();
            if let Some(ix) = ctx.element {
                let to_front_shell = shell.clone();
                items.push(
                    div()
                        .id(("canvas-context-to-front", ix))
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label("canvas.toFront"))
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(fg)
                        .hover(move |style| style.bg(hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            to_front_shell.update(cx, |this, cx| {
                                this.send_canvas_element_to(ix, true, cx);
                                this.close_canvas_context(cx);
                            });
                        })
                        .child(control_label("canvas.toFront"))
                        .into_any_element(),
                );
                let forward_shell = shell.clone();
                items.push(
                    div()
                        .id(("canvas-context-forward", ix))
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label("canvas.forward"))
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(fg)
                        .hover(move |style| style.bg(hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            forward_shell.update(cx, |this, cx| {
                                this.move_canvas_element(ix, true, cx);
                                this.close_canvas_context(cx);
                            });
                        })
                        .child(control_label("canvas.forward"))
                        .into_any_element(),
                );
                let backward_shell = shell.clone();
                items.push(
                    div()
                        .id(("canvas-context-backward", ix))
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label("canvas.backward"))
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(fg)
                        .hover(move |style| style.bg(hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            backward_shell.update(cx, |this, cx| {
                                this.move_canvas_element(ix, false, cx);
                                this.close_canvas_context(cx);
                            });
                        })
                        .child(control_label("canvas.backward"))
                        .into_any_element(),
                );
                let to_back_shell = shell.clone();
                items.push(
                    div()
                        .id(("canvas-context-to-back", ix))
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label("canvas.toBack"))
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(fg)
                        .hover(move |style| style.bg(hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            to_back_shell.update(cx, |this, cx| {
                                this.send_canvas_element_to(ix, false, cx);
                                this.close_canvas_context(cx);
                            });
                        })
                        .child(control_label("canvas.toBack"))
                        .into_any_element(),
                );
                let duplicate_shell = shell.clone();
                items.push(
                    div()
                        .id(("canvas-context-duplicate", ix))
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label("canvas.duplicate"))
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(fg)
                        .hover(move |style| style.bg(hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            duplicate_shell.update(cx, |this, cx| {
                                this.duplicate_canvas_element(ix, window, cx);
                                this.close_canvas_context(cx);
                            });
                        })
                        .child(control_label("canvas.duplicate"))
                        .into_any_element(),
                );
                items.push(Separator::horizontal().my(px(4.)).into_any_element());
                let delete_shell = shell.clone();
                items.push(
                    div()
                        .id(("canvas-context-delete", ix))
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label("projects.table.delete"))
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .hover(move |style| style.bg(hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            delete_shell.update(cx, |this, cx| {
                                this.delete_canvas_element(window, cx);
                                this.close_canvas_context(cx);
                            });
                        })
                        .child(control_label("projects.table.delete"))
                        .into_any_element(),
                );
            } else {
                let fit_shell = shell.clone();
                items.push(
                    div()
                        .id("canvas-context-fit")
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label("canvas.fitView"))
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(fg)
                        .hover(move |style| style.bg(hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            fit_shell.update(cx, |this, cx| {
                                this.fit_canvas_view(cx);
                                this.close_canvas_context(cx);
                            });
                        })
                        .child(control_label("canvas.fitView"))
                        .into_any_element(),
                );
                let actual_shell = shell.clone();
                items.push(
                    div()
                        .id("canvas-context-actual")
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label("canvas.actualSize"))
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(fg)
                        .hover(move |style| style.bg(hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            actual_shell.update(cx, |this, cx| {
                                this.actual_canvas_view(cx);
                                this.close_canvas_context(cx);
                            });
                        })
                        .child(control_label("canvas.actualSize"))
                        .into_any_element(),
                );
                items.push(Separator::horizontal().my(px(4.)).into_any_element());
                let add_shell = shell.clone();
                items.push(
                    div()
                        .id("canvas-context-add")
                        .role(gpui_kit::Role::Button)
                        .aria_label(control_label("canvas.add"))
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(fg)
                        .hover(move |style| style.bg(hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            add_shell.update(cx, |this, cx| {
                                this.toggle_canvas_add(cx);
                                this.close_canvas_context(cx);
                            });
                        })
                        .child(control_label("canvas.add"))
                        .into_any_element(),
                );
            }
            this.child(
                div()
                    .absolute()
                    .left(px(ctx.x))
                    .top(px(ctx.y))
                    .w(px(190.))
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(border)
                    .bg(cx.theme().popover)
                    .p_1()
                    .flex_col()
                    .shadow_md()
                    .children(items),
            )
        })
}

fn wristband_artwork_step(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let border = cx.theme().border;
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let paper: Hsla = gpui_kit::rgb(0xffffff).into();
    let ink: Hsla = gpui_kit::rgb(0x18181b).into();
    let hover_bg = cx.theme().secondary_hover;
    let choose_shell = shell.clone();
    let zone_choose_shell = shell.clone();
    let remove_shell = shell.clone();
    let import_shell = shell.clone();
    let cancel_shell = shell.clone();
    let drop_shell = shell.clone();

    let body = if let Some(pending) = view.pending_artwork {
        let fits = [
            ArtworkFitDto::Exact,
            ArtworkFitDto::Fill,
            ArtworkFitDto::Fit,
        ];
        let fit_labels = [
            "projects.detail.fitExact",
            "projects.detail.fitFill",
            "projects.detail.fitFit",
        ];
        let fit_enabled = [pending.info.exact, true, true];
        let fit_group_shell = shell.clone();
        let fit_group = div().cursor_pointer().w_full().child(
            ToggleGroup::new("wristband-fit")
                .outline()
                .single()
                .segmented()
                .small()
                .h(px(28.))
                .cursor_pointer()
                .w_full()
                .children((0..3).map(|ix| {
                    Toggle::new(("wristband-fit-option", ix))
                        .flex_1()
                        .h(px(28.))
                        .label(control_label(fit_labels[ix]))
                        .checked(view.pending_fit == fits[ix])
                        .disabled(!fit_enabled[ix])
                        .when(fit_enabled[ix], |this| this.cursor_pointer())
                        .when(ix == 0, |this| this.rounded_tl(px(6.)).rounded_bl(px(6.)))
                        .when(ix == 2, |this| this.rounded_tr(px(6.)).rounded_br(px(6.)))
                }))
                .on_click(move |states, _, cx| {
                    if let Some(ix) = states.iter().position(|state| *state) {
                        let fit = fits[ix];
                        fit_group_shell.update(cx, |this, cx| this.set_pending_fit(fit, cx));
                    }
                }),
        );
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w_full()
            .child(
                div()
                    .w_full()
                    .h(px(160.))
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(border)
                    .bg(cx.theme().secondary)
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(16.))
                    .child(
                        div()
                            .w_full()
                            .max_w(px(900.))
                            .h(px(80.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(border)
                            .bg(paper)
                            .shadow_md()
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(match &pending.image {
                                Some(image) => img(ImageSource::Image(image.clone()))
                                    .w_full()
                                    .h_full()
                                    .object_fit(match view.pending_fit {
                                        ArtworkFitDto::Exact => ObjectFit::Fill,
                                        ArtworkFitDto::Fill => ObjectFit::Cover,
                                        ArtworkFitDto::Fit => ObjectFit::Contain,
                                    })
                                    .into_any_element(),
                                None => div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ink)
                                    .child(SharedString::from(pending.info.file_name.clone()))
                                    .into_any_element(),
                            }),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(SharedString::from(pending.info.file_name.clone())),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(SharedString::from(format!(
                        "{} · {}",
                        artwork_kind_label(pending.info.kind),
                        artwork_dimensions(
                            pending.info.width_px,
                            pending.info.height_px,
                            pending.info.width_mm,
                            pending.info.height_mm,
                        )
                    ))),
            )
            .child(fit_group)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        Button::new("wristband-artwork-cancel")
                            .outline()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .label(control_label("common.cancel"))
                            .on_click(move |_, _, cx| {
                                cancel_shell.update(cx, |this, cx| this.cancel_pending_artwork(cx));
                            }),
                    )
                    .child(
                        Button::new("wristband-artwork-import")
                            .primary()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .label(control_label("projects.detail.import"))
                            .on_click(move |_, _, cx| {
                                import_shell.update(cx, |this, cx| {
                                    this.confirm_import_artwork(cx);
                                });
                            }),
                    ),
            )
    } else if let Some(artwork) = view.detail_artwork {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w_full()
            .when(view.canvas_preview.is_some(), |this| {
                this.child(
                    div()
                        .w_full()
                        .h(px(160.))
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(border)
                        .bg(cx.theme().secondary)
                        .flex()
                        .items_center()
                        .justify_center()
                        .p(px(16.))
                        .child(
                            div()
                                .w_full()
                                .max_w(px(900.))
                                .h(px(80.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(border)
                                .bg(paper)
                                .shadow_md()
                                .overflow_hidden()
                                .child(
                                    img(ImageSource::Image(
                                        view.canvas_preview
                                            .expect("canvas preview present")
                                            .clone(),
                                    ))
                                    .w_full()
                                    .h_full()
                                    .object_fit(ObjectFit::Fill),
                                ),
                        ),
                )
            })
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(SharedString::from(artwork.file_name.clone())),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(SharedString::from(format!(
                        "{} · {} · {} B",
                        artwork_kind_label(artwork.kind),
                        artwork_dimensions(
                            artwork.width_px,
                            artwork.height_px,
                            artwork.width_mm,
                            artwork.height_mm,
                        ),
                        i18n::count_format(Lang::En, f64::from(artwork.byte_size))
                    ))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Button::new("wristband-artwork-change")
                            .outline()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .icon(CatalogIcon::FileUp)
                            .label(control_label("projects.detail.changeFile"))
                            .on_click(move |_, _, cx| {
                                choose_shell.update(cx, |this, cx| this.choose_artwork_file(cx));
                            }),
                    )
                    .child(
                        Button::new("wristband-artwork-remove")
                            .danger()
                            .outline()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .icon(CatalogIcon::Trash)
                            .label(control_label("projects.detail.removeArtwork"))
                            .on_click(move |_, _, cx| {
                                remove_shell.update(cx, |this, cx| this.remove_artwork(cx));
                            }),
                    ),
            )
    } else {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .w_full()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(border)
            .bg(cx.theme().secondary)
            .py(px(48.))
            .child(
                Icon::new(CatalogIcon::ImagePlus)
                    .size(px(28.))
                    .text_color(muted),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(control_label("projects.detail.dropArtwork")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(control_label("projects.detail.or")),
            )
            .child(
                div()
                    .id("wristband-artwork-choose-zone")
                    .role(gpui_kit::Role::Button)
                    .aria_label(control_label("projects.detail.chooseFile"))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border)
                    .bg(cx.theme().background)
                    .cursor_pointer()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .hover(move |style| style.bg(hover_bg))
                    .on_click(move |_, _, cx| {
                        zone_choose_shell.update(cx, |this, cx| this.choose_artwork_file(cx));
                    })
                    .child(Icon::new(CatalogIcon::FileUp).xsmall().cursor_pointer())
                    .child(control_label("projects.detail.chooseFile")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(control_label("projects.detail.artworkFormats")),
            )
    };

    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .w_full()
        .on_drop::<ExternalPaths>(move |paths, _, cx| {
            if let Some(path) = paths.0.first() {
                let path = path.to_string_lossy().into_owned();
                drop_shell.update(cx, |this, cx| this.handle_artwork_path(path, cx));
            }
        })
        .when(view.artwork_error.is_some(), |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(control_label(
                        view.artwork_error.expect("artwork error present"),
                    )),
            )
        })
        .child(body)
}

fn wristband_merge_step(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let border = cx.theme().border;
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let merge_shell = shell.clone();
    let reprint_shell = shell.clone();
    let reprint_sheets = view.merge_plan.and_then(|plan| plan.reprint_sheets);
    let ready = view.merge_plan.is_some_and(|p| p.missing_input.is_none())
        && view.merge_problems.is_empty()
        && view.merge_preview.is_some()
        && !view.print_busy;

    let summary_row = |label: SharedString, value: SharedString, last: bool| {
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .py(px(10.))
            .when(!last, |this| this.border_b_1().border_color(border))
            .child(
                div()
                    .w(px(140.))
                    .flex_shrink_0()
                    .text_sm()
                    .text_color(muted)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_sm()
                    .text_color(fg)
                    .child(value),
            )
    };

    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .w_full()
        .child(
            div()
                .w_full()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(border)
                .bg(cx.theme().secondary)
                .p(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .when(view.merge_preview.is_some(), |this| {
                    this.child(
                        img(ImageSource::Image(
                            view.merge_preview.expect("merge preview present").clone(),
                        ))
                        .w_full(),
                    )
                })
                .when(view.merge_preview.is_none(), |this| {
                    this.child(
                        div()
                            .py(px(48.))
                            .text_sm()
                            .text_color(cx.theme().secondary_foreground)
                            .child(control_label(
                                view.merge_plan
                                    .and_then(|p| p.missing_input)
                                    .unwrap_or("canvas.needsTitle"),
                            )),
                    )
                }),
        )
        .when(view.merge_plan.is_some(), |this| {
            let plan = view.merge_plan.expect("merge plan present");
            this.child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .child(summary_row(
                        control_label("canvas.rows"),
                        SharedString::from(i18n::count_format(Lang::En, f64::from(plan.row_count))),
                        false,
                    ))
                    .child(summary_row(
                        control_label("canvas.sheets"),
                        SharedString::from(i18n::count_format(
                            Lang::En,
                            f64::from(plan.sheets_all),
                        )),
                        false,
                    ))
                    .child(summary_row(
                        control_label("print.pdf"),
                        SharedString::from(format!("{}.pdf", plan.file_base)),
                        false,
                    ))
                    .child(summary_row(
                        control_label("print.dataFile"),
                        SharedString::from(format!("{}.{}", plan.file_base, plan.data_extension)),
                        true,
                    )),
            )
        })
        .when_some(
            view.merge_plan
                .and_then(|p| p.missing_input)
                .filter(|_| view.merge_preview.is_some()),
            |this, key| this.child(div().text_sm().child(control_label(key))),
        )
        .when_some(reprint_sheets, |this, max| {
            let label = i18n::translate(
                Lang::En,
                "print.sheetNumber",
                &[("max", i18n::P::N(max.into()))],
            );
            this.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(div().text_sm().child(label.clone()))
                    .child(
                        div().w(px(88.)).child(
                            Input::new(view.reprint_sheet_input)
                                .small()
                                .aria_label(label),
                        ),
                    )
                    .child(
                        Button::new("wristband-reprint-sheet")
                            .small()
                            .primary()
                            .label(control_label("print.reprintSheet"))
                            .disabled(!ready)
                            .on_click(move |_, _, cx| {
                                reprint_shell
                                    .update(cx, |this, cx| this.run_merge(ScopeDto::Reprint, cx))
                            }),
                    ),
            )
        })
        .when(!view.merge_problems.is_empty(), |this| {
            this.child(div().flex().flex_col().gap(px(2.)).children(
                view.merge_problems.iter().take(3).map(|problem| {
                    div()
                        .text_xs()
                        .text_color(cx.theme().danger)
                        .child(SharedString::from(i18n::translate_message(
                            problem,
                            Lang::En,
                        )))
                }),
            ))
        })
        .when(view.merge_error.is_some(), |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(SharedString::from(
                        view.merge_error.expect("merge error present").to_owned(),
                    )),
            )
        })
        .when(view.merge_result.is_some(), |this| {
            this.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().success)
                    .child(SharedString::from(
                        view.merge_result.expect("merge result present").to_owned(),
                    )),
            )
        })
        .child(
            div().flex().items_center().justify_end().w_full().child(
                Button::new("wristband-merge-run")
                    .when(reprint_sheets.is_none(), |button| button.primary())
                    .when(reprint_sheets.is_some(), |button| button.outline())
                    .small()
                    .h(px(28.))
                    .rounded(px(6.))
                    .when(ready, |this| this.cursor_pointer())
                    .icon(CatalogIcon::Merge)
                    .label(control_label(if view.print_busy {
                        "print.inProgress"
                    } else if reprint_sheets.is_some() {
                        "print.allSheets"
                    } else {
                        "gpui.generate.start"
                    }))
                    .disabled(!ready)
                    .on_click(move |_, _, cx| {
                        merge_shell.update(cx, |this, cx| this.run_merge(ScopeDto::All, cx));
                    }),
            ),
        )
}

fn wristband_data_section(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let border = cx.theme().border;
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let background = cx.theme().background;
    let choose_shell = shell.clone();
    let create_open_shell = shell.clone();
    let drop_shell = shell.clone();
    let import_shell = shell.clone();
    let cancel_shell = shell.clone();
    let header_shell = shell.clone();
    let create_cancel_shell = shell.clone();
    let create_shell = shell.clone();

    let locked = view.detail_data.map(|data| data.locked).unwrap_or(false);
    let has_data = view.detail_data.and_then(|data| data.source).is_some();

    let control = |input: &Entity<InputState>| {
        Input::new(input)
            .small()
            .appearance(false)
            .bordered(false)
            .focus_bordered(false)
    };
    let field = |label: SharedString, input: &Entity<InputState>| {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .child(div().text_xs().text_color(muted).child(label))
            .child(
                div()
                    .w_full()
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .child(control(input)),
            )
    };

    let header_actions = if locked {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_xs()
            .text_color(muted)
            .child(Icon::new(CatalogIcon::Lock).xsmall().text_color(muted))
            .child(control_label("projects.detail.locked"))
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                Button::new("wristband-data-choose")
                    .outline()
                    .small()
                    .h(px(28.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .icon(CatalogIcon::FileUp)
                    .label(control_label("projects.detail.chooseFile"))
                    .on_click(move |_, _, cx| {
                        choose_shell.update(cx, |this, cx| this.choose_data_file(cx));
                    }),
            )
            .when(!has_data && !view.data_create_open, |this| {
                this.child(
                    Button::new("wristband-data-create-open")
                        .primary()
                        .small()
                        .h(px(28.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .icon(CatalogIcon::Plus)
                        .label(control_label("common.create"))
                        .on_click(move |_, _, cx| {
                            create_open_shell.update(cx, |this, cx| this.open_data_create(cx));
                        }),
                )
            })
    };

    let body = if let Some(pending) = view.pending_data {
        let file_name = pending
            .path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&pending.path)
            .to_owned();
        let display_rows: Vec<Vec<String>> = if pending.has_header {
            pending.preview.samples.clone()
        } else {
            std::iter::once(pending.preview.first_row.clone())
                .chain(pending.preview.samples.iter().cloned())
                .collect()
        };
        let long_description = if display_rows.len() > 3 {
            display_rows.len() - 3
        } else {
            0
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(SharedString::from(file_name)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(SharedString::from(format!(
                        "{} · {}",
                        i18n::translate(
                            Lang::En,
                            "projects.detail.rowCount",
                            &[("count", i18n::P::N(f64::from(pending.preview.row_count)))],
                        ),
                        i18n::translate(
                            Lang::En,
                            "projects.detail.columnCount",
                            &[("count", i18n::P::N(pending.preview.columns.len() as f64),)],
                        ),
                    ))),
            )
            .child(
                div()
                    .id("wristband-data-header-toggle")
                    .role(gpui_kit::Role::Button)
                    .aria_label(control_label("projects.detail.hasHeader"))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        header_shell.update(cx, |this, cx| this.toggle_pending_data_header(cx));
                    })
                    .child(table_checkbox(pending.has_header, cx))
                    .child(
                        div()
                            .text_sm()
                            .text_color(fg)
                            .child(control_label("projects.detail.hasHeader")),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(border)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .h(px(36.))
                            .px(px(12.))
                            .gap(px(12.))
                            .bg(cx.theme().secondary)
                            .border_b_1()
                            .border_color(border)
                            .children(pending.preview.columns.iter().map(|column| {
                                table_header_cell(SharedString::from(column.clone()), None, cx)
                            })),
                    )
                    .children(display_rows.iter().take(3).enumerate().map(|(ix, row)| {
                        let last = ix + 1 == display_rows.len().min(3);
                        div()
                            .flex()
                            .items_center()
                            .h(px(32.))
                            .px(px(12.))
                            .gap(px(12.))
                            .when(!last, |this| this.border_b_1().border_color(border))
                            .children(row.iter().map(|cell| {
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .truncate()
                                    .text_sm()
                                    .text_color(fg)
                                    .child(SharedString::from(cell.clone()))
                            }))
                    }))
                    .when(long_description > 0, |this| {
                        this.child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .text_xs()
                                .text_color(muted)
                                .child(SharedString::from(format!(
                                    "+ {}",
                                    i18n::count_format(Lang::En, long_description as f64)
                                ))),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        Button::new("wristband-data-cancel")
                            .outline()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .label(control_label("common.cancel"))
                            .on_click(move |_, _, cx| {
                                cancel_shell.update(cx, |this, cx| this.cancel_pending_data(cx));
                            }),
                    )
                    .child(
                        Button::new("wristband-data-import")
                            .primary()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .label(control_label("projects.detail.import"))
                            .on_click(move |_, _, cx| {
                                import_shell.update(cx, |this, cx| this.confirm_import_data(cx));
                            }),
                    ),
            )
    } else if view.data_create_open {
        let kinds = [
            DataCreateKind::Uid,
            DataCreateKind::Sequential,
            DataCreateKind::Static,
        ];
        let kind_labels = [
            "projects.detail.kindUid",
            "projects.detail.kindSequential",
            "projects.detail.kindStatic",
        ];
        let kind_group_shell = shell.clone();
        let kind_group = div().cursor_pointer().w_full().child(
            ToggleGroup::new("wristband-data-kind-group")
                .outline()
                .single()
                .segmented()
                .small()
                .h(px(28.))
                .cursor_pointer()
                .w_full()
                .children((0..3).map(|ix| {
                    Toggle::new(("wristband-data-kind", ix))
                        .flex_1()
                        .h(px(28.))
                        .cursor_pointer()
                        .when(ix == 0, |this| this.rounded_tl(px(6.)).rounded_bl(px(6.)))
                        .when(ix == 2, |this| this.rounded_tr(px(6.)).rounded_br(px(6.)))
                        .label(control_label(kind_labels[ix]))
                        .checked(view.data_create_kind == kinds[ix])
                }))
                .on_click(move |states, _, cx| {
                    if let Some(ix) = states.iter().position(|state| *state) {
                        let kind = kinds[ix];
                        kind_group_shell.update(cx, |this, cx| {
                            this.set_data_create_kind(kind, cx);
                        });
                    }
                }),
        );
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(field(
                control_label("projects.panel.name"),
                view.data_column_name_input,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .w_full()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(control_label("projects.detail.kindUid")),
                    )
                    .child(kind_group),
            )
            .when(view.data_create_kind == DataCreateKind::Uid, |this| {
                this.child(field(
                    control_label("projects.detail.prefix"),
                    view.data_prefix_input,
                ))
                .child(field(
                    control_label("projects.detail.length"),
                    view.data_length_input,
                ))
            })
            .when(
                view.data_create_kind == DataCreateKind::Sequential,
                |this| {
                    this.child(field(
                        control_label("projects.detail.prefix"),
                        view.data_prefix_input,
                    ))
                    .child(field(
                        control_label("projects.detail.digits"),
                        view.data_digits_input,
                    ))
                    .child(field(
                        control_label("projects.detail.start"),
                        view.data_start_input,
                    ))
                },
            )
            .when(view.data_create_kind == DataCreateKind::Static, |this| {
                this.child(field(
                    control_label("projects.detail.value"),
                    view.data_value_input,
                ))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        Button::new("wristband-data-create-cancel")
                            .outline()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .label(control_label("common.cancel"))
                            .on_click(move |_, _, cx| {
                                create_cancel_shell
                                    .update(cx, |this, cx| this.close_data_create(cx));
                            }),
                    )
                    .child(
                        Button::new("wristband-data-create-confirm")
                            .primary()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .label(control_label("common.create"))
                            .on_click(move |_, _, cx| {
                                create_shell.update(cx, |this, cx| {
                                    this.create_data_from_form(cx);
                                });
                            }),
                    ),
            )
    } else if let Some(data) = view.detail_data.filter(|data| data.source.is_some()) {
        let meta_row = |label: SharedString, value: SharedString, last: bool| {
            div()
                .flex()
                .items_center()
                .gap(px(16.))
                .px(px(0.))
                .py(px(10.))
                .when(!last, |this| this.border_b_1().border_color(border))
                .child(
                    div()
                        .w(px(140.))
                        .flex_shrink_0()
                        .text_sm()
                        .text_color(muted)
                        .child(label),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_sm()
                        .text_color(fg)
                        .child(value),
                )
        };
        let source_label: SharedString = match data.source {
            Some(DataSourceDto::Imported) => data
                .file_name
                .clone()
                .map(SharedString::from)
                .unwrap_or_else(|| control_label("projects.detail.sourceImported")),
            Some(DataSourceDto::Created) => control_label("projects.detail.sourceCreated"),
            None => control_label("projects.detail.noData"),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(meta_row(
                control_label("projects.detail.source"),
                source_label,
                false,
            ))
            .child(meta_row(
                control_label("dashboard.wristbands"),
                SharedString::from(i18n::count_format(Lang::En, f64::from(data.row_count))),
                false,
            ))
            .child(meta_row(
                control_label("projects.detail.columns"),
                SharedString::from(i18n::count_format(Lang::En, data.columns.len() as f64)),
                true,
            ))
            .when(!view.detail_rows.is_empty(), |this| {
                this.child(
                    div()
                        .w_full()
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(border)
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .h(px(36.))
                                .px(px(12.))
                                .gap(px(12.))
                                .bg(cx.theme().secondary)
                                .border_b_1()
                                .border_color(border)
                                .children(data.columns.iter().map(|column| {
                                    table_header_cell(
                                        SharedString::from(column.name.clone()),
                                        None,
                                        cx,
                                    )
                                })),
                        )
                        .children(view.detail_rows.iter().enumerate().map(|(ix, row)| {
                            let last = ix + 1 == view.detail_rows.len();
                            div()
                                .flex()
                                .items_center()
                                .h(px(32.))
                                .px(px(12.))
                                .gap(px(12.))
                                .when(!last, |this| this.border_b_1().border_color(border))
                                .children(row.cells.iter().map(|cell| {
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .truncate()
                                        .text_sm()
                                        .text_color(fg)
                                        .child(SharedString::from(cell.clone()))
                                }))
                        }))
                        .when(data.row_count as usize > view.detail_rows.len(), |this| {
                            this.child(
                                div()
                                    .px(px(12.))
                                    .py(px(8.))
                                    .text_xs()
                                    .text_color(muted)
                                    .child(SharedString::from(i18n::translate(
                                        Lang::En,
                                        "projects.detail.moreRows",
                                        &[(
                                            "count",
                                            i18n::P::N(
                                                (data.row_count as usize - view.detail_rows.len())
                                                    as f64,
                                            ),
                                        )],
                                    ))),
                            )
                        }),
                )
            })
    } else if locked {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .py(px(24.))
            .child(Icon::new(CatalogIcon::Lock).size(px(28.)).text_color(muted))
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(control_label("projects.detail.locked")),
            )
    } else {
        let empty_choose_shell = shell.clone();
        let empty_create_shell = shell.clone();
        div()
            .flex()
            .gap(px(24.))
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(px(8.))
                    .child(
                        div()
                            .size(px(36.))
                            .rounded(cx.theme().radius_lg)
                            .bg(cx.theme().secondary)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(Icon::new(CatalogIcon::FileUp).small().text_color(fg)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(fg)
                            .child(control_label("projects.detail.chooseFile")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(control_label("projects.detail.importDesc")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(control_label("projects.detail.dropData")),
                    )
                    .child(
                        Button::new("wristband-data-choose-empty")
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .icon(CatalogIcon::FileUp)
                            .label(control_label("projects.detail.chooseFile"))
                            .on_click(move |_, _, cx| {
                                empty_choose_shell.update(cx, |this, cx| this.choose_data_file(cx));
                            }),
                    ),
            )
            .child(div().w(px(1.)).flex_shrink_0().bg(border))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(px(8.))
                    .child(
                        div()
                            .size(px(36.))
                            .rounded(cx.theme().radius_lg)
                            .bg(cx.theme().secondary)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(Icon::new(CatalogIcon::Plus).small().text_color(fg)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(fg)
                            .child(control_label("common.create")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(control_label("projects.detail.createDesc")),
                    )
                    .child(
                        Button::new("wristband-data-create-empty")
                            .primary()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .icon(CatalogIcon::Plus)
                            .label(control_label("common.create"))
                            .on_click(move |_, _, cx| {
                                empty_create_shell.update(cx, |this, cx| this.open_data_create(cx));
                            }),
                    ),
            )
    };

    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .w_full()
        .on_drop::<ExternalPaths>(move |paths, _, cx| {
            if let Some(path) = paths.0.first() {
                let path = path.to_string_lossy().into_owned();
                drop_shell.update(cx, |this, cx| this.handle_data_path(path, cx));
            }
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(fg)
                        .child(control_label("projects.detail.data")),
                )
                .child(header_actions),
        )
        .when(view.data_error.is_some(), |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(SharedString::from(
                        view.data_error.expect("data error present").to_owned(),
                    )),
            )
        })
        .child(body)
}

fn wristband_detail_page(
    view: &PageView,
    item: &WristbandDto,
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let border = cx.theme().border;
    let subtitle: SharedString = {
        let mut parts: Vec<&str> = Vec::new();
        if !item.category.trim().is_empty() {
            parts.push(item.category.trim());
        }
        if !item.material.trim().is_empty() {
            parts.push(item.material.trim());
        }
        if parts.is_empty() {
            "-".into()
        } else {
            parts.join(" · ").into()
        }
    };
    let stepper_shell = shell.clone();
    let continue_shell = shell.clone();
    let wizard_back_shell = shell.clone();
    let mut stepper_items: Vec<gpui_kit::AnyElement> = Vec::new();
    for (ix, step) in WizardStep::ALL.iter().enumerate() {
        let step = *step;
        if ix > 0 {
            stepper_items.push(
                div()
                    .flex_1()
                    .h(px(1.))
                    .mx(px(4.))
                    .bg(border)
                    .flex_shrink_0()
                    .into_any_element(),
            );
        }
        let is_current = view.wizard_step == step;
        let is_done = ix < view.wizard_step.index();
        let step_shell = stepper_shell.clone();
        stepper_items.push(
            div()
                .id(("wizard-step", ix))
                .test_support()
                .role(gpui_kit::Role::Button)
                .aria_label(control_label(step.label_key()))
                .flex()
                .items_center()
                .gap(px(8.))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    step_shell.update(cx, |this, cx| this.set_wizard_step(step, cx));
                })
                .child(
                    div()
                        .size(px(28.))
                        .rounded(px(999.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .when(is_current, |this| {
                            this.bg(cx.theme().primary)
                                .text_color(cx.theme().primary_foreground)
                        })
                        .when(is_done, |this| {
                            this.bg(cx.theme().secondary_active).text_color(fg)
                        })
                        .when(!is_current && !is_done, |this| {
                            this.border_1().border_color(border).text_color(muted)
                        })
                        .child(if is_done {
                            Icon::new(CatalogIcon::Check).xsmall().into_any_element()
                        } else {
                            div()
                                .text_sm()
                                .child(SharedString::from(format!("{}", ix + 1)))
                                .into_any_element()
                        }),
                )
                .child(
                    div()
                        .text_sm()
                        .when(is_current, |this| this.font_weight(FontWeight::SEMIBOLD))
                        .text_color(if is_current || is_done { fg } else { muted })
                        .child(control_label(step.label_key())),
                )
                .into_any_element(),
        );
    }
    let stepper = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(24.))
        .py(px(12.))
        .w_full()
        .flex_shrink_0()
        .border_b_1()
        .border_color(border)
        .bg(cx.theme().background)
        .children(stepper_items);

    let step_body = match view.wizard_step {
        WizardStep::Artwork => div()
            .id("wizard-artwork-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .w_full()
            .child(
                div()
                    .p(px(24.))
                    .child(wristband_artwork_step(view, cx, shell)),
            ),
        WizardStep::Data => div()
            .id("wizard-data-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .w_full()
            .child(
                div()
                    .p(px(24.))
                    .child(wristband_data_section(view, cx, shell)),
            ),
        WizardStep::Canvas => div()
            .id("wizard-canvas-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .w_full()
            .child(
                div()
                    .p(px(24.))
                    .child(wristband_canvas_section(view, cx, shell)),
            ),
        WizardStep::Preview => div()
            .id("wizard-preview-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .w_full()
            .child(
                div()
                    .p(px(24.))
                    .child(wristband_merge_step(view, cx, shell)),
            ),
    };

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
                .flex()
                .flex_col()
                .gap(px(16.))
                .px(px(24.))
                .pt(px(24.))
                .pb(px(24.))
                .w_full()
                .flex_shrink_0()
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap(px(16.))
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .text_2xl()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(fg)
                                        .child(SharedString::from(item.name.clone())),
                                )
                                .child(div().text_sm().text_color(muted).child(subtitle)),
                        ),
                ),
        )
        .child(stepper)
        .child(step_body)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(24.))
                .py(px(12.))
                .w_full()
                .flex_shrink_0()
                .border_t_1()
                .border_color(border)
                .bg(cx.theme().background)
                .when(view.wizard_step != WizardStep::Artwork, |this| {
                    this.child(
                        Button::new("wizard-back")
                            .outline()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .icon(CatalogIcon::ArrowLeft)
                            .label(control_label("wizard.back"))
                            .on_click(move |_, _, cx| {
                                wizard_back_shell.update(cx, |this, cx| this.back_wizard(cx));
                            }),
                    )
                })
                .child(div().flex_1())
                .when(view.wizard_step != WizardStep::Preview, |this| {
                    this.child(
                        Button::new("wizard-continue")
                            .primary()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .label(control_label("wizard.continue"))
                            .icon(CatalogIcon::ArrowRight)
                            .on_click(move |_, _, cx| {
                                continue_shell.update(cx, |this, cx| {
                                    this.continue_wizard(cx);
                                });
                            }),
                    )
                }),
        )
}

fn page_placeholder(
    icon: CatalogIcon,
    title: SharedString,
    description: SharedString,
    _cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id("page-placeholder")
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
                    .media(
                        EmptyMedia::new()
                            .with_variant(EmptyMediaVariant::Icon)
                            .child(Icon::new(icon).size(px(28.))),
                    )
                    .title(EmptyTitle::new().child(title))
                    .description(EmptyDescription::new().child(description)),
            ),
        )
}

struct PageView<'a> {
    page_focus: Option<&'a PageFocus>,
    project_transfer: &'a ProjectTransfer,
    section: SidebarSection,
    mode: WorkspaceMode,
    dashboard: Option<&'a DashboardOverview>,
    projects: &'a [ProjectDto],
    range: ChartRange,
    wristbands: &'a [WristbandDto],
    table_page: usize,
    table_selected: &'a HashSet<String>,
    table_confirm_delete: bool,
    table_action_menu: Option<&'a str>,
    table_columns_open: bool,
    show_organizer: bool,
    show_material: bool,
    show_quantity: bool,
    show_status: bool,
    open_project: Option<&'a ProjectDto>,
    open_wristband: Option<&'a WristbandDto>,
    detail_page: usize,
    detail_selected: &'a HashSet<String>,
    detail_confirm_delete: bool,
    detail_action_menu: Option<&'a str>,
    detail_columns_open: bool,
    detail_show_description: bool,
    detail_show_category: bool,
    detail_show_material: bool,
    detail_show_quantity: bool,
    detail_show_status: bool,
    detail_artwork: Option<&'a ArtworkDto>,
    detail_data: Option<&'a DataDto>,
    detail_rows: &'a [RowDto],
    pending_artwork: Option<&'a PendingArtwork>,
    pending_fit: ArtworkFitDto,
    pending_data: Option<&'a PendingDataImport>,
    artwork_error: Option<&'static str>,
    data_error: Option<&'a str>,
    data_create_open: bool,
    data_create_kind: DataCreateKind,
    data_column_name_input: &'a Entity<InputState>,
    data_prefix_input: &'a Entity<InputState>,
    data_length_input: &'a Entity<InputState>,
    data_digits_input: &'a Entity<InputState>,
    data_start_input: &'a Entity<InputState>,
    data_value_input: &'a Entity<InputState>,
    canvas_elements: &'a [ElementDto],
    canvas_selected: Option<usize>,
    canvas_preview: Option<&'a Arc<Image>>,
    canvas_problems: &'a [MessageDto],
    canvas_error: Option<&'a str>,
    canvas_locked: bool,
    canvas_dirty: bool,
    canvas_add_open: bool,
    canvas_bounds: &'a Rc<RefCell<Option<Bounds<Pixels>>>>,
    canvas_x_input: &'a Entity<InputState>,
    canvas_y_input: &'a Entity<InputState>,
    canvas_w_input: &'a Entity<InputState>,
    canvas_zoom: f64,
    canvas_pan: (f64, f64),
    canvas_tool: CanvasTool,
    canvas_context: Option<CanvasContext>,
    canvas_panning: bool,
    canvas_viewport_bounds: &'a Rc<RefCell<Option<Bounds<Pixels>>>>,
    canvas_editor_bounds: &'a Rc<RefCell<Option<Bounds<Pixels>>>>,
    wizard_step: WizardStep,
    merge_preview: Option<&'a Arc<Image>>,
    merge_problems: &'a [MessageDto],
    print_busy: bool,
    reprint_sheet_input: &'a Entity<InputState>,
    merge_plan: Option<&'a GeneratePlanDto>,
    merge_error: Option<&'a str>,
    merge_result: Option<&'a str>,
}

fn workspace_page(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let (placeholder_icon, placeholder_title, placeholder_description) =
        if view.mode == WorkspaceMode::Studio {
            (
                view.section.icon(),
                control_label(view.section.title_key()),
                control_label(view.section.description_key()),
            )
        } else {
            (
                view.mode.icon(),
                control_label(view.mode.label_key()),
                control_label("gpui.shell.rebuilding"),
            )
        };
    let show_projects =
        view.mode == WorkspaceMode::Studio && view.section == SidebarSection::Projects;
    let show_detail = view.mode == WorkspaceMode::Studio && view.open_project.is_some();
    let show_wristband_detail = view.mode == WorkspaceMode::Studio && view.open_wristband.is_some();
    let show_project_detail = show_detail && !show_wristband_detail;

    div()
        .id("app-page")
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .bg(cx.theme().background)
        .when(show_wristband_detail, |this| {
            let item = view
                .open_wristband
                .expect("wristband detail implies a wristband");
            this.child(fade_in(
                wristband_detail_page(view, item, cx, shell),
                format!("wristband-page-fade-{}", item.id),
            ))
        })
        .when(show_project_detail, |this| {
            let project = view.open_project.expect("detail implies a project");
            this.child(fade_in(
                project_detail_page(view, project, cx, shell),
                format!("project-page-fade-{}", project.id),
            ))
        })
        .when(show_projects && !show_detail, |this| {
            this.child(fade_in(
                projects_page(view, cx, shell),
                "projects-page-fade",
            ))
        })
        .when(!show_projects && !show_detail, |this| {
            this.child(fade_in(
                page_placeholder(
                    placeholder_icon,
                    placeholder_title,
                    placeholder_description,
                    cx,
                ),
                format!(
                    "page-fade-{}-{}",
                    view.mode.label_key(),
                    view.section.title_key()
                ),
            ))
        })
}

fn panel_mode_empty(mode: WorkspaceMode, _cx: &App) -> impl IntoElement {
    let body_key = match mode {
        WorkspaceMode::Team => "panel.team.empty",
        WorkspaceMode::Console => "panel.console.empty",
        WorkspaceMode::Studio => "panel.studio.empty",
    };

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
                    .title(EmptyTitle::new().child(control_label(mode.label_key())))
                    .description(EmptyDescription::new().child(control_label(body_key))),
            ),
        )
}

#[allow(clippy::too_many_arguments)]
fn new_project_form(
    name_input: &Entity<InputState>,
    description_input: &Entity<TextareaState>,
    organizer_input: &Entity<InputState>,
    organizers: &[String],
    organizer_open: bool,
    error: Option<&str>,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let fg = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    let border = cx.theme().border;
    let background = cx.theme().background;
    let hover = cx.theme().secondary_hover;
    let cancel_shell = shell.clone();
    let create_shell = shell.clone();
    let organizer_shell = shell.clone();
    let chevron_shell = shell.clone();

    // Every field shares the same 28px bordered control as the toolbar
    // buttons and the table search box; the organizer field adds a
    // combobox dropdown of existing organizers around the same box.
    let control = |input: &Entity<InputState>| {
        Input::new(input)
            .small()
            .appearance(false)
            .bordered(false)
            .focus_bordered(false)
    };
    let field = |label: SharedString, input: &Entity<InputState>| {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .child(div().text_xs().text_color(muted).child(label))
            .child(
                div()
                    .w_full()
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .child(control(input)),
            )
    };

    let query = organizer_input.read(cx).value().trim().to_lowercase();
    let matches: Vec<String> = organizers
        .iter()
        .filter(|name| query.is_empty() || name.to_lowercase().contains(&query))
        .cloned()
        .collect();
    let organizer_panel = div()
        .id("organizer-menu")
        .occlude()
        .absolute()
        .top(px(34.))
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
                .rounded(px(6.))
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
        .gap(px(6.))
        .w_full()
        .child(
            div()
                .text_xs()
                .text_color(muted)
                .child(control_label("projects.panel.description")),
        )
        .child(
            div()
                .w_full()
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .bg(background)
                .child(
                    Textarea::new(description_input)
                        .small()
                        .appearance(false)
                        .bordered(false)
                        .h(px(76.)),
                ),
        );
    let organizer_field = div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .w_full()
        .child(
            div()
                .text_xs()
                .text_color(muted)
                .child(control_label("projects.panel.organizer")),
        )
        .child(
            div()
                .relative()
                .w_full()
                .child(
                    div()
                        .id("project-organizer-field")
                        .w_full()
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .border_1()
                        .border_color(border)
                        .bg(background)
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            cx.stop_propagation();
                            organizer_shell.update(cx, |this, cx| this.open_organizer_menu(cx));
                        })
                        .child(div().flex_1().child(control(organizer_input)))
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
                .when(organizer_open && !matches.is_empty(), |this| {
                    this.child(
                        deferred(fade_in(organizer_panel, "organizer-menu-fade")).with_priority(2),
                    )
                }),
        );

    div()
        .id("new-project-form")
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(20.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(fg)
                        .child(control_label("projects.panel.newTitle")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(control_label("projects.panel.newDescription")),
                ),
        )
        .child(field(control_label("projects.panel.name"), name_input))
        .child(description_field)
        .child(organizer_field)
        .when_some(error, |this, message| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(SharedString::from(message.to_owned())),
            )
        })
        .child(div().flex_1())
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.))
                .w_full()
                .child(
                    Button::new("project-form-cancel")
                        .outline()
                        .small()
                        .h(px(28.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .px(px(12.))
                        .label(control_label("common.cancel"))
                        .on_click(move |_, _, cx| {
                            cancel_shell.update(cx, |this, cx| this.cancel_new_project(cx));
                        }),
                )
                .child(
                    Button::new("project-form-create")
                        .primary()
                        .small()
                        .h(px(28.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .px(px(12.))
                        .label(control_label("common.create"))
                        .on_click(move |_, window, cx| {
                            create_shell
                                .update(cx, |this, cx| this.create_project_from_form(window, cx));
                        }),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn new_wristband_form(
    name_input: &Entity<InputState>,
    description_input: &Entity<TextareaState>,
    category_input: &Entity<InputState>,
    material_input: &Entity<InputState>,
    quantity_input: &Entity<InputState>,
    materials: &[String],
    material_open: bool,
    error: Option<&'static str>,
    project_name: &str,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let fg = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    let border = cx.theme().border;
    let background = cx.theme().background;
    let hover = cx.theme().secondary_hover;
    let cancel_shell = shell.clone();
    let create_shell = shell.clone();
    let material_shell = shell.clone();
    let material_chevron_shell = shell.clone();

    let control = |input: &Entity<InputState>| {
        Input::new(input)
            .small()
            .appearance(false)
            .bordered(false)
            .focus_bordered(false)
    };
    let field = |label: SharedString, input: &Entity<InputState>| {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .child(div().text_xs().text_color(muted).child(label))
            .child(
                div()
                    .w_full()
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .child(control(input)),
            )
    };
    let description_field = div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .w_full()
        .child(
            div()
                .text_xs()
                .text_color(muted)
                .child(control_label("projects.panel.description")),
        )
        .child(
            div()
                .w_full()
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .bg(background)
                .child(
                    Textarea::new(description_input)
                        .small()
                        .appearance(false)
                        .bordered(false)
                        .h(px(76.)),
                ),
        );
    let material_query = material_input.read(cx).value().trim().to_lowercase();
    let material_matches: Vec<String> = materials
        .iter()
        .filter(|name| material_query.is_empty() || name.to_lowercase().contains(&material_query))
        .cloned()
        .collect();
    let material_panel = div()
        .id("material-menu")
        .occlude()
        .absolute()
        .top(px(34.))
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
                .rounded(px(6.))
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
    let material_field = div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .w_full()
        .child(
            div()
                .text_xs()
                .text_color(muted)
                .child(control_label("projects.table.material")),
        )
        .child(
            div()
                .relative()
                .w_full()
                .child(
                    div()
                        .id("wristband-material-field")
                        .w_full()
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .border_1()
                        .border_color(border)
                        .bg(background)
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            cx.stop_propagation();
                            material_shell.update(cx, |this, cx| this.open_material_menu(cx));
                        })
                        .child(div().flex_1().child(control(material_input)))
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
                .when(material_open && !material_matches.is_empty(), |this| {
                    this.child(
                        deferred(fade_in(material_panel, "material-menu-fade")).with_priority(2),
                    )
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
                .gap(px(16.))
                .p(px(20.))
                .w_full()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(fg)
                                .child(control_label("projects.detail.newWristband")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(SharedString::from(project_name.to_owned())),
                        ),
                )
                .child(field(control_label("projects.panel.name"), name_input))
                .child(description_field)
                .child(field(control_label("error.label.category"), category_input))
                .child(material_field)
                .child(field(
                    control_label("projects.table.quantity"),
                    quantity_input,
                ))
                .when(error.is_some(), |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().danger)
                            .child(control_label(error.expect("error present"))),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            Button::new("wristband-form-cancel")
                                .outline()
                                .small()
                                .h(px(28.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .px(px(12.))
                                .label(control_label("common.cancel"))
                                .on_click(move |_, _, cx| {
                                    cancel_shell
                                        .update(cx, |this, cx| this.cancel_wristband_form(cx));
                                }),
                        )
                        .child(
                            Button::new("wristband-form-create")
                                .primary()
                                .small()
                                .h(px(28.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .px(px(12.))
                                .label(control_label("common.create"))
                                .on_click(move |_, window, cx| {
                                    create_shell.update(cx, |this, cx| {
                                        this.create_wristband_from_form(window, cx);
                                    });
                                }),
                        ),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn workspace_panel(
    mode: WorkspaceMode,
    show_form: bool,
    name_input: &Entity<InputState>,
    description_input: &Entity<TextareaState>,
    organizer_input: &Entity<InputState>,
    organizers: &[String],
    organizer_open: bool,
    error: Option<&str>,
    show_wristband_form: bool,
    wristband_name_input: &Entity<InputState>,
    wristband_description_input: &Entity<TextareaState>,
    wristband_category_input: &Entity<InputState>,
    wristband_material_input: &Entity<InputState>,
    wristband_quantity_input: &Entity<InputState>,
    materials: &[String],
    material_open: bool,
    wristband_error: Option<&'static str>,
    wristband_project_name: &str,
    width: f32,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let handle_shell = shell.clone();

    div()
        .id("app-panel")
        .relative()
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(cx.theme().background)
        .border_l_1()
        .border_color(cx.theme().border)
        .when(show_form, |this| {
            this.child(new_project_form(
                name_input,
                description_input,
                organizer_input,
                organizers,
                organizer_open,
                error,
                cx,
                shell,
            ))
        })
        .when(show_wristband_form, |this| {
            this.child(new_wristband_form(
                wristband_name_input,
                wristband_description_input,
                wristband_category_input,
                wristband_material_input,
                wristband_quantity_input,
                materials,
                material_open,
                wristband_error,
                wristband_project_name,
                cx,
                shell,
            ))
        })
        .when(!show_form && !show_wristband_form, |this| {
            this.child(panel_mode_empty(mode, cx))
        })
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
        .occlude()
        .flex()
        .justify_center()
        .items_center()
        .w(CONTROL_WIDTH)
        .h(TITLE_BAR_H)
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
        .child(icon.small().cursor_pointer())
}

fn title_bar_separator(_cx: &App) -> impl IntoElement {
    Separator::vertical().h(px(16.)).mx(px(8.))
}

/// One Explorer-style navigation arrow: a borderless 32px ghost
/// button (no hover background, tooltip) that renders dimmed and
/// inert while disabled.
#[allow(clippy::too_many_arguments)]
fn nav_button(
    id: &'static str,
    icon: CatalogIcon,
    enabled: bool,
    tooltip: SharedString,
    cx: &App,
    overlay: &Entity<TooltipOverlay>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> gpui_kit::AnyElement {
    let fg = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    let bounds: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::new(RefCell::new(None));
    let prepaint_bounds = bounds.clone();
    let hover_bounds = bounds.clone();
    let overlay = overlay.clone();
    let icon_element = if enabled {
        Icon::new(icon).small().cursor_pointer()
    } else {
        Icon::new(icon).small()
    };
    div()
        .id(id)
        .role(gpui_kit::Role::Button)
        .aria_label(tooltip.clone())
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .w(px(32.))
        .h(px(32.))
        .rounded(px(6.))
        .flex_shrink_0()
        .text_color(if enabled { fg } else { muted })
        .when(enabled, |this| {
            this.cursor_pointer().on_click(move |_, window, cx| {
                cx.stop_propagation();
                on_click(window, cx);
            })
        })
        .when(enabled, |this| {
            this.on_prepaint(move |bounds, _, _| {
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
        })
        .child(icon_element)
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
    mode: WorkspaceMode,
    section: SidebarSection,
    project: Option<(String, String)>,
    wristband: Option<(String, String)>,
    search_input: Entity<InputState>,
    search_open: bool,
    search_hits: Vec<NavSearchHit>,
}

/// Navigation bar under the title bar, after the reference shell:
/// Back/Forward arrows, a breadcrumb address area (ancestor
/// segments navigate), and a global search box on the right
/// whose dropdown jumps to matching projects/wristbands.
fn nav_bar(
    data: NavBarData,
    cx: &App,
    shell: &Entity<Shell>,
    overlay: &Entity<TooltipOverlay>,
) -> impl IntoElement {
    let fg = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    let border = cx.theme().border;
    let hover_bg = cx.theme().secondary_hover;
    let back_shell = shell.clone();
    let forward_shell = shell.clone();

    // Breadcrumb segments: (label, click target); `None` is the
    // current page, rendered inert.
    let list_location = NavLocation {
        section: SidebarSection::Projects,
        mode: WorkspaceMode::Studio,
        project: None,
        wristband: None,
        wizard_step: WizardStep::Artwork,
    };
    let mut crumbs: Vec<(SharedString, Option<NavLocation>)> = Vec::new();
    if data.mode != WorkspaceMode::Studio {
        crumbs.push((control_label(data.mode.label_key()), None));
    } else {
        crumbs.push((
            control_label(WorkspaceMode::Studio.label_key()),
            Some(list_location.clone()),
        ));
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
                                    mode: WorkspaceMode::Studio,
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
    for (ix, (label, target)) in crumbs.iter().enumerate() {
        if ix > 0 {
            crumb_items.push(
                Icon::new(CatalogIcon::ChevronRight)
                    .xsmall()
                    .text_color(muted)
                    .flex_shrink_0()
                    .into_any_element(),
            );
        }
        let segment_label = label.clone();
        let segment = div()
            .id(("nav-crumb", ix))
            .role(gpui_kit::Role::Button)
            .when(ix == 0, |this| this.aria_label(control_label("nav.home")))
            .flex()
            .items_center()
            .gap(px(6.))
            .h_full()
            .px(px(8.))
            .rounded(px(4.))
            .flex_shrink_0()
            .min_w(px(0.))
            .text_sm()
            .text_color(fg)
            .when(ix == 0, |this| {
                this.child(Icon::new(CatalogIcon::House).small().text_color(muted))
            })
            .when(ix != 0, |this| {
                this.child(div().min_w(px(0.)).truncate().child(segment_label))
            });
        let segment = match target {
            None => segment.into_any_element(),
            Some(location) => {
                let location = location.clone();
                let crumb_shell = shell.clone();
                segment
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        crumb_shell.update(cx, |this, cx| this.navigate_to(location.clone(), cx));
                    })
                    .into_any_element()
            }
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
                .rounded(px(6.))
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
        .gap(px(8.))
        .h(NAV_BAR_H)
        .px(px(8.))
        .w_full()
        .flex_shrink_0()
        .border_b_1()
        .border_color(border)
        .bg(cx.theme().background)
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
                    cx,
                    overlay,
                    move |_, cx| {
                        back_shell.update(cx, |this, cx| this.go_back_nav(cx));
                    },
                ))
                .child(nav_button(
                    "nav-forward",
                    CatalogIcon::ArrowRight,
                    data.can_forward,
                    control_label("nav.forward"),
                    cx,
                    overlay,
                    move |_, cx| {
                        forward_shell.update(cx, |this, cx| this.go_forward_nav(cx));
                    },
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .h(px(32.))
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .bg(cx.theme().secondary)
                .children(crumb_items),
        )
        .child(
            div()
                .relative()
                .w(px(300.))
                .flex_shrink_0()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("nav-search")
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .px(px(8.))
                        .w_full()
                        .h(px(32.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(border)
                        .bg(cx.theme().secondary)
                        .child(
                            Icon::new(CatalogIcon::Search)
                                .small()
                                .text_color(muted)
                                .flex_shrink_0(),
                        )
                        .child(
                            div().flex_1().min_w(px(0.)).child(
                                Input::new(&data.search_input)
                                    .small()
                                    .appearance(false)
                                    .bordered(false)
                                    .focus_bordered(false),
                            ),
                        ),
                )
                .when(data.search_open, |this| {
                    this.child(
                        deferred(
                            div()
                                .id("nav-search-results")
                                .occlude()
                                .absolute()
                                .top(px(36.))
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

#[allow(clippy::too_many_arguments)]
fn title_bar_actions(
    window: &Window,
    cx: &App,
    overlay: &Entity<TooltipOverlay>,
    update_available: bool,
    theme: ThemeChoice,
    shell: &Entity<Shell>,
    avatar_open: bool,
    notifications_open: bool,
    sidebar_open: bool,
    panel_open: bool,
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
        .h_full()
        .flex_shrink_0()
        .when(update_available, |this| {
            this.child(icon_button(
                cx,
                overlay,
                "window-update",
                Icon::new(CatalogIcon::Download),
                control_label("window.update"),
                false,
                corner,
                None,
                |_, _| {},
            ))
        })
        .child(notifications_menu(notifications_open, cx, overlay, shell))
        .child(avatar_menu(avatar_open, cx, overlay, shell, theme))
        .child({
            let sidebar_shell = shell.clone();
            icon_button(
                cx,
                overlay,
                "window-sidebar-toggle",
                Icon::new(if sidebar_open {
                    CatalogIcon::PanelLeftClose
                } else {
                    CatalogIcon::PanelLeftOpen
                }),
                control_label(if sidebar_open {
                    "sidebar.hide"
                } else {
                    "sidebar.show"
                }),
                false,
                corner,
                None,
                move |_, cx| sidebar_shell.update(cx, |this, cx| this.toggle_sidebar(cx)),
            )
        })
        .child({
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
    service: Service,
    tooltip: Entity<TooltipOverlay>,
    update_available: bool,
    version: SharedString,
    status_context: SharedString,
    settings_path: PathBuf,
    theme: ThemeChoice,
    avatar_menu_open: bool,
    notifications_open: bool,
    sidebar_open: bool,
    panel_open: bool,
    section: SidebarSection,
    mode: WorkspaceMode,
    mode_menu_open: bool,
    dashboard: Option<DashboardOverview>,
    chart_range: ChartRange,
    projects: Vec<ProjectDto>,
    wristbands: Vec<WristbandDto>,
    table_page: usize,
    table_selected: HashSet<String>,
    table_confirm_delete: bool,
    table_action_menu: Option<String>,
    open_project: Option<String>,
    open_wristband: Option<String>,
    detail_artwork: Option<ArtworkDto>,
    detail_data: Option<DataDto>,
    detail_rows: Vec<RowDto>,
    pending_artwork: Option<PendingArtwork>,
    pending_fit: ArtworkFitDto,
    pending_data: Option<PendingDataImport>,
    artwork_error: Option<&'static str>,
    data_error: Option<String>,
    data_create_open: bool,
    data_create_kind: DataCreateKind,
    data_column_name_input: Entity<InputState>,
    data_prefix_input: Entity<InputState>,
    data_length_input: Entity<InputState>,
    data_digits_input: Entity<InputState>,
    data_start_input: Entity<InputState>,
    data_value_input: Entity<InputState>,
    canvas_elements: Vec<ElementDto>,
    canvas_saved: Vec<ElementDto>,
    canvas_selected: Option<usize>,
    canvas_preview: Option<Arc<Image>>,
    canvas_problems: Vec<MessageDto>,
    canvas_error: Option<String>,
    canvas_add_open: bool,
    canvas_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    canvas_drag: Option<CanvasDrag>,
    canvas_x_input: Entity<InputState>,
    canvas_y_input: Entity<InputState>,
    canvas_w_input: Entity<InputState>,
    _canvas_x_observe: Subscription,
    _canvas_y_observe: Subscription,
    _canvas_w_observe: Subscription,
    _canvas_x_subscribe: Subscription,
    _canvas_y_subscribe: Subscription,
    _canvas_w_subscribe: Subscription,
    canvas_zoom: f64,
    canvas_pan_x: f64,
    canvas_pan_y: f64,
    canvas_tool: CanvasTool,
    canvas_context: Option<CanvasContext>,
    canvas_pan_drag: Option<(Point<Pixels>, f64, f64)>,
    canvas_viewport_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    canvas_editor_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    wizard_step: WizardStep,
    merge_preview: Option<Arc<Image>>,
    merge_problems: Vec<MessageDto>,
    page_focus: Option<PageFocus>,
    project_transfer: ProjectTransfer,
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
    detail_page: usize,
    detail_selected: HashSet<String>,
    detail_confirm_delete: bool,
    detail_action_menu: Option<String>,
    detail_columns_open: bool,
    detail_show_description: bool,
    detail_show_category: bool,
    detail_show_material: bool,
    detail_show_quantity: bool,
    detail_show_status: bool,
    wristband_name_input: Entity<InputState>,
    wristband_description_input: Entity<TextareaState>,
    wristband_category_input: Entity<InputState>,
    wristband_material_input: Entity<InputState>,
    wristband_quantity_input: Entity<InputState>,
    material_open: bool,
    _material_observe: Subscription,
    wristband_error: Option<&'static str>,
    show_wristband_form: bool,
    table_columns_open: bool,
    show_organizer: bool,
    show_material: bool,
    show_quantity: bool,
    show_status: bool,
    project_name_input: Entity<InputState>,
    project_description_input: Entity<TextareaState>,
    project_organizer_input: Entity<InputState>,
    organizer_open: bool,
    _organizer_observe: Subscription,
    show_new_project_form: bool,
    new_project_error: Option<String>,
    panel_width: f32,
    sidebar_epoch: u64,
    panel_epoch: u64,
    sidebar_anim_from: f32,
    panel_anim_from: f32,
    peek_sidebar: bool,
    peek_panel: bool,
    peek_since: Option<(PeekSide, Instant)>,
    peek_pointer: (f32, f32),
    peek_viewport: (f32, f32),
    peek_generation: u64,
    show_splash: bool,
    startup_started: Instant,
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
        theme: ThemeChoice,
    ) -> Self {
        let appearance = cx.observe_window_appearance(window, |this, window, cx| {
            if this.theme == ThemeChoice::System {
                crate::theme::set_dark(cx, this.theme.is_dark(window.appearance()));
                cx.notify();
            }
        });
        let project_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("projects.panel.namePlaceholder"))
        });
        let project_description_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(control_label("projects.panel.descriptionPlaceholder"))
        });
        let project_organizer_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(control_label("projects.panel.organizerPlaceholder"))
        });
        let nav_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("nav.searchPlaceholder"))
        });
        let wristband_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("projects.panel.namePlaceholder"))
        });
        let wristband_description_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(control_label("projects.panel.descriptionPlaceholder"))
        });
        let wristband_category_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("error.label.category"))
        });
        let wristband_material_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("projects.table.material"))
        });
        let wristband_quantity_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("projects.table.quantity"))
        });
        let data_column_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("projects.panel.namePlaceholder"))
        });
        let data_prefix_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("projects.detail.prefix"))
        });
        let data_length_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("projects.detail.length"))
        });
        let data_digits_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("projects.detail.digits"))
        });
        let data_start_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("projects.detail.start"))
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
        let mut this = Self {
            service,
            tooltip: cx.new(|_| TooltipOverlay::new()),
            update_available: false,
            version: format!("v{}", env!("CARGO_PKG_VERSION")).into(),
            status_context: control_label(WorkspaceMode::default().label_key()),
            settings_path,
            theme,
            avatar_menu_open: false,
            notifications_open: false,
            sidebar_open: true,
            panel_open: false,
            section: SidebarSection::Projects,
            mode: WorkspaceMode::default(),
            mode_menu_open: false,
            dashboard: None,
            chart_range: ChartRange::default(),
            projects: Vec::new(),
            wristbands: Vec::new(),
            table_page: 0,
            table_selected: HashSet::new(),
            table_confirm_delete: false,
            table_action_menu: None,
            open_project: None,
            open_wristband: None,
            detail_artwork: None,
            detail_data: None,
            detail_rows: Vec::new(),
            pending_artwork: None,
            pending_fit: ArtworkFitDto::Fit,
            pending_data: None,
            artwork_error: None,
            data_error: None,
            data_create_open: false,
            data_create_kind: DataCreateKind::Uid,
            data_column_name_input,
            data_prefix_input,
            data_length_input,
            data_digits_input,
            data_start_input,
            data_value_input,
            canvas_elements: Vec::new(),
            canvas_saved: Vec::new(),
            canvas_selected: None,
            canvas_preview: None,
            canvas_problems: Vec::new(),
            canvas_error: None,
            canvas_add_open: false,
            canvas_bounds: Rc::new(RefCell::new(None)),
            canvas_drag: None,
            canvas_x_input,
            canvas_y_input,
            canvas_w_input,
            _canvas_x_observe: Subscription::new(|| {}),
            _canvas_y_observe: Subscription::new(|| {}),
            _canvas_w_observe: Subscription::new(|| {}),
            _canvas_x_subscribe: Subscription::new(|| {}),
            _canvas_y_subscribe: Subscription::new(|| {}),
            _canvas_w_subscribe: Subscription::new(|| {}),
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
            merge_problems: Vec::new(),
            merge_plan: None,
            merge_error: None,
            page_focus: None,
            project_transfer: ProjectTransfer::Idle,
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
            detail_page: 0,
            detail_selected: HashSet::new(),
            detail_confirm_delete: false,
            detail_action_menu: None,
            detail_columns_open: false,
            detail_show_description: true,
            detail_show_category: true,
            detail_show_material: true,
            detail_show_quantity: true,
            detail_show_status: true,
            wristband_name_input,
            wristband_description_input,
            wristband_category_input,
            wristband_material_input,
            wristband_quantity_input,
            material_open: false,
            _material_observe: Subscription::new(|| {}),
            wristband_error: None,
            show_wristband_form: false,
            table_columns_open: false,
            show_organizer: true,
            show_material: true,
            show_quantity: true,
            show_status: true,
            project_name_input,
            project_description_input,
            project_organizer_input,
            organizer_open: false,
            _organizer_observe: Subscription::new(|| {}),
            show_new_project_form: false,
            new_project_error: None,
            panel_width: PANEL_MAX_WIDTH,
            sidebar_epoch: 0,
            panel_epoch: 0,
            sidebar_anim_from: 256.,
            panel_anim_from: 0.,
            peek_sidebar: false,
            peek_panel: false,
            peek_since: None,
            peek_pointer: (0., 0.),
            peek_viewport: (0., 0.),
            peek_generation: 0,
            show_splash: !cfg!(test),
            startup_started: Instant::now(),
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
        this.refresh_overview();
        this.start_splash(cx);
        this
    }

    /// Drives the startup splash frames until its duration elapses.
    fn start_splash(&self, cx: &mut Context<Self>) {
        if !self.show_splash {
            return;
        }
        play_startup_sound();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let done = this
                    .update(cx, |this, cx| {
                        let done = this.startup_started.elapsed() >= SPLASH_DURATION;
                        if done {
                            this.show_splash = false;
                        }
                        cx.notify();
                        done
                    })
                    .unwrap_or(true);
                if done {
                    break;
                }
            }
        })
        .detach();
    }

    fn set_theme(&mut self, choice: ThemeChoice, window: &mut Window, cx: &mut Context<Self>) {
        if self.theme == choice {
            return;
        }
        self.theme = choice;
        crate::theme::set_dark(cx, choice.is_dark(window.appearance()));
        Settings {
            theme: choice,
            lang: Lang::En,
        }
        .save(&self.settings_path);
        cx.notify();
    }

    fn toggle_avatar_menu(&mut self, cx: &mut Context<Self>) {
        self.avatar_menu_open = !self.avatar_menu_open;
        if self.avatar_menu_open {
            self.notifications_open = false;
            self.mode_menu_open = false;
            self.table_action_menu = None;
            self.table_columns_open = false;
            self.detail_action_menu = None;
            self.detail_columns_open = false;
            self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        }
        cx.notify();
    }

    fn toggle_notifications(&mut self, cx: &mut Context<Self>) {
        self.notifications_open = !self.notifications_open;
        if self.notifications_open {
            self.avatar_menu_open = false;
            self.mode_menu_open = false;
            self.table_action_menu = None;
            self.table_columns_open = false;
            self.detail_action_menu = None;
            self.detail_columns_open = false;
            self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        }
        cx.notify();
    }

    fn dismiss_menus(&mut self, cx: &mut Context<Self>) {
        self.avatar_menu_open = false;
        self.notifications_open = false;
        self.mode_menu_open = false;
        self.table_action_menu = None;
        self.table_columns_open = false;
        self.detail_action_menu = None;
        self.detail_columns_open = false;
        self.material_open = false;
        self.organizer_open = false;
        self.nav_search_open = false;
        self.canvas_add_open = false;
        self.canvas_context = None;
        cx.notify();
    }

    fn toggle_table_columns(&mut self, cx: &mut Context<Self>) {
        self.table_columns_open = !self.table_columns_open;
        if self.table_columns_open {
            self.avatar_menu_open = false;
            self.notifications_open = false;
            self.mode_menu_open = false;
            self.table_action_menu = None;
            self.detail_action_menu = None;
            self.detail_columns_open = false;
            self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        }
        cx.notify();
    }

    fn toggle_table_column(&mut self, column: TableColumn, cx: &mut Context<Self>) {
        match column {
            TableColumn::Organizer => self.show_organizer = !self.show_organizer,
            TableColumn::Material => self.show_material = !self.show_material,
            TableColumn::Quantity => self.show_quantity = !self.show_quantity,
            TableColumn::Status => self.show_status = !self.show_status,
        }
        cx.notify();
    }

    fn toggle_mode_menu(&mut self, cx: &mut Context<Self>) {
        self.mode_menu_open = !self.mode_menu_open;
        if self.mode_menu_open {
            self.avatar_menu_open = false;
            self.notifications_open = false;
            self.table_action_menu = None;
            self.table_columns_open = false;
            self.detail_action_menu = None;
            self.detail_columns_open = false;
            self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        }
        cx.notify();
    }

    fn set_mode(&mut self, mode: WorkspaceMode, cx: &mut Context<Self>) {
        if self.mode == mode && !self.mode_menu_open {
            return;
        }
        let before = self.nav_location();
        self.mode = mode;
        self.mode_menu_open = false;
        self.open_project = None;
        self.open_wristband = None;
        self.clear_wristband_detail();
        self.clear_wristband_form();
        self.show_new_project_form = false;
        self.new_project_error = None;
        if mode == WorkspaceMode::Studio && self.section == SidebarSection::Projects {
            self.refresh_overview();
        }
        self.status_context = if mode == WorkspaceMode::Studio {
            control_label(self.section.title_key())
        } else {
            control_label(mode.label_key())
        };
        self.commit_nav_history(before);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn refresh_overview(&mut self) {
        self.dashboard = self.service.dashboard().ok();
        self.projects = self.service.list_projects().unwrap_or_default();
        self.wristbands = self.service.all_wristbands().unwrap_or_default();
        self.table_page = 0;
        self.table_selected.clear();
        self.table_confirm_delete = false;
        self.table_action_menu = None;
    }

    fn set_dashboard_range(&mut self, range: ChartRange, cx: &mut Context<Self>) {
        if self.chart_range == range {
            return;
        }
        self.chart_range = range;
        self.table_page = 0;
        self.table_selected.clear();
        self.table_action_menu = None;
        cx.notify();
    }

    fn delete_selected(&mut self, cx: &mut Context<Self>) {
        self.table_action_menu = None;
        if !self.table_confirm_delete {
            self.table_confirm_delete = true;
            cx.notify();
            return;
        }
        let ids: Vec<String> = self.table_selected.iter().cloned().collect();
        let open_deleted = self
            .open_project
            .as_ref()
            .is_some_and(|open| ids.contains(open));
        for id in ids {
            self.service.delete_project(&id).ok();
        }
        if open_deleted {
            self.open_project = None;
        }
        self.refresh_overview();
        cx.notify();
    }

    fn detail_filtered(&self) -> Vec<&WristbandDto> {
        let Some(project_id) = self.open_project.as_deref() else {
            return Vec::new();
        };
        self.wristbands
            .iter()
            .filter(|item| item.project_id == project_id)
            .collect()
    }

    fn toggle_detail_row(&mut self, id: String, cx: &mut Context<Self>) {
        self.detail_confirm_delete = false;
        self.detail_action_menu = None;
        if !self.detail_selected.remove(&id) {
            self.detail_selected.insert(id);
        }
        cx.notify();
    }

    fn toggle_detail_page(&mut self, ids: &[String], cx: &mut Context<Self>) {
        self.detail_confirm_delete = false;
        self.detail_action_menu = None;
        let all_selected = ids.iter().all(|id| self.detail_selected.contains(id));
        if all_selected {
            for id in ids {
                self.detail_selected.remove(id);
            }
        } else {
            for id in ids {
                self.detail_selected.insert(id.clone());
            }
        }
        cx.notify();
    }

    fn detail_set_page(&mut self, page: usize, cx: &mut Context<Self>) {
        if self.detail_page == page {
            return;
        }
        self.detail_page = page;
        self.detail_action_menu = None;
        cx.notify();
    }

    fn delete_detail_selected(&mut self, cx: &mut Context<Self>) {
        self.detail_action_menu = None;
        if !self.detail_confirm_delete {
            self.detail_confirm_delete = true;
            cx.notify();
            return;
        }
        let ids: Vec<String> = self.detail_selected.iter().cloned().collect();
        let open_wristband_deleted = self
            .open_wristband
            .as_ref()
            .is_some_and(|open| ids.contains(open));
        for id in &ids {
            self.service.delete_wristband(id).ok();
        }
        if open_wristband_deleted {
            self.open_wristband = None;
            self.clear_wristband_detail();
        }
        self.detail_selected.clear();
        self.detail_confirm_delete = false;
        self.refresh_overview();
        let total = self.detail_filtered().len();
        let pages = total.div_ceil(10).max(1);
        self.detail_page = self.detail_page.min(pages - 1);
        cx.notify();
    }

    fn arm_detail_delete(&mut self, id: String, cx: &mut Context<Self>) {
        self.detail_action_menu = None;
        self.detail_selected.clear();
        self.detail_selected.insert(id);
        self.detail_confirm_delete = true;
        cx.notify();
    }

    fn toggle_detail_action_menu(&mut self, id: String, cx: &mut Context<Self>) {
        if self.detail_action_menu.as_deref() == Some(id.as_str()) {
            self.detail_action_menu = None;
        } else {
            self.detail_action_menu = Some(id);
            self.avatar_menu_open = false;
            self.notifications_open = false;
            self.mode_menu_open = false;
            self.table_action_menu = None;
            self.table_columns_open = false;
            self.detail_columns_open = false;
            self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        }
        cx.notify();
    }

    fn toggle_detail_columns(&mut self, cx: &mut Context<Self>) {
        self.detail_columns_open = !self.detail_columns_open;
        if self.detail_columns_open {
            self.avatar_menu_open = false;
            self.notifications_open = false;
            self.mode_menu_open = false;
            self.table_action_menu = None;
            self.table_columns_open = false;
            self.detail_action_menu = None;
            self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        }
        cx.notify();
    }

    fn toggle_detail_column(&mut self, column: DetailColumn, cx: &mut Context<Self>) {
        match column {
            DetailColumn::Description => {
                self.detail_show_description = !self.detail_show_description
            }
            DetailColumn::Category => self.detail_show_category = !self.detail_show_category,
            DetailColumn::Material => self.detail_show_material = !self.detail_show_material,
            DetailColumn::Quantity => self.detail_show_quantity = !self.detail_show_quantity,
            DetailColumn::Status => self.detail_show_status = !self.detail_show_status,
        }
        cx.notify();
    }

    fn open_wristband_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open_project.is_none() {
            return;
        }
        self.detail_action_menu = None;
        self.detail_columns_open = false;
        self.show_new_project_form = false;
        self.new_project_error = None;
        if !self.panel_open {
            self.panel_epoch = self.panel_epoch.wrapping_add(1);
            self.panel_anim_from = 0.;
        }
        self.panel_open = true;
        self.show_wristband_form = true;
        self.wristband_error = None;
        self.material_open = false;
        self.wristband_name_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.wristband_description_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.wristband_category_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.wristband_material_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.wristband_quantity_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        let handle = self.wristband_name_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn cancel_wristband_form(&mut self, cx: &mut Context<Self>) {
        self.show_wristband_form = false;
        self.wristband_error = None;
        self.material_open = false;
        self.close_panel();
        cx.notify();
    }

    fn create_wristband_from_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
            self.wristband_error = Some("projects.panel.nameRequired");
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
            self.wristband_error = Some("projects.detail.categoryRequired");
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
            self.wristband_error = Some("projects.detail.materialRequired");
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
            self.wristband_error = Some("projects.detail.quantityInvalid");
            cx.notify();
            return;
        };
        if quantity == 0 {
            self.wristband_error = Some("projects.detail.quantityInvalid");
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
        match self.service.create_wristband(&project_id, input) {
            Ok(_) => {
                self.show_wristband_form = false;
                self.wristband_error = None;
                self.material_open = false;
                self.close_panel();
                self.refresh_overview();
                let total = self.detail_filtered().len();
                let pages = total.div_ceil(10).max(1);
                self.detail_page = self.detail_page.min(pages - 1);
            }
            Err(_) => {
                self.wristband_error = Some("projects.detail.failed");
            }
        }
        cx.notify();
    }

    fn toggle_table_row(&mut self, id: String, cx: &mut Context<Self>) {
        self.table_confirm_delete = false;
        self.table_action_menu = None;
        if !self.table_selected.remove(&id) {
            self.table_selected.insert(id);
        }
        cx.notify();
    }

    fn toggle_table_page(&mut self, ids: &[String], cx: &mut Context<Self>) {
        self.table_confirm_delete = false;
        self.table_action_menu = None;
        let all_selected = ids.iter().all(|id| self.table_selected.contains(id));
        if all_selected {
            for id in ids {
                self.table_selected.remove(id);
            }
        } else {
            for id in ids {
                self.table_selected.insert(id.clone());
            }
        }
        cx.notify();
    }

    fn set_table_page(&mut self, page: usize, cx: &mut Context<Self>) {
        if self.table_page == page {
            return;
        }
        self.table_page = page;
        self.table_action_menu = None;
        cx.notify();
    }

    fn toggle_table_action_menu(&mut self, id: String, cx: &mut Context<Self>) {
        if self.table_action_menu.as_deref() == Some(id.as_str()) {
            self.table_action_menu = None;
        } else {
            self.table_action_menu = Some(id);
            self.avatar_menu_open = false;
            self.notifications_open = false;
            self.mode_menu_open = false;
            self.table_columns_open = false;
            self.detail_action_menu = None;
            self.detail_columns_open = false;
            self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        }
        cx.notify();
    }

    fn arm_project_delete(&mut self, id: String, cx: &mut Context<Self>) {
        self.table_action_menu = None;
        self.table_selected.clear();
        self.table_selected.insert(id);
        self.table_confirm_delete = true;
        cx.notify();
    }

    fn open_wristband(&mut self, id: String, cx: &mut Context<Self>) {
        let before = self.nav_location();
        let Some((item_id, item_name)) = self
            .wristbands
            .iter()
            .find(|w| w.id == id)
            .map(|w| (w.id.clone(), w.name.clone()))
        else {
            return;
        };
        self.page_focus = Some(PageFocus::new("wristband-detail-page", cx));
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
        self.detail_selected.clear();
        self.detail_selected.insert(item_id);
        self.detail_confirm_delete = false;
        self.detail_action_menu = None;
        self.detail_columns_open = false;
        self.status_context = item_name.into();
        self.commit_nav_history(before);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn load_wristband_rows(&mut self) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        self.detail_rows = if self.detail_data.as_ref().and_then(|d| d.source).is_some() {
            self.service
                .data_rows(&id, 0, 10)
                .map(|page| page.rows)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
    }

    fn clear_wristband_detail(&mut self) {
        self.detail_artwork = None;
        self.detail_data = None;
        self.detail_rows.clear();
        self.pending_artwork = None;
        self.pending_data = None;
        self.artwork_error = None;
        self.data_error = None;
        self.data_create_open = false;
        self.canvas_elements.clear();
        self.canvas_saved.clear();
        self.canvas_selected = None;
        self.canvas_preview = None;
        self.canvas_problems.clear();
        self.canvas_error = None;
        self.canvas_add_open = false;
        self.canvas_drag = None;
        self.canvas_zoom = 1.0;
        self.canvas_pan_x = 0.0;
        self.canvas_pan_y = 0.0;
        self.canvas_tool = CanvasTool::Select;
        self.canvas_context = None;
        self.canvas_pan_drag = None;
        self.wizard_step = WizardStep::Artwork;
        self.merge_preview = None;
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
        self.canvas_elements = self
            .service
            .canvas_layout(&id)
            .map(|layout| layout.elements)
            .unwrap_or_default();
        self.canvas_saved = self.canvas_elements.clone();
        self.canvas_selected = None;
        self.canvas_problems.clear();
        self.canvas_error = None;
        self.canvas_add_open = false;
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

    fn handle_artwork_path(&mut self, path: String, cx: &mut Context<Self>) {
        if std::fs::metadata(&path)
            .map(|metadata| metadata.len() > 5 * 1024 * 1024)
            .unwrap_or(false)
        {
            self.artwork_error = Some("projects.detail.artworkTooLarge");
            cx.notify();
            return;
        }
        match self.service.inspect_artwork(&path) {
            Ok(info) => {
                self.pending_fit = if info.exact {
                    ArtworkFitDto::Exact
                } else {
                    ArtworkFitDto::Fill
                };
                let image = match info.kind {
                    ArtworkKindDto::Pdf => None,
                    ArtworkKindDto::Png => std::fs::read(&path)
                        .ok()
                        .map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes))),
                    ArtworkKindDto::Jpeg => std::fs::read(&path)
                        .ok()
                        .map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes))),
                };
                self.pending_artwork = Some(PendingArtwork { path, info, image });
                self.artwork_error = None;
            }
            Err(_) => self.artwork_error = Some("projects.detail.artworkFailed"),
        }
        cx.notify();
    }

    fn handle_data_path(&mut self, path: String, cx: &mut Context<Self>) {
        match self.service.preview_data_file(&path) {
            Ok(preview) => {
                self.pending_data = Some(PendingDataImport {
                    has_header: preview.has_header,
                    preview,
                    path,
                });
                self.data_error = None;
            }
            Err(error) => self.data_error = Some(i18n::translate_error(&error, Lang::En)),
        }
        cx.notify();
    }

    fn choose_artwork_file(&mut self, cx: &mut Context<Self>) {
        if self.open_wristband.is_none() {
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let path = path.to_string_lossy().into_owned();
            this.update(cx, |this, cx| this.handle_artwork_path(path, cx))
                .ok();
        })
        .detach();
    }

    fn set_pending_fit(&mut self, fit: ArtworkFitDto, cx: &mut Context<Self>) {
        self.pending_fit = fit;
        cx.notify();
    }

    fn confirm_import_artwork(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        let Some(pending) = self.pending_artwork.clone() else {
            return;
        };
        let fit = if pending.info.exact {
            None
        } else {
            Some(self.pending_fit)
        };
        match self.service.import_artwork(&id, &pending.path, fit) {
            Ok(artwork) => {
                self.detail_artwork = Some(artwork);
                self.pending_artwork = None;
                self.artwork_error = None;
                self.refresh_canvas_preview();
            }
            Err(_) => self.artwork_error = Some("projects.detail.artworkFailed"),
        }
        cx.notify();
    }

    fn cancel_pending_artwork(&mut self, cx: &mut Context<Self>) {
        self.pending_artwork = None;
        self.artwork_error = None;
        cx.notify();
    }

    fn remove_artwork(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.open_wristband.clone()
            && self.service.remove_artwork(&id).is_ok()
        {
            self.detail_artwork = None;
            self.refresh_canvas_preview();
        }
        cx.notify();
    }

    fn canvas_locked(&self) -> bool {
        self.detail_data
            .as_ref()
            .map(|data| data.locked)
            .unwrap_or(false)
    }

    fn refresh_canvas_preview(&mut self) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        let rows = self
            .detail_data
            .as_ref()
            .map(|data| data.row_count)
            .unwrap_or(0);
        if rows > 0 {
            match self
                .service
                .record_preview(&id, 1, 1600, self.canvas_elements.clone())
            {
                Ok((bytes, problems)) => {
                    self.canvas_preview =
                        Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                    self.canvas_problems = problems;
                    self.canvas_error = None;
                }
                Err(error) => {
                    self.canvas_error = Some(i18n::translate_error(&error, Lang::En));
                }
            }
        } else if self.detail_artwork.is_some() {
            match self.service.preview_png(&id, 1600) {
                Ok(bytes) => {
                    self.canvas_preview =
                        Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                    self.canvas_problems.clear();
                    self.canvas_error = None;
                }
                Err(error) => {
                    self.canvas_error = Some(i18n::translate_error(&error, Lang::En));
                }
            }
        } else {
            self.canvas_preview = None;
            self.canvas_problems.clear();
        }
    }

    fn sync_canvas_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let values = self
            .canvas_selected
            .and_then(|ix| self.canvas_elements.get(ix))
            .map(|element| (element.x_mm, element.y_mm, element.width_mm));
        let (x, y, w) = match values {
            Some((x, y, w)) => (canvas_fmt_mm(x), canvas_fmt_mm(y), canvas_fmt_mm(w)),
            None => (String::new(), String::new(), String::new()),
        };
        self.canvas_x_input
            .update(cx, |state, cx| state.set_value(x, window, cx));
        self.canvas_y_input
            .update(cx, |state, cx| state.set_value(y, window, cx));
        self.canvas_w_input
            .update(cx, |state, cx| state.set_value(w, window, cx));
    }

    fn apply_canvas_inputs(&mut self, refresh: bool, cx: &mut Context<Self>) {
        let Some(ix) = self.canvas_selected else {
            return;
        };
        if self.canvas_locked() {
            return;
        }
        let parse = |input: &Entity<InputState>| input.read(cx).value().trim().parse::<f64>().ok();
        let x = parse(&self.canvas_x_input);
        let y = parse(&self.canvas_y_input);
        let w = parse(&self.canvas_w_input);
        if let Some(element) = self.canvas_elements.get_mut(ix) {
            if let Some(x) = x {
                element.x_mm = canvas_round_mm(x.clamp(-225.0, 450.0));
            }
            if let Some(y) = y {
                element.y_mm = canvas_round_mm(y.clamp(-20.0, 40.0));
            }
            if let Some(w) = w {
                element.width_mm = canvas_round_mm(w.clamp(1.0, 225.0));
            }
        }
        if refresh {
            self.refresh_canvas_preview();
        }
        cx.notify();
    }

    fn select_canvas_element(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.canvas_elements.len() {
            self.canvas_selected = Some(ix);
            self.sync_canvas_inputs(window, cx);
            cx.notify();
        }
    }

    fn delete_canvas_element(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.canvas_selected else {
            return;
        };
        if self.canvas_locked() || ix >= self.canvas_elements.len() {
            return;
        }
        self.canvas_elements.remove(ix);
        self.canvas_selected = if self.canvas_elements.is_empty() {
            None
        } else {
            Some(ix.min(self.canvas_elements.len() - 1))
        };
        self.refresh_canvas_preview();
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    fn toggle_canvas_add(&mut self, cx: &mut Context<Self>) {
        self.canvas_add_open = !self.canvas_add_open;
        cx.notify();
    }

    fn add_canvas_element(
        &mut self,
        column: String,
        preset: PresetDto,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        if self.canvas_locked() || self.canvas_elements.len() >= 20 {
            return;
        }
        match self
            .service
            .presets(&id, preset, &column, false, &self.canvas_elements)
        {
            Ok(mut elements) => {
                let start = self.canvas_elements.len();
                self.canvas_elements.append(&mut elements);
                if self.canvas_elements.len() > start {
                    self.canvas_selected = Some(start);
                }
                self.canvas_add_open = false;
                self.canvas_error = None;
                self.refresh_canvas_preview();
                self.sync_canvas_inputs(window, cx);
            }
            Err(error) => {
                self.canvas_error = Some(i18n::translate_error(&error, Lang::En));
            }
        }
        cx.notify();
    }

    fn save_canvas_layout(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        if self.canvas_locked() {
            return;
        }
        match self.service.save_layout(&id, self.canvas_elements.clone()) {
            Ok(layout) => {
                self.canvas_elements = layout.elements.clone();
                self.canvas_saved = layout.elements;
                self.canvas_error = None;
                self.refresh_canvas_preview();
            }
            Err(error) => {
                self.canvas_error = Some(i18n::translate_error(&error, Lang::En));
            }
        }
        cx.notify();
    }

    fn set_imported_fit(&mut self, fit: ArtworkFitDto, cx: &mut Context<Self>) {
        if self.detail_artwork.as_ref().map(|artwork| artwork.fit) == Some(fit) {
            return;
        }
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        match self.service.set_artwork_fit(&id, fit) {
            Ok(artwork) => {
                self.detail_artwork = Some(artwork);
                self.refresh_canvas_preview();
            }
            Err(error) => {
                self.canvas_error = Some(i18n::translate_error(&error, Lang::En));
            }
        }
        cx.notify();
    }

    fn begin_canvas_drag(
        &mut self,
        ix: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.canvas_locked() || ix >= self.canvas_elements.len() {
            return;
        }
        self.canvas_selected = Some(ix);
        let group = self.canvas_elements[ix].group.clone();
        let indices: Vec<usize> = match &group {
            Some(group) => (0..self.canvas_elements.len())
                .filter(|&i| self.canvas_elements[i].group.as_deref() == Some(group.as_str()))
                .collect(),
            None => vec![ix],
        };
        let orig = indices
            .iter()
            .map(|&i| (self.canvas_elements[i].x_mm, self.canvas_elements[i].y_mm))
            .collect();
        self.canvas_drag = Some(CanvasDrag {
            indices,
            start: position,
            orig,
        });
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    fn drag_canvas_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = &self.canvas_drag else {
            return;
        };
        let Some(bounds) = *self.canvas_bounds.borrow() else {
            return;
        };
        let width_px = f32::from(bounds.size.width);
        let height_px = f32::from(bounds.size.height);
        if width_px <= 0.0 || height_px <= 0.0 {
            return;
        }
        let dx = f64::from(position.x - drag.start.x) * 225.0 / f64::from(width_px);
        let dy = f64::from(position.y - drag.start.y) * 20.0 / f64::from(height_px);
        for (k, &ix) in drag.indices.iter().enumerate() {
            let (ox, oy) = drag.orig[k];
            if let Some(element) = self.canvas_elements.get_mut(ix) {
                element.x_mm = canvas_round_mm((ox + dx).clamp(-225.0, 450.0));
                element.y_mm = canvas_round_mm((oy + dy).clamp(-20.0, 40.0));
            }
        }
        cx.notify();
    }

    fn end_canvas_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.canvas_drag.take().is_some() {
            self.refresh_canvas_preview();
            self.sync_canvas_inputs(window, cx);
            cx.notify();
        }
    }

    fn canvas_viewport_size(&self) -> (f64, f64) {
        match &*self.canvas_viewport_bounds.borrow() {
            Some(bounds) => (f64::from(bounds.size.width), f64::from(bounds.size.height)),
            None => (1200.0, CANVAS_VIEWPORT_H),
        }
    }

    fn canvas_fit_width(&self) -> f64 {
        (self.canvas_viewport_size().0 - CANVAS_FIT_PAD).max(200.0)
    }

    fn set_canvas_tool(&mut self, tool: CanvasTool, cx: &mut Context<Self>) {
        self.canvas_tool = tool;
        cx.notify();
    }

    fn deselect_canvas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.canvas_selected.take().is_some() {
            self.sync_canvas_inputs(window, cx);
            cx.notify();
        }
    }

    fn begin_canvas_pan(&mut self, position: Point<Pixels>, _cx: &mut Context<Self>) {
        if self.canvas_tool == CanvasTool::Hand {
            self.canvas_pan_drag = Some((position, self.canvas_pan_x, self.canvas_pan_y));
        }
    }

    fn pan_canvas_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((start, pan_x, pan_y)) = self.canvas_pan_drag else {
            return;
        };
        self.canvas_pan_x = pan_x + f64::from(position.x - start.x);
        self.canvas_pan_y = pan_y + f64::from(position.y - start.y);
        cx.notify();
    }

    fn pan_canvas_by(&mut self, delta_x: f64, delta_y: f64, cx: &mut Context<Self>) {
        self.canvas_pan_x -= delta_x;
        self.canvas_pan_y -= delta_y;
        cx.notify();
    }

    fn end_canvas_pan(&mut self) {
        self.canvas_pan_drag = None;
    }

    fn nav_location(&self) -> NavLocation {
        NavLocation {
            section: self.section,
            mode: self.mode,
            project: self.open_project.clone(),
            wristband: self.open_wristband.clone(),
            wizard_step: self.wizard_step,
        }
    }

    /// Records `before` on the Back stack when a navigation entry
    /// point actually changed the page (and clears Forward). A
    /// change that crosses a mode boundary instead clears both
    /// stacks: Team/Console/Studio are separate workspaces, so
    /// Back/Forward never move the user out of the current mode.
    fn commit_nav_history(&mut self, before: NavLocation) {
        let after = self.nav_location();
        if after == before {
            return;
        }
        if after.mode != before.mode {
            self.nav_back.clear();
            self.nav_forward.clear();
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

    fn pick_first_nav_search_hit(&mut self, cx: &mut Context<Self>) {
        let hits = nav_search_results(&self.projects, &self.wristbands, &self.nav_search_query);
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
        // Drop stops whose project or wristband was deleted since
        // the stop was recorded.
        if let Some(project_id) = location.project.clone()
            && !self.projects.iter().any(|project| project.id == project_id)
        {
            location.project = None;
            location.wristband = None;
            location.section = SidebarSection::Projects;
            location.mode = WorkspaceMode::Studio;
        }
        if let Some(wristband_id) = location.wristband.clone() {
            match self.wristbands.iter().find(|item| item.id == wristband_id) {
                Some(item) if self.projects.iter().any(|p| p.id == item.project_id) => {
                    location.project = Some(item.project_id.clone());
                    location.section = SidebarSection::Projects;
                    location.mode = WorkspaceMode::Studio;
                }
                _ => location.wristband = None,
            }
        }

        let project_changed = self.open_project != location.project;
        self.mode = location.mode;
        self.section = location.section;
        self.mode_menu_open = false;
        self.open_project = location.project.clone();

        if let Some(wristband_id) = location.wristband.clone() {
            if self.open_wristband.as_deref() != Some(wristband_id.as_str()) {
                self.open_wristband = Some(wristband_id.clone());
                self.load_wristband_detail();
                self.detail_selected.clear();
                self.detail_selected.insert(wristband_id);
                self.detail_confirm_delete = false;
                self.detail_action_menu = None;
                self.detail_columns_open = false;
            }
            self.set_wizard_step(location.wizard_step, cx);
        } else if self.open_wristband.is_some() {
            self.open_wristband = None;
            self.clear_wristband_detail();
        }

        if project_changed || location.project.is_none() {
            self.clear_wristband_form();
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
        } else if location.mode == WorkspaceMode::Studio {
            control_label(location.section.title_key())
        } else {
            control_label(location.mode.label_key())
        };

        if location.project.is_none()
            && location.section == SidebarSection::Projects
            && location.mode == WorkspaceMode::Studio
        {
            self.refresh_overview();
        }
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn set_wizard_step(&mut self, step: WizardStep, cx: &mut Context<Self>) {
        if step == WizardStep::Preview {
            if self.pending_artwork.is_some() {
                self.confirm_import_artwork(cx);
                if self.pending_artwork.is_some() {
                    self.wizard_step = WizardStep::Artwork;
                    cx.notify();
                    return;
                }
            }
            if self.pending_data.is_some() {
                self.confirm_import_data(cx);
                if self.pending_data.is_some() {
                    self.wizard_step = WizardStep::Data;
                    cx.notify();
                    return;
                }
            }
            if self.canvas_elements != self.canvas_saved {
                self.save_canvas_layout(cx);
                if self.canvas_elements != self.canvas_saved {
                    self.wizard_step = WizardStep::Canvas;
                    cx.notify();
                    return;
                }
            }
            self.refresh_merge_preview();
        }
        self.wizard_step = step;
        cx.notify();
    }

    fn back_wizard(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.wizard_step.prev() {
            self.set_wizard_step(prev, cx);
        }
    }

    fn continue_wizard(&mut self, cx: &mut Context<Self>) {
        match self.wizard_step {
            WizardStep::Artwork => {
                if self.pending_artwork.is_some() {
                    self.confirm_import_artwork(cx);
                    if self.pending_artwork.is_some() {
                        return;
                    }
                }
                self.set_wizard_step(WizardStep::Data, cx);
            }
            WizardStep::Data => {
                if self.pending_data.is_some() {
                    self.confirm_import_data(cx);
                    if self.pending_data.is_some() {
                        return;
                    }
                }
                self.set_wizard_step(WizardStep::Canvas, cx);
            }
            WizardStep::Canvas => self.set_wizard_step(WizardStep::Preview, cx),
            WizardStep::Preview => {}
        }
    }

    fn refresh_merge_preview(&mut self) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        self.merge_error = None;
        self.merge_plan = match self.service.generate_plan(&id) {
            Ok(plan) => Some(plan),
            Err(error) => {
                self.merge_error = Some(i18n::translate_error(&error, Lang::En));
                None
            }
        };
        self.merge_preview = None;
        self.merge_problems.clear();
        let rows = self
            .detail_data
            .as_ref()
            .map(|data| data.row_count)
            .unwrap_or(0);
        if rows > 0 {
            match self
                .service
                .record_preview(&id, 1, 1600, self.canvas_saved.clone())
            {
                Ok((bytes, problems)) => {
                    self.merge_preview = Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                    self.merge_problems = problems;
                }
                Err(error) => {
                    self.merge_error = Some(i18n::translate_error(&error, Lang::En));
                }
            }
        } else if self.detail_artwork.is_some() {
            match self.service.preview_png(&id, 1600) {
                Ok(bytes) => {
                    self.merge_preview = Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                    self.merge_problems.clear();
                }
                Err(error) => {
                    self.merge_error = Some(i18n::translate_error(&error, Lang::En));
                }
            }
        } else {
            self.merge_preview = None;
            self.merge_problems.clear();
        }
    }

    fn run_merge(&mut self, scope: ScopeDto, cx: &mut Context<Self>) {
        let (Some(id), Some(plan)) = (self.open_wristband.clone(), self.merge_plan.as_ref()) else {
            return;
        };
        if self.printing.is_some()
            || plan.missing_input.is_some()
            || !self.merge_problems.is_empty()
            || self.merge_preview.is_none()
        {
            return;
        }
        let sheets = if scope == ScopeDto::Reprint {
            let Some(max) = plan.reprint_sheets else {
                return;
            };
            let parsed = self
                .reprint_sheet_input
                .read(cx)
                .value()
                .trim()
                .parse::<u32>();
            let Some(sheet) = parsed.ok().filter(|n| (1..=max).contains(n)) else {
                self.merge_error = Some(i18n::translate(
                    Lang::En,
                    "print.sheetRange",
                    &[("max", i18n::P::N(max.into()))],
                ));
                cx.notify();
                return;
            };
            Some(SheetRangeDto {
                first: sheet,
                last: sheet,
            })
        } else {
            None
        };
        self.merge_error = None;
        self.print_outcomes.remove(&id);
        self.printing = Some(id.clone());
        cx.notify();
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        let service = self.service.clone();
        cx.spawn(async move |this, cx| {
            let folder = match receiver.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            let Some(folder) = folder else {
                this.update(cx, |this, cx| {
                    this.printing = None;
                    cx.notify();
                })
                .ok();
                return;
            };
            let band = id.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    service.generate(
                        &band,
                        &folder.to_string_lossy(),
                        scope,
                        sheets,
                        false,
                        &|_| {},
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                this.printing = None;
                let outcome = result
                    .map(|result| {
                        let key = if scope == ScopeDto::Reprint {
                            "print.sheetDone"
                        } else {
                            "print.batchDone"
                        };
                        i18n::translate(
                            Lang::En,
                            key,
                            &[
                                ("sheet", i18n::P::N(result.first_sheet.into())),
                                ("path", i18n::P::S(&result.pdf_path)),
                            ],
                        )
                    })
                    .map_err(|error| i18n::translate_error(&error, Lang::En));
                if outcome.is_ok() {
                    this.refresh_overview();
                    if this.open_wristband.as_ref() == Some(&id) {
                        this.detail_data = this.service.data(&id).ok();
                        this.refresh_merge_preview();
                    }
                }
                this.print_outcomes.insert(id, outcome);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn set_canvas_zoom(&mut self, zoom: f64, cx: &mut Context<Self>) {
        self.canvas_zoom = zoom.clamp(0.1, 8.0);
        cx.notify();
    }

    fn zoom_canvas_by(&mut self, factor: f64, cx: &mut Context<Self>) {
        let zoom = self.canvas_zoom * factor;
        self.set_canvas_zoom(zoom, cx);
    }

    fn canvas_zoom_at(&mut self, position: Point<Pixels>, factor: f64, cx: &mut Context<Self>) {
        let (vw, vh) = self.canvas_viewport_size();
        let (ox, oy) = match &*self.canvas_viewport_bounds.borrow() {
            Some(bounds) => (f64::from(bounds.origin.x), f64::from(bounds.origin.y)),
            None => (0.0, 0.0),
        };
        let fit_w = self.canvas_fit_width();
        let old_w = fit_w * self.canvas_zoom;
        let old_h = old_w * 20.0 / 225.0;
        let old_left = (vw - old_w) / 2.0 + self.canvas_pan_x;
        let old_top = (vh - old_h) / 2.0 + self.canvas_pan_y;
        let px = f64::from(position.x) - ox;
        let py = f64::from(position.y) - oy;
        let fx = if old_w > 0.0 {
            (px - old_left) / old_w
        } else {
            0.5
        };
        let fy = if old_h > 0.0 {
            (py - old_top) / old_h
        } else {
            0.5
        };
        let new_zoom = (self.canvas_zoom * factor).clamp(0.1, 8.0);
        let new_w = fit_w * new_zoom;
        let new_h = new_w * 20.0 / 225.0;
        self.canvas_pan_x = px - fx * new_w - (vw - new_w) / 2.0;
        self.canvas_pan_y = py - fy * new_h - (vh - new_h) / 2.0;
        self.canvas_zoom = new_zoom;
        cx.notify();
    }

    fn fit_canvas_view(&mut self, cx: &mut Context<Self>) {
        self.canvas_zoom = 1.0;
        self.canvas_pan_x = 0.0;
        self.canvas_pan_y = 0.0;
        cx.notify();
    }

    fn actual_canvas_view(&mut self, cx: &mut Context<Self>) {
        self.canvas_zoom = (CANVAS_ACTUAL_WIDTH_PX / self.canvas_fit_width()).clamp(0.1, 8.0);
        self.canvas_pan_x = 0.0;
        self.canvas_pan_y = 0.0;
        cx.notify();
    }

    fn open_canvas_context(
        &mut self,
        element: Option<usize>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(ix) = element {
            self.select_canvas_element(ix, window, cx);
        }
        let (ox, oy, ew, eh) = match &*self.canvas_editor_bounds.borrow() {
            Some(bounds) => (
                f64::from(bounds.origin.x),
                f64::from(bounds.origin.y),
                f64::from(bounds.size.width),
                f64::from(bounds.size.height),
            ),
            None => (0.0, 0.0, 1200.0, 800.0),
        };
        let x = (f64::from(position.x) - ox).clamp(0.0, (ew - 196.0).max(0.0)) as f32;
        let y = (f64::from(position.y) - oy).clamp(0.0, (eh - 180.0).max(0.0)) as f32;
        self.canvas_context = Some(CanvasContext { x, y, element });
        cx.notify();
    }

    fn close_canvas_context(&mut self, cx: &mut Context<Self>) {
        if self.canvas_context.take().is_some() {
            cx.notify();
        }
    }

    fn move_canvas_element(&mut self, ix: usize, forward: bool, cx: &mut Context<Self>) {
        if self.canvas_locked() {
            return;
        }
        let target = if forward {
            ix + 1
        } else {
            ix.checked_sub(1).unwrap_or(usize::MAX)
        };
        if target >= self.canvas_elements.len() {
            return;
        }
        self.canvas_elements.swap(ix, target);
        self.canvas_selected = Some(target);
        self.refresh_canvas_preview();
        cx.notify();
    }

    fn send_canvas_element_to(&mut self, ix: usize, front: bool, cx: &mut Context<Self>) {
        if self.canvas_locked() || ix >= self.canvas_elements.len() {
            return;
        }
        let element = self.canvas_elements.remove(ix);
        if front {
            self.canvas_elements.push(element);
            self.canvas_selected = Some(self.canvas_elements.len() - 1);
        } else {
            self.canvas_elements.insert(0, element);
            self.canvas_selected = Some(0);
        }
        self.refresh_canvas_preview();
        cx.notify();
    }

    fn duplicate_canvas_element(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.canvas_locked()
            || ix >= self.canvas_elements.len()
            || self.canvas_elements.len() >= 20
        {
            return;
        }
        let mut copy = self.canvas_elements[ix].clone();
        let mut id = format!("el-dup-{ix}");
        while self.canvas_elements.iter().any(|e| e.id == id) {
            id.push('x');
        }
        copy.id = id;
        copy.x_mm = (copy.x_mm + 3.0).clamp(-225.0, 450.0);
        copy.y_mm = (copy.y_mm + 2.0).clamp(-20.0, 40.0);
        self.canvas_elements.insert(ix + 1, copy);
        self.canvas_selected = Some(ix + 1);
        self.refresh_canvas_preview();
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    fn choose_data_file(&mut self, cx: &mut Context<Self>) {
        if self.open_wristband.is_none() {
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let path = path.to_string_lossy().into_owned();
            this.update(cx, |this, cx| this.handle_data_path(path, cx))
                .ok();
        })
        .detach();
    }

    fn toggle_pending_data_header(&mut self, cx: &mut Context<Self>) {
        if let Some(pending) = &mut self.pending_data {
            pending.has_header = !pending.has_header;
        }
        cx.notify();
    }

    fn confirm_import_data(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        let Some(pending) = self.pending_data.clone() else {
            return;
        };
        match self
            .service
            .import_data_file(&id, &pending.path, pending.has_header)
        {
            Ok(data) => {
                self.detail_data = Some(data);
                self.pending_data = None;
                self.data_error = None;
                self.load_wristband_rows();
                self.refresh_canvas_preview();
            }
            Err(error) => self.data_error = Some(i18n::translate_error(&error, Lang::En)),
        }
        cx.notify();
    }

    fn cancel_pending_data(&mut self, cx: &mut Context<Self>) {
        self.pending_data = None;
        self.data_error = None;
        cx.notify();
    }

    fn open_data_create(&mut self, cx: &mut Context<Self>) {
        self.data_create_open = true;
        self.data_error = None;
        cx.notify();
    }

    fn close_data_create(&mut self, cx: &mut Context<Self>) {
        self.data_create_open = false;
        self.data_error = None;
        cx.notify();
    }

    fn set_data_create_kind(&mut self, kind: DataCreateKind, cx: &mut Context<Self>) {
        self.data_create_kind = kind;
        cx.notify();
    }

    fn create_data_from_form(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        let name = self
            .data_column_name_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if name.is_empty() {
            self.data_error = Some(control_label("projects.panel.nameRequired").to_string());
            cx.notify();
            return;
        }
        let prefix = self.data_prefix_input.read(cx).value().trim().to_string();
        let number = |input: &Entity<InputState>, fallback: u32| {
            input
                .read(cx)
                .value()
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|value| *value > 0)
                .unwrap_or(fallback)
        };
        let kind = match self.data_create_kind {
            DataCreateKind::Uid => ColumnKindDto::Uid {
                prefix,
                length: number(&self.data_length_input, 8),
            },
            DataCreateKind::Sequential => ColumnKindDto::Sequential {
                prefix,
                digits: number(&self.data_digits_input, 6),
                start: number(&self.data_start_input, 1),
            },
            DataCreateKind::Static => ColumnKindDto::Static {
                value: self.data_value_input.read(cx).value().trim().to_string(),
            },
        };
        match self
            .service
            .create_data(&id, vec![ColumnInput { name, kind }], None)
        {
            Ok(data) => {
                self.detail_data = Some(data);
                self.data_create_open = false;
                self.data_error = None;
                self.load_wristband_rows();
                self.refresh_canvas_preview();
            }
            Err(error) => self.data_error = Some(i18n::translate_error(&error, Lang::En)),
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
                    control_label("projectFile.pickerError").to_string()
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
                        for band in this
                            .wristbands
                            .iter()
                            .filter(|b| b.project_id == imported.project_id)
                        {
                            this.print_outcomes.remove(&band.id);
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
                    control_label("projectFile.pickerError").to_string()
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
        self.open_project = Some(id);
        self.open_wristband = None;
        self.clear_wristband_detail();
        self.section = SidebarSection::Projects;
        self.mode = WorkspaceMode::Studio;
        self.mode_menu_open = false;
        self.table_selected.clear();
        self.table_selected.insert(project_id);
        self.table_confirm_delete = false;
        self.table_action_menu = None;
        self.table_columns_open = false;
        self.status_context = project_name.into();
        self.commit_nav_history(before);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn open_recent_project(&mut self, id: String, name: SharedString, cx: &mut Context<Self>) {
        let before = self.nav_location();
        self.section = SidebarSection::Projects;
        self.mode = WorkspaceMode::Studio;
        self.mode_menu_open = false;
        self.table_page = 0;
        self.open_project = Some(id.clone());
        self.open_wristband = None;
        self.clear_wristband_detail();
        self.table_selected.clear();
        self.table_selected.insert(id);
        self.table_confirm_delete = false;
        self.table_action_menu = None;
        self.status_context = name;
        self.commit_nav_history(before);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn open_section(&mut self, section: SidebarSection, cx: &mut Context<Self>) {
        let before = self.nav_location();
        self.open_project = None;
        self.open_wristband = None;
        self.clear_wristband_detail();
        self.clear_wristband_form();
        if section == SidebarSection::Projects {
            self.refresh_overview();
        }
        let mode_reset = self.mode != WorkspaceMode::Studio;
        if self.section == section && !mode_reset && !self.mode_menu_open {
            self.commit_nav_history(before.clone());
            if section == SidebarSection::Projects {
                cx.notify();
            }
            return;
        }
        self.section = section;
        self.mode = WorkspaceMode::Studio;
        self.mode_menu_open = false;
        self.status_context = control_label(section.title_key());
        self.commit_nav_history(before);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn open_new_project_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.table_action_menu = None;
        self.table_confirm_delete = false;
        if !self.panel_open {
            self.panel_epoch = self.panel_epoch.wrapping_add(1);
            self.panel_anim_from = 0.;
        }
        self.panel_open = true;
        self.show_new_project_form = true;
        self.show_wristband_form = false;
        self.wristband_error = None;
        self.new_project_error = None;
        self.project_name_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.project_description_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.project_organizer_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.organizer_open = false;
        let handle = self.project_name_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn cancel_new_project(&mut self, cx: &mut Context<Self>) {
        self.show_new_project_form = false;
        self.new_project_error = None;
        self.organizer_open = false;
        if self.panel_open {
            self.panel_open = false;
            self.panel_epoch = self.panel_epoch.wrapping_add(1);
            self.panel_anim_from = self.panel_width;
        }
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

    fn create_project_from_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.project_name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.new_project_error = Some(control_label("projects.panel.nameRequired").to_string());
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
        match self.service.create_project(name, description, organizer) {
            Ok(project) => {
                self.show_new_project_form = false;
                self.new_project_error = None;
                self.organizer_open = false;
                self.panel_open = false;
                self.panel_epoch = self.panel_epoch.wrapping_add(1);
                self.panel_anim_from = self.panel_width;
                self.refresh_overview();
                self.table_selected.insert(project.id.clone());
                self.status_context = project.name.clone().into();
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
                self.new_project_error = Some(i18n::translate_error(&error, Lang::En));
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
        let in_workspace = y >= f32::from(TITLE_BAR_H) && y <= height - 28.;
        if self.sidebar_open {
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
        let in_workspace = y >= f32::from(TITLE_BAR_H) && y <= height - 28.;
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
        self.sidebar_open = !self.sidebar_open;
        self.sidebar_epoch = self.sidebar_epoch.wrapping_add(1);
        self.sidebar_anim_from = if self.sidebar_open { 0. } else { 256. };
        self.peek_sidebar = false;
        self.peek_since = None;
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn begin_panel_resize(&mut self, x: f32, _cx: &mut Context<Self>) {
        self.panel_resizing = true;
        self.panel_resize_start_x = x;
        self.panel_resize_start_width = self.panel_width;
    }

    fn resize_panel_to(&mut self, x: f32, cx: &mut Context<Self>) {
        if !self.panel_resizing {
            return;
        }
        let raw = self.panel_resize_start_width + (self.panel_resize_start_x - x);
        let clamped = raw.clamp(PANEL_MIN_WIDTH, PANEL_MAX_WIDTH);
        if clamped != self.panel_width {
            self.panel_width = clamped;
            self.panel_anim_from = clamped;
            cx.notify();
        }
    }

    fn end_panel_resize(&mut self, cx: &mut Context<Self>) {
        if self.panel_resizing {
            self.panel_resizing = false;
            let snapped = snap_panel_width(self.panel_width);
            if snapped != self.panel_width {
                self.panel_anim_from = self.panel_width;
                self.panel_width = snapped;
                self.panel_epoch = self.panel_epoch.wrapping_add(1);
            }
            cx.notify();
        }
    }

    /// The Panel only exists while it has something to show; today
    /// that is the New Project or New Wristband form.
    fn panel_has_content(&self) -> bool {
        self.show_new_project_form || self.show_wristband_form
    }

    fn close_panel(&mut self) {
        if self.panel_open {
            self.panel_open = false;
            self.panel_epoch = self.panel_epoch.wrapping_add(1);
            self.panel_anim_from = self.panel_width;
        }
    }

    fn clear_wristband_form(&mut self) {
        if self.show_wristband_form {
            self.show_wristband_form = false;
            self.wristband_error = None;
            self.material_open = false;
            self.close_panel();
        }
    }

    fn toggle_panel(&mut self, cx: &mut Context<Self>) {
        if !self.panel_open && !self.panel_has_content() {
            return;
        }
        self.panel_open = !self.panel_open;
        self.panel_epoch = self.panel_epoch.wrapping_add(1);
        self.panel_anim_from = if self.panel_open {
            0.
        } else {
            self.panel_width
        };
        self.peek_panel = false;
        self.peek_since = None;
        if !self.panel_open {
            self.show_new_project_form = false;
            self.new_project_error = None;
            self.show_wristband_form = false;
            self.wristband_error = None;
            self.material_open = false;
        }
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    /// Shows the update affordance once an update check reports a newer build.
    #[allow(dead_code)]
    pub fn set_update_available(&mut self, available: bool, cx: &mut Context<Self>) {
        if self.update_available != available {
            self.update_available = available;
            cx.notify();
        }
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

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(target) = &mut self.page_focus
            && std::mem::take(&mut target.pending)
        {
            window.focus(&target.handle, cx);
        }
        let radii = window_corner_radii(window, cx);
        let shell = cx.entity();

        if self.show_splash {
            // Simple startup: the wordmark on the app background with
            // one soft diagonal shine band sweeping from the lower
            // left to the upper right and back, fading in and out
            // at the edges (sound plays from start_splash). The shine's
            // bright and dark tones derive from the background
            // color so they harmonize in either theme.
            let t = (self.startup_started.elapsed().as_secs_f32() / SPLASH_DURATION.as_secs_f32())
                .clamp(0., 1.);
            let logo_h = 52f32;
            let logo_w = logo_h * LOGO_ASPECT;
            let sweep = ((t - 0.08) / 0.84).clamp(0., 1.);
            let leg = if sweep < 0.5 {
                sweep * 2.
            } else {
                2. - sweep * 2.
            };
            let eased = leg * leg * (3. - 2. * leg);
            let edge = if t < 0.12 {
                1. - t / 0.12
            } else if t > 0.85 {
                (t - 0.85) / 0.15
            } else {
                0.
            };
            let background = cx.theme().background;
            let dark = cx.theme().mode == gpui_kit::component::theme::ThemeMode::Dark;
            let fade = 1. - edge;
            let base_l = if dark { 0.72 } else { 0.30 };
            let bright_l = (background.l + 0.82).clamp(0.05, 0.97);
            let shade_l = (background.l - 0.06).clamp(0.02, 0.97);
            // Band center x at the bottom row; each higher row shifts
            // it right, tilting the band toward the upper right.
            let band_x = -120. + eased * (logo_w + 240.);
            const ROWS: usize = 26;
            let row_h = logo_h / ROWS as f32;
            const BRIGHT: [(f32, f32); 9] = [
                (-54., 0.05),
                (-42., 0.12),
                (-30., 0.22),
                (-18., 0.32),
                (-6., 0.38),
                (6., 0.32),
                (18., 0.22),
                (30., 0.12),
                (42., 0.05),
            ];
            const SHADE: [(f32, f32); 3] = [(54., 0.16), (66., 0.10), (78., 0.05)];
            return div()
                .relative()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .bg(background)
                .child(
                    div()
                        .relative()
                        .w(px(logo_w))
                        .h(px(logo_h))
                        .overflow_hidden()
                        .child(
                            div().absolute().top_0().left_0().child(
                                svg()
                                    .path("brand/logo.svg")
                                    .w(px(logo_w))
                                    .h(px(logo_h))
                                    .text_color(Hsla {
                                        h: background.h,
                                        s: background.s,
                                        l: base_l,
                                        a: fade,
                                    }),
                            ),
                        )
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .w(px(logo_w))
                                .h(px(logo_h))
                                .flex()
                                .flex_col()
                                .children((0..ROWS).map(|i| {
                                    let y0 = i as f32 * row_h;
                                    let xc = band_x + (logo_h - y0) * 0.8;
                                    div()
                                        .relative()
                                        .w(px(logo_w))
                                        .h(px(row_h))
                                        .flex_shrink_0()
                                        .children(
                                            BRIGHT
                                                .iter()
                                                .copied()
                                                .map(|(off, alpha)| {
                                                    div()
                                                        .absolute()
                                                        .left(px(xc + off))
                                                        .w(px(12.))
                                                        .h(px(row_h))
                                                        .bg(Hsla {
                                                            h: background.h,
                                                            s: background.s,
                                                            l: bright_l,
                                                            a: alpha * fade,
                                                        })
                                                })
                                                .chain(SHADE.iter().copied().map(
                                                    |(off, alpha)| {
                                                        div()
                                                            .absolute()
                                                            .left(px(xc + off))
                                                            .w(px(12.))
                                                            .h(px(row_h))
                                                            .bg(Hsla {
                                                                h: background.h,
                                                                s: background.s,
                                                                l: shade_l,
                                                                a: alpha * fade,
                                                            })
                                                    },
                                                )),
                                        )
                                })),
                        ),
                );
        }
        let move_shell = shell.clone();
        let up_shell = shell.clone();
        let dismiss_shell = shell.clone();
        let sidebar_to = if self.sidebar_open { 256. } else { 0. };
        let sidebar_from = self.sidebar_anim_from;
        let panel_to = if self.panel_open && self.panel_has_content() {
            self.panel_width
        } else {
            0.
        };
        let panel_from = self.panel_anim_from;
        let peek_panel_width = self.panel_width;
        // GPUI has no backdrop blur; a translucent veil over the page is the
        // supported stand-in while a peek pane floats above it.
        let peek_active =
            (self.peek_sidebar && !self.sidebar_open) || (self.peek_panel && !self.panel_open);
        let peek_scrim = cx.theme().background.opacity(0.62);
        let organizers = distinct_organizers(&self.projects);
        let materials = distinct_materials(&self.wristbands);
        let detail_project_name: String = self
            .open_project
            .as_ref()
            .and_then(|id| self.projects.iter().find(|p| &p.id == id))
            .map(|project| project.name.clone())
            .unwrap_or_default();
        if self.nav_search_pending_clear {
            self.nav_search_pending_clear = false;
            self.nav_search_input
                .update(cx, |state, cx| state.set_value("", window, cx));
        }
        let nav_bar_data = NavBarData {
            can_back: !self.nav_back.is_empty(),
            can_forward: !self.nav_forward.is_empty(),
            mode: self.mode,
            section: self.section,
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
            search_hits: nav_search_results(
                &self.projects,
                &self.wristbands,
                &self.nav_search_query,
            ),
        };
        let page = PageView {
            page_focus: self.page_focus.as_ref(),
            project_transfer: &self.project_transfer,
            section: self.section,
            mode: self.mode,
            dashboard: self.dashboard.as_ref(),
            projects: &self.projects,
            range: self.chart_range,
            wristbands: &self.wristbands,
            table_page: self.table_page,
            table_selected: &self.table_selected,
            table_confirm_delete: self.table_confirm_delete,
            table_action_menu: self.table_action_menu.as_deref(),
            table_columns_open: self.table_columns_open,
            show_organizer: self.show_organizer,
            show_material: self.show_material,
            show_quantity: self.show_quantity,
            show_status: self.show_status,
            open_project: self
                .open_project
                .as_ref()
                .and_then(|id| self.projects.iter().find(|p| &p.id == id)),
            open_wristband: self
                .open_wristband
                .as_ref()
                .and_then(|id| self.wristbands.iter().find(|w| &w.id == id)),
            detail_page: self.detail_page,
            detail_selected: &self.detail_selected,
            detail_confirm_delete: self.detail_confirm_delete,
            detail_action_menu: self.detail_action_menu.as_deref(),
            detail_columns_open: self.detail_columns_open,
            detail_show_description: self.detail_show_description,
            detail_show_category: self.detail_show_category,
            detail_show_material: self.detail_show_material,
            detail_show_quantity: self.detail_show_quantity,
            detail_show_status: self.detail_show_status,
            detail_artwork: self.detail_artwork.as_ref(),
            detail_data: self.detail_data.as_ref(),
            detail_rows: &self.detail_rows,
            pending_artwork: self.pending_artwork.as_ref(),
            pending_fit: self.pending_fit,
            pending_data: self.pending_data.as_ref(),
            artwork_error: self.artwork_error,
            data_error: self.data_error.as_deref(),
            data_create_open: self.data_create_open,
            data_create_kind: self.data_create_kind,
            data_column_name_input: &self.data_column_name_input,
            data_prefix_input: &self.data_prefix_input,
            data_length_input: &self.data_length_input,
            data_digits_input: &self.data_digits_input,
            data_start_input: &self.data_start_input,
            data_value_input: &self.data_value_input,
            canvas_elements: &self.canvas_elements,
            canvas_selected: self.canvas_selected,
            canvas_preview: self.canvas_preview.as_ref(),
            canvas_problems: &self.canvas_problems,
            canvas_error: self.canvas_error.as_deref(),
            canvas_locked: self
                .detail_data
                .as_ref()
                .map(|data| data.locked)
                .unwrap_or(false),
            canvas_dirty: self.canvas_elements != self.canvas_saved,
            canvas_add_open: self.canvas_add_open,
            canvas_bounds: &self.canvas_bounds,
            canvas_x_input: &self.canvas_x_input,
            canvas_y_input: &self.canvas_y_input,
            canvas_w_input: &self.canvas_w_input,
            canvas_zoom: self.canvas_zoom,
            canvas_pan: (self.canvas_pan_x, self.canvas_pan_y),
            canvas_tool: self.canvas_tool,
            canvas_context: self.canvas_context,
            canvas_panning: self.canvas_pan_drag.is_some(),
            canvas_viewport_bounds: &self.canvas_viewport_bounds,
            canvas_editor_bounds: &self.canvas_editor_bounds,
            wizard_step: self.wizard_step,
            merge_preview: self.merge_preview.as_ref(),
            merge_problems: &self.merge_problems,
            print_busy: self.printing.is_some(),
            reprint_sheet_input: &self.reprint_sheet_input,
            merge_plan: self.merge_plan.as_ref(),
            merge_error: self.merge_error.as_deref().or_else(|| {
                self.open_wristband
                    .as_ref()
                    .and_then(|id| self.print_outcomes.get(id)?.as_ref().err())
                    .map(String::as_str)
            }),
            merge_result: self
                .open_wristband
                .as_ref()
                .and_then(|id| self.print_outcomes.get(id)?.as_ref().ok())
                .map(String::as_str),
        };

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
                    this.drag_canvas_to(position, cx);
                    this.pan_canvas_to(position, cx);
                    this.track_edge_hover(x, y, width, height, cx);
                });
            })
            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                up_shell.update(cx, |this, cx| {
                    this.end_panel_resize(cx);
                    this.end_canvas_drag(window, cx);
                    this.end_canvas_pan();
                });
            })
            .on_mouse_down(MouseButton::Left, move |_, _window, cx| {
                dismiss_shell.update(cx, |this, cx| this.dismiss_menus(cx));
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(TITLE_BAR_H)
                    .flex_shrink_0()
                    .bg(cx.theme().background)
                    .border_b_1()
                    .border_color(cx.theme().title_bar_border)
                    .rounded_tl(radii.top_left)
                    .rounded_tr(radii.top_right)
                    .child(
                        div()
                            .id("title-bar-brand")
                            .flex()
                            .items_center()
                            .flex_shrink_0()
                            .h_full()
                            .pl(px(8.))
                            .window_control_area(WindowControlArea::Drag)
                            .child(
                                svg()
                                    .path("brand/logo.svg")
                                    .w(BRAND_SIZE.0)
                                    .h(BRAND_SIZE.1)
                                    .text_color(cx.theme().foreground),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_shrink_0()
                            .h_full()
                            .pl(px(8.))
                            .child(mode_select(self.mode, self.mode_menu_open, cx, &shell)),
                    )
                    .child(
                        div()
                            .id("title-bar-drag")
                            .flex()
                            .items_center()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(title_bar_actions(
                        window,
                        cx,
                        &self.tooltip,
                        self.update_available,
                        self.theme,
                        &shell,
                        self.avatar_menu_open,
                        self.notifications_open,
                        self.sidebar_open,
                        self.panel_open,
                    )),
            )
            .child(nav_bar(nav_bar_data, cx, &shell, &self.tooltip))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        div()
                            .id("sidebar-pane")
                            .h_full()
                            .flex_shrink_0()
                            .overflow_hidden()
                            .child(workspace_sidebar(
                                self.section,
                                self.mode,
                                &self.projects,
                                cx,
                                &shell,
                            ))
                            .with_animation(
                                format!("sidebar-pane-width-{}", self.sidebar_epoch),
                                Animation::new(Duration::from_millis(220))
                                    .with_easing(ease_out_quint()),
                                move |this, delta| {
                                    this.w(px(sidebar_from + (sidebar_to - sidebar_from) * delta))
                                },
                            ),
                    )
                    .child(workspace_page(&page, cx, &shell))
                    .child(
                        div()
                            .id("panel-pane")
                            .h_full()
                            .flex_shrink_0()
                            .overflow_hidden()
                            .child(workspace_panel(
                                self.mode,
                                self.show_new_project_form,
                                &self.project_name_input,
                                &self.project_description_input,
                                &self.project_organizer_input,
                                &organizers,
                                self.organizer_open,
                                self.new_project_error.as_deref(),
                                self.show_wristband_form,
                                &self.wristband_name_input,
                                &self.wristband_description_input,
                                &self.wristband_category_input,
                                &self.wristband_material_input,
                                &self.wristband_quantity_input,
                                &materials,
                                self.material_open,
                                self.wristband_error,
                                &detail_project_name,
                                self.panel_width,
                                cx,
                                &shell,
                            ))
                            .with_animation(
                                format!(
                                    "panel-pane-width-{}-{}",
                                    self.panel_epoch,
                                    self.panel_width.to_bits()
                                ),
                                Animation::new(Duration::from_millis(220))
                                    .with_easing(ease_out_quint()),
                                move |this, delta| {
                                    this.w(px(panel_from + (panel_to - panel_from) * delta))
                                },
                            ),
                    ),
            )
            .child(
                StatusBar::new()
                    .bg(cx.theme().background)
                    .border_color(cx.theme().title_bar_border)
                    .px(px(8.))
                    .left(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(connection_indicator(cx, &self.tooltip))
                            .child(self.status_context.clone()),
                    )
                    .right(self.version.clone()),
            )
            .when(peek_active, |this| {
                this.child(
                    deferred(fade_in(
                        div()
                            .id("peek-scrim")
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(TITLE_BAR_H + NAV_BAR_H)
                            .bottom(px(28.))
                            .bg(peek_scrim),
                        "peek-scrim-fade",
                    ))
                    .with_priority(2),
                )
            })
            .when(self.peek_sidebar && !self.sidebar_open, |this| {
                this.child(
                    deferred(
                        div()
                            .absolute()
                            .left_0()
                            .top(TITLE_BAR_H + NAV_BAR_H)
                            .bottom(px(28.))
                            .overflow_hidden()
                            .child(workspace_sidebar(
                                self.section,
                                self.mode,
                                &self.projects,
                                cx,
                                &shell,
                            ))
                            .with_animation(
                                "peek-sidebar-slide",
                                Animation::new(Duration::from_millis(180))
                                    .with_easing(ease_out_quint()),
                                |this, delta| this.w(px(256. * delta)),
                            ),
                    )
                    .with_priority(3),
                )
            })
            .when(self.peek_panel && !self.panel_open, |this| {
                this.child(
                    deferred(
                        div()
                            .absolute()
                            .right_0()
                            .top(TITLE_BAR_H + NAV_BAR_H)
                            .bottom(px(28.))
                            .overflow_hidden()
                            .child(workspace_panel(
                                self.mode,
                                self.show_new_project_form,
                                &self.project_name_input,
                                &self.project_description_input,
                                &self.project_organizer_input,
                                &organizers,
                                self.organizer_open,
                                self.new_project_error.as_deref(),
                                self.show_wristband_form,
                                &self.wristband_name_input,
                                &self.wristband_description_input,
                                &self.wristband_category_input,
                                &self.wristband_material_input,
                                &self.wristband_quantity_input,
                                &materials,
                                self.material_open,
                                self.wristband_error,
                                &detail_project_name,
                                self.panel_width,
                                cx,
                                &shell,
                            ))
                            .with_animation(
                                "peek-panel-slide",
                                Animation::new(Duration::from_millis(180))
                                    .with_easing(ease_out_quint()),
                                move |this, delta| this.w(px(peek_panel_width * delta)),
                            ),
                    )
                    .with_priority(3),
                )
            })
            .child(self.tooltip.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{Bounds, TestAppContext, WindowBounds, WindowOptions};
    use kemxtri_host::state::AppState;
    use std::sync::{Arc, Mutex};

    fn test_state(dir: &std::path::Path) -> Arc<AppState> {
        std::fs::create_dir_all(dir).unwrap();
        let mut conn = kemxtri_host::db::open_database(&dir.join("kemxtri.db")).unwrap();
        kemxtri_host::db::migrate(
            &mut conn,
            &kemxtri_host::db::all_migrations(),
            &kemxtri_kernel::clock::SystemClock,
        )
        .unwrap();
        Arc::new(AppState {
            db: Mutex::new(conn),
            data_dir: dir.to_path_buf(),
            assets_dir: dir.join("assets"),
            generation: Default::default(),
            pending_files: Default::default(),
        })
    }

    async fn operator_window(
        service: Service,
        dir: &Path,
        height: f32,
        cx: &mut TestAppContext,
    ) -> (gpui_kit::AnyWindowHandle, Entity<Shell>) {
        let settings_path = dir.join("settings.json");
        cx.update(gpui_kit::init);
        cx.update(move |cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                        Default::default(),
                        gpui_kit::size(px(1280.), px(height)),
                    ))),
                    ..gpui_kit::component::TitleBar::window_options()
                },
                cx,
                |window, cx| {
                    cx.new(|cx| Shell::new(window, cx, service, settings_path, ThemeChoice::Light))
                },
            )
        })
        .await
        .expect("open operator window")
    }

    fn tab_to(window: &mut Window, id: &str, cx: &mut App) {
        let id: SharedString = id.to_owned().into();
        for _ in 0..100 {
            if window.find(id.clone()).focused() == Some(true) {
                return;
            }
            window.press("tab", cx);
        }
        panic!("Tab did not reach {id}");
    }

    #[gpui_kit::test]
    async fn operator_selects_a_single_reprint_from_the_window(cx: &mut TestAppContext) {
        use gpui_kit::test::TestAppContextExt as _;
        use kemxtri_engine::raster::{HayroRasterizer, Rasterizer};
        use kemxtri_engine::wristband::{WristbandScene, render_wristband_pdf};
        let fixture = tempfile::tempdir().unwrap();
        let dir = fixture.path();
        let service = Service::new(test_state(dir));
        let project = service
            .create_project("Gate".into(), String::new(), String::new())
            .unwrap();
        let band = service
            .create_wristband(
                &project.id,
                WristbandInput {
                    name: "Friday".into(),
                    category: "Day".into(),
                    description: String::new(),
                    material: "Tyvek".into(),
                    quantity: 65,
                    security_cut: SecurityCutDto::Left,
                },
            )
            .unwrap();
        let artwork = dir.join("template.pdf");
        std::fs::write(
            &artwork,
            render_wristband_pdf(&WristbandScene::default(), false).unwrap(),
        )
        .unwrap();
        let artwork = artwork.to_str().unwrap();
        service.inspect_artwork(artwork).unwrap();
        service.import_artwork(&band.id, artwork, None).unwrap();
        let csv = dir.join("tickets.csv");
        let rows: Vec<_> = (1..=65).map(|n| format!("{n:06}")).collect();
        std::fs::write(&csv, format!("Code\n{}", rows.join("\n"))).unwrap();
        let csv = csv.to_str().unwrap();
        service.preview_data_file(csv).unwrap();
        service.import_data_file(&band.id, csv, true).unwrap();
        let (handle, shell) = operator_window(service.clone(), dir, 1700., cx).await;
        shell.update(cx, |s, cx| s.set_mode(WorkspaceMode::Studio, cx));

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            tab_to(window, &format!("projects-row-check-{}", project.id), cx);
            window.press("space", cx);
            assert!(shell.read(cx).table_selected.contains(&project.id));
            tab_to(window, &format!("projects-row-open-{}", project.id), cx);
            window.press("enter", cx);
            assert_eq!(shell.read(cx).open_project.as_ref(), Some(&project.id));
            tab_to(window, &format!("detail-row-check-{}", band.id), cx);
            window.press("space", cx);
            assert!(shell.read(cx).detail_selected.contains(&band.id));
            tab_to(window, &format!("detail-row-open-{}", band.id), cx);
            window.press("enter", cx);
            assert_eq!(shell.read(cx).open_wristband.as_ref(), Some(&band.id));
        })
        .unwrap();

        cx.update_window(handle, |_, window, cx| {
            window.click(("wizard-step", 3usize), cx);
            assert_eq!(window.find("wristband-merge-run").disabled(), Some(true));
            window.click(("wizard-step", 2usize), cx);
            window.click("canvas-add-element", cx);
            window.click("canvas-add-print.qr-Code", cx);
            assert!(
                !shell.read(cx).canvas_elements.is_empty(),
                "QR preset did not reach the canvas: {:?}",
                shell.read(cx).canvas_error
            );
            assert!(shell.read(cx).canvas_saved.is_empty());
            window.click(("wizard-step", 3usize), cx);
            assert_eq!(shell.read(cx).wizard_step, WizardStep::Preview);
            assert_eq!(service.canvas_layout(&band.id).unwrap().elements.len(), 1);
            window.click(("wizard-step", 2usize), cx);
            window.click("canvas-add-element", cx);
            window.click("canvas-add-print.text-Code", cx);
            assert_eq!(shell.read(cx).canvas_elements.len(), 2);
            window.click("wizard-continue", cx);
            assert_eq!(service.canvas_layout(&band.id).unwrap().elements.len(), 2);
            assert_eq!(shell.read(cx).wizard_step, WizardStep::Preview);
            window.click("wristband-merge-run", cx);
            assert_eq!(window.find("wristband-merge-run").disabled(), Some(true));
        })
        .unwrap();
        let output = dir.join("batch");
        std::fs::create_dir(&output).unwrap();
        cx.simulate_path_prompt_response(|opts| {
            assert!(opts.directories);
            Some(vec![output.clone()])
        });
        cx.wait_for(handle, Duration::from_secs(5), |_, cx| {
            shell.read(cx).printing.is_none()
        })
        .await;
        shell.read_with(cx, |s, _| {
            assert!(s.print_outcomes[&band.id].is_ok(), "{:?}", s.print_outcomes);
            assert!(s.detail_data.as_ref().unwrap().locked);
            assert_eq!(s.merge_plan.as_ref().unwrap().reprint_sheets, Some(3));
        });
        cx.update_window(handle, |_, window, cx| {
            let input = shell.read(cx).reprint_sheet_input.clone();
            input.update(cx, |i, cx| i.set_value("4", window, cx));
            window.click("wristband-reprint-sheet", cx);
            assert!(shell.read(cx).merge_error.is_some());
            input.update(cx, |i, cx| i.set_value("3", window, cx));
            window.click("wristband-reprint-sheet", cx);
        })
        .unwrap();
        let replacement = dir.join("replacement");
        std::fs::create_dir(&replacement).unwrap();
        cx.simulate_path_prompt_response(|_| Some(vec![replacement.clone()]));
        cx.wait_for(handle, Duration::from_secs(5), |_, cx| {
            shell.read(cx).printing.is_none()
        })
        .await;
        let full = std::fs::read(output.join("Gate-Friday.pdf")).unwrap();
        let single = std::fs::read(replacement.join("Gate-Friday sheet 3.pdf")).unwrap();
        assert_eq!(std::fs::read_dir(&replacement).unwrap().count(), 1);
        assert_eq!(
            kemxtri_engine::inspect::inspect_pdf(&single)
                .unwrap()
                .page_count,
            1
        );
        assert!(
            HayroRasterizer.render_png(&full, 2, 1000).unwrap()
                == HayroRasterizer.render_png(&single, 0, 1000).unwrap()
        );
        assert!(shell.read_with(cx, |s, _| {
            s.print_outcomes[&band.id]
                .as_ref()
                .unwrap()
                .contains("sheet 3.pdf")
        }));
        shell.update(cx, |s, cx| s.go_back_nav(cx));
        let band_button: SharedString = format!("detail-row-open-{}", band.id).into();
        cx.wait_for(handle, Duration::from_secs(1), |w, _| {
            w.find(band_button.clone()).focused() == Some(true)
        })
        .await;
    }

    #[gpui_kit::test]
    async fn operator_reviews_a_project_before_replacing_it(cx: &mut TestAppContext) {
        use gpui_kit::test::TestAppContextExt as _;
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let service = Service::new(test_state(dir));
        let project = service
            .create_project("Gate".into(), String::new(), String::new())
            .unwrap();
        let (handle, shell) = operator_window(service.clone(), dir, 1600., cx).await;
        shell.update(cx, |s, cx| {
            s.set_mode(WorkspaceMode::Studio, cx);
            s.open_project(project.id.clone(), cx);
        });
        cx.update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            w.click("project-export", cx);
        })
        .unwrap();
        let file = dir.join("Gate.kemxtri");
        cx.simulate_new_path_selection(|_| Some(file.clone()));
        cx.wait_for(handle, Duration::from_secs(5), |_, cx| {
            !shell.read(cx).project_transfer.pending()
        })
        .await;
        assert!(file.is_file());
        service
            .create_wristband(
                &project.id,
                WristbandInput {
                    name: "Later addition".into(),
                    description: String::new(),
                    category: "Day".into(),
                    material: "Tyvek".into(),
                    quantity: 1,
                    security_cut: SecurityCutDto::Left,
                },
            )
            .unwrap();
        shell.update(cx, |s, cx| s.go_back_nav(cx));
        for confirm in [false, true] {
            cx.update_window(handle, |_, w, cx| {
                w.render_frame(cx);
                w.click("project-import", cx);
            })
            .unwrap();
            cx.simulate_path_prompt_response(|opts| {
                assert!(opts.files && !opts.directories);
                Some(vec![file.clone()])
            });
            cx.wait_for(handle, Duration::from_secs(5), |_, cx| {
                matches!(shell.read(cx).project_transfer, ProjectTransfer::Review(..))
            })
            .await;
            shell.read_with(cx, |s, _| {
                let ProjectTransfer::Review(_, info) = &s.project_transfer else {
                    unreachable!()
                };
                assert!(info.exists && info.wristbands == 0);
                assert_eq!(info.existing_name.as_deref(), Some("Gate"));
            });
            assert_eq!(service.list_wristbands(&project.id).unwrap().len(), 1);
            cx.update_window(handle, |_, w, cx| {
                w.click(
                    if confirm {
                        "confirm-project-import"
                    } else {
                        "cancel-project-import"
                    },
                    cx,
                )
            })
            .unwrap();
            cx.wait_for(handle, Duration::from_secs(5), |_, cx| {
                !shell.read(cx).project_transfer.pending()
            })
            .await;
        }
        assert!(service.list_wristbands(&project.id).unwrap().is_empty());
        shell.read_with(cx, |s, _| {
            assert!(matches!(
                s.project_transfer,
                ProjectTransfer::Finished(Ok(_))
            ));
            assert_eq!(s.open_project.as_ref(), Some(&project.id));
        });
    }

    #[gpui_kit::test]
    async fn three_part_shell_opens_and_toggles(cx: &mut TestAppContext) {
        let dir = std::env::temp_dir().join(format!("kemxtri-ui-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let service = Service::new(test_state(&dir));
        let (handle, shell) = operator_window(service, &dir, 800., cx).await;

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
        })
        .unwrap();

        shell.read_with(cx, |s, _| {
            assert!(s.sidebar_open);
            assert!(!s.panel_open);
            assert_eq!(s.panel_width, PANEL_MAX_WIDTH);
            assert_eq!(s.section, SidebarSection::Projects);
            assert_eq!(s.mode, WorkspaceMode::Team);
            assert!(!s.mode_menu_open);
            assert_eq!(s.status_context.as_ref(), "Team");
        });

        cx.dispatch_keystroke(handle, gpui_kit::Keystroke::parse("ctrl-shift-e").unwrap());
        shell.read_with(cx, |s, _| assert!(!s.sidebar_open));
        cx.dispatch_keystroke(handle, gpui_kit::Keystroke::parse("ctrl-shift-r").unwrap());
        // No Panel content yet, so the keybind cannot open it.
        shell.read_with(cx, |s, _| assert!(!s.panel_open));
        cx.dispatch_keystroke(handle, gpui_kit::Keystroke::parse("ctrl-shift-e").unwrap());
        cx.dispatch_keystroke(handle, gpui_kit::Keystroke::parse("ctrl-shift-r").unwrap());
        shell.read_with(cx, |s, _| {
            assert!(s.sidebar_open);
            assert!(!s.panel_open);
        });

        cx.update_window(handle, |_, window, cx| {
            shell.update(cx, |s, cx| {
                s.open_new_project_form(window, cx);
                s.project_name_input
                    .update(cx, |input, cx| input.set_value("X".repeat(121), window, cx));
                s.create_project_from_form(window, cx);
                assert!(s.new_project_error.as_deref().unwrap().contains("120"));
                assert!(
                    s.project_name_input
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(window)
                );
                s.project_name_input
                    .update(cx, |state, cx| state.set_value("Form Project", window, cx));
                s.project_description_input
                    .update(cx, |state, cx| state.set_value("Form Desc", window, cx));
                s.project_organizer_input
                    .update(cx, |state, cx| state.set_value("Form Org", window, cx));
                s.create_project_from_form(window, cx);
            });
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
        })
        .unwrap();

        shell.read_with(cx, |s, _| {
            assert!(!s.panel_open);
            assert!(!s.show_new_project_form);
            assert_eq!(s.projects.len(), 1);
            assert_eq!(s.projects[0].name, "Form Project");
            assert_eq!(s.projects[0].description, "Form Desc");
            assert_eq!(s.projects[0].organizer, "Form Org");
            assert_eq!(s.table_selected.len(), 1);
        });

        let created_id = shell.read_with(cx, |s, _| s.projects[0].id.clone());
        shell.update(cx, |s, cx| s.set_mode(WorkspaceMode::Studio, cx));
        shell.update(cx, |s, cx| s.open_project(created_id.clone(), cx));
        shell.read_with(cx, |s, _| assert!(s.open_project.is_some()));

        cx.update_window(handle, |_, window, cx| {
            shell.update(cx, |s, cx| {
                s.open_wristband_form(window, cx);
                assert!(s.show_wristband_form);
                s.wristband_name_input
                    .update(cx, |state, cx| state.set_value("New Band", window, cx));
                s.wristband_category_input
                    .update(cx, |state, cx| state.set_value("Wristband", window, cx));
                s.wristband_material_input
                    .update(cx, |state, cx| state.set_value("Art Paper", window, cx));
                s.wristband_quantity_input
                    .update(cx, |state, cx| state.set_value("25", window, cx));
                s.create_wristband_from_form(window, cx);
            });
        })
        .unwrap();
        shell.read_with(cx, |s, _| {
            assert!(!s.show_wristband_form);
            assert!(!s.panel_open);
            assert_eq!(
                s.wristbands
                    .iter()
                    .filter(|w| w.project_id == created_id)
                    .count(),
                1
            );
        });
        let created_wristband_id = shell.read_with(cx, |s, _| s.wristbands[0].id.clone());
        shell.update(cx, |s, cx| s.open_wristband(created_wristband_id, cx));
        shell.read_with(cx, |s, _| assert!(s.open_wristband.is_some()));
        cx.update_window(handle, |_, window, cx| {
            shell.update(cx, |s, cx| {
                s.data_column_name_input
                    .update(cx, |state, cx| state.set_value("Code", window, cx));
                s.create_data_from_form(cx);
            });
        })
        .unwrap();
        shell.read_with(cx, |s, _| {
            assert_eq!(s.detail_data.as_ref().map(|d| d.row_count), Some(25));
        });

        // Back/Forward walk the page history: wristband -> project
        // -> wristband -> project -> list.
        shell.update(cx, |s, cx| s.go_back_nav(cx));
        shell.read_with(cx, |s, _| {
            assert!(s.open_wristband.is_none());
            assert!(s.open_project.is_some());
        });

        shell.update(cx, |s, cx| s.go_forward_nav(cx));
        shell.read_with(cx, |s, _| assert!(s.open_wristband.is_some()));

        shell.update(cx, |s, cx| s.go_back_nav(cx));
        shell.update(cx, |s, cx| s.go_back_nav(cx));
        shell.read_with(cx, |s, _| assert!(s.open_project.is_none()));

        // History never crosses a mode boundary: at the Studio
        // list, further Back stays in Studio (it cannot return
        // to the Team location the test started from).
        shell.update(cx, |s, cx| s.go_back_nav(cx));
        shell.read_with(cx, |s, _| {
            assert!(s.open_project.is_none());
            assert_eq!(s.mode, WorkspaceMode::Studio);
            assert!(s.nav_back.is_empty());
        });

        shell.update(cx, |s, cx| {
            s.begin_panel_resize(1000., cx);
            s.resize_panel_to(900., cx);
        });
        shell.read_with(cx, |s, _| assert_eq!(s.panel_width, 512.));

        shell.update(cx, |s, cx| s.resize_panel_to(1100., cx));
        shell.read_with(cx, |s, _| assert_eq!(s.panel_width, 412.));

        shell.update(cx, |s, cx| s.end_panel_resize(cx));
        shell.read_with(cx, |s, _| assert_eq!(s.panel_width, 384.));

        shell.update(cx, |s, cx| {
            s.begin_panel_resize(1100., cx);
            s.resize_panel_to(1400., cx);
            s.end_panel_resize(cx);
        });
        shell.read_with(cx, |s, _| {
            assert_eq!(s.panel_width, 256.);
            assert!(!s.panel_resizing);
        });

        // Peek needs a dwell: close the (default-open) Sidebar first,
        // then the first hover only arms the timer.
        shell.update(cx, |s, cx| s.toggle_sidebar(cx));
        shell.update(cx, |s, cx| s.track_edge_hover(5., 400., 1440., 900., cx));
        shell.read_with(cx, |s, _| {
            assert!(!s.sidebar_open);
            assert!(!s.peek_sidebar);
            assert!(s.peek_since.is_some());
        });
        shell.update(cx, |s, _cx| {
            if let Some((_, since)) = &mut s.peek_since {
                *since = Instant::now() - Duration::from_secs(2);
            }
        });
        shell.update(cx, |s, cx| s.track_edge_hover(5., 400., 1440., 900., cx));
        shell.read_with(cx, |s, _| {
            assert!(!s.sidebar_open);
            assert!(s.peek_sidebar);
        });

        shell.update(cx, |s, cx| s.track_edge_hover(300., 400., 1440., 900., cx));
        shell.read_with(cx, |s, _| assert!(!s.peek_sidebar));

        shell.update(cx, |s, cx| s.track_edge_hover(1435., 400., 1440., 900., cx));
        shell.read_with(cx, |s, _| {
            assert!(!s.panel_open);
            // No Panel content, so the right edge neither arms nor peeks.
            assert!(!s.peek_panel);
            assert!(s.peek_since.is_none());
        });

        shell.update(cx, |s, cx| s.track_edge_hover(1000., 400., 1440., 900., cx));
        shell.read_with(cx, |s, _| assert!(!s.peek_panel));

        shell.update(cx, |s, cx| s.toggle_sidebar(cx));

        shell.update(cx, |s, cx| {
            s.toggle_mode_menu(cx);
            s.set_mode(WorkspaceMode::Team, cx);
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
        })
        .unwrap();

        shell.read_with(cx, |s, _| {
            assert_eq!(s.mode, WorkspaceMode::Team);
            assert!(!s.mode_menu_open);
            assert_eq!(s.status_context.as_ref(), "Team");
        });

        shell.update(cx, |s, cx| {
            s.open_section(SidebarSection::CodeRegistry, cx);
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
        })
        .unwrap();

        shell.read_with(cx, |s, _| {
            assert_eq!(s.section, SidebarSection::CodeRegistry);
            assert_eq!(s.mode, WorkspaceMode::Studio);
            assert_eq!(s.status_context.as_ref(), "Code Registry");
        });

        shell.update(cx, |s, _cx| {
            s.avatar_menu_open = true;
            s.notifications_open = true;
            s.mode_menu_open = true;
            s.table_action_menu = Some("project-1".into());
        });
        shell.update(cx, |s, cx| s.dismiss_menus(cx));
        shell.read_with(cx, |s, _| {
            assert!(!s.avatar_menu_open);
            assert!(!s.notifications_open);
            assert!(!s.mode_menu_open);
            assert!(s.table_action_menu.is_none());
        });

        shell.update(cx, |s, cx| {
            s.toggle_sidebar(cx);
            s.toggle_panel(cx);
            s.open_section(SidebarSection::History, cx);
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
        })
        .unwrap();

        shell.read_with(cx, |s, _| {
            assert!(!s.sidebar_open);
            assert!(!s.panel_open);
            assert_eq!(s.section, SidebarSection::History);
        });

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dashboard_overview_aggregates_materials_and_sheets() {
        let dir =
            std::env::temp_dir().join(format!("kemxtri-dashboard-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        let state = test_state(&dir);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let day = 86_400_000i64;
        let conn = state.lock_db().unwrap();
        conn.execute_batch(&format!(
            r#"
            INSERT INTO projects_projects (id, name, description, created_at_ms, updated_at_ms) VALUES
                ('11111111-1111-4111-8111-111111111111', 'Event Alpha', '', {now}, {now}),
                ('22222222-2222-4222-8222-222222222222', 'Event Beta', '', {now}, {now}),
                ('33333333-3333-4333-8333-333333333333', 'Event Gamma', '', {now}, {now});
            INSERT INTO projects_wristbands
                (id, project_id, name, name_key, category, quantity, security_cut, status,
                 created_at_ms, updated_at_ms, description, material)
            VALUES
                ('44444444-4444-4444-8444-444444444441', '11111111-1111-4111-8111-111111111111', 'Art Paper 500', 'art paper 500', 'Wristband', 500, 'left', 'in_progress', {d1}, {d1}, '', 'Art Paper'),
                ('44444444-4444-4444-8444-444444444442', '11111111-1111-4111-8111-111111111111', 'LMO Paper 300', 'lmo paper 300', 'Wristband', 300, 'left', 'ready_to_export', {d5}, {d5}, '', 'LMO Paper'),
                ('44444444-4444-4444-8444-444444444443', '22222222-2222-4222-8222-222222222222', 'Tyvek Paper 800', 'tyvek paper 800', 'Wristband', 800, 'left', 'exported', {d20}, {d20}, '', 'Tyvek Paper'),
                ('44444444-4444-4444-8444-444444444444', '22222222-2222-4222-8222-222222222222', 'Art Paper 200', 'art paper 200', 'Wristband', 200, 'left', 'exported', {d45}, {d45}, '', 'Art Paper'),
                ('44444444-4444-4444-8444-444444444445', '33333333-3333-4333-8333-333333333333', 'LMO Paper 150', 'lmo paper 150', 'Wristband', 150, 'left', 'exported', {d80}, {d80}, '', 'LMO Paper'),
                ('44444444-4444-4444-8444-444444444446', '33333333-3333-4333-8333-333333333333', 'Tyvek Paper 50', 'tyvek paper 50', 'Wristband', 50, 'left', 'in_progress', {d3}, {d3}, '', 'Tyvek Paper'),
                ('44444444-4444-4444-8444-444444444447', '33333333-3333-4333-8333-333333333333', 'Old Art Paper 900', 'old art paper 900', 'Wristband', 900, 'left', 'exported', {d120}, {d120}, '', 'Art Paper');
            INSERT INTO export_runs
                (id, wristband_id, project_id, scope, first_row, last_row, first_sheet, last_sheet,
                 generated_at_ms)
            VALUES
                ('55555555-5555-4555-8555-555555555551', '44444444-4444-4444-8444-444444444441', '11111111-1111-4111-8111-111111111111', 'all', 1, 100, 1, 10, {d2}),
                ('55555555-5555-4555-8555-555555555552', '44444444-4444-4444-8444-444444444443', '22222222-2222-4222-8222-222222222222', 'all', 1, 50, 1, 5, {d40});
            "#,
            d1 = now - day,
            d2 = now - 2 * day,
            d3 = now - 3 * day,
            d5 = now - 5 * day,
            d20 = now - 20 * day,
            d40 = now - 40 * day,
            d45 = now - 45 * day,
            d80 = now - 80 * day,
            d120 = now - 120 * day,
        ))
        .unwrap();
        drop(conn);

        let service = Service::new(state);
        let overview = service.dashboard().unwrap();
        assert_eq!(service.list_projects().unwrap().len(), 3);
        assert_eq!(overview.total_projects, 3);
        assert_eq!(overview.active_projects, 2);
        assert_eq!(overview.wristbands_in_progress, 2);
        assert_eq!(overview.total_sheets, 15);
        assert_eq!(overview.sheets_exported_last_30_days, 10);
        let totals: std::collections::BTreeMap<&str, u32> =
            overview
                .material_days
                .iter()
                .fold(Default::default(), |mut totals, row| {
                    *totals.entry(row.material.as_str()).or_default() += row.wristbands;
                    totals
                });
        assert_eq!(totals.get("Art Paper"), Some(&700));
        assert_eq!(totals.get("LMO Paper"), Some(&450));
        assert_eq!(totals.get("Tyvek Paper"), Some(&850));
        assert!(
            !overview
                .material_days
                .iter()
                .any(|row| row.material.trim().is_empty())
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
