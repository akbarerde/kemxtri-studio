use gpui_kit::assets::IconName as AssetsIcon;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::chart::AreaChart;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::radio::RadioGroup;
use gpui_kit::component::sidebar::{
    Sidebar, SidebarFooter, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem,
    SidebarToggleButton,
};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, Entity, FontWeight, Image, ImageFormat, InteractiveElement as _,
    IntoElement, MouseButton, ObjectFit, ParentElement as _, Pixels, Point, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Subscription, Task, Window,
    div, img, linear_color_stop, linear_gradient, px,
};
use kemxtri_artwork::{ArtworkDto, ArtworkFileDto, ArtworkFitDto, ArtworkKindDto};
use kemxtri_dataset::{
    CodeStatusDto, CodeTotalsDto, ColumnInput, ColumnKindDto, DataDto, DataSourceDto,
    EditColumnsInput, RowDto, TablePreviewDto,
};
use kemxtri_export::ScopeDto;
use kemxtri_host::workflows::backup::{BackupInfoDto, BackupSummaryDto};
use kemxtri_host::workflows::canvas::{PreflightIssueDto, PreflightKindDto, PresetDto};
use kemxtri_host::workflows::dashboard::DashboardOverview;
use kemxtri_host::workflows::generate::{
    GeneratePlanDto, GenerateProgressDto, GenerateResultDto, SheetRangeDto,
};
use kemxtri_host::workflows::history::{CodeMatchDto, HistoryRunDto};
use kemxtri_host::workflows::project_file::ProjectFileSummaryDto;
use kemxtri_merge::{ElementKindDto, LayoutDto};
use kemxtri_projects::{
    ProjectDto, SecurityCutDto, WristbandDto, WristbandInput, WristbandStatusDto,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::i18n::{Lang, P};
use crate::service::{AppInfo, Service};
use crate::settings::Settings;
use crate::theme::Fonts;

#[derive(Clone, PartialEq)]
enum Page {
    Dashboard,
    Projects,
    ProjectDetail {
        id: String,
        name: String,
    },
    Wristband {
        id: String,
        name: String,
        project_id: String,
        project_name: String,
    },
    Exports,
    CodeRegistry,
    Settings,
    Help,
}

impl Page {
    fn title(&self, lang: Lang) -> String {
        match self {
            Page::Dashboard => crate::i18n::translate(lang, "nav.dashboard", &[]),
            Page::Projects => crate::i18n::translate(lang, "dashboard.projects", &[]),
            Page::ProjectDetail { name, .. } => name.clone(),
            Page::Wristband { name, .. } => name.clone(),
            Page::Exports => crate::i18n::translate(lang, "gpui.nav.exports", &[]),
            Page::CodeRegistry => crate::i18n::translate(lang, "registry.title", &[]),
            Page::Settings => crate::i18n::translate(lang, "nav.settings", &[]),
            Page::Help => crate::i18n::translate(lang, "nav.help", &[]),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum WbTab {
    Overview,
    Artwork,
    Data,
    Canvas,
    Generate,
}

const STAGE_SCALE: f64 = 720.0 / 225.0;

#[derive(Clone)]
struct DragState {
    index: usize,
    resize: bool,
    start: Point<Pixels>,
    orig: (f64, f64, f64, f64),
}

struct ColDraft {
    key: usize,
    origin: Option<usize>,
    format: usize,
    name: Entity<InputState>,
    prefix: Entity<InputState>,
    length: Entity<InputState>,
    digits: Entity<InputState>,
    start: Entity<InputState>,
    value: Entity<InputState>,
}

#[derive(Default)]
struct DraftVals {
    name: String,
    prefix: String,
    length: String,
    digits: String,
    start: String,
    value: String,
}

#[derive(Default)]
struct GenShared {
    done: u32,
    total: u32,
    finished: Option<Result<GenerateResultDto, kemxtri_host::error::CommandError>>,
}

pub struct Shell {
    service: Service,
    fonts: Fonts,
    page: Page,
    projects: Vec<ProjectDto>,
    wristbands: Vec<WristbandDto>,
    error: Option<String>,
    show_new: bool,
    name_input: Entity<InputState>,
    dashboard: Option<DashboardOverview>,
    history: Vec<HistoryRunDto>,
    code_query: Entity<InputState>,
    code_results: Vec<CodeMatchDto>,
    code_more: bool,
    code_searched: bool,
    code_totals: Option<CodeTotalsDto>,
    dark: bool,
    lang: Lang,
    settings_path: PathBuf,
    sidebar_collapsed: bool,
    dash_wristbands: Vec<WristbandDto>,
    dash_history: Vec<HistoryRunDto>,
    chart_range: usize,
    dash_scope_tab: usize,
    dash_page: usize,
    selected_runs: HashSet<String>,
    pending_import: Option<(String, ProjectFileSummaryDto)>,
    project_query: Entity<InputState>,
    _project_query_sub: Subscription,
    exports_scope_tab: usize,
    app_info: Option<AppInfo>,
    wb_tab: WbTab,
    wristband: Option<WristbandDto>,
    ov_name: Entity<InputState>,
    ov_description: Entity<InputState>,
    ov_category: Entity<InputState>,
    ov_material: Entity<InputState>,
    ov_quantity: Entity<InputState>,
    ov_cut: Option<usize>,
    confirm_delete_wb: bool,
    artwork: Option<ArtworkDto>,
    artwork_img: Option<Arc<Image>>,
    artwork_path: Option<String>,
    artwork_inspect: Option<ArtworkFileDto>,
    artwork_fit: Option<usize>,
    art_pick_fit: Option<usize>,
    confirm_remove_artwork: bool,
    data: Option<DataDto>,
    data_preview: Option<TablePreviewDto>,
    data_path: Option<String>,
    data_has_header: bool,
    data_rows: Vec<RowDto>,
    confirm_unlock: bool,
    layout: Option<LayoutDto>,
    canvas_img: Option<Arc<Image>>,
    canvas_problems: Vec<kemxtri_host::error::MessageDto>,
    preflight: Vec<PreflightIssueDto>,
    canvas_checked: bool,
    plan: Option<GeneratePlanDto>,
    gen_folder: Option<String>,
    gen_overwrite: bool,
    gen_running: bool,
    gen_done: u32,
    gen_total: u32,
    gen_result: Option<String>,
    gen_shared: Arc<Mutex<GenShared>>,
    _gen_task: Option<Task<()>>,
    data_append: bool,
    append_check: Option<(u32, u32)>,
    backup_info: Option<BackupInfoDto>,
    backup_path: Option<String>,
    backup_summary: Option<BackupSummaryDto>,
    confirm_restore: bool,
    backup_busy: bool,
    backup_result: Option<String>,
    gen_scope: Option<usize>,
    gen_first: Entity<InputState>,
    gen_last: Entity<InputState>,
    sel_element: Option<usize>,
    drag: Option<DragState>,
    num_x: Entity<InputState>,
    num_y: Entity<InputState>,
    num_w: Entity<InputState>,
    num_h: Entity<InputState>,
    preset_kind: Option<usize>,
    preset_column: Entity<InputState>,
    preset_qr: bool,
    show_create: bool,
    create_editing: bool,
    columns_draft: Vec<ColDraft>,
    orig_inputs: Vec<ColumnInput>,
    next_col_key: usize,
}

impl Shell {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        service: Service,
        fonts: Fonts,
        settings: Settings,
        settings_path: PathBuf,
    ) -> Self {
        let name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::i18n::translate(
                settings.lang,
                "gpui.projects.namePlaceholder",
                &[],
            ))
        });
        let code_query = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::i18n::translate(
                settings.lang,
                "registry.search",
                &[],
            ))
        });
        let project_query = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::i18n::translate(
                settings.lang,
                "gpui.projects.searchPlaceholder",
                &[],
            ))
        });
        let project_query_sub =
            cx.subscribe(&project_query, |_, _, _: &InputEvent, cx| cx.notify());
        let ov_name = cx.new(|cx| InputState::new(window, cx));
        let ov_description = cx.new(|cx| InputState::new(window, cx));
        let ov_category = cx.new(|cx| InputState::new(window, cx));
        let ov_material = cx.new(|cx| InputState::new(window, cx));
        let ov_quantity = cx.new(|cx| InputState::new(window, cx));
        let app_info = service.app_info().ok();
        let backup_info = service.backup_info().ok();
        let gen_first = cx.new(|cx| InputState::new(window, cx).default_value("1"));
        let gen_last = cx.new(|cx| InputState::new(window, cx));
        let num_x = cx.new(|cx| InputState::new(window, cx));
        let num_y = cx.new(|cx| InputState::new(window, cx));
        let num_w = cx.new(|cx| InputState::new(window, cx));
        let num_h = cx.new(|cx| InputState::new(window, cx));
        let preset_column = cx.new(|cx| InputState::new(window, cx));
        let mut shell = Self {
            service,
            fonts,
            page: Page::Projects,
            projects: Vec::new(),
            wristbands: Vec::new(),
            error: None,
            show_new: false,
            name_input,
            dashboard: None,
            history: Vec::new(),
            code_query,
            code_results: Vec::new(),
            code_more: false,
            code_searched: false,
            code_totals: None,
            dark: settings.dark,
            lang: settings.lang,
            settings_path,
            sidebar_collapsed: false,
            dash_wristbands: Vec::new(),
            dash_history: Vec::new(),
            chart_range: 0,
            dash_scope_tab: 0,
            dash_page: 0,
            selected_runs: HashSet::new(),
            pending_import: None,
            project_query,
            _project_query_sub: project_query_sub,
            exports_scope_tab: 0,
            app_info,
            wb_tab: WbTab::Overview,
            wristband: None,
            ov_name,
            ov_description,
            ov_category,
            ov_material,
            ov_quantity,
            ov_cut: None,
            confirm_delete_wb: false,
            artwork: None,
            artwork_img: None,
            artwork_path: None,
            artwork_inspect: None,
            artwork_fit: None,
            art_pick_fit: None,
            confirm_remove_artwork: false,
            data: None,
            data_preview: None,
            data_path: None,
            data_has_header: false,
            data_rows: Vec::new(),
            confirm_unlock: false,
            layout: None,
            canvas_img: None,
            canvas_problems: Vec::new(),
            preflight: Vec::new(),
            canvas_checked: false,
            plan: None,
            gen_folder: None,
            gen_overwrite: false,
            gen_running: false,
            gen_done: 0,
            gen_total: 0,
            gen_result: None,
            gen_shared: Arc::new(Mutex::new(GenShared::default())),
            _gen_task: None,
            data_append: false,
            append_check: None,
            backup_info,
            backup_path: None,
            backup_summary: None,
            confirm_restore: false,
            backup_busy: false,
            backup_result: None,
            gen_scope: None,
            gen_first,
            gen_last,
            sel_element: None,
            drag: None,
            num_x,
            num_y,
            num_w,
            num_h,
            preset_kind: None,
            preset_column,
            preset_qr: false,
            show_create: false,
            create_editing: false,
            columns_draft: Vec::new(),
            orig_inputs: Vec::new(),
            next_col_key: 0,
        };
        shell.reload();
        shell
    }

    fn reload(&mut self) {
        match self.service.list_projects() {
            Ok(projects) => {
                self.projects = projects;
                self.error = None;
            }
            Err(error) => self.set_error(&error),
        }
    }

    fn t(&self, key: &str) -> String {
        crate::i18n::translate(self.lang, key, &[])
    }

    fn t1(&self, key: &str, name: &'static str, value: P<'_>) -> String {
        crate::i18n::translate(self.lang, key, &[(name, value)])
    }

    fn tp(&self, key: &str, params: &[(&str, P<'_>)]) -> String {
        crate::i18n::translate(self.lang, key, params)
    }

    fn set_error(&mut self, error: &kemxtri_host::error::CommandError) {
        self.error = Some(crate::i18n::translate_error(error, self.lang));
    }

    fn save_settings(&self) {
        Settings {
            dark: self.dark,
            lang: self.lang,
        }
        .save(&self.settings_path);
    }

    fn open_wristband(
        &mut self,
        id: String,
        name: String,
        project_id: String,
        project_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let wristband = match self.service.get_wristband(&id) {
            Ok(w) => w,
            Err(error) => {
                self.set_error(&error);
                cx.notify();
                return;
            }
        };
        self.ov_name =
            cx.new(|cx| InputState::new(window, cx).default_value(wristband.name.clone()));
        self.ov_description =
            cx.new(|cx| InputState::new(window, cx).default_value(wristband.description.clone()));
        self.ov_category =
            cx.new(|cx| InputState::new(window, cx).default_value(wristband.category.clone()));
        self.ov_material =
            cx.new(|cx| InputState::new(window, cx).default_value(wristband.material.clone()));
        self.ov_quantity =
            cx.new(|cx| InputState::new(window, cx).default_value(wristband.quantity.to_string()));
        self.ov_cut = Some(match wristband.security_cut {
            SecurityCutDto::Left => 0,
            SecurityCutDto::Right => 1,
        });
        self.wristband = Some(wristband);
        self.confirm_delete_wb = false;
        self.confirm_remove_artwork = false;
        self.confirm_unlock = false;
        self.artwork_path = None;
        self.artwork_inspect = None;
        self.data_preview = None;
        self.data_path = None;
        self.canvas_img = None;
        self.canvas_problems = Vec::new();
        self.preflight = Vec::new();
        self.canvas_checked = false;
        self.data_append = false;
        self.append_check = None;
        self.gen_running = false;
        self.gen_result = None;
        self.reload_artwork(&id);
        self.reload_data(&id);
        self.layout = self.service.canvas_layout(&id).ok();
        self.preset_column = cx.new(|cx| {
            InputState::new(window, cx).default_value(
                self.data
                    .as_ref()
                    .and_then(|d| d.columns.first())
                    .map(|c| c.name.clone())
                    .unwrap_or_default(),
            )
        });
        self.preset_kind = None;
        self.preset_qr = false;
        self.select_element(None, window, cx);
        self.plan = self.service.generate_plan(&id).ok();
        let reprint_max = self.plan.as_ref().and_then(|p| p.reprint_sheets);
        self.gen_first = cx.new(|cx| InputState::new(window, cx).default_value("1"));
        self.gen_last = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(reprint_max.map(|n| n.to_string()).unwrap_or_default())
        });
        self.gen_scope = None;
        self.wb_tab = WbTab::Overview;
        self.error = None;
        self.page = Page::Wristband {
            id,
            name,
            project_id,
            project_name,
        };
        cx.notify();
    }

    fn select_element(
        &mut self,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sel_element = index;
        let dims = match (index, &self.layout) {
            (Some(i), Some(layout)) => layout
                .elements
                .get(i)
                .map(|e| (e.x_mm, e.y_mm, e.width_mm, e.height_mm)),
            _ => None,
        };
        let (x, y, w, h) = dims.unwrap_or((0.0, 0.0, 0.0, 0.0));
        self.num_x = cx.new(|cx| InputState::new(window, cx).default_value(format!("{x:.1}")));
        self.num_y = cx.new(|cx| InputState::new(window, cx).default_value(format!("{y:.1}")));
        self.num_w = cx.new(|cx| InputState::new(window, cx).default_value(format!("{w:.1}")));
        self.num_h = cx.new(|cx| InputState::new(window, cx).default_value(format!("{h:.1}")));
    }

    fn reload_artwork(&mut self, id: &str) {
        self.artwork = self.service.get_artwork(id).ok().flatten();
        self.artwork_img = if self.artwork.is_some() {
            self.service
                .preview_png(id, 1400)
                .ok()
                .map(|b| Arc::new(Image::from_bytes(ImageFormat::Png, b)))
        } else {
            None
        };
        if let Some(artwork) = &self.artwork {
            self.artwork_fit = Some(match &artwork.fit {
                ArtworkFitDto::Fill => 0,
                ArtworkFitDto::Fit | ArtworkFitDto::Exact => 1,
            });
        }
    }

    fn reload_data(&mut self, id: &str) {
        self.data = self.service.data(id).ok();
        self.data_rows = self
            .service
            .data_rows(id, 0, 20)
            .map(|page| page.rows)
            .unwrap_or_default();
    }

    fn reload_plan(&mut self, id: &str) {
        self.plan = self.service.generate_plan(id).ok();
    }

    fn back_to_project(&mut self, cx: &mut Context<Self>) {
        if let Page::Wristband {
            project_id,
            project_name,
            ..
        } = &self.page
        {
            let (project_id, project_name) = (project_id.clone(), project_name.clone());
            self.wristbands = self
                .service
                .list_wristbands(&project_id)
                .unwrap_or_default();
            self.page = Page::ProjectDetail {
                id: project_id,
                name: project_name,
            };
        }
        cx.notify();
    }

    fn open_project(&mut self, id: String, name: String, cx: &mut Context<Self>) {
        match self.service.list_wristbands(&id) {
            Ok(wristbands) => self.wristbands = wristbands,
            Err(error) => self.set_error(&error),
        }
        self.open(Page::ProjectDetail { id, name }, cx);
    }

    fn open(&mut self, page: Page, cx: &mut Context<Self>) {
        self.error = None;
        match &page {
            Page::Dashboard => {
                match self.service.dashboard() {
                    Ok(overview) => self.dashboard = Some(overview),
                    Err(error) => self.set_error(&error),
                }
                if let Ok(wristbands) = self.service.all_wristbands() {
                    self.dash_wristbands = wristbands;
                }
                if let Ok(history) = self.service.export_history() {
                    self.dash_history = history;
                }
                if let Ok(totals) = self.service.code_totals() {
                    self.code_totals = Some(totals);
                }
            }
            Page::Exports => match self.service.export_history() {
                Ok(runs) => self.history = runs,
                Err(error) => self.set_error(&error),
            },
            Page::Projects => {
                if let Ok(wristbands) = self.service.all_wristbands() {
                    self.dash_wristbands = wristbands;
                }
            }
            Page::CodeRegistry => {
                match self.service.code_totals() {
                    Ok(totals) => self.code_totals = Some(totals),
                    Err(error) => self.set_error(&error),
                }
                if let Ok(history) = self.service.export_history() {
                    self.dash_history = history;
                }
            }
            _ => {}
        }
        self.page = page;
        cx.notify();
    }

    fn sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let mut recent = self.projects.clone();
        recent.sort_by(|a, b| {
            b.updated_at_ms
                .partial_cmp(&a.updated_at_ms)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        recent.truncate(5);
        let current_project_id = match &self.page {
            Page::ProjectDetail { id, .. } => Some(id.clone()),
            Page::Wristband { project_id, .. } => Some(project_id.clone()),
            _ => None,
        };
        Sidebar::new("kemxtri-sidebar")
            .collapsible(true)
            .collapsed(self.sidebar_collapsed)
            .header(
                SidebarHeader::new().child(
                    v_flex()
                        .gap_2()
                        .child(
                            Button::new("nav-brand")
                                .ghost()
                                .small()
                                .w_full()
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open(Page::Dashboard, cx)),
                                )
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .when(self.sidebar_collapsed, |this| {
                                            this.child(div().flex_1())
                                        })
                                        .child(
                                            div()
                                                .size_7()
                                                .rounded_full()
                                                .border_2()
                                                .border_color(cx.theme().foreground)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(
                                                    div()
                                                        .size_1()
                                                        .rounded_full()
                                                        .bg(cx.theme().foreground),
                                                ),
                                        )
                                        .when(!self.sidebar_collapsed, |this| {
                                            this.child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(self.t("gpui.appName")),
                                            )
                                            .child(div().flex_1())
                                        }),
                                ),
                        )
                        .when(self.sidebar_collapsed, |this| {
                            this.child(
                                Button::new("quick-create-collapsed")
                                    .primary()
                                    .small()
                                    .w_full()
                                    .icon(IconName::Plus)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open(Page::Projects, cx);
                                        this.show_new = true;
                                        cx.notify();
                                    })),
                            )
                        })
                        .when(!self.sidebar_collapsed, |this| {
                            this.child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        Button::new("quick-create")
                                            .primary()
                                            .small()
                                            .flex_1()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open(Page::Projects, cx);
                                                this.show_new = true;
                                                cx.notify();
                                            }))
                                            .child(
                                                h_flex()
                                                    .w_full()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(Icon::new(IconName::Plus).small())
                                                    .child(self.t("gpui.nav.quickCreate"))
                                                    .child(div().flex_1())
                                                    .child(
                                                        Icon::new(IconName::ChevronDown).small(),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        Button::new("quick-mail")
                                            .outline()
                                            .small()
                                            .icon(AssetsIcon::Mail)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open(Page::Exports, cx)
                                            })),
                                    ),
                            )
                        }),
                ),
            )
            .child(
                SidebarGroup::new("").child(
                    SidebarMenu::new()
                        .child(
                            SidebarMenuItem::new(self.t("nav.dashboard"))
                                .icon(IconName::LayoutDashboard)
                                .active(matches!(self.page, Page::Dashboard))
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open(Page::Dashboard, cx)),
                                ),
                        )
                        .child(
                            SidebarMenuItem::new(self.t("nav.projectsSection"))
                                .icon(IconName::Folder)
                                .active(matches!(
                                    self.page,
                                    Page::Projects
                                        | Page::ProjectDetail { .. }
                                        | Page::Wristband { .. }
                                ))
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open(Page::Projects, cx)),
                                ),
                        )
                        .child(
                            SidebarMenuItem::new(self.t("gpui.nav.exports"))
                                .icon(AssetsIcon::ChartColumn)
                                .active(matches!(self.page, Page::Exports))
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open(Page::Exports, cx)),
                                ),
                        )
                        .child(
                            SidebarMenuItem::new(self.t("nav.codeRegistry"))
                                .icon(AssetsIcon::Database)
                                .active(matches!(self.page, Page::CodeRegistry))
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open(Page::CodeRegistry, cx)),
                                ),
                        ),
                ),
            )
            .child(
                SidebarGroup::new(self.t("gpui.nav.documents")).child(
                    SidebarMenu::new()
                        .child(
                            SidebarMenuItem::new(self.t("gpui.nav.artworkLibrary"))
                                .icon(AssetsIcon::Database)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open(Page::Projects, cx)),
                                ),
                        )
                        .child(
                            SidebarMenuItem::new(self.t("gpui.nav.dataLibrary"))
                                .icon(IconName::FileText)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open(Page::CodeRegistry, cx)),
                                ),
                        )
                        .child(
                            SidebarMenuItem::new(self.t("gpui.nav.more"))
                                .icon(IconName::Ellipsis)
                                .on_click(cx.listener(|this, _, _, cx| this.open(Page::Help, cx))),
                        ),
                ),
            )
            .when(!self.sidebar_collapsed && !recent.is_empty(), |this| {
                this.child(SidebarGroup::new(self.t("nav.recentProjects")).child(
                    SidebarMenu::new().children(recent.iter().map(|project| {
                        let id = project.id.clone();
                        let name = project.name.clone();
                        SidebarMenuItem::new(name.clone())
                            .icon(IconName::FolderOpen)
                            .active(current_project_id.as_deref() == Some(id.as_str()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_project(id.clone(), name.clone(), cx)
                            }))
                    })),
                ))
            })
            .footer(
                SidebarFooter::new().child(
                    v_flex()
                        .gap_2()
                        .child(
                            v_flex()
                                .gap_1()
                                .child(
                                    Button::new("nav-settings")
                                        .ghost()
                                        .small()
                                        .w_full()
                                        .selected(matches!(self.page, Page::Settings))
                                        .child(
                                            h_flex()
                                                .w_full()
                                                .items_center()
                                                .gap_2()
                                                .when(self.sidebar_collapsed, |this| {
                                                    this.justify_center()
                                                })
                                                .child(Icon::new(IconName::Settings).small())
                                                .when(!self.sidebar_collapsed, |this| {
                                                    this.child(self.t("nav.settings"))
                                                        .child(div().flex_1())
                                                }),
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.open(Page::Settings, cx)
                                        })),
                                )
                                .child(
                                    Button::new("nav-help")
                                        .ghost()
                                        .small()
                                        .w_full()
                                        .selected(matches!(self.page, Page::Help))
                                        .child(
                                            h_flex()
                                                .w_full()
                                                .items_center()
                                                .gap_2()
                                                .when(self.sidebar_collapsed, |this| {
                                                    this.justify_center()
                                                })
                                                .child(Icon::new(IconName::BookOpen).small())
                                                .when(!self.sidebar_collapsed, |this| {
                                                    this.child(self.t("nav.help"))
                                                        .child(div().flex_1())
                                                }),
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.open(Page::Help, cx)),
                                        ),
                                )
                                .child(
                                    Button::new("nav-search")
                                        .ghost()
                                        .small()
                                        .w_full()
                                        .selected(matches!(self.page, Page::CodeRegistry))
                                        .child(
                                            h_flex()
                                                .w_full()
                                                .items_center()
                                                .gap_2()
                                                .when(self.sidebar_collapsed, |this| {
                                                    this.justify_center()
                                                })
                                                .child(Icon::new(IconName::Search).small())
                                                .when(!self.sidebar_collapsed, |this| {
                                                    this.child(self.t("gpui.common.search"))
                                                        .child(div().flex_1())
                                                }),
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.open(Page::CodeRegistry, cx)
                                        })),
                                ),
                        )
                        .child(
                            Button::new("nav-user")
                                .ghost()
                                .small()
                                .w_full()
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open(Page::Settings, cx)),
                                )
                                .child(
                                    h_flex()
                                        .w_full()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .size_7()
                                                .flex_none()
                                                .rounded_full()
                                                .bg(cx.theme().sidebar_primary)
                                                .text_color(cx.theme().sidebar_primary_foreground)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .child("OP"),
                                                ),
                                        )
                                        .when(!self.sidebar_collapsed, |this| {
                                            this.child(
                                                v_flex()
                                                    .flex_1()
                                                    .gap_0()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .child(self.t("gpui.nav.operator")),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(self.t("gpui.nav.localDb")),
                                                    ),
                                            )
                                            .child(Icon::new(AssetsIcon::EllipsisVertical).small())
                                        }),
                                ),
                        ),
                ),
            )
    }

    fn choose_import(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title(self.t("gpui.import.button"))
            .add_filter(self.t("gpui.import.filter"), &["kemxtri"])
            .pick_file()
        {
            let path = path.to_string_lossy().into_owned();
            match self.service.inspect_project(&path) {
                Ok(summary) => {
                    self.pending_import = Some((path, summary));
                    self.error = None;
                }
                Err(error) => self.set_error(&error),
            }
        }
        cx.notify();
    }

    fn import_banner(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((path, summary)) = &self.pending_import else {
            return div().into_any_element();
        };
        let path = path.clone();
        let (border, muted, radius) = (
            cx.theme().border,
            cx.theme().muted_foreground,
            cx.theme().radius_lg,
        );
        let date = crate::i18n::date_time(Some(summary.created_at_ms), self.lang);
        let existing_name = summary
            .existing_name
            .clone()
            .unwrap_or_else(|| summary.name.clone());
        let import_path = path.clone();
        let replace = summary.exists;
        let project_id = summary.project_id.clone();
        let project_name = summary.name.clone();
        v_flex()
            .gap_2()
            .p_4()
            .rounded(radius)
            .border_1()
            .border_color(border)
            .bg(cx.theme().secondary)
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("gpui.import.confirm")),
            )
            .child(div().text_sm().text_color(muted).child(self.tp(
                "gpui.import.summary",
                &[
                    ("name", P::S(&summary.name)),
                    ("count", P::N(summary.wristbands as f64)),
                    ("date", P::S(&date)),
                ],
            )))
            .when(summary.exists, |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.tp("gpui.import.exists", &[("name", P::S(&existing_name))])),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("import-cancel")
                            .ghost()
                            .small()
                            .label(self.t("common.cancel"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pending_import = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("import-confirm")
                            .primary()
                            .small()
                            .label(self.t("gpui.import.confirm"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                match this.service.import_project(&import_path, replace) {
                                    Ok(imported) => {
                                        let shared = imported.shared_codes;
                                        this.pending_import = None;
                                        this.reload();
                                        this.open_project(
                                            project_id.clone(),
                                            project_name.clone(),
                                            cx,
                                        );
                                        if shared > 0 {
                                            this.error = Some(this.tp(
                                                "gpui.import.sharedCodes",
                                                &[("count", P::N(shared as f64))],
                                            ));
                                        }
                                    }
                                    Err(error) => this.set_error(&error),
                                }
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    fn breadcrumb(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let segments: Vec<String> = match &self.page {
            Page::Dashboard => vec![self.t("nav.dashboard")],
            Page::Projects => vec![self.t("dashboard.projects")],
            Page::ProjectDetail { name, .. } => {
                vec![self.t("dashboard.projects"), name.clone()]
            }
            Page::Wristband { project_name, .. } => {
                vec![self.t("dashboard.projects"), project_name.clone()]
            }
            Page::Exports => vec![self.t("gpui.nav.exports")],
            Page::CodeRegistry => vec![self.t("registry.title")],
            Page::Settings => vec![self.t("nav.settings")],
            Page::Help => vec![self.t("nav.help")],
        };
        let last = segments.len().saturating_sub(1);
        h_flex()
            .items_center()
            .gap_1()
            .children(segments.into_iter().enumerate().flat_map(|(i, segment)| {
                let is_last = i == last;
                let text = div()
                    .text_sm()
                    .when(is_last, |this| this.font_weight(FontWeight::MEDIUM))
                    .when(!is_last, |this| this.text_color(muted))
                    .child(segment)
                    .into_any_element();
                if is_last {
                    vec![text]
                } else {
                    vec![
                        text,
                        Icon::new(IconName::ChevronRight)
                            .small()
                            .text_color(muted)
                            .into_any_element(),
                    ]
                }
            }))
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, background) = (cx.theme().border, cx.theme().background);
        let export_project = match &self.page {
            Page::Wristband {
                project_id,
                project_name,
                ..
            } => Some((project_id.clone(), project_name.clone())),
            _ => None,
        };
        h_flex()
            .h_12()
            .px_4()
            .items_center()
            .gap_3()
            .border_b_1()
            .border_color(border)
            .bg(background)
            .child(
                SidebarToggleButton::new()
                    .collapsed(self.sidebar_collapsed)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sidebar_collapsed = !this.sidebar_collapsed;
                        cx.notify();
                    })),
            )
            .child(div().w(px(1.)).h_4().bg(border))
            .child(self.breadcrumb(cx))
            .child(div().flex_1())
            .when(export_project.is_some(), |this| {
                let (project_id, project_name) = export_project.clone().unwrap();
                this.child(
                    Button::new("header-export")
                        .outline()
                        .small()
                        .label(self.t("gpui.project.export"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title(this.t("gpui.project.export"))
                                .add_filter(this.t("gpui.import.filter"), &["kemxtri"])
                                .set_file_name(format!("{project_name}.kemxtri"))
                                .save_file()
                            {
                                let path = path.to_string_lossy().into_owned();
                                match this.service.export_project(&project_id, &path) {
                                    Ok(_) => this.error = None,
                                    Err(error) => this.set_error(&error),
                                }
                            }
                            cx.notify();
                        })),
                )
            })
            .when(export_project.is_none(), |this| {
                this.child(
                    Button::new("header-import")
                        .outline()
                        .small()
                        .label(self.t("gpui.import.button"))
                        .on_click(cx.listener(|this, _, _, cx| this.choose_import(cx))),
                )
            })
    }

    fn page_heading(&self, title: impl Into<String>) -> impl IntoElement {
        div()
            .text_2xl()
            .font_weight(FontWeight::SEMIBOLD)
            .child(title.into())
    }

    fn page_subtitle(&self, key: &str, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(self.t(key))
    }

    fn dashboard_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted, danger, radius, radius_lg, background, primary) = (
            cx.theme().border,
            cx.theme().muted_foreground,
            cx.theme().danger_foreground,
            cx.theme().radius,
            cx.theme().radius_lg,
            cx.theme().background,
            cx.theme().primary,
        );
        let error = self.error.clone();
        let overview = self.dashboard.clone();
        let empty = overview.is_none() && error.is_none();
        let now_ms = kemxtri_host::startup::local_now().unix_timestamp_nanos() as f64 / 1_000_000.0;
        let day_ms = 86_400_000.0;
        let by_date: HashMap<String, (u32, u32)> = overview
            .as_ref()
            .map(|o| {
                o.exports_per_day
                    .iter()
                    .map(|d| (d.date.clone(), (d.sheets, d.wristbands)))
                    .collect()
            })
            .unwrap_or_default();
        let range_total = |days: u32, offset: u32| -> (u32, u32) {
            (0..days)
                .map(|i| {
                    by_date
                        .get(&fmt_date(now_ms - (offset + i) as f64 * day_ms))
                        .copied()
                        .unwrap_or_default()
                })
                .fold((0, 0), |acc, day| (acc.0 + day.0, acc.1 + day.1))
        };
        let (_sheets30, wrist30) = range_total(30, 0);
        let (sheets_prev30, wrist_prev30) = range_total(30, 30);
        let pct_of = |current: u32, previous: u32| -> Option<i32> {
            if previous == 0 {
                None
            } else {
                Some(((current as f64 - previous as f64) * 100.0 / previous as f64).round() as i32)
            }
        };
        let sheets_pct = pct_of(
            overview
                .as_ref()
                .map(|o| o.sheets_exported_last_30_days)
                .unwrap_or(0),
            sheets_prev30,
        );
        let wrist_pct = pct_of(wrist30, wrist_prev30);
        let created_6m = self
            .projects
            .iter()
            .filter(|p| p.created_at_ms >= now_ms - 180.0 * day_ms)
            .count();
        let trend_line = |pct: Option<i32>| -> String {
            match pct {
                Some(p) if p > 0 => {
                    self.tp("gpui.dashboard.upThisPeriod", &[("pct", P::N(p as f64))])
                }
                Some(p) if p < 0 => self.tp(
                    "gpui.dashboard.downThisPeriod",
                    &[("pct", P::N((-p) as f64))],
                ),
                _ => self.t("gpui.dashboard.trendingUp"),
            }
        };
        let wrist_trend = trend_line(wrist_pct);
        let sheets_trend = trend_line(sheets_pct);
        let badge_text = |pct: Option<i32>| -> Option<(bool, String)> {
            pct.map(|p| {
                (
                    p >= 0,
                    if p >= 0 {
                        format!("+{p}%")
                    } else {
                        format!("{p}%")
                    },
                )
            })
        };
        let chart_days: u32 = match self.chart_range {
            0 => 90,
            1 => 30,
            _ => 7,
        };
        let mut points: Vec<(String, f64, f64)> = Vec::new();
        for i in (0..chart_days).rev() {
            let at = now_ms - i as f64 * day_ms;
            let (sheets, wristbands) = by_date.get(&fmt_date(at)).copied().unwrap_or_default();
            points.push((
                crate::i18n::day_month(at, self.lang),
                wristbands as f64,
                (wristbands + sheets) as f64,
            ));
        }
        let chart_empty = points.iter().all(|p| p.1 == 0.0 && p.2 == 0.0);
        let mut runs = self.dash_history.clone();
        runs.sort_by(|a, b| {
            b.generated_at_ms
                .partial_cmp(&a.generated_at_ms)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let scope_counts = [
            runs.len(),
            runs.iter()
                .filter(|r| matches!(r.scope, ScopeDto::NewRows))
                .count(),
            runs.iter()
                .filter(|r| matches!(r.scope, ScopeDto::Reprint))
                .count(),
        ];
        let filtered: Vec<HistoryRunDto> = runs
            .iter()
            .filter(|r| match self.dash_scope_tab {
                1 => matches!(r.scope, ScopeDto::NewRows),
                2 => matches!(r.scope, ScopeDto::Reprint),
                _ => true,
            })
            .cloned()
            .collect();
        let page_count = filtered.len().div_ceil(10).max(1);
        let page = self.dash_page.min(page_count - 1);
        let page_runs: Vec<HistoryRunDto> =
            filtered.iter().skip(page * 10).take(10).cloned().collect();
        let selected_count = filtered
            .iter()
            .filter(|r| self.selected_runs.contains(&r.id))
            .count();
        let all_page_selected =
            !page_runs.is_empty() && page_runs.iter().all(|r| self.selected_runs.contains(&r.id));
        let some_page_selected = page_runs.iter().any(|r| self.selected_runs.contains(&r.id));
        let section_card = |label: String,
                            value: String,
                            badge: Option<(bool, String)>,
                            foot_top: String,
                            foot_bottom: String,
                            up: bool|
         -> gpui_kit::AnyElement {
            v_flex()
                .flex_1()
                .gap_2()
                .p_5()
                .rounded(radius_lg)
                .border_1()
                .border_color(border)
                .shadow_xs()
                .bg(linear_gradient(
                    0.,
                    linear_color_stop(primary.opacity(0.05), 0.),
                    linear_color_stop(primary.opacity(0.), 1.),
                ))
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_sm().text_color(muted).child(label))
                        .when(badge.is_some(), |this| {
                            let (badge_up, badge_label) = badge.clone().unwrap();
                            this.child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .px_2()
                                    .py_1()
                                    .rounded_full()
                                    .border_1()
                                    .border_color(border)
                                    .child(
                                        Icon::new(if badge_up {
                                            AssetsIcon::TrendingUp
                                        } else {
                                            AssetsIcon::TrendingDown
                                        })
                                        .xsmall(),
                                    )
                                    .child(div().text_xs().child(badge_label)),
                            )
                        }),
                )
                .child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value),
                )
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(foot_top),
                                )
                                .child(
                                    Icon::new(if up {
                                        AssetsIcon::TrendingUp
                                    } else {
                                        AssetsIcon::TrendingDown
                                    })
                                    .small(),
                                ),
                        )
                        .child(div().text_sm().text_color(muted).child(foot_bottom)),
                )
                .into_any_element()
        };

        v_flex()
            .flex_1()
            .min_h_0()
            .id("dashboard-scroll")
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(self.import_banner(cx))
            .when(error.is_some(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(danger)
                        .child(error.unwrap_or_default()),
                )
            })
            .when(empty, |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.dashboard.noData")),
                )
            })
            .child(
                h_flex()
                    .gap_4()
                    .child(section_card(
                        self.t("gpui.dashboard.activeProjects"),
                        crate::i18n::count_format(
                            self.lang,
                            overview
                                .as_ref()
                                .map(|o| o.active_projects as f64)
                                .unwrap_or(0.),
                        ),
                        None,
                        self.tp(
                            "gpui.dashboard.createdLast6m",
                            &[("count", P::N(created_6m as f64))],
                        ),
                        self.t("dashboard.projectsNote"),
                        true,
                    ))
                    .child(section_card(
                        self.t("dashboard.wristbands"),
                        crate::i18n::count_format(self.lang, wrist30 as f64),
                        badge_text(wrist_pct),
                        wrist_trend,
                        self.t("dashboard.sheetsNote"),
                        wrist_pct.is_none_or(|p| p >= 0),
                    ))
                    .child(section_card(
                        self.t("gpui.dashboard.sheets30Days"),
                        crate::i18n::count_format(
                            self.lang,
                            overview
                                .as_ref()
                                .map(|o| o.sheets_exported_last_30_days as f64)
                                .unwrap_or(0.),
                        ),
                        badge_text(sheets_pct),
                        sheets_trend,
                        self.tp(
                            "gpui.dashboard.sheetsPrev30",
                            &[("count", P::N(sheets_prev30 as f64))],
                        ),
                        sheets_pct.is_none_or(|p| p >= 0),
                    ))
                    .child(section_card(
                        self.t("gpui.dashboard.codeRegistry"),
                        crate::i18n::count_format(
                            self.lang,
                            overview
                                .as_ref()
                                .map(|o| o.codes_issued as f64)
                                .unwrap_or(0.),
                        ),
                        None,
                        self.t("gpui.dashboard.codesAllTime"),
                        match self.code_totals {
                            Some(t) => self.tp(
                                "gpui.registry.totals",
                                &[
                                    ("active", P::N(t.active as f64)),
                                    ("retired", P::N(t.retired as f64)),
                                ],
                            ),
                            None => self.t("gpui.dashboard.codesIssued"),
                        },
                        true,
                    )),
            )
            .child(
                v_flex()
                    .gap_4()
                    .p_5()
                    .rounded(radius_lg)
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .shadow_xs()
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                v_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(self.t("gpui.dashboard.chartTitle")),
                                    )
                                    .child(div().text_sm().text_color(muted).child(self.tp(
                                        "gpui.dashboard.chartSubtitle",
                                        &[(
                                            "range",
                                            P::S(&self.t(match self.chart_range {
                                                0 => "dashboard.chart.last90",
                                                1 => "dashboard.chart.last30",
                                                _ => "dashboard.chart.last7",
                                            })),
                                        )],
                                    ))),
                            )
                            .child(
                                h_flex()
                                    .rounded(radius)
                                    .border_1()
                                    .border_color(border)
                                    .overflow_hidden()
                                    .children(
                                        [
                                            (0usize, "dashboard.chart.last90", "dash-range-90"),
                                            (1, "dashboard.chart.last30", "dash-range-30"),
                                            (2, "dashboard.chart.last7", "dash-range-7"),
                                        ]
                                        .into_iter()
                                        .map(
                                            |(index, key, id)| {
                                                Button::new(id)
                                                    .ghost()
                                                    .small()
                                                    .selected(self.chart_range == index)
                                                    .label(self.t(key))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.chart_range = index;
                                                        cx.notify();
                                                    }))
                                            },
                                        ),
                                    ),
                            ),
                    )
                    .when(chart_empty, |this| {
                        this.child(
                            div().h_64().flex().items_center().justify_center().child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(self.t("dashboard.chart.emptyDescription")),
                            ),
                        )
                    })
                    .when(!chart_empty, |this| {
                        this.child(
                            div().h_64().child(
                                AreaChart::new(points)
                                    .id("dashboard-chart")
                                    .x(|point: &(String, f64, f64)| point.0.clone())
                                    .y(|point: &(String, f64, f64)| point.2)
                                    .stroke(cx.theme().chart_2)
                                    .fill(cx.theme().chart_1.opacity(0.7))
                                    .name(self.t("dashboard.sheets"))
                                    .natural()
                                    .y(|point: &(String, f64, f64)| point.1)
                                    .stroke(cx.theme().chart_5)
                                    .fill(linear_gradient(
                                        180.,
                                        linear_color_stop(primary.opacity(0.9), 0.),
                                        linear_color_stop(primary.opacity(0.35), 1.),
                                    ))
                                    .name(self.t("gpui.dashboard.chartTitle"))
                                    .natural()
                                    .x_tick_count(6)
                                    .grid_dashed(true)
                                    .y_axis(false),
                            ),
                        )
                    }),
            )
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        h_flex()
                            .gap_1()
                            .p_1()
                            .rounded(radius_lg)
                            .bg(cx.theme().secondary)
                            .children(
                                [
                                    (0usize, "gpui.dashboard.allRuns"),
                                    (1, "history.scope.newRows"),
                                    (2, "history.scope.reprint"),
                                ]
                                .into_iter()
                                .enumerate()
                                .map(|(tab, (index, key))| {
                                    let label = self.t(key);
                                    let count = scope_counts[tab];
                                    Button::new(format!("dash-scope-tab-{index}"))
                                        .small()
                                        .selected(self.dash_scope_tab == index)
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_2()
                                                .child(div().child(label))
                                                .when(index > 0, |this| {
                                                    this.child(
                                                        div().text_xs().text_color(muted).child(
                                                            crate::i18n::count_format(
                                                                self.lang,
                                                                count as f64,
                                                            ),
                                                        ),
                                                    )
                                                }),
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.dash_scope_tab = index;
                                            this.dash_page = 0;
                                            cx.notify();
                                        }))
                                }),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("dash-customize").outline().small().child(
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .child(Icon::new(AssetsIcon::Columns3).small())
                                        .child(self.t("table.customizeColumns"))
                                        .child(Icon::new(IconName::ChevronDown).small()),
                                ),
                            )
                            .child(
                                Button::new("dash-new-project")
                                    .outline()
                                    .small()
                                    .icon(IconName::Plus)
                                    .label(self.t("projects.newTitle"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open(Page::Projects, cx);
                                        this.show_new = true;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .rounded(radius_lg)
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .overflow_hidden()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_3()
                            .px_3()
                            .py_2()
                            .bg(cx.theme().secondary)
                            .border_b_1()
                            .border_color(border)
                            .child(div().w_6())
                            .child(div().w_6().flex().justify_center().child({
                                let page_ids: Vec<String> =
                                    page_runs.iter().map(|r| r.id.clone()).collect();
                                let weak = cx.weak_entity();
                                Checkbox::new("run-select-all")
                                    .checked(all_page_selected)
                                    .indeterminate(some_page_selected && !all_page_selected)
                                    .accessibility_label(self.t("table.selectAll"))
                                    .on_click(move |checked, _, app| {
                                        let checked = *checked;
                                        let ids = page_ids.clone();
                                        weak.update(app, |this, cx| {
                                            for id in ids {
                                                if checked {
                                                    this.selected_runs.insert(id);
                                                } else {
                                                    this.selected_runs.remove(&id);
                                                }
                                            }
                                            cx.notify();
                                        })
                                        .ok();
                                    })
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(self.t("gpui.table.project")),
                            )
                            .child(
                                div()
                                    .w(px(144.))
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(self.t("gpui.common.scope")),
                            )
                            .child(
                                div()
                                    .w(px(144.))
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(self.t("common.status")),
                            )
                            .child(
                                div()
                                    .w(px(112.))
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_right()
                                    .child(self.t("dashboard.wristbands")),
                            )
                            .child(
                                div()
                                    .w_20()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_right()
                                    .child(self.t("dashboard.sheets")),
                            )
                            .child(
                                div()
                                    .w(px(112.))
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(self.t("gpui.table.reviewer")),
                            )
                            .child(div().w_6()),
                    )
                    .when(page_runs.is_empty(), |this| {
                        this.child(
                            div()
                                .p_4()
                                .text_sm()
                                .text_color(muted)
                                .child(self.t("gpui.dashboard.noExports90")),
                        )
                    })
                    .children(page_runs.iter().map(|run| {
                        let scope_label = match run.scope {
                            ScopeDto::All => self.t("history.scope.all"),
                            ScopeDto::NewRows => self.t("history.scope.newRows"),
                            ScopeDto::Reprint => self.t("history.scope.reprint"),
                        };
                        let is_reprint = matches!(run.scope, ScopeDto::Reprint);
                        let status_label = if is_reprint {
                            self.t("history.scope.reprint")
                        } else {
                            self.t("gpui.dashboard.completed")
                        };
                        let weak = cx.weak_entity();
                        let run_id = run.id.clone();
                        let checked = self.selected_runs.contains(&run.id);
                        h_flex()
                            .id(SharedString::from(run.id.clone()))
                            .items_center()
                            .gap_3()
                            .px_3()
                            .py_2()
                            .border_b_1()
                            .border_color(border)
                            .child(
                                div()
                                    .w_6()
                                    .flex()
                                    .justify_center()
                                    .text_color(muted)
                                    .child(Icon::new(AssetsIcon::GripVertical).small()),
                            )
                            .child(
                                div().w_6().flex().justify_center().child(
                                    Checkbox::new(format!("run-select-{}", run.id))
                                        .checked(checked)
                                        .accessibility_label(self.t("table.selectRow"))
                                        .on_click(move |checked, _, app| {
                                            let checked = *checked;
                                            let id = run_id.clone();
                                            weak.update(app, |this, cx| {
                                                if checked {
                                                    this.selected_runs.insert(id);
                                                } else {
                                                    this.selected_runs.remove(&id);
                                                }
                                                cx.notify();
                                            })
                                            .ok();
                                        }),
                                ),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(run.project_name.clone()),
                                    )
                                    .child(div().text_xs().text_color(muted).child(format!(
                                        "{} · {}",
                                        run.wristband_name,
                                        crate::i18n::date_time(
                                            Some(run.generated_at_ms),
                                            self.lang
                                        )
                                    ))),
                            )
                            .child(
                                div().w(px(144.)).child(
                                    div()
                                        .px_2()
                                        .py_1()
                                        .rounded_full()
                                        .border_1()
                                        .border_color(border)
                                        .child(div().text_xs().child(scope_label)),
                                ),
                            )
                            .child(
                                div().w(px(144.)).child(
                                    h_flex()
                                        .items_center()
                                        .gap_1()
                                        .px_2()
                                        .py_1()
                                        .rounded_full()
                                        .border_1()
                                        .border_color(border)
                                        .child(
                                            Icon::new(if is_reprint {
                                                AssetsIcon::LoaderCircle
                                            } else {
                                                AssetsIcon::CircleCheck
                                            })
                                            .xsmall(),
                                        )
                                        .child(div().text_xs().child(status_label)),
                                ),
                            )
                            .child(div().w(px(112.)).text_sm().text_right().child(
                                crate::i18n::count_format(
                                    self.lang,
                                    (run.last_row - run.first_row + 1) as f64,
                                ),
                            ))
                            .child(div().w_20().text_sm().text_right().child(
                                crate::i18n::count_format(
                                    self.lang,
                                    (run.last_sheet - run.first_sheet + 1) as f64,
                                ),
                            ))
                            .child(
                                div()
                                    .w(px(112.))
                                    .text_sm()
                                    .child(self.t("gpui.nav.operator")),
                            )
                            .child(
                                div()
                                    .w_6()
                                    .flex()
                                    .justify_center()
                                    .text_color(muted)
                                    .child(Icon::new(AssetsIcon::EllipsisVertical).small()),
                            )
                    })),
            )
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_sm().text_color(muted).child(self.tp(
                        "table.selected",
                        &[
                            ("selected", P::N(selected_count as f64)),
                            ("total", P::N(filtered.len() as f64)),
                        ],
                    )))
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().child(self.t("table.rowsPerPage")))
                            .child(
                                div()
                                    .w(px(56.))
                                    .px_2()
                                    .py_1()
                                    .rounded(radius)
                                    .border_1()
                                    .border_color(border)
                                    .text_sm()
                                    .child(crate::i18n::count_format(self.lang, 10.)),
                            )
                            .child(div().text_sm().child(self.tp(
                                "table.page",
                                &[
                                    ("page", P::N((page + 1) as f64)),
                                    ("pages", P::N(page_count as f64)),
                                ],
                            )))
                            .child(
                                Button::new("dash-page-first")
                                    .ghost()
                                    .small()
                                    .icon(AssetsIcon::ChevronsLeft)
                                    .disabled(page == 0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.dash_page = 0;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("dash-page-prev")
                                    .ghost()
                                    .small()
                                    .icon(AssetsIcon::ChevronLeft)
                                    .disabled(page == 0)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.dash_page = page.saturating_sub(1);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("dash-page-next")
                                    .ghost()
                                    .small()
                                    .icon(AssetsIcon::ChevronRight)
                                    .disabled(page + 1 >= page_count)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.dash_page = (page + 1).min(page_count - 1);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("dash-page-last")
                                    .ghost()
                                    .small()
                                    .icon(AssetsIcon::ChevronsRight)
                                    .disabled(page + 1 >= page_count)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.dash_page = page_count - 1;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
    }

    fn exports_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted, danger, radius, radius_lg, background, primary, primary_fg) = (
            cx.theme().border,
            cx.theme().muted_foreground,
            cx.theme().danger_foreground,
            cx.theme().radius,
            cx.theme().radius_lg,
            cx.theme().background,
            cx.theme().primary,
            cx.theme().primary_foreground,
        );
        let error = self.error.clone();
        let mut runs = self.history.clone();
        runs.sort_by(|a, b| {
            b.generated_at_ms
                .partial_cmp(&a.generated_at_ms)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let filtered: Vec<(usize, HistoryRunDto)> = runs
            .iter()
            .enumerate()
            .filter(|(_, r)| match self.exports_scope_tab {
                1 => matches!(r.scope, ScopeDto::NewRows),
                2 => matches!(r.scope, ScopeDto::Reprint),
                _ => true,
            })
            .map(|(i, r)| (i, r.clone()))
            .collect();
        let empty = filtered.is_empty() && error.is_none();
        let total_runs = runs.len();

        v_flex()
            .flex_1()
            .min_h_0()
            .id("exports-scroll")
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(self.page_heading(self.t("gpui.nav.exports")))
            .child(self.page_subtitle("history.description", cx))
            .child(
                h_flex().gap_2().children(
                    [
                        (0usize, "gpui.dashboard.allRuns"),
                        (1, "history.scope.newRows"),
                        (2, "history.scope.reprint"),
                    ]
                    .into_iter()
                    .map(|(index, key)| {
                        Button::new(format!("exports-tab-{index}"))
                            .small()
                            .selected(self.exports_scope_tab == index)
                            .label(self.t(key))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.exports_scope_tab = index;
                                cx.notify();
                            }))
                    }),
                ),
            )
            .when(error.is_some(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(danger)
                        .child(error.unwrap_or_default()),
                )
            })
            .when(empty, |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.history.noExports")),
                )
            })
            .child(
                v_flex()
                    .gap_3()
                    .p_5()
                    .rounded(radius_lg)
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("gpui.exports.historyTitle")),
                    )
                    .when(!empty, |this| {
                        this.child(
                            v_flex()
                                .rounded(radius)
                                .border_1()
                                .border_color(border)
                                .overflow_hidden()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_3()
                                        .px_3()
                                        .py_2()
                                        .bg(cx.theme().secondary)
                                        .border_b_1()
                                        .border_color(border)
                                        .child(
                                            div()
                                                .w(px(90.))
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(self.t("gpui.table.run")),
                                        )
                                        .child(
                                            div()
                                                .w(px(190.))
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(self.t("gpui.table.date")),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(self.t("gpui.table.project")),
                                        )
                                        .child(
                                            div()
                                                .w(px(200.))
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(self.t("gpui.common.scope")),
                                        )
                                        .child(
                                            div()
                                                .w(px(90.))
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(self.t("history.rows")),
                                        )
                                        .child(
                                            div()
                                                .w(px(130.))
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(self.t("common.status")),
                                        ),
                                )
                                .children(filtered.iter().map(|(index, run)| {
                                    let scope_label = match run.scope {
                                        ScopeDto::All => self.t("history.scope.all"),
                                        ScopeDto::NewRows => self.t("history.scope.newRows"),
                                        ScopeDto::Reprint => self.t("history.scope.reprint"),
                                    };
                                    let is_reprint = matches!(run.scope, ScopeDto::Reprint);
                                    h_flex()
                                        .id(SharedString::from(run.id.clone()))
                                        .items_center()
                                        .gap_3()
                                        .px_3()
                                        .py_2()
                                        .border_b_1()
                                        .border_color(border)
                                        .child(
                                            div()
                                                .w(px(90.))
                                                .font_family(self.fonts.mono.clone())
                                                .text_sm()
                                                .child(format!("R-{}", total_runs - index)),
                                        )
                                        .child(
                                            div()
                                                .w(px(190.))
                                                .font_family(self.fonts.mono.clone())
                                                .text_sm()
                                                .child(crate::i18n::date_time(
                                                    Some(run.generated_at_ms),
                                                    self.lang,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .text_sm()
                                                .child(run.project_name.clone()),
                                        )
                                        .child(div().w(px(200.)).text_sm().child(scope_label))
                                        .child(div().w(px(90.)).text_sm().child(
                                            crate::i18n::count_format(
                                                self.lang,
                                                (run.last_row - run.first_row + 1) as f64,
                                            ),
                                        ))
                                        .child(
                                            div().w(px(130.)).child(
                                                div()
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_full()
                                                    .when(is_reprint, |this| {
                                                        this.bg(cx.theme().secondary)
                                                    })
                                                    .when(!is_reprint, |this| {
                                                        this.bg(primary).text_color(primary_fg)
                                                    })
                                                    .child(div().text_xs().child(if is_reprint {
                                                        self.t("history.scope.reprint")
                                                    } else {
                                                        self.t("gpui.dashboard.completed")
                                                    })),
                                            ),
                                        )
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(self.t("gpui.exports.footnote")),
            )
    }

    fn run_code_search(&mut self, query: &str, cx: &mut Context<Self>) {
        self.code_searched = true;
        match self.service.search_codes(query) {
            Ok(found) => {
                self.code_results = found.matches;
                self.code_more = found.more;
                self.error = None;
            }
            Err(error) => self.set_error(&error),
        }
        cx.notify();
    }

    fn codes_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted, danger, radius, radius_lg, background, primary, primary_fg) = (
            cx.theme().border,
            cx.theme().muted_foreground,
            cx.theme().danger_foreground,
            cx.theme().radius,
            cx.theme().radius_lg,
            cx.theme().background,
            cx.theme().primary,
            cx.theme().primary_foreground,
        );
        let error = self.error.clone();
        let totals = self.code_totals;
        let projects_using = self
            .dash_history
            .iter()
            .map(|r| r.project_id.as_str())
            .collect::<HashSet<_>>()
            .len();
        let searched = self.code_searched;
        let more = self.code_more;
        let empty = searched && self.code_results.is_empty() && error.is_none();

        v_flex()
            .flex_1()
            .min_h_0()
            .id("codes-scroll")
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(
                v_flex()
                    .gap_1()
                    .child(self.page_heading(self.t("registry.title")))
                    .child(self.page_subtitle("registry.description", cx)),
            )
            .child(
                h_flex().gap_4().children(
                    [
                        (
                            self.t("registry.issued"),
                            totals.map(|t| crate::i18n::count_format(self.lang, t.active as f64)),
                        ),
                        (
                            self.t("registry.retired"),
                            totals.map(|t| crate::i18n::count_format(self.lang, t.retired as f64)),
                        ),
                        (
                            self.t("gpui.registry.projectsUsing"),
                            Some(crate::i18n::count_format(self.lang, projects_using as f64)),
                        ),
                    ]
                    .into_iter()
                    .map(|(label, value)| {
                        v_flex()
                            .flex_1()
                            .gap_1()
                            .p_5()
                            .rounded(radius_lg)
                            .border_1()
                            .border_color(border)
                            .bg(background)
                            .child(div().text_sm().text_color(muted).child(label))
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(value.unwrap_or_else(|| "—".into())),
                            )
                    }),
                ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().w_72().child(Input::new(&self.code_query)))
                    .child(
                        Button::new("code-search")
                            .outline()
                            .small()
                            .label(self.t("gpui.common.search"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let query = this.code_query.read(cx).value().to_string();
                                this.run_code_search(&query, cx);
                            })),
                    ),
            )
            .when(error.is_some(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(danger)
                        .child(error.unwrap_or_default()),
                )
            })
            .when(!searched, |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.registry.searchHint")),
                )
            })
            .when(empty, |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.registry.noMatches")),
                )
            })
            .when(more, |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.registry.moreMatches")),
                )
            })
            .child(
                v_flex()
                    .gap_3()
                    .p_5()
                    .rounded(radius_lg)
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("gpui.registry.codesTitle")),
                    )
                    .when(!self.code_results.is_empty(), |this| {
                        this.child(
                            v_flex()
                                .rounded(radius)
                                .border_1()
                                .border_color(border)
                                .overflow_hidden()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_3()
                                        .px_3()
                                        .py_2()
                                        .bg(cx.theme().secondary)
                                        .border_b_1()
                                        .border_color(border)
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child("UID"),
                                        )
                                        .child(
                                            div()
                                                .w(px(300.))
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(self.t("gpui.table.project")),
                                        )
                                        .child(
                                            div()
                                                .w(px(150.))
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(self.t("registry.issued")),
                                        )
                                        .child(
                                            div()
                                                .w(px(120.))
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(self.t("common.status")),
                                        ),
                                )
                                .children(self.code_results.iter().map(|code| {
                                    let active = matches!(code.status, CodeStatusDto::Active);
                                    let secondary = [
                                        code.wristband_name.clone().unwrap_or_default(),
                                        match code.row {
                                            Some(row) => self.tp(
                                                "gpui.registry.rowNumber",
                                                &[("row", P::N(row as f64))],
                                            ),
                                            None => String::new(),
                                        },
                                    ]
                                    .into_iter()
                                    .filter(|s| !s.is_empty())
                                    .collect::<Vec<_>>()
                                    .join(" · ");
                                    h_flex()
                                        .id(SharedString::from(code.code.clone()))
                                        .items_center()
                                        .gap_3()
                                        .px_3()
                                        .py_2()
                                        .border_b_1()
                                        .border_color(border)
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .font_family(self.fonts.mono.clone())
                                                .text_sm()
                                                .child(code.code.clone()),
                                        )
                                        .child(
                                            v_flex()
                                                .w(px(300.))
                                                .gap_0()
                                                .child(div().text_sm().child(
                                                    code.project_name.clone().unwrap_or_else(
                                                        || {
                                                            code.wristband_name
                                                                .clone()
                                                                .unwrap_or_else(|| "—".into())
                                                        },
                                                    ),
                                                ))
                                                .when(!secondary.is_empty(), |this| {
                                                    this.child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(secondary),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .w(px(150.))
                                                .font_family(self.fonts.mono.clone())
                                                .text_sm()
                                                .child(fmt_date(code.issued_at_ms)),
                                        )
                                        .child(
                                            div().w(px(120.)).child(
                                                div()
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_full()
                                                    .when(active, |this| {
                                                        this.bg(primary).text_color(primary_fg)
                                                    })
                                                    .when(!active, |this| {
                                                        this.bg(cx.theme().secondary)
                                                    })
                                                    .child(div().text_xs().child(if active {
                                                        self.t("registry.issued")
                                                    } else {
                                                        self.t("registry.retired")
                                                    })),
                                            ),
                                        )
                                })),
                        )
                    }),
            )
    }

    fn settings_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted, danger, radius_lg, background) = (
            cx.theme().border,
            cx.theme().muted_foreground,
            cx.theme().danger_foreground,
            cx.theme().radius_lg,
            cx.theme().background,
        );
        let info = self.app_info.clone();
        let settings_error = self.error.clone();
        let backup = self.backup_info.as_ref();
        let backup_result = self.backup_result.clone();
        let backup_busy = self.backup_busy;
        let confirm_restore = self.confirm_restore;
        let (summary_created, summary_version): (Option<String>, Option<String>) =
            match &self.backup_summary {
                Some(s) => (
                    Some(crate::i18n::date_time(Some(s.created_at_ms), self.lang)),
                    Some(s.version.clone()),
                ),
                None => (None, None),
            };

        v_flex()
            .flex_1()
            .min_h_0()
            .id("settings-scroll")
            .overflow_y_scroll()
            .p_6()
            .gap_5()
            .child(self.page_heading(self.t("nav.settings")))
            .child(self.page_subtitle("gpui.settings.subtitle", cx))
            .child(
                v_flex()
                    .gap_3()
                    .p_5()
                    .rounded(radius_lg)
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("gpui.settings.appearance")),
                    )
                    .child(
                        Switch::new("dark-mode")
                            .label(self.t("gpui.settings.darkMode"))
                            .checked(self.dark)
                            .on_change(cx.listener(|this, value, _, cx| {
                                this.dark = *value;
                                let fonts = this.fonts.clone();
                                crate::theme::apply(cx, &fonts, this.dark);
                                this.save_settings();
                                cx.notify();
                            })),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .w_32()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(self.t("settings.language")),
                            )
                            .child(
                                RadioGroup::new("language")
                                    .children(["English", "Bahasa Indonesia"])
                                    .selected_index(Some(match self.lang {
                                        Lang::En => 0,
                                        Lang::Id => 1,
                                    }))
                                    .on_change(cx.listener(|this, value, _, cx| {
                                        this.lang = if *value == 1 { Lang::Id } else { Lang::En };
                                        this.save_settings();
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(self.t("gpui.settings.savedNote")),
                    ),
            )
            .child(
                v_flex()
                    .gap_2()
                    .p_5()
                    .rounded(radius_lg)
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("settings.about.title")),
                    )
                    .when(info.is_none(), |this| {
                        this.child(
                            div()
                                .text_sm()
                                .text_color(muted)
                                .child(self.t("gpui.settings.aboutUnavailable")),
                        )
                    })
                    .when(info.is_some(), |this| {
                        let AppInfo {
                            version,
                            data_dir,
                            schema,
                        } = info.unwrap();
                        this.child(
                            v_flex()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .gap_3()
                                        .child(
                                            div()
                                                .w_32()
                                                .text_sm()
                                                .text_color(muted)
                                                .child(self.t("settings.version")),
                                        )
                                        .child(
                                            div()
                                                .font_family(self.fonts.mono.clone())
                                                .text_sm()
                                                .child(version),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_3()
                                        .child(
                                            div()
                                                .w_32()
                                                .text_sm()
                                                .text_color(muted)
                                                .child(self.t("settings.dataFolder")),
                                        )
                                        .child(
                                            div()
                                                .font_family(self.fonts.mono.clone())
                                                .text_sm()
                                                .flex_1()
                                                .child(data_dir),
                                        ),
                                )
                                .child(v_flex().gap_1().children(schema.into_iter().map(
                                    |(module, version)| {
                                        h_flex()
                                            .gap_3()
                                            .child(
                                                div()
                                                    .w_40()
                                                    .text_sm()
                                                    .text_color(muted)
                                                    .child(module),
                                            )
                                            .child(
                                                div()
                                                    .font_family(self.fonts.mono.clone())
                                                    .text_sm()
                                                    .child(format!("v{version}")),
                                            )
                                    },
                                ))),
                        )
                    }),
            )
            .child(
                v_flex()
                    .gap_2()
                    .p_5()
                    .rounded(radius_lg)
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("gpui.settings.backupRestore")),
                    )
                    .when(settings_error.is_some(), |this| {
                        this.child(
                            div()
                                .text_sm()
                                .text_color(danger)
                                .child(settings_error.unwrap_or_default()),
                        )
                    })
                    .when(backup.is_none(), |this| {
                        this.child(
                            div()
                                .text_sm()
                                .text_color(muted)
                                .child(self.t("gpui.settings.backupInfoUnavailable")),
                        )
                    })
                    .children(backup.iter().flat_map(|info| {
                        let latest = match &info.latest {
                            Some(file) => format!(
                                "{} · {}",
                                crate::i18n::date_time(Some(file.created_at_ms), self.lang),
                                crate::i18n::bytes(Some(file.size_bytes), self.lang)
                            ),
                            None => self.t("settings.noneYet"),
                        };
                        [
                            info_row(
                                self.t("settings.backupFolder"),
                                info.backup_dir.clone(),
                                muted,
                            )
                            .into_any_element(),
                            info_row(self.t("gpui.settings.latestBackup"), latest, muted)
                                .into_any_element(),
                            info_row(
                                self.t("settings.automatic"),
                                self.tp(
                                    "gpui.settings.automaticKept",
                                    &[("count", P::N(info.automatic_count as f64))],
                                ),
                                muted,
                            )
                            .into_any_element(),
                        ]
                    }))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                Button::new("backup-now")
                                    .primary()
                                    .small()
                                    .label(self.t("settings.backUpNow"))
                                    .disabled(backup_busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.backup_busy {
                                            return;
                                        }
                                        let stamp = fmt_date(
                                            time::OffsetDateTime::now_utc().unix_timestamp_nanos()
                                                as f64
                                                / 1_000_000.0,
                                        );
                                        if let Some(path) = rfd::FileDialog::new()
                                            .set_title(this.t("gpui.settings.backUpTitle"))
                                            .set_file_name(format!("kemxtri-backup-{stamp}.zip"))
                                            .save_file()
                                        {
                                            let path = path.to_string_lossy().into_owned();
                                            this.backup_busy = true;
                                            this.backup_result = None;
                                            this.error = None;
                                            let service = this.service.clone();
                                            cx.spawn(async move |this, cx| {
                                                let result = cx
                                                    .background_spawn(async move {
                                                        service.backup_now(&path)
                                                    })
                                                    .await;
                                                this.update(cx, |this, cx| {
                                                    this.backup_busy = false;
                                                    match result {
                                                        Ok(file) => {
                                                            this.backup_result = Some(this.t1(
                                                                "gpui.settings.backupWritten",
                                                                "path",
                                                                P::S(&file.path),
                                                            ));
                                                            this.backup_info =
                                                                this.service.backup_info().ok();
                                                            this.error = None;
                                                        }
                                                        Err(error) => this.set_error(&error),
                                                    }
                                                    cx.notify();
                                                })
                                                .ok();
                                            })
                                            .detach();
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("backup-restore-choose")
                                    .ghost()
                                    .small()
                                    .label(self.t("settings.restoreFrom"))
                                    .disabled(backup_busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(path) = rfd::FileDialog::new()
                                            .set_title(this.t("gpui.settings.restore"))
                                            .add_filter(
                                                this.t("gpui.settings.backupFilter"),
                                                &["zip"],
                                            )
                                            .pick_file()
                                        {
                                            let path = path.to_string_lossy().into_owned();
                                            match this.service.inspect_backup(&path) {
                                                Ok(summary) => {
                                                    this.backup_path = Some(path);
                                                    this.backup_summary = Some(summary);
                                                    this.confirm_restore = false;
                                                    this.error = None;
                                                }
                                                Err(error) => this.set_error(&error),
                                            }
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when(backup_result.is_some(), |this| {
                        this.child(
                            div()
                                .text_sm()
                                .text_color(muted)
                                .child(backup_result.unwrap_or_default()),
                        )
                    })
                    .when(summary_created.is_some(), |this| {
                        this.child(
                            v_flex()
                                .gap_2()
                                .child(info_row(
                                    self.t("gpui.settings.backupMade"),
                                    summary_created.clone().unwrap_or_default(),
                                    muted,
                                ))
                                .child(info_row(
                                    self.t("gpui.settings.madeByVersion"),
                                    summary_version.clone().unwrap_or_default(),
                                    muted,
                                ))
                                .when(!confirm_restore, |this| {
                                    this.child(
                                        Button::new("backup-restore-arm")
                                            .ghost()
                                            .small()
                                            .danger()
                                            .label(self.t("gpui.settings.restoreArm"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.confirm_restore = true;
                                                cx.notify();
                                            })),
                                    )
                                })
                                .when(confirm_restore, |this| {
                                    this.child(
                                        h_flex()
                                            .gap_2()
                                            .items_center()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .child(self.t("gpui.settings.restoreNote")),
                                            )
                                            .child(
                                                Button::new("backup-restore-confirm")
                                                    .danger()
                                                    .small()
                                                    .label(self.t("gpui.settings.restore"))
                                                    .disabled(backup_busy)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        if this.backup_busy {
                                                            return;
                                                        }
                                                        let Some(path) = this.backup_path.clone()
                                                        else {
                                                            return;
                                                        };
                                                        this.backup_busy = true;
                                                        let service = this.service.clone();
                                                        cx.spawn(async move |this, cx| {
                                                            let result = cx
                                                                .background_spawn(async move {
                                                                    service.restore_backup(&path)
                                                                })
                                                                .await;
                                                            this.update(cx, |this, cx| {
                                                                this.backup_busy = false;
                                                                match result {
                                                                    Ok(()) => {
                                                                        this.backup_summary = None;
                                                                        this.backup_path = None;
                                                                        this.confirm_restore =
                                                                            false;
                                                                        this.backup_info = this
                                                                            .service
                                                                            .backup_info()
                                                                            .ok();
                                                                        this.app_info = this
                                                                            .service
                                                                            .app_info()
                                                                            .ok();
                                                                        this.reload();
                                                                        this.page = Page::Projects;
                                                                        this.error = None;
                                                                        this.backup_result =
                                                                    Some(this.t(
                                                                        "gpui.settings.restored",
                                                                    ));
                                                                    }
                                                                    Err(error) => {
                                                                        this.set_error(&error)
                                                                    }
                                                                }
                                                                cx.notify();
                                                            })
                                                            .ok();
                                                        })
                                                        .detach();
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                Button::new("backup-restore-cancel")
                                                    .ghost()
                                                    .small()
                                                    .label(self.t("common.cancel"))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.confirm_restore = false;
                                                        cx.notify();
                                                    })),
                                            ),
                                    )
                                }),
                        )
                    }),
            )
    }

    fn help_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted, radius_lg, background) = (
            cx.theme().border,
            cx.theme().muted_foreground,
            cx.theme().radius_lg,
            cx.theme().background,
        );
        let card = |title: String, body: String| {
            v_flex()
                .flex_1()
                .gap_2()
                .p_5()
                .rounded(radius_lg)
                .border_1()
                .border_color(border)
                .bg(background)
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(div().text_sm().text_color(muted).child(body))
                .into_any_element()
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .id("help-scroll")
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(
                v_flex()
                    .gap_1()
                    .child(self.page_heading(self.t("nav.help")))
                    .child(self.page_subtitle("gpui.help.subtitle", cx)),
            )
            .child(card(self.t("help.flow.title"), self.t("gpui.help.flow")))
            .child(
                h_flex()
                    .gap_4()
                    .child(card(
                        self.t("dashboard.projects"),
                        self.t("gpui.help.organize"),
                    ))
                    .child(card(self.t("help.data.title"), self.t("gpui.help.local"))),
            )
    }

    fn projects_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted, danger, radius, radius_lg, background, primary, primary_fg) = (
            cx.theme().border,
            cx.theme().muted_foreground,
            cx.theme().danger_foreground,
            cx.theme().radius,
            cx.theme().radius_lg,
            cx.theme().background,
            cx.theme().primary,
            cx.theme().primary_foreground,
        );
        let error = self.error.clone();
        let show_new = self.show_new;
        let query = self
            .project_query
            .read(cx)
            .value()
            .to_string()
            .to_lowercase();
        let filtered: Vec<ProjectDto> = self
            .projects
            .iter()
            .filter(|p| query.is_empty() || p.name.to_lowercase().contains(&query))
            .cloned()
            .collect();
        let empty = filtered.is_empty() && error.is_none();

        v_flex()
            .flex_1()
            .min_h_0()
            .id("projects-scroll")
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(self.page_heading(self.t("dashboard.projects")))
                            .child(self.page_subtitle("gpui.projects.subtitle", cx)),
                    )
                    .child(
                        Button::new("project-new")
                            .primary()
                            .small()
                            .label(self.t("projects.newTitle"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_new = true;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(380.))
                            .child(Input::new(&self.project_query).id("project-search")),
                    )
                    .child(div().text_sm().text_color(muted).child(self.tp(
                        "gpui.projects.count",
                        &[("count", P::N(filtered.len() as f64))],
                    ))),
            )
            .child(self.import_banner(cx))
            .when(show_new, |this| {
                this.child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().w_72().child(Input::new(&self.name_input)))
                        .child(
                            Button::new("project-create")
                                .primary()
                                .small()
                                .label(self.t("common.create"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let name = this.name_input.read(cx).value().to_string();
                                    match this.service.create_project(name) {
                                        Ok(_) => {
                                            this.show_new = false;
                                            this.name_input = cx.new(|cx| {
                                                InputState::new(window, cx).placeholder(
                                                    this.t("gpui.projects.namePlaceholder"),
                                                )
                                            });
                                            this.reload();
                                        }
                                        Err(error) => this.set_error(&error),
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("project-cancel")
                                .ghost()
                                .small()
                                .label(self.t("common.cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.show_new = false;
                                    cx.notify();
                                })),
                        ),
                )
            })
            .when(error.is_some(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(danger)
                        .child(error.unwrap_or_default()),
                )
            })
            .when(empty, |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.projects.empty")),
                )
            })
            .when(!filtered.is_empty(), |this| {
                this.child(
                    v_flex()
                        .rounded(radius_lg)
                        .border_1()
                        .border_color(border)
                        .bg(background)
                        .overflow_hidden()
                        .children(filtered.iter().map(|project| {
                            let id = project.id.clone();
                            let name = project.name.clone();
                            let initial = name
                                .chars()
                                .next()
                                .map(|c| c.to_uppercase().collect::<String>())
                                .unwrap_or_else(|| "?".into());
                            let material = self
                                .dash_wristbands
                                .iter()
                                .find(|w| w.project_id == project.id && !w.material.is_empty())
                                .map(|w| w.material.clone());
                            let locked = self.dash_wristbands.iter().any(|w| {
                                w.project_id == project.id
                                    && matches!(w.status, WristbandStatusDto::Exported)
                            });
                            let updated = self.tp(
                                "gpui.projects.updated",
                                &[(
                                    "date",
                                    P::S(&crate::i18n::date_time(
                                        Some(project.updated_at_ms),
                                        self.lang,
                                    )),
                                )],
                            );
                            let mut meta_parts = vec![self.tp(
                                "gpui.projects.wristbandCount",
                                &[("count", P::N(project.wristband_count as f64))],
                            )];
                            if let Some(material) = material {
                                meta_parts.push(material);
                            }
                            meta_parts.push(updated);
                            h_flex()
                                .id(SharedString::from(project.id.clone()))
                                .items_center()
                                .gap_3()
                                .px_4()
                                .py_3()
                                .border_b_1()
                                .border_color(border)
                                .child(
                                    div()
                                        .size_9()
                                        .rounded(radius)
                                        .bg(cx.theme().secondary)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(initial),
                                )
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap_0()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family(self.fonts.mono.clone())
                                                .text_color(muted)
                                                .child(meta_parts.join(" · ")),
                                        ),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py_1()
                                        .rounded_full()
                                        .when(locked, |this| {
                                            this.bg(primary).text_color(primary_fg)
                                        })
                                        .when(!locked, |this| this.bg(cx.theme().secondary))
                                        .child(div().text_xs().child(if locked {
                                            self.t("gpui.projects.locked")
                                        } else {
                                            self.t("gpui.projects.draft")
                                        })),
                                )
                                .child(
                                    Button::new(format!("open-{}", project.id))
                                        .ghost()
                                        .small()
                                        .label(self.t("common.open"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_project(id.clone(), name.clone(), cx)
                                        })),
                                )
                        })),
                )
            })
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .p_5()
                    .rounded(radius_lg)
                    .bg(cx.theme().secondary)
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.t("gpui.projects.moveTitle")),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(self.t("gpui.projects.moveText")),
                            ),
                    )
                    .child(
                        Button::new("project-import")
                            .outline()
                            .small()
                            .label(self.t("common.importEllipsis"))
                            .on_click(cx.listener(|this, _, _, cx| this.choose_import(cx))),
                    ),
            )
    }

    fn project_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted, radius) = (
            cx.theme().border,
            cx.theme().muted_foreground,
            cx.theme().radius,
        );
        let (project_id, project_name) = match &self.page {
            Page::ProjectDetail { id, name } => (id.clone(), name.clone()),
            _ => (String::new(), String::new()),
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .p_6()
            .gap_4()
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(
                        Button::new("project-back")
                            .ghost()
                            .small()
                            .icon(IconName::ArrowLeft)
                            .label(self.t("gpui.projects.allProjects"))
                            .on_click(cx.listener(|this, _, _, cx| this.open(Page::Projects, cx))),
                    )
                    .child(
                        div()
                            .font_family(self.fonts.heading.clone())
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.page.title(self.lang)),
                    ),
            )
            .when(self.wristbands.is_empty(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.wristband.noWristbands")),
                )
            })
            .child(
                v_flex()
                    .gap_2()
                    .children(self.wristbands.iter().map(|wristband| {
                        h_flex()
                            .id(SharedString::from(wristband.id.clone()))
                            .items_center()
                            .gap_3()
                            .p_3()
                            .rounded(radius)
                            .border_1()
                            .border_color(border)
                            .child(div().flex_1().child({
                                let id = wristband.id.clone();
                                let name = wristband.name.clone();
                                let project_id = project_id.clone();
                                let project_name = project_name.clone();
                                Button::new(format!("open-wb-{}", wristband.id))
                                    .ghost()
                                    .small()
                                    .label(name.clone())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_wristband(
                                            id.clone(),
                                            name.clone(),
                                            project_id.clone(),
                                            project_name.clone(),
                                            window,
                                            cx,
                                        )
                                    }))
                            }))
                            .child(div().text_sm().text_color(muted).child(
                                match wristband.status {
                                    WristbandStatusDto::InProgress => {
                                        self.t("wristband.status.in_progress")
                                    }
                                    WristbandStatusDto::ReadyToExport => {
                                        self.t("wristband.status.ready_to_export")
                                    }
                                    WristbandStatusDto::Exported => {
                                        self.t("wristband.status.exported")
                                    }
                                },
                            ))
                            .child(div().text_sm().text_color(muted).child(self.tp(
                                "gpui.wristband.pieces",
                                &[("count", P::N(wristband.quantity as f64))],
                            )))
                    })),
            )
    }

    fn wristband_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted, danger, foreground) = (
            cx.theme().border,
            cx.theme().muted_foreground,
            cx.theme().danger_foreground,
            cx.theme().foreground,
        );
        let error = self.error.clone();
        let body = match self.wb_tab {
            WbTab::Overview => self.overview_tab(cx).into_any_element(),
            WbTab::Artwork => self.artwork_tab(cx).into_any_element(),
            WbTab::Data => self.data_tab(cx).into_any_element(),
            WbTab::Canvas => self.canvas_tab(cx).into_any_element(),
            WbTab::Generate => self.generate_tab(cx).into_any_element(),
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .px_6()
                    .pt_4()
                    .child(
                        Button::new("wb-back")
                            .ghost()
                            .small()
                            .icon(IconName::ArrowLeft)
                            .on_click(cx.listener(|this, _, _, cx| this.back_to_project(cx))),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(self.t("dashboard.projects")),
                            )
                            .child(div().text_sm().text_color(muted).child("/"))
                            .child(div().text_sm().text_color(muted).child(match &self.page {
                                Page::Wristband { project_name, .. } => project_name.clone(),
                                _ => String::new(),
                            }))
                            .child(div().text_sm().text_color(muted).child("/"))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(foreground)
                                    .child(self.page.title(self.lang)),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .gap_1()
                    .px_6()
                    .pt_3()
                    .border_b_1()
                    .border_color(border)
                    .children(
                        [
                            ("wb-tab-overview", self.t("nav.overview"), WbTab::Overview),
                            (
                                "wb-tab-artwork",
                                self.t("wristband.tab.artwork"),
                                WbTab::Artwork,
                            ),
                            ("wb-tab-data", self.t("wristband.tab.data"), WbTab::Data),
                            (
                                "wb-tab-canvas",
                                self.t("wristband.tab.canvas"),
                                WbTab::Canvas,
                            ),
                            ("wb-tab-generate", self.t("generate.title"), WbTab::Generate),
                        ]
                        .into_iter()
                        .map(|(id, label, tab)| {
                            let selected = self.wb_tab == tab;
                            Button::new(id)
                                .ghost()
                                .small()
                                .child(
                                    div()
                                        .when(selected, |this| {
                                            this.border_b_2()
                                                .border_color(foreground)
                                                .pb_1()
                                                .font_weight(FontWeight::MEDIUM)
                                        })
                                        .when(!selected, |this| this.text_color(muted).pb_1())
                                        .child(label),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.wb_tab = tab;
                                    cx.notify();
                                }))
                        }),
                    ),
            )
            .when(error.is_some(), |this| {
                this.child(
                    div()
                        .px_6()
                        .pt_2()
                        .text_sm()
                        .text_color(danger)
                        .child(error.unwrap_or_default()),
                )
            })
            .child(body)
    }

    fn overview_tab(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted, radius_lg, background) = (
            cx.theme().border,
            cx.theme().muted_foreground,
            cx.theme().radius_lg,
            cx.theme().background,
        );
        let wristband = self.wristband.clone();
        let confirm_delete = self.confirm_delete_wb;

        v_flex()
            .flex_1()
            .min_h_0()
            .id("wb-overview-scroll")
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .when(wristband.is_none(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.wristband.noneSelected")),
                )
            })
            .child(
                v_flex()
                    .gap_2()
                    .p_5()
                    .rounded(radius_lg)
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.t("gpui.wristband.production")),
                    )
                    .children(wristband.iter().flat_map(|w| {
                        [
                            info_row(
                                self.t("common.status"),
                                match w.status {
                                    WristbandStatusDto::InProgress => {
                                        self.t("wristband.status.in_progress")
                                    }
                                    WristbandStatusDto::ReadyToExport => {
                                        self.t("wristband.status.ready_to_export")
                                    }
                                    WristbandStatusDto::Exported => {
                                        self.t("wristband.status.exported")
                                    }
                                },
                                muted,
                            )
                            .into_any_element(),
                            info_row(
                                self.t("wristband.quantity"),
                                crate::i18n::count_format(self.lang, w.quantity as f64),
                                muted,
                            )
                            .into_any_element(),
                            info_row(
                                self.t("wristband.securityCut"),
                                match w.security_cut {
                                    SecurityCutDto::Left => self.t("common.left"),
                                    SecurityCutDto::Right => self.t("common.right"),
                                },
                                muted,
                            )
                            .into_any_element(),
                            info_row(
                                self.t("common.created"),
                                crate::i18n::date_time(Some(w.created_at_ms), self.lang),
                                muted,
                            )
                            .into_any_element(),
                            info_row(
                                self.t("common.updated"),
                                crate::i18n::date_time(Some(w.updated_at_ms), self.lang),
                                muted,
                            )
                            .into_any_element(),
                        ]
                    })),
            )
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("gpui.wristband.details")),
            )
            .child(field_row(
                self.t("common.name"),
                &self.ov_name.clone(),
                muted,
            ))
            .child(field_row(
                self.t("common.description"),
                &self.ov_description.clone(),
                muted,
            ))
            .child(field_row(
                self.t("wristband.category"),
                &self.ov_category.clone(),
                muted,
            ))
            .child(field_row(
                self.t("wristband.material"),
                &self.ov_material.clone(),
                muted,
            ))
            .child(field_row(
                self.t("wristband.quantity"),
                &self.ov_quantity.clone(),
                muted,
            ))
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w_32()
                            .text_sm()
                            .text_color(muted)
                            .child(self.t("wristband.securityCut")),
                    )
                    .child(
                        RadioGroup::new("ov-cut")
                            .children([self.t("common.left"), self.t("common.right")])
                            .selected_index(self.ov_cut)
                            .on_change(cx.listener(|this, value, _, cx| {
                                this.ov_cut = Some(*value);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("wb-save")
                            .primary()
                            .small()
                            .label(self.t("gpui.wristband.save"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let wb_id = this
                                    .wristband
                                    .as_ref()
                                    .map(|w| w.id.clone())
                                    .unwrap_or_default();
                                let quantity = this.ov_quantity.read(cx).value().to_string();
                                let Ok(quantity) = quantity.trim().parse::<u32>() else {
                                    this.error = Some(this.t("gpui.wristband.quantityWhole"));
                                    cx.notify();
                                    return;
                                };
                                let input = WristbandInput {
                                    name: this.ov_name.read(cx).value().to_string(),
                                    description: this.ov_description.read(cx).value().to_string(),
                                    category: this.ov_category.read(cx).value().to_string(),
                                    material: this.ov_material.read(cx).value().to_string(),
                                    quantity,
                                    security_cut: if this.ov_cut == Some(1) {
                                        SecurityCutDto::Right
                                    } else {
                                        SecurityCutDto::Left
                                    },
                                };
                                match this.service.update_wristband(&wb_id, input) {
                                    Ok(updated) => {
                                        this.wristband = Some(updated);
                                        this.error = None;
                                        this.reload_plan(&wb_id);
                                    }
                                    Err(error) => this.set_error(&error),
                                }
                                cx.notify();
                            })),
                    )
                    .when(!confirm_delete, |this| {
                        this.child(
                            Button::new("wb-delete")
                                .ghost()
                                .small()
                                .danger()
                                .label(self.t("wristband.deleteOne"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.confirm_delete_wb = true;
                                    cx.notify();
                                })),
                        )
                    })
                    .when(confirm_delete, |this| {
                        this.child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .text_sm()
                                        .child(self.t("gpui.wristband.deleteConfirm")),
                                )
                                .child(
                                    Button::new("wb-delete-confirm")
                                        .danger()
                                        .small()
                                        .label(self.t("wristband.deleteOne"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let wb_id = this
                                                .wristband
                                                .as_ref()
                                                .map(|w| w.id.clone())
                                                .unwrap_or_default();
                                            match this.service.delete_wristband(&wb_id) {
                                                Ok(()) => this.back_to_project(cx),
                                                Err(error) => {
                                                    this.set_error(&error);
                                                    cx.notify();
                                                }
                                            }
                                        })),
                                )
                                .child(
                                    Button::new("wb-delete-cancel")
                                        .ghost()
                                        .small()
                                        .label(self.t("common.cancel"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.confirm_delete_wb = false;
                                            cx.notify();
                                        })),
                                ),
                        )
                    }),
            )
    }

    fn artwork_tab(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let artwork = self.artwork.clone();
        let inspect = self.artwork_inspect.clone();
        let confirm_remove = self.confirm_remove_artwork;
        let show_fit = artwork
            .as_ref()
            .is_some_and(|a| a.fit != ArtworkFitDto::Exact);

        v_flex()
            .flex_1()
            .min_h_0()
            .id("wb-artwork-scroll")
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(self.page_heading(self.t("wristband.tab.artwork")))
            .when(artwork.is_none() && inspect.is_none(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.artwork.none")),
                )
            })
            .children(artwork.iter().flat_map(|a| {
                let size = match (a.width_mm, a.height_mm) {
                    (Some(w), Some(h)) => format!(
                        "{} × {} mm",
                        crate::i18n::format_fixed(self.lang, w, 1),
                        crate::i18n::format_fixed(self.lang, h, 1)
                    ),
                    _ => match (a.width_px, a.height_px) {
                        (Some(w), Some(h)) => format!(
                            "{} × {} px",
                            crate::i18n::count_format(self.lang, w as f64),
                            crate::i18n::count_format(self.lang, h as f64)
                        ),
                        _ => "—".into(),
                    },
                };
                [
                    info_row(self.t("artwork.file"), a.file_name.clone(), muted).into_any_element(),
                    info_row(
                        self.t("gpui.artwork.kind"),
                        match a.kind {
                            ArtworkKindDto::Pdf => self.t("gpui.artwork.kindPdf"),
                            ArtworkKindDto::Png => self.t("gpui.artwork.kindPng"),
                            ArtworkKindDto::Jpeg => self.t("gpui.artwork.kindJpeg"),
                        },
                        muted,
                    )
                    .into_any_element(),
                    info_row(
                        self.t("artwork.fit"),
                        match a.fit {
                            ArtworkFitDto::Exact => self.t("gpui.artwork.exact"),
                            ArtworkFitDto::Fill => self.t("artwork.fill"),
                            ArtworkFitDto::Fit => self.t("artwork.fit"),
                        },
                        muted,
                    )
                    .into_any_element(),
                    info_row(self.t("canvas.size"), size, muted).into_any_element(),
                ]
            }))
            .when(self.artwork_img.is_some(), |this| {
                this.child(
                    img(self.artwork_img.clone().unwrap())
                        .id("artwork-preview-img")
                        .w(px(720.)),
                )
            })
            .when(show_fit, |this| {
                this.child(
                    h_flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w_32()
                                .text_sm()
                                .text_color(muted)
                                .child(self.t("artwork.fit")),
                        )
                        .child(
                            RadioGroup::new("artwork-fit")
                                .children([self.t("artwork.fill"), self.t("artwork.fit")])
                                .selected_index(self.artwork_fit)
                                .on_change(cx.listener(|this, value, _, cx| {
                                    this.artwork_fit = Some(*value);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("artwork-fit-apply")
                                .ghost()
                                .small()
                                .label(self.t("gpui.artwork.applyFit"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let wb_id = this
                                        .wristband
                                        .as_ref()
                                        .map(|w| w.id.clone())
                                        .unwrap_or_default();
                                    let fit = if this.artwork_fit == Some(0) {
                                        ArtworkFitDto::Fill
                                    } else {
                                        ArtworkFitDto::Fit
                                    };
                                    match this.service.set_artwork_fit(&wb_id, fit) {
                                        Ok(_) => {
                                            this.reload_artwork(&wb_id);
                                            this.error = None;
                                        }
                                        Err(error) => this.set_error(&error),
                                    }
                                    cx.notify();
                                })),
                        ),
                )
            })
            .when(artwork.is_some() && !confirm_remove, |this| {
                this.child(
                    Button::new("artwork-remove")
                        .ghost()
                        .small()
                        .danger()
                        .label(self.t("artwork.removeTitle"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.confirm_remove_artwork = true;
                            cx.notify();
                        })),
                )
            })
            .when(confirm_remove, |this| {
                this.child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().text_sm().child(self.t("gpui.artwork.removeConfirm")))
                        .child(
                            Button::new("artwork-remove-confirm")
                                .danger()
                                .small()
                                .label(self.t("artwork.removeTitle"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let wb_id = this
                                        .wristband
                                        .as_ref()
                                        .map(|w| w.id.clone())
                                        .unwrap_or_default();
                                    match this.service.remove_artwork(&wb_id) {
                                        Ok(()) => {
                                            this.confirm_remove_artwork = false;
                                            this.reload_artwork(&wb_id);
                                            this.reload_plan(&wb_id);
                                            this.error = None;
                                        }
                                        Err(error) => this.set_error(&error),
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("artwork-remove-cancel")
                                .ghost()
                                .small()
                                .label(self.t("common.cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.confirm_remove_artwork = false;
                                    cx.notify();
                                })),
                        ),
                )
            })
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("artwork.import")),
            )
            .child(
                Button::new("artwork-choose")
                    .ghost()
                    .small()
                    .icon(IconName::Plus)
                    .label(self.t("gpui.artwork.chooseFile"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_title(this.t("gpui.artwork.chooseTitle"))
                            .add_filter(
                                this.t("wristband.tab.artwork"),
                                &["pdf", "png", "jpg", "jpeg"],
                            )
                            .pick_file()
                        {
                            let path = path.to_string_lossy().into_owned();
                            match this.service.inspect_artwork(&path) {
                                Ok(dto) => {
                                    this.artwork_path = Some(path);
                                    this.artwork_inspect = Some(dto);
                                    this.art_pick_fit = Some(1);
                                    this.error = None;
                                }
                                Err(error) => this.set_error(&error),
                            }
                        }
                        cx.notify();
                    })),
            )
            .when(inspect.is_some(), |this| {
                let dto = inspect.unwrap();
                let size = match (dto.width_mm, dto.height_mm) {
                    (Some(w), Some(h)) => format!(
                        "{} × {} mm",
                        crate::i18n::format_fixed(self.lang, w, 1),
                        crate::i18n::format_fixed(self.lang, h, 1)
                    ),
                    _ => match (dto.width_px, dto.height_px) {
                        (Some(w), Some(h)) => format!(
                            "{} × {} px",
                            crate::i18n::count_format(self.lang, w as f64),
                            crate::i18n::count_format(self.lang, h as f64)
                        ),
                        _ => "—".into(),
                    },
                };
                this.child(
                    v_flex()
                        .gap_2()
                        .child(info_row(
                            self.t("artwork.file"),
                            dto.file_name.clone(),
                            muted,
                        ))
                        .child(info_row(
                            self.t("gpui.artwork.kind"),
                            match dto.kind {
                                ArtworkKindDto::Pdf => self.t("gpui.artwork.kindPdf"),
                                ArtworkKindDto::Png => self.t("gpui.artwork.kindPng"),
                                ArtworkKindDto::Jpeg => self.t("gpui.artwork.kindJpeg"),
                            },
                            muted,
                        ))
                        .child(info_row(self.t("canvas.size"), size, muted))
                        .when(dto.exact, |this| {
                            this.child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(self.t("gpui.artwork.exactSize")),
                            )
                        })
                        .when(!dto.exact, |this| {
                            this.child(
                                h_flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(muted)
                                            .child(self.t("artwork.fit")),
                                    )
                                    .child(
                                        RadioGroup::new("art-pick-fit")
                                            .children([
                                                self.t("artwork.fill"),
                                                self.t("artwork.fit"),
                                            ])
                                            .selected_index(self.art_pick_fit)
                                            .on_change(cx.listener(|this, value, _, cx| {
                                                this.art_pick_fit = Some(*value);
                                                cx.notify();
                                            })),
                                    ),
                            )
                        })
                        .child(
                            Button::new("artwork-import")
                                .primary()
                                .small()
                                .label(self.t("gpui.artwork.import"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let wb_id = this
                                        .wristband
                                        .as_ref()
                                        .map(|w| w.id.clone())
                                        .unwrap_or_default();
                                    let Some(path) = this.artwork_path.clone() else {
                                        return;
                                    };
                                    let fit = match &this.artwork_inspect {
                                        Some(dto) if !dto.exact => {
                                            Some(if this.art_pick_fit == Some(0) {
                                                ArtworkFitDto::Fill
                                            } else {
                                                ArtworkFitDto::Fit
                                            })
                                        }
                                        _ => None,
                                    };
                                    match this.service.import_artwork(&wb_id, &path, fit) {
                                        Ok(_) => {
                                            this.artwork_path = None;
                                            this.artwork_inspect = None;
                                            this.reload_artwork(&wb_id);
                                            this.reload_plan(&wb_id);
                                            if let Ok(w) = this.service.get_wristband(&wb_id) {
                                                this.wristband = Some(w);
                                            }
                                            this.error = None;
                                        }
                                        Err(error) => this.set_error(&error),
                                    }
                                    cx.notify();
                                })),
                        ),
                )
            })
    }

    fn make_draft(
        window: &mut Window,
        cx: &mut Context<Self>,
        format: usize,
        key: usize,
        origin: Option<usize>,
        init: &DraftVals,
    ) -> ColDraft {
        ColDraft {
            key,
            origin,
            format,
            name: cx.new(|cx| InputState::new(window, cx).default_value(init.name.clone())),
            prefix: cx.new(|cx| InputState::new(window, cx).default_value(init.prefix.clone())),
            length: cx.new(|cx| InputState::new(window, cx).default_value(init.length.clone())),
            digits: cx.new(|cx| InputState::new(window, cx).default_value(init.digits.clone())),
            start: cx.new(|cx| InputState::new(window, cx).default_value(init.start.clone())),
            value: cx.new(|cx| InputState::new(window, cx).default_value(init.value.clone())),
        }
    }

    fn draft_values(&self, cx: &gpui_kit::App) -> Vec<(usize, DraftVals)> {
        self.columns_draft
            .iter()
            .map(|d| {
                (
                    d.key,
                    DraftVals {
                        name: d.name.read(cx).value().to_string(),
                        prefix: clean_prefix(&d.prefix.read(cx).value()),
                        length: d.length.read(cx).value().to_string(),
                        digits: d.digits.read(cx).value().to_string(),
                        start: d.start.read(cx).value().to_string(),
                        value: d.value.read(cx).value().to_string(),
                    },
                )
            })
            .collect()
    }

    fn add_draft(&mut self, format: usize, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.next_col_key;
        self.next_col_key += 1;
        let draft = Self::make_draft(window, cx, format, key, None, &DraftVals::default());
        self.columns_draft.push(draft);
        cx.notify();
    }

    fn open_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let data = self.data.clone();
        self.create_editing = matches!(
            data.as_ref().and_then(|d| d.source),
            Some(DataSourceDto::Created)
        );
        self.orig_inputs = if self.create_editing {
            data.as_ref()
                .map(|d| {
                    d.columns
                        .iter()
                        .map(|c| ColumnInput {
                            name: c.name.clone(),
                            kind: c.kind.clone(),
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        self.columns_draft = if self.create_editing {
            data.as_ref()
                .map(|d| {
                    d.columns
                        .iter()
                        .enumerate()
                        .filter_map(|(i, c)| {
                            let (format, vals) = match &c.kind {
                                ColumnKindDto::Uid { prefix, length } => (
                                    0,
                                    DraftVals {
                                        name: c.name.clone(),
                                        prefix: prefix.clone(),
                                        length: length.to_string(),
                                        ..DraftVals::default()
                                    },
                                ),
                                ColumnKindDto::Sequential {
                                    prefix,
                                    digits,
                                    start,
                                } => (
                                    1,
                                    DraftVals {
                                        name: c.name.clone(),
                                        prefix: prefix.clone(),
                                        digits: digits.to_string(),
                                        start: start.to_string(),
                                        ..DraftVals::default()
                                    },
                                ),
                                ColumnKindDto::Static { value } => (
                                    2,
                                    DraftVals {
                                        name: c.name.clone(),
                                        value: value.clone(),
                                        ..DraftVals::default()
                                    },
                                ),
                                ColumnKindDto::Imported => return None,
                            };
                            Some(Self::make_draft(window, cx, format, i, Some(i), &vals))
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        self.next_col_key = self.columns_draft.len();
        self.show_create = true;
        cx.notify();
    }

    fn data_tab(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted, danger, radius) = (
            cx.theme().border,
            cx.theme().muted_foreground,
            cx.theme().danger_foreground,
            cx.theme().radius,
        );
        let data = self.data.clone();
        let locked = data.as_ref().is_some_and(|d| d.locked);
        let has_data = data.as_ref().is_some_and(|d| d.source.is_some());
        let preview = self.data_preview.clone();
        let preview_cols: Vec<String> = match &preview {
            Some(p) => {
                if self.data_has_header {
                    p.columns.clone()
                } else {
                    p.plain_columns.clone()
                }
            }
            None => Vec::new(),
        };
        let sample_lines: Vec<String> = preview
            .as_ref()
            .map(|p| {
                p.samples
                    .iter()
                    .map(|row| row.join(" · "))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let confirm_unlock = self.confirm_unlock;
        let show_create = self.show_create;
        let create_editing = self.create_editing;
        let draft_vals = self.draft_values(cx);
        let rows_for_check = if create_editing {
            data.as_ref().map(|d| d.row_count).unwrap_or(0)
        } else {
            self.wristband.as_ref().map(|w| w.quantity).unwrap_or(0)
        };
        let rows_text = self.t1("data.rows", "count", P::N(rows_for_check as f64));
        let (name_errors, names_error) = check_names(&draft_vals, self.lang);
        let checks: Vec<(Option<String>, String)> = self
            .columns_draft
            .iter()
            .zip(draft_vals.iter())
            .map(|(d, (_, v))| check_draft(d.format, v, rows_for_check, self.lang))
            .collect();
        let draft_inputs: Vec<ColumnInput> = self
            .columns_draft
            .iter()
            .zip(draft_vals.iter())
            .map(|(d, (_, v))| draft_to_input(d.format, v))
            .collect();
        let unchanged = create_editing && draft_inputs == self.orig_inputs;
        let ready = show_create
            && !unchanged
            && names_error.is_none()
            && name_errors.is_empty()
            && checks.iter().all(|(e, _)| e.is_none());
        let at_max = self.columns_draft.len() >= 20;
        let mode_labels: Vec<String> = if locked {
            vec![self.t("gpui.data.appendRows")]
        } else if has_data {
            vec![
                self.t("gpui.data.replaceExisting"),
                self.t("gpui.data.appendRows"),
            ]
        } else {
            vec![self.t("gpui.data.replaceExisting")]
        };
        let mode_selected: Option<usize> = if locked || !has_data {
            Some(0)
        } else {
            Some(usize::from(self.data_append))
        };
        let append_effective = locked || (has_data && self.data_append);

        v_flex()
            .flex_1()
            .min_h_0()
            .id("wb-data-scroll")
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(self.page_heading(self.t("data.title")))
            .children(data.iter().flat_map(|d| {
                let source = match d.source {
                    Some(s) => match s {
                        DataSourceDto::Imported => self.t("gpui.data.sourceImported"),
                        DataSourceDto::Created => self.t("gpui.data.sourceCreated"),
                    },
                    None => "—".into(),
                };
                let columns = d
                    .columns
                    .iter()
                    .map(|c| c.name.clone())
                    .collect::<Vec<_>>()
                    .join(", ");
                [
                    info_row(self.t("registry.source"), source, muted).into_any_element(),
                    info_row(
                        self.t("artwork.file"),
                        d.file_name.clone().unwrap_or_else(|| "—".into()),
                        muted,
                    )
                    .into_any_element(),
                    info_row(self.t("table.columns"), columns, muted).into_any_element(),
                    info_row(
                        self.t("history.rows"),
                        crate::i18n::count_format(self.lang, d.row_count as f64),
                        muted,
                    )
                    .into_any_element(),
                    info_row(
                        self.t("gpui.data.locked"),
                        if d.locked {
                            self.t("gpui.common.yes")
                        } else {
                            self.t("gpui.common.no")
                        },
                        muted,
                    )
                    .into_any_element(),
                ]
            }))
            .when(!has_data, |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.data.empty")),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("data-import-choose")
                            .ghost()
                            .small()
                            .icon(IconName::Plus)
                            .label(self.t("gpui.data.importFile"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(path) = rfd::FileDialog::new()
                                    .set_title(this.t("gpui.data.importButton"))
                                    .add_filter("Data", &["csv", "xlsx", "xls"])
                                    .pick_file()
                                {
                                    let path = path.to_string_lossy().into_owned();
                                    match this.service.preview_data_file(&path) {
                                        Ok(preview) => {
                                            this.data_has_header = preview.has_header;
                                            this.data_path = Some(path);
                                            this.data_preview = Some(preview);
                                            this.append_check = None;
                                            this.error = None;
                                        }
                                        Err(error) => this.set_error(&error),
                                    }
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("data-export-csv")
                            .ghost()
                            .small()
                            .label(self.t("gpui.data.exportCsv"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let wb_id = this
                                    .wristband
                                    .as_ref()
                                    .map(|w| w.id.clone())
                                    .unwrap_or_default();
                                if let Some(path) = rfd::FileDialog::new()
                                    .set_title(this.t("gpui.data.exportTitle"))
                                    .set_file_name("data.csv")
                                    .save_file()
                                {
                                    if let Err(error) =
                                        this.service.export_csv(&wb_id, &path.to_string_lossy())
                                    {
                                        this.set_error(&error);
                                    } else {
                                        this.error = None;
                                    }
                                }
                                cx.notify();
                            })),
                    )
                    .when(data.is_some() && !has_data, |this| {
                        this.child(
                            Button::new("data-create-open")
                                .ghost()
                                .small()
                                .label(self.t("data.createData"))
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.open_create(window, cx)),
                                ),
                        )
                    })
                    .when(
                        matches!(
                            data.as_ref().and_then(|d| d.source),
                            Some(DataSourceDto::Created)
                        ),
                        |this| {
                            this.child(
                                Button::new("data-edit-open")
                                    .ghost()
                                    .small()
                                    .label(self.t("data.editData"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_create(window, cx)
                                    })),
                            )
                        },
                    )
                    .when(!locked && has_data, |this| {
                        this.child(
                            Button::new("data-lock")
                                .ghost()
                                .small()
                                .label(self.t("gpui.data.lock"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let wb_id = this
                                        .wristband
                                        .as_ref()
                                        .map(|w| w.id.clone())
                                        .unwrap_or_default();
                                    match this.service.set_data_locked(&wb_id, true) {
                                        Ok(_) => {
                                            this.reload_data(&wb_id);
                                            this.error = None;
                                        }
                                        Err(error) => this.set_error(&error),
                                    }
                                    cx.notify();
                                })),
                        )
                    })
                    .when(locked && !confirm_unlock, |this| {
                        this.child(
                            Button::new("data-unlock")
                                .ghost()
                                .small()
                                .label(self.t("gpui.data.unlock"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.confirm_unlock = true;
                                    cx.notify();
                                })),
                        )
                    })
                    .when(locked && confirm_unlock, |this| {
                        this.child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(div().text_sm().child(self.t("gpui.data.unlockNote")))
                                .child(
                                    Button::new("data-unlock-confirm")
                                        .danger()
                                        .small()
                                        .label(self.t("gpui.data.unlock"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let wb_id = this
                                                .wristband
                                                .as_ref()
                                                .map(|w| w.id.clone())
                                                .unwrap_or_default();
                                            match this.service.set_data_locked(&wb_id, false) {
                                                Ok(_) => {
                                                    this.confirm_unlock = false;
                                                    this.reload_data(&wb_id);
                                                    this.reload_plan(&wb_id);
                                                    this.error = None;
                                                }
                                                Err(error) => this.set_error(&error),
                                            }
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("data-unlock-cancel")
                                        .ghost()
                                        .small()
                                        .label(self.t("common.cancel"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.confirm_unlock = false;
                                            cx.notify();
                                        })),
                                ),
                        )
                    }),
            )
            .when(preview.is_some(), |this| {
                let preview = preview.as_ref().unwrap();
                this.child(
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.t("gpui.data.filePreview")),
                        )
                        .child(info_row(
                            self.t("table.columns"),
                            preview_cols.join(", "),
                            muted,
                        ))
                        .child(info_row(
                            self.t("gpui.data.firstRow"),
                            preview.first_row.join(" · "),
                            muted,
                        ))
                        .child(info_row(
                            self.t("gpui.data.rowsInFile"),
                            preview.row_count.to_string(),
                            muted,
                        ))
                        .children(sample_lines.iter().map(|line| {
                            div()
                                .font_family(self.fonts.mono.clone())
                                .text_sm()
                                .text_color(muted)
                                .truncate()
                                .child(line.clone())
                        }))
                        .child(
                            Switch::new("data-header")
                                .label(self.t("gpui.data.firstRowHeader"))
                                .checked(self.data_has_header)
                                .on_change(cx.listener(|this, value, _, cx| {
                                    this.data_has_header = *value;
                                    this.append_check = None;
                                    cx.notify();
                                })),
                        )
                        .when(has_data || locked, |this| {
                            this.child(
                                h_flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        RadioGroup::new("data-mode")
                                            .children(mode_labels.clone())
                                            .selected_index(mode_selected)
                                            .on_change(cx.listener(move |this, value, _, cx| {
                                                this.data_append =
                                                    if locked { true } else { *value == 1 };
                                                this.append_check = None;
                                                cx.notify();
                                            })),
                                    )
                                    .when(append_effective, |this| {
                                        this.child(
                                            Button::new("data-check-append")
                                                .ghost()
                                                .small()
                                                .label(self.t("gpui.data.checkAppend"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    let wb_id = this
                                                        .wristband
                                                        .as_ref()
                                                        .map(|w| w.id.clone())
                                                        .unwrap_or_default();
                                                    let Some(path) = this.data_path.clone() else {
                                                        return;
                                                    };
                                                    match this.service.check_append(
                                                        &wb_id,
                                                        &path,
                                                        this.data_has_header,
                                                    ) {
                                                        Ok(check) => {
                                                            this.append_check = Some((
                                                                check.row_count,
                                                                check.duplicate_count,
                                                            ));
                                                            this.error = None;
                                                        }
                                                        Err(error) => this.set_error(&error),
                                                    }
                                                    cx.notify();
                                                })),
                                        )
                                    }),
                            )
                        })
                        .when(self.append_check.is_some() && append_effective, |this| {
                            let (rows, dup) = self.append_check.unwrap();
                            this.child(div().text_sm().text_color(muted).child(self.tp(
                                "gpui.data.rowsAdded",
                                &[("rows", P::N(rows as f64)), ("dup", P::N(dup as f64))],
                            )))
                        })
                        .child(
                            Button::new("data-import-confirm")
                                .primary()
                                .small()
                                .label(if append_effective {
                                    self.t("gpui.data.appendRows")
                                } else {
                                    self.t("gpui.data.importButton")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let wb_id = this
                                        .wristband
                                        .as_ref()
                                        .map(|w| w.id.clone())
                                        .unwrap_or_default();
                                    let Some(path) = this.data_path.clone() else {
                                        return;
                                    };
                                    let append = this.data.as_ref().is_some_and(|d| d.locked)
                                        || this.data_append;
                                    let result = if append {
                                        this.service.append_data_file(
                                            &wb_id,
                                            &path,
                                            this.data_has_header,
                                        )
                                    } else {
                                        this.service.import_data_file(
                                            &wb_id,
                                            &path,
                                            this.data_has_header,
                                        )
                                    };
                                    match result {
                                        Ok(_) => {
                                            this.data_preview = None;
                                            this.data_path = None;
                                            this.append_check = None;
                                            this.reload_data(&wb_id);
                                            this.reload_plan(&wb_id);
                                            if let Ok(w) = this.service.get_wristband(&wb_id) {
                                                this.wristband = Some(w);
                                            }
                                            this.error = None;
                                        }
                                        Err(error) => this.set_error(&error),
                                    }
                                    cx.notify();
                                })),
                        ),
                )
            })
            .when(show_create, |this| {
                this.child(
                    v_flex()
                        .gap_3()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(if create_editing {
                                    self.t("data.editData")
                                } else {
                                    self.t("data.createData")
                                }),
                        )
                        .child(div().text_sm().text_color(muted).child(
                            self.tp("data.createDescription", &[("rows", P::S(&rows_text))]),
                        ))
                        .when(self.columns_draft.is_empty(), |this| {
                            this.child(
                                v_flex()
                                    .gap_1()
                                    .p_6()
                                    .items_center()
                                    .rounded(radius)
                                    .border_1()
                                    .border_color(border)
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(self.t("data.noColumnsTitle")),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(muted)
                                            .child(self.t("data.noColumnsDescription")),
                                    ),
                            )
                        })
                        .children(self.columns_draft.iter().enumerate().map(|(i, draft)| {
                            let (check_error, example) = &checks[i];
                            let row_error = name_errors
                                .get(&draft.key)
                                .cloned()
                                .or_else(|| check_error.clone());
                            v_flex()
                                .gap_2()
                                .p_3()
                                .rounded(radius)
                                .border_1()
                                .border_color(if row_error.is_some() { danger } else { border })
                                .child(
                                    h_flex()
                                        .flex_wrap()
                                        .items_end()
                                        .gap_3()
                                        .child(
                                            v_flex()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(muted)
                                                        .child(self.t("common.name")),
                                                )
                                                .child(div().w_40().child(Input::new(&draft.name))),
                                        )
                                        .child(
                                            v_flex()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(muted)
                                                        .child(self.t("data.cell.format")),
                                                )
                                                .child(
                                                    RadioGroup::new(format!(
                                                        "col-fmt-{}",
                                                        draft.key
                                                    ))
                                                    .children([
                                                        self.t("data.format.uid"),
                                                        self.t("data.format.sequential"),
                                                        self.t("data.format.static"),
                                                    ])
                                                    .selected_index(Some(draft.format))
                                                    .on_change(cx.listener(
                                                        move |this, value, _, cx| {
                                                            if let Some(d) =
                                                                this.columns_draft.get_mut(i)
                                                            {
                                                                d.format = *value;
                                                            }
                                                            cx.notify();
                                                        },
                                                    )),
                                                ),
                                        )
                                        .when(draft.format != 2, |this| {
                                            this.child(
                                                v_flex()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(self.t("data.cell.prefix")),
                                                    )
                                                    .child(
                                                        div()
                                                            .w_32()
                                                            .child(Input::new(&draft.prefix)),
                                                    ),
                                            )
                                        })
                                        .when(draft.format == 0, |this| {
                                            this.child(
                                                v_flex()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(self.t("data.cell.hex")),
                                                    )
                                                    .child(
                                                        div()
                                                            .w_32()
                                                            .child(Input::new(&draft.length)),
                                                    ),
                                            )
                                        })
                                        .when(draft.format == 1, |this| {
                                            this.child(
                                                v_flex()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(self.t("data.cell.digits")),
                                                    )
                                                    .child(
                                                        div()
                                                            .w_32()
                                                            .child(Input::new(&draft.digits)),
                                                    ),
                                            )
                                            .child(
                                                v_flex()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(self.t("data.cell.start")),
                                                    )
                                                    .child(
                                                        div()
                                                            .w_32()
                                                            .child(Input::new(&draft.start)),
                                                    ),
                                            )
                                        })
                                        .when(draft.format == 2, |this| {
                                            this.child(
                                                v_flex()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(self.t("data.cell.text")),
                                                    )
                                                    .child(
                                                        div()
                                                            .w_72()
                                                            .child(Input::new(&draft.value)),
                                                    ),
                                            )
                                        })
                                        .child(
                                            Button::new(format!("col-remove-{}", draft.key))
                                                .ghost()
                                                .small()
                                                .danger()
                                                .icon(IconName::Delete)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if i < this.columns_draft.len() {
                                                        this.columns_draft.remove(i);
                                                    }
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .gap_4()
                                        .child(
                                            div()
                                                .font_family(self.fonts.mono.clone())
                                                .text_sm()
                                                .text_color(muted)
                                                .child(if example.is_empty() {
                                                    " ".to_string()
                                                } else {
                                                    example.clone()
                                                }),
                                        )
                                        .when(row_error.is_some(), |this| {
                                            this.child(
                                                div()
                                                    .text_sm()
                                                    .text_color(danger)
                                                    .child(row_error.clone().unwrap_or_default()),
                                            )
                                        }),
                                )
                        }))
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("col-add-uid")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Plus)
                                        .label(self.t("data.format.uid"))
                                        .disabled(at_max)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.add_draft(0, window, cx)
                                        })),
                                )
                                .child(
                                    Button::new("col-add-seq")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Plus)
                                        .label(self.t("data.format.sequential"))
                                        .disabled(at_max)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.add_draft(1, window, cx)
                                        })),
                                )
                                .child(
                                    Button::new("col-add-static")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Plus)
                                        .label(self.t("data.format.static"))
                                        .disabled(at_max)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.add_draft(2, window, cx)
                                        })),
                                ),
                        )
                        .when(names_error.is_some(), |this| {
                            this.child(
                                div()
                                    .text_sm()
                                    .text_color(danger)
                                    .child(names_error.clone().unwrap_or_default()),
                            )
                        })
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("create-cancel")
                                        .ghost()
                                        .small()
                                        .label(self.t("common.cancel"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.show_create = false;
                                            this.columns_draft = Vec::new();
                                            this.orig_inputs = Vec::new();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("create-submit")
                                        .primary()
                                        .small()
                                        .label(if create_editing {
                                            self.t("common.save")
                                        } else {
                                            self.tp(
                                                "data.createRows",
                                                &[("rows", P::S(&rows_text))],
                                            )
                                        })
                                        .disabled(!ready)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let wb_id = this
                                                .wristband
                                                .as_ref()
                                                .map(|w| w.id.clone())
                                                .unwrap_or_default();
                                            let vals = this.draft_values(cx);
                                            let inputs: Vec<ColumnInput> = this
                                                .columns_draft
                                                .iter()
                                                .zip(vals.iter())
                                                .map(|(d, (_, v))| draft_to_input(d.format, v))
                                                .collect();
                                            let edit = if this.create_editing {
                                                Some(EditColumnsInput {
                                                    before: this.orig_inputs.clone(),
                                                    positions: this
                                                        .columns_draft
                                                        .iter()
                                                        .map(|d| d.origin.map(|o| o as u32))
                                                        .collect(),
                                                })
                                            } else {
                                                None
                                            };
                                            match this.service.create_data(&wb_id, inputs, edit) {
                                                Ok(_) => {
                                                    this.show_create = false;
                                                    this.columns_draft = Vec::new();
                                                    this.orig_inputs = Vec::new();
                                                    this.reload_data(&wb_id);
                                                    this.reload_plan(&wb_id);
                                                    if let Ok(w) =
                                                        this.service.get_wristband(&wb_id)
                                                    {
                                                        this.wristband = Some(w);
                                                    }
                                                    this.error = None;
                                                }
                                                Err(error) => this.set_error(&error),
                                            }
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
            })
            .when(!self.data_rows.is_empty(), |this| {
                this.child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.t("gpui.data.rowsFirst20")),
                        )
                        .children(self.data_rows.iter().map(|row| {
                            div()
                                .font_family(self.fonts.mono.clone())
                                .text_sm()
                                .truncate()
                                .child(format!(
                                    "{}: {}",
                                    crate::i18n::count_format(self.lang, row.no as f64),
                                    row.cells.join(" · ")
                                ))
                        })),
                )
            })
    }

    fn canvas_tab(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted, danger, primary, radius, fill) = (
            cx.theme().border,
            cx.theme().muted_foreground,
            cx.theme().danger_foreground,
            cx.theme().primary,
            cx.theme().radius,
            gpui_kit::Hsla {
                a: 0.45,
                ..cx.theme().muted
            },
        );
        let elements = self
            .layout
            .as_ref()
            .map(|l| l.elements.clone())
            .unwrap_or_default();
        let elements_arc = Arc::new(elements);
        let preview_elements = elements_arc.clone();
        let check_elements = elements_arc.clone();
        let save_elements = elements_arc.clone();
        let problems = self.canvas_problems.clone();
        let issues = self.preflight.clone();
        let checked = self.canvas_checked;
        let sel = self.sel_element;
        let selected_label = sel.and_then(|i| elements_arc.get(i)).map(|el| {
            let kind = match &el.kind {
                ElementKindDto::Text { .. } => self.t("canvas.text"),
                ElementKindDto::Qr { .. } => "QR".to_string(),
            };
            self.tp(
                "gpui.canvas.elementLabel",
                &[("kind", P::S(&kind)), ("column", P::S(&el.column))],
            )
        });

        v_flex()
            .flex_1()
            .min_h_0()
            .id("wb-canvas-scroll")
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(self.page_heading(self.t("canvas.canvas")))
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(self.t("gpui.canvas.note")),
            )
            .child(
                div()
                    .id("canvas-stage")
                    .relative()
                    .w(px(720.))
                    .h(px(64.))
                    .rounded(radius)
                    .border_1()
                    .border_color(border)
                    .bg(cx.theme().muted)
                    .when(self.artwork_img.is_some(), |this| {
                        this.child(
                            img(self.artwork_img.clone().unwrap())
                                .absolute()
                                .inset_0()
                                .w(px(720.))
                                .h(px(64.))
                                .object_fit(ObjectFit::Fill),
                        )
                    })
                    .children(elements_arc.iter().enumerate().map(|(i, el)| {
                        let selected = sel == Some(i);
                        let (x, y, w, h) = (el.x_mm, el.y_mm, el.width_mm, el.height_mm);
                        let kind = match &el.kind {
                            ElementKindDto::Text { .. } => self.t("canvas.text"),
                            ElementKindDto::Qr { .. } => "QR".to_string(),
                        };
                        div()
                            .id(SharedString::from(el.id.clone()))
                            .absolute()
                            .left(px((x * STAGE_SCALE) as f32))
                            .top(px((y * STAGE_SCALE) as f32))
                            .w(px((w * STAGE_SCALE) as f32))
                            .h(px((h * STAGE_SCALE) as f32))
                            .border_1()
                            .border_color(if selected { primary } else { border })
                            .bg(fill)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, event: &gpui_kit::MouseDownEvent, window, cx| {
                                    this.select_element(Some(i), window, cx);
                                    this.drag = Some(DragState {
                                        index: i,
                                        resize: false,
                                        start: event.position,
                                        orig: (x, y, w, h),
                                    });
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .truncate()
                                    .child(self.tp(
                                        "gpui.canvas.elementLabel",
                                        &[
                                            ("kind", P::S(&kind)),
                                            ("column", P::S(&el.column)),
                                        ],
                                    )),
                            )
                            .when(selected, |this| {
                                this.child(
                                    div()
                                        .absolute()
                                        .right(px(0.))
                                        .bottom(px(0.))
                                        .size(px(10.))
                                        .bg(primary)
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, event: &gpui_kit::MouseDownEvent, _, cx| {
                                                cx.stop_propagation();
                                                this.drag = Some(DragState {
                                                    index: i,
                                                    resize: true,
                                                    start: event.position,
                                                    orig: (x, y, w, h),
                                                });
                                                cx.notify();
                                            }),
                                        ),
                                )
                            })
                    }))
                    .on_mouse_move(cx.listener(|this, event: &gpui_kit::MouseMoveEvent, _, cx| {
                        let Some(drag) = this.drag.clone() else {
                            return;
                        };
                        let dx = f32::from(event.position.x - drag.start.x) as f64 / STAGE_SCALE;
                        let dy = f32::from(event.position.y - drag.start.y) as f64 / STAGE_SCALE;
                        if let Some(layout) = &mut this.layout
                            && let Some(el) = layout.elements.get_mut(drag.index)
                        {
                            if drag.resize {
                                el.width_mm = (drag.orig.2 + dx).max(0.5);
                                el.height_mm = (drag.orig.3 + dy).max(0.5);
                            } else {
                                el.x_mm = (drag.orig.0 + dx).max(0.0);
                                el.y_mm = (drag.orig.1 + dy).max(0.0);
                            }
                        }
                        cx.notify();
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.drag = None;
                            cx.notify();
                        }),
                    ),
            )
            .when(elements_arc.is_empty(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.canvas.none")),
                )
            })
            .when(selected_label.is_some(), |this| {
                this.child(
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.tp(
                                    "gpui.canvas.selected",
                                    &[(
                                        "label",
                                        P::S(&selected_label.clone().unwrap_or_default()),
                                    )],
                                )),
                        )
                        .child(field_row(self.t("gpui.canvas.xMm"), &self.num_x.clone(), muted))
                        .child(field_row(self.t("gpui.canvas.yMm"), &self.num_y.clone(), muted))
                        .child(field_row(self.t("gpui.canvas.widthMm"), &self.num_w.clone(), muted))
                        .child(field_row(self.t("gpui.canvas.heightMm"), &self.num_h.clone(), muted))
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("element-apply-nums")
                                        .ghost()
                                        .small()
                                        .label(self.t("gpui.canvas.applyNumbers"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let parse = |entity: &Entity<InputState>| {
                                                entity
                                                    .read(cx)
                                                    .value()
                                                    .to_string()
                                                    .trim()
                                                    .parse::<f64>()
                                                    .ok()
                                            };
                                            let values = (
                                                parse(&this.num_x),
                                                parse(&this.num_y),
                                                parse(&this.num_w),
                                                parse(&this.num_h),
                                            );
                                            if let (Some(x), Some(y), Some(w), Some(h)) = values {
                                                if let (Some(layout), Some(i)) =
                                                    (&mut this.layout, this.sel_element)
                                                    && let Some(el) =
                                                        layout.elements.get_mut(i)
                                                {
                                                    el.x_mm = x.max(0.0);
                                                    el.y_mm = y.max(0.0);
                                                    el.width_mm = w.max(0.5);
                                                    el.height_mm = h.max(0.5);
                                                }
                                                this.error = None;
                                            } else {
                                                this.error = Some(
                                                    this.t("gpui.canvas.numbersError"),
                                                );
                                            }
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("element-delete")
                                        .ghost()
                                        .small()
                                        .danger()
                                        .label(self.t("gpui.canvas.deleteElement"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let (Some(layout), Some(i)) =
                                                (&mut this.layout, this.sel_element)
                                                && i < layout.elements.len()
                                            {
                                                layout.elements.remove(i);
                                            }
                                            this.sel_element = None;
                                            this.drag = None;
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
            })
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("gpui.canvas.presets")))
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(
                        RadioGroup::new("preset-kind")
                            .children([self.t("gpui.canvas.presetQrPanel"), self.t("gpui.canvas.presetNumberPanel"), self.t("gpui.canvas.presetStaticText")])
                            .selected_index(self.preset_kind)
                            .on_change(cx.listener(|this, value, _, cx| {
                                this.preset_kind = Some(*value);
                                cx.notify();
                            })),
                    )
                    .child(div().w_32().text_sm().text_color(muted).child(self.t("gpui.canvas.column")))
                    .child(div().w_72().child(Input::new(&self.preset_column.clone())))
                    .child(
                        Switch::new("preset-qr")
                            .label(self.t("gpui.canvas.withQr"))
                            .checked(self.preset_qr)
                            .on_change(cx.listener(|this, value, _, cx| {
                                this.preset_qr = *value;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("preset-load")
                            .ghost()
                            .small()
                            .label(self.t("gpui.canvas.loadPreset"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let wb_id = this
                                    .wristband
                                    .as_ref()
                                    .map(|w| w.id.clone())
                                    .unwrap_or_default();
                                let preset = match this.preset_kind.unwrap_or(0) {
                                    1 => PresetDto::NumberPanel,
                                    2 => PresetDto::StaticText,
                                    _ => PresetDto::QrPanel,
                                };
                                let column =
                                    this.preset_column.read(cx).value().to_string();
                                match this.service.presets(&wb_id, preset, &column, this.preset_qr) {
                                    Ok(elements) => {
                                        let saved_at =
                                            this.layout.as_ref().and_then(|l| l.saved_at_ms);
                                        this.layout = Some(LayoutDto {
                                            wristband_id: wb_id,
                                            elements,
                                            saved_at_ms: saved_at,
                                        });
                                        this.sel_element = None;
                                        this.drag = None;
                                        this.canvas_checked = false;
                                        this.preflight = Vec::new();
                                        this.canvas_problems = Vec::new();
                                        this.canvas_img = None;
                                        this.error = None;
                                    }
                                    Err(error) => this.set_error(&error),
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("canvas-save")
                            .primary()
                            .small()
                            .label(self.t("gpui.canvas.saveLayout"))
                            .disabled(elements_arc.is_empty())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let wb_id = this
                                    .wristband
                                    .as_ref()
                                    .map(|w| w.id.clone())
                                    .unwrap_or_default();
                                match this.service.save_layout(&wb_id, (*save_elements).clone()) {
                                    Ok(layout) => {
                                        this.layout = Some(layout);
                                        this.reload_plan(&wb_id);
                                        if let Ok(w) = this.service.get_wristband(&wb_id) {
                                            this.wristband = Some(w);
                                        }
                                        this.error = None;
                                    }
                                    Err(error) => this.set_error(&error),
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("canvas-preview")
                            .primary()
                            .small()
                            .label(self.t("gpui.canvas.renderPreview"))
                            .disabled(elements_arc.is_empty())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let wb_id = this
                                    .wristband
                                    .as_ref()
                                    .map(|w| w.id.clone())
                                    .unwrap_or_default();
                                match this.service.record_preview(
                                    &wb_id,
                                    1,
                                    1400,
                                    (*preview_elements).clone(),
                                ) {
                                    Ok((png, problems)) => {
                                        this.canvas_img = Some(Arc::new(Image::from_bytes(
                                            ImageFormat::Png,
                                            png,
                                        )));
                                        this.canvas_problems = problems;
                                        this.error = None;
                                    }
                                    Err(error) => this.set_error(&error),
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("canvas-check")
                            .ghost()
                            .small()
                            .label(self.t("gpui.canvas.checkLayout"))
                            .disabled(elements_arc.is_empty())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let wb_id = this
                                    .wristband
                                    .as_ref()
                                    .map(|w| w.id.clone())
                                    .unwrap_or_default();
                                match this.service.check_layout(&wb_id, (*check_elements).clone()) {
                                    Ok(issues) => {
                                        this.preflight = issues;
                                        this.canvas_checked = true;
                                        this.error = None;
                                    }
                                    Err(error) => this.set_error(&error),
                                }
                                cx.notify();
                            })),
                    ),
            )
            .children(problems.into_iter().map(|problem| {
                let text = crate::i18n::translate_message(&problem, self.lang);
                div().text_sm().text_color(danger).child(text)
            }))
            .when(self.canvas_img.is_some(), |this| {
                this.child(
                    img(self.canvas_img.clone().unwrap())
                        .id("canvas-preview-img")
                        .w(px(720.)),
                )
            })
            .when(checked && issues.is_empty(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.canvas.noProblems")),
                )
            })
            .children(issues.into_iter().map(|issue| {
                let what = match issue.kind {
                    PreflightKindDto::MissingColumn => self.tp(
                        "gpui.canvas.issueMissingColumn",
                        &[("column", P::S(&issue.column))],
                    ),
                    PreflightKindDto::Empty => {
                        self.t1("canvas.issue.empty", "count", P::N(issue.count as f64))
                    }
                    PreflightKindDto::UnsupportedCharacter => self.t1(
                        "canvas.issue.unsupportedCharacter",
                        "count",
                        P::N(issue.count as f64),
                    ),
                    PreflightKindDto::TooWide => {
                        self.t1("canvas.issue.tooWide", "count", P::N(issue.count as f64))
                    }
                    PreflightKindDto::QrTooDense => self.t1(
                        "canvas.issue.qrTooDense",
                        "count",
                        P::N(issue.count as f64),
                    ),
                };
                div().text_sm().child(format!(
                    "{} · {}: {}",
                    self.t1(
                        "gpui.canvas.elementNumber",
                        "element",
                        P::N(issue.element as f64)
                    ),
                    issue.column,
                    what
                ))
            }))
    }

    fn generate_tab(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let plan = self.plan.clone();
        let running = self.gen_running;
        let result = self.gen_result.clone();
        let scope_labels: Vec<String> = {
            let mut labels = vec![self.t("history.scope.all")];
            if plan.as_ref().is_some_and(|p| p.new_rows.is_some()) {
                labels.push(self.t("history.scope.newRows"));
            }
            if plan.as_ref().is_some_and(|p| p.reprint_sheets.is_some()) {
                labels.push(self.t("generate.reprint"));
            }
            labels
        };
        let scope_selected = self
            .gen_scope
            .filter(|i| *i < scope_labels.len())
            .or(Some(0));
        let show_reprint = matches!(scope_selected, Some(2))
            || (matches!(scope_selected, Some(1))
                && plan
                    .as_ref()
                    .is_some_and(|p| p.new_rows.is_none() && p.reprint_sheets.is_some()));
        let reprint_max = plan.as_ref().and_then(|p| p.reprint_sheets);

        v_flex()
            .flex_1()
            .min_h_0()
            .id("wb-generate-scroll")
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(self.page_heading(self.t("generate.title")))
            .children(plan.iter().flat_map(|plan| {
                let latest = match &plan.latest {
                    Some(run) => self.tp(
                        "gpui.generate.latestInfo",
                        &[
                            (
                                "date",
                                P::S(&crate::i18n::date_time(
                                    Some(run.generated_at_ms),
                                    self.lang,
                                )),
                            ),
                            ("first", P::N(run.first_sheet as f64)),
                            ("last", P::N(run.last_sheet as f64)),
                        ],
                    ),
                    None => "—".into(),
                };
                let mut rows = vec![
                    info_row(
                        self.t("gpui.generate.output"),
                        format!("{}.{}", plan.file_base, plan.data_extension),
                        muted,
                    )
                    .into_any_element(),
                    info_row(
                        self.t("history.rows"),
                        crate::i18n::count_format(self.lang, plan.row_count as f64),
                        muted,
                    )
                    .into_any_element(),
                    info_row(
                        self.t("gpui.generate.sheetsAll"),
                        crate::i18n::count_format(self.lang, plan.sheets_all as f64),
                        muted,
                    )
                    .into_any_element(),
                    info_row(self.t("gpui.generate.latestRun"), latest, muted).into_any_element(),
                ];
                if let Some(new_rows) = &plan.new_rows {
                    rows.push(
                        info_row(
                            self.t("gpui.generate.newRows"),
                            self.tp(
                                "gpui.generate.newRowsInfo",
                                &[
                                    ("first", P::N(new_rows.first_row as f64)),
                                    ("last", P::N(new_rows.last_row as f64)),
                                    ("sheet", P::N(new_rows.first_sheet as f64)),
                                ],
                            ),
                            muted,
                        )
                        .into_any_element(),
                    );
                }
                if let Some(sheets) = plan.reprint_sheets {
                    rows.push(
                        info_row(
                            self.t("history.scope.reprint"),
                            self.tp(
                                "gpui.generate.reprintInfo",
                                &[("sheets", P::N(sheets as f64))],
                            ),
                            muted,
                        )
                        .into_any_element(),
                    );
                }
                rows
            }))
            .when(plan.is_none(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(self.t("gpui.generate.noPlan")),
                )
            })
            .when(plan.is_some(), |this| {
                this.child(
                    h_flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w_32()
                                .text_sm()
                                .text_color(muted)
                                .child(self.t("gpui.generate.scope")),
                        )
                        .child(
                            RadioGroup::new("gen-scope")
                                .children(scope_labels.clone())
                                .selected_index(scope_selected)
                                .on_change(cx.listener(|this, value, _, cx| {
                                    this.gen_scope = Some(*value);
                                    cx.notify();
                                })),
                        ),
                )
            })
            .when(show_reprint, |this| {
                this.child(
                    h_flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w_32()
                                .text_sm()
                                .text_color(muted)
                                .child(self.t("gpui.generate.sheets")),
                        )
                        .child(div().w_32().child(Input::new(&self.gen_first.clone())))
                        .child(div().text_sm().text_color(muted).child("to"))
                        .child(div().w_32().child(Input::new(&self.gen_last.clone())))
                        .child(div().text_sm().text_color(muted).child(format!(
                            "{} {}",
                            self.t("gpui.generate.of"),
                            crate::i18n::count_format(
                                self.lang,
                                reprint_max.unwrap_or_default() as f64
                            )
                        ))),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().text_sm().text_color(muted).child(
                        match &self.gen_folder {
                            Some(folder) => folder.clone(),
                            None => self.t("gpui.generate.noFolder"),
                        },
                    ))
                    .child(
                        Button::new("gen-folder")
                            .ghost()
                            .small()
                            .label(self.t("generate.chooseFolder"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(path) = rfd::FileDialog::new()
                                    .set_title(this.t("gpui.generate.chooseFolderTitle"))
                                    .pick_folder()
                                {
                                    this.gen_folder = Some(path.to_string_lossy().into_owned());
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Switch::new("gen-overwrite")
                    .label(self.t("gpui.generate.replaceFiles"))
                    .checked(self.gen_overwrite)
                    .on_change(cx.listener(|this, value, _, cx| {
                        this.gen_overwrite = *value;
                        cx.notify();
                    })),
            )
            .when(running, |this| {
                this.child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .font_family(self.fonts.mono.clone())
                                .text_sm()
                                .child(self.tp(
                                    "gpui.generate.sheetsOf",
                                    &[
                                        ("done", P::N(self.gen_done as f64)),
                                        ("total", P::N(self.gen_total as f64)),
                                    ],
                                )),
                        )
                        .child(
                            Button::new("gen-cancel")
                                .ghost()
                                .small()
                                .danger()
                                .label(self.t("common.cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.service.cancel_generate();
                                    cx.notify();
                                })),
                        ),
                )
            })
            .when(result.is_some(), |this| {
                this.child(div().text_sm().child(result.unwrap_or_default()))
            })
            .child(
                Button::new("gen-start")
                    .primary()
                    .small()
                    .label(self.t("gpui.generate.start"))
                    .disabled(running || self.gen_folder.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.start_generate(cx))),
            )
    }

    fn start_generate(&mut self, cx: &mut Context<Self>) {
        let (Some(folder), Some(wristband)) = (self.gen_folder.clone(), self.wristband.clone())
        else {
            return;
        };
        let shared = Arc::new(Mutex::new(GenShared::default()));
        self.gen_shared = shared.clone();
        self.gen_running = true;
        self.gen_done = 0;
        self.gen_total = 0;
        self.gen_result = None;
        self.error = None;

        let (scope, sheets) = {
            let plan = self.plan.clone();
            let has_new = plan.as_ref().is_some_and(|p| p.new_rows.is_some());
            let has_reprint = plan.as_ref().is_some_and(|p| p.reprint_sheets.is_some());
            let idx = self.gen_scope.unwrap_or(0);
            if idx == 1 && has_new {
                (ScopeDto::NewRows, None)
            } else if (idx == 2 && has_reprint) || (idx == 1 && has_reprint && !has_new) {
                let max = plan
                    .as_ref()
                    .and_then(|p| p.reprint_sheets)
                    .unwrap_or_default();
                let first = self.gen_first.read(cx).value().to_string();
                let last = self.gen_last.read(cx).value().to_string();
                let (Ok(first), Ok(last)) =
                    (first.trim().parse::<u32>(), last.trim().parse::<u32>())
                else {
                    self.error = Some(self.t("gpui.generate.reprintWhole"));
                    cx.notify();
                    return;
                };
                if first == 0 || last < first || last > max {
                    self.error =
                        Some(self.t1("gpui.generate.reprintRange", "max", P::N(max as f64)));
                    cx.notify();
                    return;
                }
                (ScopeDto::Reprint, Some(SheetRangeDto { first, last }))
            } else {
                (ScopeDto::All, None)
            }
        };

        let service = self.service.clone();
        let overwrite = self.gen_overwrite;
        let id = wristband.id.clone();
        {
            let shared = shared.clone();
            cx.background_spawn(async move {
                let writer = shared.clone();
                let callback = move |dto: GenerateProgressDto| {
                    if let Ok(mut g) = writer.lock() {
                        g.done = dto.sheets_done;
                        g.total = dto.sheets_total;
                    }
                };
                let result = service.generate(&id, &folder, scope, sheets, overwrite, &callback);
                if let Ok(mut g) = shared.lock() {
                    g.finished = Some(match result {
                        Ok(r) => Ok(r),
                        Err(e) => Err(e),
                    });
                }
            })
            .detach();
        }

        let poll_id = wristband.id.clone();
        self._gen_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(150))
                    .await;
                let snapshot = {
                    let g = shared.lock().unwrap();
                    (g.done, g.total, g.finished.clone())
                };
                let finished = snapshot.2.is_some();
                let poll_id = poll_id.clone();
                this.update(cx, move |this, cx| {
                    this.gen_done = snapshot.0;
                    this.gen_total = snapshot.1;
                    if let Some(result) = &snapshot.2 {
                        this.gen_running = false;
                        match result {
                            Ok(r) => {
                                this.gen_result = Some(this.tp(
                                    "gpui.generate.wrote",
                                    &[
                                        ("path", P::S(&r.pdf_path)),
                                        ("first", P::N(r.first_sheet as f64)),
                                        ("last", P::N(r.last_sheet as f64)),
                                    ],
                                ));
                                this.error = None;
                                this.reload_plan(&poll_id);
                                if let Ok(w) = this.service.get_wristband(&poll_id) {
                                    this.wristband = Some(w);
                                }
                            }
                            Err(e) => this.error = Some(crate::i18n::translate_error(e, this.lang)),
                        }
                    }
                    cx.notify();
                })
                .ok();
                if finished {
                    break;
                }
            }
        }));
        cx.notify();
    }

    fn content(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.page {
            Page::Dashboard => self.dashboard_page(cx).into_any_element(),
            Page::Projects => self.projects_page(cx).into_any_element(),
            Page::ProjectDetail { .. } => self.project_page(cx).into_any_element(),
            Page::Wristband { .. } => self.wristband_page(cx).into_any_element(),
            Page::Exports => self.exports_page(cx).into_any_element(),
            Page::CodeRegistry => self.codes_page(cx).into_any_element(),
            Page::Settings => self.settings_page(cx).into_any_element(),
            Page::Help => self.help_page(cx).into_any_element(),
        }
    }
}

