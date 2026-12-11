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
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::sidebar::{Sidebar, SidebarMenu, SidebarMenuItem};

mod artwork;
mod canvas;
mod data;
mod deletion;
mod printing;
mod records;
mod tables;
use gpui_kit::component::button::{
    Button, ButtonVariants as _, Toggle, ToggleGroup, ToggleVariants as _,
};
use gpui_kit::component::chart::AreaChart;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::input::{
    Input, InputEvent, InputGroup, InputState, Textarea, TextareaState,
};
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
use tables::{Column, TableKind, TableState};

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

#[derive(Clone, Copy)]
enum WristbandFile {
    Artwork,
    Data,
}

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

fn appearance_menu(shell: &Entity<Shell>, theme: ThemeChoice) -> impl IntoElement {
    let shell = shell.clone();
    Button::new("appearance-menu")
        .ghost()
        .small()
        .icon(theme_icon(theme))
        .accessibility_label(control_label("settings.theme"))
        .tooltip(control_label("settings.theme"))
        .dropdown_menu(move |mut menu, _, _| {
            for choice in [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark] {
                let shell = shell.clone();
                menu = menu.item(
                    PopupMenuItem::new(theme_label(choice))
                        .checked(choice == theme)
                        .on_click(move |_, window, cx| {
                            shell.update(cx, |s, cx| s.set_theme(choice, window, cx))
                        }),
                );
            }
            menu
        })
}

fn workspace_sidebar(
    section: SidebarSection,
    projects: &[ProjectDto],
    _cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let mut recent: Vec<_> = projects.iter().collect();
    recent.sort_by(|a, b| b.updated_at_ms.total_cmp(&a.updated_at_ms));
    recent.truncate(5);
    let mut menu = SidebarMenu::new().children(
        [
            (SidebarSection::Projects, "sidebar-projects"),
            (SidebarSection::CodeRegistry, "sidebar-code-registry"),
            (SidebarSection::History, "sidebar-history"),
        ]
        .map(|(item, id)| {
            let shell = shell.clone();
            SidebarMenuItem::new(control_label(item.title_key()))
                .id(id)
                .icon(item.icon())
                .active(item == section)
                .on_click(move |_, _, cx| shell.update(cx, |s, cx| s.open_section(item, cx)))
        }),
    );
    if !recent.is_empty() {
        menu = menu.child(
            SidebarMenuItem::new(control_label("sidebar.recent"))
                .id("sidebar-recent")
                .default_open(true)
                .children(recent.into_iter().map(|project| {
                    let id = project.id.clone();
                    let shell = shell.clone();
                    SidebarMenuItem::new(project.name.clone())
                        .id(SharedString::from(format!("sidebar-recent-{id}")))
                        .on_click(move |_, _, cx| {
                            shell.update(cx, |s, cx| s.open_project(id.clone(), cx))
                        })
                })),
        );
    }
    Sidebar::new("app-sidebar")
        .w(SIDE_PANE_WIDTH)
        .h_full()
        .child(menu)
}

