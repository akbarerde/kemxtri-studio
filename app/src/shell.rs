//! GPUI shell: window chrome (inset sidebar + header) with placeholder pages.
//!
//! Pages are rebuilt one at a time from scratch; each `Page` currently
//! renders a placeholder until its turn comes. State and handlers for a
//! page are added together with that page.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::sidebar::{
    Sidebar, SidebarFooter, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem,
    SidebarToggleButton,
};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Selectable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, svg,
};
use kemxtri_projects::ProjectDto;

use crate::i18n::Lang;
use crate::service::Service;
use gpui_kit::assets::IconName as AssetsIcon;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Dashboard,
    Projects,
    Exports,
    CodeRegistry,
    Settings,
    Help,
}

impl Page {
    fn title(self) -> String {
        let key = match self {
            Page::Dashboard => "nav.dashboard",
            Page::Projects => "dashboard.projects",
            Page::Exports => "gpui.nav.exports",
            Page::CodeRegistry => "registry.title",
            Page::Settings => "nav.settings",
            Page::Help => "nav.help",
        };
        crate::i18n::translate(Lang::En, key, &[])
    }
}

pub struct Shell {
    service: Service,
    projects: Vec<ProjectDto>,
    page: Page,
    error: Option<String>,
    sidebar_collapsed: bool,
}

impl Shell {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>, service: Service) -> Self {
        let mut shell = Self {
            service,
            projects: Vec::new(),
            page: Page::Dashboard,
            error: None,
            sidebar_collapsed: false,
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
        crate::i18n::translate(Lang::En, key, &[])
    }

    fn set_error(&mut self, error: &kemxtri_host::error::CommandError) {
        self.error = Some(crate::i18n::translate_error(error, Lang::En));
    }

    fn open(&mut self, page: Page, cx: &mut Context<Self>) {
        self.error = None;
        self.page = page;
        if page == Page::Projects {
            self.reload();
        }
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
                                            svg()
                                                .path("brand/mark.svg")
                                                .w(px(17.))
                                                .h(px(28.))
                                                .flex_none()
                                                .text_color(cx.theme().foreground),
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
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.open(Page::Projects, cx)),
                                    ),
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
                                                this.open(Page::Projects, cx)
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
                                .active(self.page == Page::Dashboard)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open(Page::Dashboard, cx)),
                                ),
                        )
                        .child(
                            SidebarMenuItem::new(self.t("nav.projectsSection"))
                                .icon(IconName::Folder)
                                .active(self.page == Page::Projects)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open(Page::Projects, cx)),
                                ),
                        )
                        .child(
                            SidebarMenuItem::new(self.t("gpui.nav.exports"))
                                .icon(AssetsIcon::ChartColumn)
                                .active(self.page == Page::Exports)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open(Page::Exports, cx)),
                                ),
                        )
                        .child(
                            SidebarMenuItem::new(self.t("nav.codeRegistry"))
                                .icon(AssetsIcon::Database)
                                .active(self.page == Page::CodeRegistry)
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
                        SidebarMenuItem::new(project.name.clone())
                            .icon(IconName::FolderOpen)
                            .on_click(cx.listener(|this, _, _, cx| this.open(Page::Projects, cx)))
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
                                        .selected(self.page == Page::Settings)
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
                                        .selected(self.page == Page::Help)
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
                                        .selected(self.page == Page::CodeRegistry)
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

    fn breadcrumb(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().foreground)
            .child(self.page.title())
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, background) = (cx.theme().border, cx.theme().background);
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
    }

    fn placeholder_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (muted, danger) = (cx.theme().muted_foreground, cx.theme().danger_foreground);
        let error = self.error.clone();
        v_flex()
            .flex_1()
            .min_h_0()
            .id("page-scroll")
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.page.title()),
            )
            .when(error.is_some(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(danger)
                        .child(error.unwrap_or_default()),
                )
            })
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(self.t("gpui.shell.rebuilding")),
            )
    }

    fn content(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        self.placeholder_page(cx)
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
    use gpui_kit::AppContext as _;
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

    #[gpui_kit::test]
    async fn placeholder_shell_opens_and_navigates(cx: &mut TestAppContext) {
        let dir = std::env::temp_dir().join(format!("kemxtri-ui-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let service = Service::new(test_state(&dir));
        let fonts = crate::theme::Fonts {
            sans: ".SystemUIFont".into(),
            mono: "Consolas".into(),
            heading: ".SystemUIFont".into(),
        };

        cx.update(gpui_kit::init);
        cx.update(|cx| {
            crate::theme::apply(cx, &fonts, false);
        });
        let (handle, shell) = cx
            .update(move |cx| {
                let service = service.clone();
                gpui_kit::open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                            Default::default(),
                            gpui_kit::size(gpui_kit::px(1280.), gpui_kit::px(800.)),
                        ))),
                        ..Default::default()
                    },
                    cx,
                    |window, cx| cx.new(|cx| Shell::new(window, cx, service)),
                )
            })
            .await
            .expect("open test window");

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(shell.read(cx).page, Page::Dashboard);
            assert!(shell.read(cx).error.is_none());

            window.click("collapse", cx);
            assert!(shell.read(cx).sidebar_collapsed);

            shell.update(cx, |shell, cx| {
                shell.open(Page::Settings, cx);
            });
            window.render_frame(cx);
            assert_eq!(shell.read(cx).page, Page::Settings);
        })
        .unwrap();

        let _ = std::fs::remove_dir_all(&dir);
    }
}