fn field_row(
    label: impl Into<String>,
    input: &Entity<InputState>,
    muted: gpui_kit::Hsla,
) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap_3()
        .child(div().w_32().text_sm().text_color(muted).child(label.into()))
        .child(div().w_72().child(Input::new(input)))
}

fn info_row(label: impl Into<String>, value: String, muted: gpui_kit::Hsla) -> impl IntoElement {
    h_flex()
        .gap_3()
        .items_center()
        .child(div().w_40().text_sm().text_color(muted).child(label.into()))
        .child(div().text_sm().child(value))
}

fn clean_prefix(text: &str) -> String {
    text.to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(4)
        .collect()
}

fn draft_to_input(format: usize, v: &DraftVals) -> ColumnInput {
    let name = v.name.trim().to_owned();
    match format {
        0 => ColumnInput {
            name,
            kind: ColumnKindDto::Uid {
                prefix: clean_prefix(&v.prefix),
                length: v.length.trim().parse().unwrap_or(0),
            },
        },
        1 => ColumnInput {
            name,
            kind: ColumnKindDto::Sequential {
                prefix: clean_prefix(&v.prefix),
                digits: v.digits.trim().parse().unwrap_or(0),
                start: v.start.trim().parse().unwrap_or(0),
            },
        },
        _ => ColumnInput {
            name,
            kind: ColumnKindDto::Static {
                value: v.value.clone(),
            },
        },
    }
}