fn section_header(
    title: SharedString,
    description: Option<SharedString>,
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

struct MetricCardData {
    id: &'static str,
    label: SharedString,
    value: u32,
    change: Option<(SharedString, bool)>,
    trend: SharedString,
    note: SharedString,
}

fn rate_badge(current: f64, previous: f64) -> Option<(SharedString, bool)> {
    if previous == 0.0 || current == previous {
        return None;
    }
    let rate = (current - previous) / previous * 100.0;
    let text = format!(
        "{}{}%",
        if rate >= 0.0 { "+" } else { "-" },
        i18n::format_fixed(Lang::En, rate.abs(), 1)
    );
    Some((text.into(), rate > 0.0))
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
                .when_some(card.change.as_ref(), |header, (label, up)| {
                    header.child(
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
                                Icon::new(if *up {
                                    CatalogIcon::ArrowUpRight
                                } else {
                                    CatalogIcon::ArrowDownRight
                                })
                                .xsmall(),
                            )
                            .child(label.clone()),
                    )
                }),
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
            Some(subtitle),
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

fn projects_table_toolbar(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let actions = TableKind::Projects.actions(view.project_table, shell);

    div().w_full().pb(px(16.)).child(section_header(
        control_label("projects.table.title"),
        None,
        actions,
        cx,
    ))
}

fn projects_table_row(
    row: &ProjectTableRow,
    view: &PageView,
    last: bool,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let border = cx.theme().border;
    let hover = cx.theme().secondary_hover;
    let selected_bg = cx.theme().secondary_active;
    let muted = cx.theme().muted_foreground;
    let selected = view.project_table.selected.contains(&row.id);
    let open_shell = shell.clone();
    let open_id = row.id.clone();

    div()
        .id(SharedString::from(format!("projects-row-{}", row.id)))
        .flex()
        .items_center()
        .h(px(52.))
        .px_4()
        .gap_3()
        .when(selected, move |this| this.bg(selected_bg))
        .hover(move |style| style.bg(hover))
        .when(!last, move |this| this.border_b_1().border_color(border))
        .child(TableKind::Projects.row_checkbox(&row.id, &row.name, selected, shell))
        .child(
            Button::new(SharedString::from(format!("projects-row-open-{}", row.id)))
                .when_some(
                    view.page_focus.filter(|f| f.id == row.id),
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
        .when(view.project_table.shows(Column::Organizer), |this| {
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
        .when(view.project_table.shows(Column::Material), |this| {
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
        .when(view.project_table.shows(Column::Quantity), |this| {
            this.child(table_number_cell(row.quantity.clone(), px(100.), cx))
        })
        .when(view.project_table.shows(Column::Status), |this| {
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
        .child(deletion::row_delete(
            TableKind::Projects,
            &row.id,
            &row.name,
            shell,
        ))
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

fn projects_table_card(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let rows = project_table_rows(view.projects, view.wristbands);
    let total_rows = rows.len();
    let visible = view.project_table.visible_rows(&rows);
    let ids = visible.iter().map(|row| row.id.clone()).collect();
    let muted = cx.theme().muted_foreground;

    div()
        .id("projects-table")
        .flex()
        .flex_col()
        .w_full()
        .child(projects_table_toolbar(view, cx, shell))
        .when(
            !matches!(view.project_transfer, ProjectTransfer::Idle),
            |this| this.child(project_transfer_feedback(view.project_transfer, cx, shell)),
        )
        .child(
            div()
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
                            .h(px(100.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .text_color(muted)
                            .child(control_label("projects.table.emptyState")),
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
                                    .children(visible.iter().enumerate().map(|(ix, row)| {
                                        projects_table_row(
                                            row,
                                            view,
                                            ix + 1 == visible.len(),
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
            (current, previous)
        }
        None => (0, 0),
    };
    let projects_trend = if active == 0 {
        control_label("dashboard.projectsUpToDate")
    } else {
        control_label_n("dashboard.projectsActive", active)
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
            change: rate_badge(projects_current, projects_previous),
            trend: projects_trend,
            note: control_label("projects.card.projectsNote"),
        },
        MetricCardData {
            id: "wristbands-card",
            label: control_label("dashboard.wristbands"),
            value: total_units,
            change: rate_badge(wristbands_current, wristbands_previous),
            trend: wristbands_trend,
            note: control_label("projects.card.wristbandsNote"),
        },
        MetricCardData {
            id: "sheets-card",
            label: control_label("dashboard.sheets"),
            value: sheets,
            change: rate_badge(f64::from(sheets_current), f64::from(sheets_previous)),
            trend: control_label_n("projects.card.sheetsTrend", sheets_current),
            note: control_label("projects.card.sheetsNote"),
        },
    ];
    let add_shell = shell.clone();
    let add = Button::new("projects-add")
        .when_some(
            view.page_focus.filter(|f| f.id == "projects-add"),
            |b, f| b.track_focus(&f.handle),
        )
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

    let commands = div().flex().flex_wrap().gap(px(8.)).child(add).child({
        let shell = shell.clone();
        Button::new("project-import")
            .small()
            .h(px(28.))
            .outline()
            .label(control_label("projectFile.chooseImport"))
            .disabled(view.project_transfer.pending())
            .on_click(move |_, _, cx| shell.update(cx, Shell::choose_project_import))
    });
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
                .child(commands)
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
                .child(projects_table_card(view, cx, shell))
                .when(
                    !view.projects.is_empty() && !view.compact_projects,
                    |this| {
                        this.child(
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
                    },
                ),
        )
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

fn detail_table_toolbar(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let add_shell = shell.clone();
    let add = Button::new("detail-add-wristband")
        .when_some(
            view.page_focus.filter(|f| f.id == "detail-add-wristband"),
            |b, f| b.track_focus(&f.handle),
        )
        .primary()
        .small()
        .h(px(28.))
        .rounded(px(6.))
        .cursor_pointer()
        .icon(CatalogIcon::Plus)
        .label(control_label("projects.addWristbandEllipsis"))
        .on_click(move |_, window, cx| {
            add_shell.update(cx, |this, cx| this.open_wristband_form(window, cx));
        });

    let actions = TableKind::Wristbands
        .actions(view.wristband_table, shell)
        .child(add);

    div().w_full().pb(px(16.)).child(section_header(
        control_label("projects.chart.title"),
        None,
        actions,
        cx,
    ))
}

fn detail_table_row(
    item: &WristbandDto,
    view: &PageView,
    last: bool,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let border = cx.theme().border;
    let hover = cx.theme().secondary_hover;
    let selected_bg = cx.theme().secondary_active;
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let open_shell = shell.clone();
    let selected = view.wristband_table.selected.contains(&item.id);
    let open_id = item.id.clone();

    div()
        .id(SharedString::from(format!("detail-row-{}", item.id)))
        .flex()
        .items_center()
        .h(px(52.))
        .px_4()
        .gap_3()
        .when(selected, move |this| this.bg(selected_bg))
        .hover(move |style| style.bg(hover))
        .when(!last, move |this| this.border_b_1().border_color(border))
        .child(TableKind::Wristbands.row_checkbox(&item.id, &item.name, selected, shell))
        .child(
            Button::new(SharedString::from(format!("detail-row-open-{}", item.id)))
                .when_some(
                    view.page_focus.filter(|f| f.id == item.id),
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
        .when(view.wristband_table.shows(Column::Description), |this| {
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
        .when(view.wristband_table.shows(Column::Category), |this| {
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
        .when(view.wristband_table.shows(Column::Material), |this| {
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
        .when(view.wristband_table.shows(Column::Quantity), |this| {
            this.child(table_number_cell(
                SharedString::from(i18n::count_format(Lang::En, f64::from(item.quantity))),
                px(100.),
                cx,
            ))
        })
        .when(view.wristband_table.shows(Column::Status), |this| {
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
        .child(deletion::row_delete(
            TableKind::Wristbands,
            &item.id,
            &item.name,
            shell,
        ))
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
                .child(TableKind::Wristbands.header(view.wristband_table, ids, cx, shell))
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
                    detail_table_row(item, view, ix + 1 == visible.len(), cx, shell)
                }))
                .child(TableKind::Wristbands.footer(view.wristband_table, total_rows, cx, shell)),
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
        let is_done = !is_current
            && match step {
                WizardStep::Artwork => view.detail_artwork.is_some(),
                WizardStep::Data => view
                    .detail_data
                    .is_some_and(|d| d.source.is_some() && d.row_count > 0),
                WizardStep::Canvas => view.has_saved_layout && !view.canvas_dirty,
                WizardStep::Preview => false,
            };
        let step_shell = stepper_shell.clone();
        stepper_items.push(
            Button::new(("wizard-step", ix))
                .ghost()
                .small()
                .accessibility_label(control_label(step.label_key()))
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
                            div()
                                .id(("step-complete", ix))
                                .test_support()
                                .child(Icon::new(CatalogIcon::Check).xsmall())
                                .into_any_element()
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
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .w_full()
        .child(div().p_6().child(content));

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

struct PageView<'a> {
    records: &'a Entity<records::Records>,
    compact_projects: bool,
    delete_error: Option<&'a str>,
    page_focus: Option<&'a PageFocus>,
    project_transfer: &'a ProjectTransfer,
    section: SidebarSection,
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
    pending_artwork: Option<&'a PendingArtwork>,
    pending_fit: ArtworkFitDto,
    pending_data: Option<&'a PendingDataImport>,
    artwork_error: Option<&'a str>,
    data_error: Option<&'a str>,
    generator_error: Option<&'static str>,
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
    has_saved_layout: bool,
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
    let page = match (view.section, view.open_project, view.open_wristband) {
        (SidebarSection::Projects, _, Some(band)) => fade_in(
            wristband_detail_page(view, band, cx, shell),
            format!("wristband-page-fade-{}", band.id),
        )
        .into_any_element(),
        (SidebarSection::Projects, Some(project), _) => fade_in(
            project_detail_page(view, project, cx, shell),
            format!("project-page-fade-{}", project.id),
        )
        .into_any_element(),
        (SidebarSection::Projects, None, None) => {
            fade_in(projects_page(view, cx, shell), "projects-page-fade").into_any_element()
        }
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
                        Textarea::new(&self.project_description_input)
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
                            .child(div().flex_1().child(control(&self.project_organizer_input)))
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
                        this.child(
                            deferred(fade_in(organizer_panel, "organizer-menu-fade"))
                                .with_priority(2),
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
            .child(field(
                control_label("projects.panel.name"),
                &self.project_name_input,
            ))
            .child(description_field)
            .child(organizer_field)
            .when_some(self.new_project_error.as_deref(), |this, message| {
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
                            .label(control_label("projects.panel.create"))
                            .on_click(move |_, window, cx| {
                                create_shell.update(cx, |this, cx| {
                                    this.create_project_from_form(window, cx)
                                });
                            }),
                    ),
            )
    }

    fn render_wristband_form(&self, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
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
                        Textarea::new(&self.wristband_description_input)
                            .small()
                            .appearance(false)
                            .bordered(false)
                            .h(px(76.)),
                    ),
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
                            .child(
                                div()
                                    .flex_1()
                                    .child(control(&self.wristband_material_input)),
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
                        this.child(
                            deferred(fade_in(material_panel, "material-menu-fade"))
                                .with_priority(2),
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
                                div().text_xs().text_color(muted).child(
                                    self.open_project
                                        .as_ref()
                                        .and_then(|id| self.projects.iter().find(|p| &p.id == id))
                                        .map(|p| p.name.clone())
                                        .unwrap_or_default(),
                                ),
                            ),
                    )
                    .child(field(
                        control_label("projects.panel.name"),
                        &self.wristband_name_input,
                    ))
                    .child(description_field)
                    .child(field(
                        control_label("error.label.category"),
                        &self.wristband_category_input,
                    ))
                    .child(material_field)
                    .child(field(
                        control_label("projects.table.quantity"),
                        &self.wristband_quantity_input,
                    ))
                    .when_some(self.wristband_error.as_deref(), |this, error| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().danger)
                                .child(error.to_owned()),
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
                                    .label(control_label("projects.detail.createWristband"))
                                    .on_click(move |_, window, cx| {
                                        create_shell.update(cx, |this, cx| {
                                            this.create_wristband_from_form(window, cx);
                                        });
                                    }),
                            ),
                    ),
            )
    }

    fn render_panel(&self, width: f32, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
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
            .when(self.show_new_project_form, |panel| {
                panel.child(self.render_project_form(cx, shell))
            })
            .when(self.show_wristband_form, |panel| {
                panel.child(self.render_wristband_form(cx, shell))
            })
            .when(!self.panel_has_content(), |panel| {
                panel.child(panel_empty(cx))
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

fn nav_button(
    id: &'static str,
    icon: CatalogIcon,
    enabled: bool,
    tooltip: SharedString,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> gpui_kit::AnyElement {
    Button::new(id)
        .ghost()
        .small()
        .icon(icon)
        .disabled(!enabled)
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

/// Navigation bar under the title bar, after the reference shell:
/// Back/Forward arrows, a breadcrumb address area (ancestor
/// segments navigate), and a global search box on the right
/// whose dropdown jumps to matching projects/wristbands.
fn nav_bar(data: NavBarData, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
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
        project: None,
        wristband: None,
        wizard_step: WizardStep::Artwork,
    };
    let mut crumbs: Vec<(SharedString, Option<NavLocation>)> = Vec::new();
    {
        crumbs.push((control_label("mode.studio"), Some(list_location.clone())));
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
        let segment = if let Some(location) = target {
            let location = location.clone();
            let shell = shell.clone();
            Button::new(("nav-crumb", ix))
                .ghost()
                .small()
                .when(ix == 0, |b| {
                    b.icon(CatalogIcon::House)
                        .accessibility_label(control_label("nav.home"))
                })
                .when(ix != 0, |b| b.label(label.clone()))
                .on_click(move |_, _, cx| {
                    shell.update(cx, |s, cx| s.navigate_to(location.clone(), cx))
                })
                .into_any_element()
        } else {
            div()
                .text_sm()
                .truncate()
                .text_color(fg)
                .child(label.clone())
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
    theme: ThemeChoice,
    shell: &Entity<Shell>,
    sidebar_open: bool,
    panel_open: bool,
    panel_available: bool,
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
        .child(appearance_menu(shell, theme))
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
    pending_artwork: Option<PendingArtwork>,
    pending_fit: ArtworkFitDto,
    pending_data: Option<PendingDataImport>,
    artwork_error: Option<String>,
    data_error: Option<String>,
    generator_error: Option<&'static str>,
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
    canvas_drafts: HashMap<String, CanvasDraft>,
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
    wristband_table: TableState,
    wristband_name_input: Entity<InputState>,
    wristband_description_input: Entity<TextareaState>,
    wristband_category_input: Entity<InputState>,
    wristband_material_input: Entity<InputState>,
    wristband_quantity_input: Entity<InputState>,
    material_open: bool,
    _material_observe: Subscription,
    wristband_error: Option<String>,
    show_wristband_form: bool,
    project_name_input: Entity<InputState>,
    project_description_input: Entity<TextareaState>,
    project_organizer_input: Entity<InputState>,
    organizer_open: bool,
    _organizer_observe: Subscription,
    show_new_project_form: bool,
    new_project_error: Option<String>,
    panel_width: f32,
    compact_form: bool,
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
        let records = cx.new(|cx| records::Records::new(service.clone(), window, cx));
        let mut this = Self {
            records,
            delete_failure: None,
            service,
            tooltip: cx.new(|_| TooltipOverlay::new()),
            version: format!("v{}", env!("CARGO_PKG_VERSION")).into(),
            status_context: control_label(SidebarSection::Projects.title_key()),
            settings_path,
            theme,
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
            pending_artwork: None,
            pending_fit: ArtworkFitDto::Fit,
            pending_data: None,
            artwork_error: None,
            data_error: None,
            generator_error: None,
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
            canvas_drafts: HashMap::new(),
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
            wristband_table: TableState::default(),
            wristband_name_input,
            wristband_description_input,
            wristband_category_input,
            wristband_material_input,
            wristband_quantity_input,
            material_open: false,
            _material_observe: Subscription::new(|| {}),
            wristband_error: None,
            show_wristband_form: false,
            project_name_input,
            project_description_input,
            project_organizer_input,
            organizer_open: false,
            _organizer_observe: Subscription::new(|| {}),
            show_new_project_form: false,
            new_project_error: None,
            panel_width: PANEL_MAX_WIDTH,
            compact_form: false,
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

    fn dismiss_menus(&mut self, cx: &mut Context<Self>) {
        self.material_open = false;
        self.organizer_open = false;
        self.nav_search_open = false;
        self.canvas_add_open = false;
        self.canvas_context = None;
        cx.notify();
    }

    fn refresh_overview(&mut self) {
        self.dashboard = self.service.dashboard().ok();
        self.projects = self.service.list_projects().unwrap_or_default();
        self.wristbands = self.service.all_wristbands().unwrap_or_default();
        self.project_table.page = 0;
        self.project_table.selected.clear();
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
            .filter(|item| item.project_id == project_id)
            .collect()
    }

    fn open_wristband_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open_project.is_none() {
            return;
        }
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
        self.page_focus = Some(PageFocus::new("detail-add-wristband", cx));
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
        match self.service.create_wristband(&project_id, input) {
            Ok(_) => {
                self.show_wristband_form = false;
                self.wristband_error = None;
                self.material_open = false;
                self.close_panel();
                self.refresh_overview();
                let total = self.detail_filtered().len();
                self.wristband_table.page =
                    self.wristband_table.page.min(TableState::last_page(total));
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
            && self.canvas_elements != self.canvas_saved
        {
            self.canvas_drafts.insert(
                id,
                CanvasDraft {
                    saved: std::mem::take(&mut self.canvas_saved),
                    elements: std::mem::take(&mut self.canvas_elements),
                },
            );
        }
        self.clear_wristband_detail();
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
        if let Some(draft) = self.canvas_drafts.remove(&id)
            && !self.canvas_locked()
            && draft.saved == self.canvas_saved
        {
            self.canvas_elements = draft.elements;
        }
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
        let query = self.nav_search_input.read(cx).value();
        let hits = nav_search_results(&self.projects, &self.wristbands, &query);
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
                if self.canvas_elements == self.canvas_saved {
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
        }
        self.peek_sidebar = false;
        self.section = section;
        self.show_new_project_form = false;
        self.records.update(cx, |r, cx| r.open(section, cx));
        self.status_context = control_label(section.title_key());
        self.commit_nav_history(before);
        self.tooltip.update(cx, |overlay, cx| overlay.hide(cx));
        cx.notify();
    }

    fn open_new_project_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_new_project_form && self.panel_open {
            window.focus(&self.project_name_input.focus_handle(cx), cx);
            return;
        }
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
        self.page_focus = Some(PageFocus::new("projects-add", cx));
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
                self.project_table.selected.insert(project.id.clone());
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
        if self.compact_form {
            self.peek_sidebar = !self.peek_sidebar;
            cx.notify();
            return;
        }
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
        let viewport_width = f32::from(window.viewport_size().width);
        let form_open = self.panel_open && self.panel_has_content();
        let compact_form = form_open && viewport_width < 1280.;
        self.compact_form = compact_form;
        let panel_width = self
            .panel_width
            .min((viewport_width * 0.42).max(PANEL_MIN_WIDTH));
        let sidebar_to = if self.sidebar_open && !compact_form {
            256.
        } else {
            0.
        };
        let sidebar_from = if compact_form {
            0.
        } else {
            self.sidebar_anim_from
        };
        let panel_to = if form_open { panel_width } else { 0. };
        let panel_from = self.panel_anim_from.min(panel_width);
        let peek_panel_width = panel_width;
        // GPUI has no backdrop blur; a translucent veil over the page is the
        // supported stand-in while a peek pane floats above it.
        let peek_active = (self.peek_sidebar && (!self.sidebar_open || compact_form))
            || (self.peek_panel && !self.panel_open);
        let peek_scrim = cx.theme().background.opacity(0.62);
        if self.nav_search_pending_clear {
            self.nav_search_pending_clear = false;
            self.nav_search_input
                .update(cx, |state, cx| state.set_value("", window, cx));
        }
        let nav_bar_data = NavBarData {
            can_back: !self.nav_back.is_empty(),
            can_forward: !self.nav_forward.is_empty(),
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
            records: &self.records,
            delete_error: self
                .delete_failure
                .as_ref()
                .filter(|f| f.project == self.open_project)
                .map(|f| f.message.as_str()),
            compact_projects: viewport_width - sidebar_to - panel_to < 740.,
            page_focus: self.page_focus.as_ref(),
            project_transfer: &self.project_transfer,
            section: self.section,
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
            pending_artwork: self.pending_artwork.as_ref(),
            pending_fit: self.pending_fit,
            pending_data: self.pending_data.as_ref(),
            artwork_error: self.artwork_error.as_deref(),
            data_error: self.data_error.as_deref(),
            generator_error: self.generator_error,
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
            has_saved_layout: !self.canvas_saved.is_empty(),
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
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(control_label("mode.studio")),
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
                        self.theme,
                        &shell,
                        sidebar_to > 0. || self.peek_sidebar,
                        self.panel_open,
                        self.show_new_project_form || self.show_wristband_form,
                    )),
            )
            .child(nav_bar(nav_bar_data, cx, &shell))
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
                            .when(sidebar_to > 0., |this| {
                                this.child(workspace_sidebar(
                                    self.section,
                                    &self.projects,
                                    cx,
                                    &shell,
                                ))
                            })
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
                            .test_support()
                            .h_full()
                            .flex_shrink_0()
                            .overflow_hidden()
                            .child(self.render_panel(panel_width, cx, &shell))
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
            .when(
                self.peek_sidebar && (!self.sidebar_open || compact_form),
                |this| {
                    this.child(
                        deferred(
                            div()
                                .absolute()
                                .left_0()
                                .top(TITLE_BAR_H + NAV_BAR_H)
                                .bottom(px(28.))
                                .overflow_hidden()
                                .child(workspace_sidebar(self.section, &self.projects, cx, &shell))
                                .with_animation(
                                    "peek-sidebar-slide",
                                    Animation::new(Duration::from_millis(180))
                                        .with_easing(ease_out_quint()),
                                    |this, delta| this.w(px(256. * delta)),
                                ),
                        )
                        .with_priority(3),
                    )
                },
            )
            .when(self.peek_panel && !self.panel_open, |this| {
                this.child(
                    deferred(
                        div()
                            .absolute()
                            .right_0()
                            .top(TITLE_BAR_H + NAV_BAR_H)
                            .bottom(px(28.))
                            .overflow_hidden()
                            .child(self.render_panel(panel_width, cx, &shell))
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
mod tests;