fn check_draft(format: usize, v: &DraftVals, rows: u32, lang: Lang) -> (Option<String>, String) {
    fn tr(lang: Lang, key: &str) -> String {
        crate::i18n::translate(lang, key, &[])
    }
    let lead = |prefix: &str| {
        let cleaned = clean_prefix(prefix);
        if cleaned.is_empty() {
            String::new()
        } else {
            format!("{cleaned}-")
        }
    };
    match format {
        0 => {
            let length: i64 = v.length.trim().parse().unwrap_or(0);
            let example = if v.length.is_empty() {
                String::new()
            } else {
                format!(
                    "{}{}",
                    lead(&v.prefix),
                    "1E7BD98D6C3A"
                        .chars()
                        .take(length.clamp(0, 10) as usize)
                        .collect::<String>()
                )
            };
            if !(4..=10).contains(&length) {
                return (Some(tr(lang, "error.data.hexLength")), example);
            }
            if 16f64.powi(length as i32) < 10.0 * rows as f64 {
                return (
                    Some(crate::i18n::translate(
                        lang,
                        "error.data.uniqueCodes",
                        &[("rows", P::N(rows as f64))],
                    )),
                    example,
                );
            }
            (None, example)
        }
        1 => {
            let digits: i64 = v.digits.trim().parse().unwrap_or(0);
            if !(1..=6).contains(&digits) {
                return (Some(tr(lang, "error.data.digits")), String::new());
            }
            let start: i64 = if v.start.trim().is_empty() {
                -1
            } else {
                v.start.trim().parse().unwrap_or(-1)
            };
            let pad = |n: i64| {
                format!(
                    "{}{:0>width$}",
                    lead(&v.prefix),
                    n.max(0),
                    width = digits as usize
                )
            };
            let last = start.max(0) + (rows.max(1) as i64) - 1;
            let example = if v.digits.trim().is_empty() || v.start.trim().is_empty() {
                String::new()
            } else {
                format!("{} … {}", pad(start), pad(last))
            };
            if !(0..=999_999).contains(&start) {
                return (Some(tr(lang, "error.data.firstNumber")), example);
            }
            let needed = last.to_string().len();
            if needed as i64 > digits {
                return (
                    Some(crate::i18n::translate(
                        lang,
                        "error.data.needDigits",
                        &[("last", P::N(last as f64)), ("needed", P::N(needed as f64))],
                    )),
                    example,
                );
            }
            (None, example)
        }
        _ => {
            let value = &v.value;
            let count = value.chars().count();
            let ok = (1..=40).contains(&count)
                && !value.trim().is_empty()
                && value.chars().all(|c| c.is_alphanumeric() || c == ' ');
            if ok {
                (None, value.clone())
            } else {
                (Some(tr(lang, "error.data.staticText")), value.clone())
            }
        }
    }
}

fn check_names(
    drafts: &[(usize, DraftVals)],
    lang: Lang,
) -> (HashMap<usize, String>, Option<String>) {
    fn tr(lang: Lang, key: &str) -> String {
        crate::i18n::translate(lang, key, &[])
    }
    let mut by_key: HashMap<usize, String> = HashMap::new();
    if drafts.is_empty() {
        return (by_key, Some(tr(lang, "error.data.noColumns")));
    }
    if drafts.len() > 20 {
        return (by_key, Some(tr(lang, "error.data.tooManyColumns")));
    }
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (key, v) in drafts {
        let name = v.name.trim();
        if name.is_empty() {
            by_key.insert(*key, tr(lang, "error.data.columnName"));
            continue;
        }
        if name.chars().count() > 40 {
            by_key.insert(*key, tr(lang, "error.data.columnNameLong"));
            continue;
        }
        let lower = name.to_lowercase();
        if let Some(first) = seen.get(&lower) {
            let msg = tr(lang, "error.data.columnNamesUnique");
            by_key.insert(*key, msg.clone());
            by_key.insert(*first, msg);
        } else {
            seen.insert(lower, *key);
        }
    }
    (by_key, None)
}

fn fmt_date(ms: f64) -> String {
    let offset = kemxtri_host::startup::local_now().offset();
    match time::OffsetDateTime::from_unix_timestamp_nanos((ms * 1_000_000.0) as i128) {
        Ok(t) => {
            let t = t.to_offset(offset);
            format!("{:04}-{:02}-{:02}", t.year(), u8::from(t.month()), t.day())
        }
        Err(_) => String::new(),
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (background, foreground, sidebar_bg, border, radius) = (
            cx.theme().background,
            cx.theme().foreground,
            cx.theme().sidebar,
            cx.theme().border,
            cx.theme().radius_lg,
        );
        h_flex()
            .size_full()
            .bg(sidebar_bg)
            .text_color(foreground)
            .child(
                div()
                    .when(self.sidebar_collapsed, |this| this.w_12())
                    .when(!self.sidebar_collapsed, |this| this.w_72())
                    .flex_none()
                    .h_full()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.sidebar(cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .min_h_0()
                    .p_2()
                    .pl_0()
                    .child(
                        v_flex()
                            .size_full()
                            .rounded(radius)
                            .border_1()
                            .border_color(border)
                            .bg(background)
                            .shadow_sm()
                            .child(self.header(cx))
                            .child(self.content(cx)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{Bounds, TestAppContext, WindowBounds, WindowOptions};
    use kemxtri_host::state::AppState;
    use std::sync::Mutex;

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

    #[gpui_kit::test]
    async fn new_project_flow_and_dark_persistence(cx: &mut TestAppContext) {
        let dir = std::env::temp_dir().join(format!("kemxtri-ui-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let service = Service::new(test_state(&dir));
        let settings_path = dir.join("settings.json");
        let fonts = Fonts {
            sans: ".SystemUIFont".into(),
            mono: "Consolas".into(),
            heading: ".SystemUIFont".into(),
        };

        cx.update(gpui_kit::init);
        cx.update(|cx| {
            crate::theme::apply(cx, &fonts, false);
            let theme = gpui_kit::component::Theme::global(cx);
            assert_eq!(theme.background, gpui_kit::rgb(0xffffff).into());
            assert_eq!(theme.foreground, gpui_kit::rgb(0x18181b).into());
            assert_eq!(theme.primary, gpui_kit::rgb(0x27272a).into());
        });
        let settings_path_inner = settings_path.clone();
        let (handle, shell) = cx
            .update(move |cx| {
                let service = service.clone();
                let fonts = fonts.clone();
                let settings_path = settings_path_inner;
                gpui_kit::open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                            Default::default(),
                            gpui_kit::size(gpui_kit::px(1280.), gpui_kit::px(800.)),
                        ))),
                        ..Default::default()
                    },
                    cx,
                    |window, cx| {
                        cx.new(|cx| {
                            Shell::new(
                                window,
                                cx,
                                service,
                                fonts,
                                Settings::default(),
                                settings_path,
                            )
                        })
                    },
                )
            })
            .await
            .expect("open test window");

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            window.click("project-new", cx);
            window.click("project-create", cx);
            let shell_read = shell.read(cx);
            assert!(
                shell_read.error.is_some(),
                "empty name must be rejected: {:?}",
                shell_read.error
            );
            let _ = shell_read;

            let input = shell.read(cx).name_input.clone();
            input.update(cx, |state, cx| {
                state.set_value("Beta", window, cx);
            });
            window.click("project-create", cx);
            let shell_read = shell.read(cx);
            assert_eq!(shell_read.projects.len(), 1);
            assert_eq!(shell_read.projects[0].name, "Beta");
            assert!(
                shell_read.error.is_none(),
                "create must succeed: {:?}",
                shell_read.error
            );
            let _ = shell_read;

            shell.update(cx, |shell, cx| {
                shell.page = Page::Settings;
                cx.notify();
            });
            window.render_frame(cx);
            window.click("dark-mode", cx);
            assert!(shell.read(cx).dark);

            window.render_frame(cx);
            window.click("collapse", cx);
            assert!(shell.read(cx).sidebar_collapsed);

            shell.update(cx, |shell, cx| {
                shell.page = Page::Dashboard;
                cx.notify();
            });
            window.render_frame(cx);
            window.click("dash-range-7", cx);
            assert_eq!(shell.read(cx).chart_range, 2);
            window.click("dash-scope-tab-1", cx);
            assert_eq!(shell.read(cx).dash_scope_tab, 1);

            window.click("nav-search", cx);
            assert!(matches!(shell.read(cx).page, Page::CodeRegistry));
            let query = shell.read(cx).code_query.clone();
            query.update(cx, |state, cx| {
                state.set_value("Alpha", window, cx);
            });
            window.click("code-search", cx);
            assert!(matches!(shell.read(cx).page, Page::CodeRegistry));
        })
        .unwrap();

        let saved = std::fs::read_to_string(&settings_path).expect("settings written");
        assert!(
            saved.contains("\"dark\": true"),
            "settings not persisted: {saved}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
