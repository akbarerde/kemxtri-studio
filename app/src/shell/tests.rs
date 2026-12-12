use super::*;
use gpui_kit::test::{TestAppContextExt as _, TestEventExt as _, TestQueryExt as _, TestWindowExt};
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

fn test_band(service: &Service, project: &str, name: &str, quantity: u32) -> WristbandDto {
    service
        .create_wristband(
            project,
            WristbandInput {
                name: name.into(),
                category: "Day".into(),
                description: String::new(),
                material: "Tyvek".into(),
                quantity,
                security_cut: SecurityCutDto::Left,
            },
        )
        .unwrap()
}

async fn operator_window(
    service: Service,
    dir: &Path,
    height: f32,
    cx: &mut TestAppContext,
) -> (gpui_kit::AnyWindowHandle, Entity<Shell>) {
    operator_window_at_size(service, dir, gpui_kit::size(px(1280.), px(height)), cx).await
}

async fn operator_window_at_size(
    service: Service,
    dir: &Path,
    size: gpui_kit::Size<Pixels>,
    cx: &mut TestAppContext,
) -> (gpui_kit::AnyWindowHandle, Entity<Shell>) {
    let settings_path = dir.join("settings.json");
    cx.update(gpui_kit::init);
    cx.update(move |cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size,
                ))),
                ..gpui_kit::component::TitleBar::window_options()
            },
            cx,
            |window, cx| {
                cx.new(|cx| {
                    Shell::new(
                        window,
                        cx,
                        service,
                        settings_path,
                        Settings {
                            mode: AppMode::Studio,
                            theme: ThemeChoice::Light,
                            ..Default::default()
                        },
                    )
                })
            },
        )
    })
    .await
    .expect("open operator window")
}

fn choose_canvas_preset(window: &mut Window, name: &str, cx: &mut App) {
    window.click("canvas-add-element", cx);
    window.render_frame(cx);
    let item = window
        .within("dropdown-menu:Name(\"canvas-add-element\")")
        .find_by_label(name);
    window
        .within("dropdown-menu:Name(\"canvas-add-element\")")
        .click(item.path().last().unwrap().clone(), cx);
    window.render_frame(cx);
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

fn assert_hover_cursor(
    cx: &mut TestAppContext,
    handle: gpui_kit::AnyWindowHandle,
    target: &str,
    expected: CursorStyle,
    position: impl FnOnce(&mut Window) -> Point<Pixels>,
) {
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        let position = position(w);
        w.simulate_mouse_move(position, cx);
        w.render_frame(cx);
    })
    .unwrap();
    assert_current_cursor(cx, target, expected);
}

fn assert_current_cursor(cx: &mut TestAppContext, target: &str, expected: CursorStyle) {
    let cursor = cx.read(|cx| cx.debug_state()["windows"][0]["cursor_style"].clone());
    let cursor = serde_json::from_value::<Option<CursorStyle>>(cursor)
        .unwrap()
        .unwrap_or_default();
    assert_eq!(cursor, expected, "{target}");
}

#[gpui_kit::test]
async fn workspace_hover_uses_the_cursor_of_the_active_target(cx: &mut TestAppContext) {
    use CursorStyle::{Arrow, IBeam, PointingHand};

    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Friday".into(), String::new(), String::new())
        .unwrap();
    let (handle, _) = operator_window(service, dir.path(), 1500., cx).await;
    let row = format!("projects-row-open-{}", project.id);
    let check = format!("projects-row-check-{}", project.id);
    for (id, expected) in [
        ("projects-add", PointingHand),
        (&row, PointingHand),
        (&check, PointingHand),
        ("nav-back", Arrow),
        ("projects-name-header", Arrow),
    ] {
        assert_hover_cursor(cx, handle, id, expected, |w| {
            w.find(SharedString::from(id.to_owned())).bounds().center()
        });
    }
    assert_hover_cursor(
        cx,
        handle,
        "Active sidebar destination",
        PointingHand,
        |w| {
            w.within("app-sidebar")
                .find_by_label("Projects")
                .bounds()
                .center()
        },
    );
    cx.update_window(handle, |_, w, cx| w.click("appearance-menu", cx))
        .unwrap();
    for edge in ["left", "right"] {
        assert_hover_cursor(cx, handle, edge, PointingHand, |w| {
            let bounds = w.within("popup-menu").find_by_label("Light").bounds();
            let x = if edge == "left" {
                bounds.left() + px(1.)
            } else {
                bounds.right() - px(1.)
            };
            gpui_kit::point(x, bounds.center().y)
        });
    }
    cx.update_window(handle, |_, w, cx| {
        w.press("escape", cx);
    })
    .unwrap();
    assert_hover_cursor(cx, handle, "Navigation search", IBeam, |w| {
        w.within("nav-search").find("input-state").bounds().center()
    });

    cx.update_window(handle, |_, w, cx| {
        w.click(SharedString::from(project_menu_id(&project.id)), cx);
    })
    .unwrap();
    assert_hover_cursor(cx, handle, "Delete menu item padding", PointingHand, |w| {
        let bounds = w.within("popup-menu").find_by_label("Delete").bounds();
        gpui_kit::point(bounds.left() + px(1.), bounds.center().y)
    });
    cx.update_window(handle, |_, w, cx| {
        let mut popup = w.within("popup-menu");
        let delete = popup.find_by_label("Delete").path().last().unwrap().clone();
        popup.click(delete, cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(1), |w, _| {
        w.try_find("cancel")
            .is_some_and(|button| button.focused() == Some(true))
    })
    .await;
    for id in ["cancel", "ok"] {
        assert_hover_cursor(cx, handle, id, PointingHand, |w| {
            w.find(id).bounds().center()
        });
    }
}

#[gpui_kit::test]
async fn project_row_navigation_and_menu_actions(cx: &mut TestAppContext) {
    use gpui_kit::component::WindowExt as _;

    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let other = service
        .create_project("Saturday".into(), String::new(), String::new())
        .unwrap();
    let project = service
        .create_project("Friday".into(), "Gate plan".into(), "Events".into())
        .unwrap();
    let band = test_band(&service, &project.id, "Guests", 20);
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1500., cx).await;
    let row: SharedString = format!("projects-row-open-{}", project.id).into();
    let menu: SharedString = format!("projects-row-menu-{}", project.id).into();
    let choose = |w: &mut Window, label: &str, cx: &mut App| {
        let mut popup = w.within("popup-menu");
        let item = popup.find_by_label(label);
        popup.click(item.path().last().unwrap().clone(), cx);
    };

    cx.update_window(handle, |_, w, cx| {
        let checkbox: SharedString = format!("projects-row-check-{}", project.id).into();
        w.render_frame(cx);
        assert_eq!(w.find(row.clone()).role(), Some(gpui_kit::Role::Row));
        assert_eq!(
            w.find(row.clone()).bounds().left(),
            w.find("projects-name-header").bounds().left(),
        );
        w.click(checkbox, cx);
        assert!(shell.read(cx).project_table.selected.contains(&project.id));
        assert!(shell.read(cx).open_project.is_none());

        w.click(row.clone(), cx);
        assert_eq!(shell.read(cx).open_project.as_ref(), Some(&project.id));
        w.click("nav-back", cx);
        assert_eq!(w.find(row.clone()).focused(), Some(true));
        w.press("enter", cx);
        assert_eq!(shell.read(cx).open_project.as_ref(), Some(&project.id));
        w.click("nav-back", cx);

        tab_to(w, &menu, cx);
        w.press("enter", cx);
        assert_eq!(w.find(menu.clone()).label(), Some("Actions for Friday"));
        w.press("down", cx);
        w.press("enter", cx);
        let studio = shell.read(cx);
        assert!(studio.open_project.is_none());
        assert_eq!(
            studio.project_name_input.read(cx).value().as_ref(),
            "Friday"
        );
        assert_eq!(
            studio.project_description_input.read(cx).value().as_ref(),
            "Gate plan"
        );
        assert_eq!(
            studio.project_organizer_input.read(cx).value().as_ref(),
            "Events"
        );
        assert!(studio.project_name_input.focus_handle(cx).is_focused(w));
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(1), |w, _| {
        let pane = w.find("panel-pane").bounds();
        w.try_find("project-form-create")
            .is_some_and(|button| button.visible() && button.bounds().right() <= pane.right())
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.press("ctrl-a", cx);
        w.input("Friday evening", cx);
        assert_eq!(
            shell.read(cx).project_name_input.read(cx).value().as_ref(),
            "Friday evening"
        );
        w.click("project-form-create", cx);
        let studio = shell.read(cx);
        assert!(
            studio.project_form.is_none(),
            "{:?}",
            studio.project_form_error
        );
        let edited = service
            .list_projects()
            .unwrap()
            .into_iter()
            .find(|p| p.id == project.id)
            .unwrap();
        assert_eq!(edited.name, "Friday evening");
        assert_eq!(edited.description, "Gate plan");
        assert_eq!(edited.organizer, "Events");
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(1), |w, _| {
        let menu = w.find(menu.clone());
        w.find("panel-pane").bounds().size.width == px(0.)
            && menu.visible()
            && menu.focused() == Some(true)
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.click(menu.clone(), cx);
        choose(w, "Archive", cx);
        assert!(w.try_find(row.clone()).is_none());
        assert!(w.try_find_by_label("Friday evening").is_none());
        assert!(shell.read(cx).open_project.is_none());
        assert!(
            service
                .list_projects()
                .unwrap()
                .iter()
                .any(|p| p.id == project.id && p.archived)
        );
        assert_eq!(service.list_wristbands(&project.id).unwrap()[0].id, band.id);
        tab_to(w, "projects-archive-view", cx);
        w.press("enter", cx);
        assert!(w.find(row.clone()).visible());
        w.click(menu.clone(), cx);
        choose(w, "Restore", cx);
        assert!(w.try_find(row.clone()).is_none());
        w.click("projects-archive-view", cx);
        assert!(w.find(row).visible());

        w.click(
            SharedString::from(format!("projects-row-check-{}", other.id)),
            cx,
        );
        w.click(menu.clone(), cx);
        choose(w, "Delete", cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(1), |w, cx| {
        w.has_active_dialog(cx)
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.press("escape", cx);
        assert!(!w.has_active_dialog(cx));
        assert_eq!(service.list_projects().unwrap().len(), 2);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(1), |w, _| {
        w.try_find("ok").is_none() && w.find(menu.clone()).focused() == Some(true)
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.click(menu, cx);
        choose(w, "Delete", cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(1), |w, _| {
        w.try_find("ok").is_some_and(|button| button.visible())
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.click("ok", cx);
        let remaining = service.list_projects().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, other.id);
        assert!(shell.read(cx).project_table.selected.contains(&other.id));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn wristband_row_menu_edits_archives_and_restores(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Friday".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Guests", 20);
    let keep = test_band(&service, &project.id, "Crew", 5);
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1500., cx).await;
    let row: SharedString = format!("detail-row-open-{}", band.id).into();
    let menu: SharedString = format!("detail-row-menu-{}", band.id).into();
    let choose = |w: &mut Window, label: &str, cx: &mut App| {
        let mut popup = w.within("popup-menu");
        let item = popup.find_by_label(label);
        popup.click(item.path().last().unwrap().clone(), cx);
    };

    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert!(
            w.try_find_by_label("Recent").is_none(),
            "sidebar has no Recent destination"
        );
        w.click(
            SharedString::from(format!("projects-row-open-{}", project.id)),
            cx,
        );
        w.render_frame(cx);
        w.click(
            SharedString::from(format!("detail-row-check-{}", band.id)),
            cx,
        );
        assert!(
            w.try_find("detail-delete").is_none(),
            "wristband toolbar has no bulk delete"
        );
        assert_eq!(w.find(menu.clone()).label(), Some("Actions for Guests"));
        w.click(menu.clone(), cx);
        for label in ["Edit", "Archive", "Delete"] {
            assert!(
                w.within("popup-menu").try_find_by_label(label).is_some(),
                "{label}"
            );
        }
        choose(w, "Edit", cx);
        let studio = shell.read(cx);
        assert!(matches!(&studio.wristband_form, Some(WristbandForm::Edit(id)) if id == &band.id));
        assert_eq!(
            studio.wristband_name_input.read(cx).value().as_ref(),
            "Guests"
        );
        assert_eq!(
            studio.wristband_category_input.read(cx).value().as_ref(),
            "Day"
        );
        assert_eq!(
            studio.wristband_material_input.read(cx).value().as_ref(),
            "Tyvek"
        );
        assert_eq!(
            studio.wristband_quantity_input.read(cx).value().as_ref(),
            "20"
        );
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(2), |w, _| {
        let pane = w.find("panel-pane").bounds();
        w.try_find("wristband-form-title")
            .is_some_and(|title| title.visible())
            && pane.size.width > px(300.)
            && w.try_find("wristband-form-create")
                .is_some_and(|button| button.visible() && button.bounds().right() <= pane.right())
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        shell.update(cx, |s, cx| {
            s.wristband_name_input
                .update(cx, |input, cx| input.set_value("Guests evening", w, cx));
        });
        w.click("wristband-form-create", cx);
        let studio = shell.read(cx);
        assert!(
            studio.wristband_form.is_none(),
            "{:?}",
            studio.wristband_error
        );
        let edited = service.get_wristband(&band.id).unwrap();
        assert_eq!(edited.name, "Guests evening");
        assert_eq!(edited.quantity, 20);
        assert!(!edited.archived);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(2), |w, _| {
        w.find("panel-pane").bounds().size.width == px(0.)
            && w.try_find(menu.clone())
                .is_some_and(|button| button.focused() == Some(true))
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.click(menu.clone(), cx);
        choose(w, "Archive", cx);
        assert!(
            w.try_find(row.clone()).is_none(),
            "archived row hidden by default"
        );
        assert!(service.get_wristband(&band.id).unwrap().archived);
        assert_eq!(shell.read(cx).detail_filtered().len(), 1);
        let keep_row: SharedString = format!("detail-row-open-{}", keep.id).into();
        assert!(w.find(keep_row).visible());

        w.click("detail-archive-view", cx);
        assert!(w.find(row.clone()).visible(), "archived view shows the row");
        w.click(menu.clone(), cx);
        choose(w, "Restore", cx);
        assert!(!service.get_wristband(&band.id).unwrap().archived);
        assert!(
            w.try_find(row.clone()).is_none(),
            "restored row leaves the archived view"
        );

        w.click("detail-archive-view", cx);
        assert!(
            w.find(row).visible(),
            "restored row is back in the current list"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn studio_chrome_places_theme_after_toggles_and_scales_search(cx: &mut TestAppContext) {
    use gpui_kit::component::theme::Theme;

    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, _) =
        operator_window_at_size(service, dir.path(), gpui_kit::size(px(1024.), px(680.)), cx).await;
    cx.update_window(handle, |_, w, cx| {
        let assert_theme_order = |w: &Window, last_toggle| {
            let theme = w.find("appearance-menu").bounds();
            let toggle = w.find(last_toggle).bounds();
            if last_toggle == "window-sidebar-toggle" {
                assert!(toggle.left() > w.find("title-bar-wordmark").bounds().right());
                assert!(toggle.right() < w.find("nav-back").bounds().left());
            } else {
                assert_eq!(toggle.right(), theme.left());
            }
            assert!(theme.right() < w.find("window-minimize").bounds().left());
        };
        w.render_frame(cx);
        assert!(w.try_find("window-panel-toggle").is_none());
        assert_theme_order(w, "window-sidebar-toggle");
        w.click("projects-add", cx);
        let new_item = w.within("popup-menu").find_by_label("New");
        w.within("popup-menu")
            .click(new_item.path().last().unwrap().clone(), cx);
        assert_theme_order(w, "window-panel-toggle");
        w.click("window-panel-toggle", cx);
        assert!(w.try_find("window-panel-toggle").is_none());
        assert_theme_order(w, "window-sidebar-toggle");

        for base in [px(16.), px(20.)] {
            Theme::update(cx, |theme| theme.font_size = base);
            w.render_frame(cx);
            let frame = w.find("nav-search").bounds();
            assert_eq!(frame.size, gpui_kit::size(base * 16., base * 2.));
            let input = w.within("nav-search").find("input-state");
            assert_eq!(input.label(), Some("Search projects and wristbands"));
            assert_eq!(input.placeholder(), Some("Search"));
            assert!(input.bounds().top() >= frame.top());
            assert!(input.bounds().bottom() <= frame.bottom());
        }
    })
    .unwrap();
}

#[gpui_kit::test]
async fn marlow_product_cover_stays_in_the_local_store(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, _) = operator_window(service.clone(), dir.path(), 900., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click("mode.console", cx);
        w.click("marlow-products", cx);
        w.click(("product", 0usize), cx);
        w.click("upload-photo", cx);
    })
    .unwrap();
    let photo = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/marlow/banner.jpg");
    cx.simulate_path_prompt_response(|_| Some(vec![photo.clone()]));
    cx.wait_for(handle, Duration::from_secs(4), |w, _| {
        w.find("upload-photo").label() == Some("Replace photo")
    })
    .await;
    cx.update_window(handle, |_, w, cx| w.click("product-save", cx))
        .unwrap();
    let stored = std::fs::read_dir(dir.path().join("marlow-covers"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    assert_eq!(
        std::fs::read(stored.path()).unwrap(),
        std::fs::read(photo).unwrap()
    );
    assert!(service.list_projects().unwrap().is_empty());
}

#[gpui_kit::test]
async fn fulfilment_reorder_and_shipping_cancel_keep_the_original_status(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, _) = operator_window(service, dir.path(), 1600., cx).await;
    cx.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        w.render_frame(cx);
        w.click("mode.console", cx);
        w.click("marlow-fulfilment", cx);
        let card = |i: usize| ("pack", i);
        let start = w.find(card(7)).bounds().center();
        let end = w.find(card(3)).bounds().center();
        w.drag(start, end, cx);
        assert!(w.find(card(7)).bounds().top() > w.find(card(6)).bounds().top());
        let start = w.find(card(7)).bounds().center();
        let shipped = w.find(("lane", 3usize)).bounds();
        let target = gpui::point(shipped.left() + px(40.), shipped.top() + px(110.));
        w.drag(start, target, cx);
        assert_eq!(w.find("submit").label(), Some("Ship order"));
        w.click("cancel", cx);
        assert_eq!(w.find(card(7)).bounds().center(), start);
        w.drag(start, gpui::point(px(90.), px(250.)), cx);
        assert!(w.try_find("parcel-slot").is_none());
        assert_eq!(w.find(card(7)).bounds().center(), start);
        w.click(card(7), cx);
        assert_eq!(w.find("advance-card").label(), Some("Start packing"));
    })
    .unwrap();
    let saved = std::fs::read(dir.path().join("marlow-console.json")).unwrap();
    let data: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(data[0]["orders"][7][7], "Unfulfilled");
    assert!(data[0]["events"].is_null());
}

#[gpui_kit::test]
async fn fulfilment_drag_previews_the_card_and_commits_only_on_drop(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, _) = operator_window(service.clone(), dir.path(), 1600., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click("mode.console", cx);
        w.click("marlow-fulfilment", cx);
        for cancel in [true, false] {
            use gpui_kit::{
                InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, point,
                px,
            };
            let source = w.find(("pack", 7usize)).bounds();
            let from = source.center();
            let destination = w.find(("pack", 9usize)).bounds();
            let to = point(destination.center().x, destination.bottom() + px(12.));
            let modifiers = Default::default();
            let left = MouseButton::Left;
            w.dispatch_event(
                MouseMoveEvent {
                    position: from,
                    pressed_button: None,
                    modifiers,
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
            w.dispatch_event(
                MouseDownEvent {
                    button: left,
                    position: from,
                    modifiers,
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
            for position in [point(from.x + px(6.), from.y), to] {
                w.dispatch_event(
                    MouseMoveEvent {
                        position,
                        pressed_button: Some(left),
                        modifiers,
                    }
                    .to_platform_input(),
                    cx,
                );
                w.render_frame(cx);
            }
            assert!(cx.has_active_drag());
            let floating = w.find("moving-order").bounds();
            assert!(floating.contains(&to));
            assert!(floating.size.width >= source.size.width - px(2.));
            assert!(floating.size.height >= px(130.));
            let slot = w.find("parcel-slot").bounds();
            assert!((slot.center().x - destination.center().x).abs() < px(3.));
            assert!(w.try_find("marlow-dialog").is_none());
            if cancel {
                w.press("escape", cx);
                assert!(!cx.has_active_drag());
            }
            w.dispatch_event(
                MouseUpEvent {
                    button: left,
                    position: to,
                    modifiers,
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
            assert!(w.try_find("moving-order").is_none());
            assert!(w.try_find("parcel-slot").is_none());
            let current = w.find(("pack", 7usize)).bounds();
            assert!((current.center().x - if cancel { from.x } else { to.x }).abs() < px(3.));
        }
    })
    .unwrap();
    let saved = std::fs::read(dir.path().join("marlow-console.json")).unwrap();
    let fixture: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(fixture[0]["orders"][7][7], "Packing");
    assert_eq!(fixture[0]["board-order"][1][1], "MS-1399");
    assert_eq!(fixture[0]["events"].as_array().unwrap().len(), 1);
    assert!(service.list_projects().unwrap().is_empty());
}

#[gpui_kit::test]
async fn both_modes_keep_panes_between_the_window_bars(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, _) =
        operator_window_at_size(service, dir.path(), gpui_kit::size(px(1024.), px(680.)), cx).await;
    cx.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        w.render_frame(cx);
        let title = w.find("title-bar").bounds();
        let status = w.find("status-bar").bounds();
        assert_eq!(title.size.height, TITLE_BAR_H);
        assert_eq!(status.size.height, STATUS_BAR_H);
        assert_eq!(title.size.width, status.size.width);
        let panes_fit = |bounds: Bounds<Pixels>, title: Bounds<Pixels>, status: Bounds<Pixels>| {
            assert_eq!(bounds.top(), title.bottom());
            assert_eq!(bounds.bottom(), status.top());
        };
        panes_fit(w.find("sidebar-pane").bounds(), title, status);
        w.click("mode.console", cx);
        let title = w.find("title-bar").bounds();
        let status = w.find("status-bar").bounds();
        assert_eq!(title.size.height, TITLE_BAR_H);
        for id in ["window-minimize", "window-maximize", "window-close"] {
            let control = w.find(id).bounds();
            assert_eq!(control.size.width, px(32.));
            assert_eq!(control.size.width, control.size.height);
            assert!((control.center().y - title.center().y).abs() <= px(1.));
        }
        assert_eq!(status.size.height, px(32.));
        let sidebar = w.find("console-sidebar").bounds();
        let nav = w.find("console-nav").bounds();
        panes_fit(w.find("marlow-console").bounds(), nav, status);
        panes_fit(sidebar, nav, status);
        panes_fit(w.find("console-page").bounds(), nav, status);
        assert_eq!(nav.top(), title.bottom());
        assert_eq!(nav.left(), title.left());
        assert_eq!(nav.right(), title.right());
        assert_eq!(nav.size.height, px(48.));
        let path = w.find("console-path").bounds();
        let search = w.find("marlow-search").bounds();
        assert_eq!(search.size.width, px(260.));
        assert_eq!(search.size.height, path.size.height);
        assert_eq!(search.top(), path.top());
        assert_eq!(search.left() - path.right(), px(8.));
        assert_eq!(nav.right() - search.right(), px(12.));
        let toggle = w.find("console-sidebar-toggle").bounds();
        let brand = w.find("title-bar-brand").bounds();
        assert_eq!(brand.right(), sidebar.right());
        assert!(brand.contains(&toggle.center()));
        for id in ["appearance-menu", "window-settings"] {
            assert!(title.contains(&w.find(id).bounds().center()));
        }
        assert!(w.try_find("quick-product").is_none());
        for key in [
            "console-back",
            "console-forward",
            "console-up",
            "console-refresh",
            "console-home",
            "marlow-search",
            "breadcrumb-current",
        ] {
            assert!(nav.contains(&w.find(key).bounds().center()));
        }
        let wordmark = w.find("console-wordmark").bounds();
        assert!(wordmark.bottom() <= title.bottom());
        assert!(title.contains(&w.find("notifications").bounds().center()));
        let profile = w.find("profile-card").bounds();
        let identity = w.find("marlow-profile").bounds();
        let menu_button = w.find("profile-menu").bounds();
        assert_eq!(identity.left(), profile.left());
        assert_eq!(identity.right(), menu_button.left());
        assert_eq!(menu_button.right(), profile.right());
        assert_eq!(identity.size.height, profile.size.height);
        assert_eq!(menu_button.size.height, profile.size.height);
        assert!(sidebar.contains(&profile.center()));
        assert_eq!(profile.size.height, px(48.));
        assert_eq!(sidebar.bottom() - profile.bottom(), px(12.));
        assert!(w.find("window-close").bounds().right() <= title.right());
        assert!(w.try_find("marlow-export").is_none());
        assert_eq!(
            w.within("marlow-search").find("input-state").placeholder(),
            Some("Search Overview")
        );
        w.click("marlow-search", cx);
        assert!(w.find("marlow-dialog").visible());
        w.click("console-sidebar-toggle", cx);
        assert!(w.try_find("marlow-dialog").is_none());
        assert_eq!(wordmark, w.find("console-wordmark").bounds());
        assert!(w.try_find("console-sidebar").is_none());
        assert_eq!(w.find("console-nav").bounds().left(), title.left());
        assert_eq!(
            w.find("console-sidebar-toggle").bounds().center().y,
            toggle.center().y
        );
        assert!(w.try_find("marlow-profile").is_none());
        w.click("console-sidebar-toggle", cx);
        w.click("marlow-profile", cx);
        assert!(w.try_find("marlow-dialog").is_none());
        assert!(w.try_find("modal-scrim").is_none());
        let badge = w.find("profile-badge").bounds();
        assert!(sidebar.contains(&badge.center()));
        w.click("profile-badge", cx);
        assert!(w.try_find("badge-logo").is_none());
        let mark = w.find("profile-badge-back").bounds();
        assert!((mark.center().x - badge.center().x).abs() < px(1.));
        assert!((mark.center().y - badge.center().y).abs() < px(1.));
        let start = badge.center();
        w.drag(start, gpui::point(start.x + px(12.), start.y + px(30.)), cx);
        assert_eq!(w.find("profile-badge").bounds(), badge);
        assert!(w.find("profile-badge-back").visible());
        w.drag(start, gpui::point(start.x, start.y + px(100.)), cx);
        assert!(w.try_find("profile-badge").is_none());
        w.click("marlow-profile", cx);
        assert!(w.find("badge-logo").visible());
        w.click("profile-menu", cx);
        assert!(w.try_find("profile-badge").is_none());
        let menu = w.find("profile-popover").bounds();
        assert_eq!(menu.bottom(), profile.bottom());
        assert!(w.try_find("modal-scrim").is_none());
        w.click("profile-account", cx);
        let panel = w.find("marlow-dialog").bounds();
        assert!(panel.top() >= nav.bottom() && panel.bottom() <= status.top());
        assert_eq!(w.find("modal-scrim").bounds().left(), sidebar.right());
        assert!(sidebar.right() < panel.left());
        w.press("escape", cx);
        w.click("marlow-profile", cx);
        assert!(w.find("profile-badge").visible());
        w.press("escape", cx);
        assert!(w.try_find("profile-badge").is_none());
        w.click("window-settings", cx);
        assert!(w.find("page-settings").visible());
        w.click("marlow-home", cx);
        assert_eq!(
            w.within("marlow-search").find("input-state").placeholder(),
            Some("Search Overview")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn console_nav_uses_the_same_history_for_buttons_keys_and_breadcrumbs(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, _) = operator_window(service, dir.path(), 900., cx).await;
    cx.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        w.render_frame(cx);
        w.click("mode.console", cx);
        assert_eq!(w.find("console-up").disabled(), Some(true));
        assert_eq!(w.find("console-back").disabled(), Some(true));
        assert_eq!(w.find("console-forward").disabled(), Some(true));
        w.click("marlow-orders/drafts", cx);
        w.click("breadcrumb-up", cx);
        assert!(w.find("page-orders").visible());
        w.click("create-order", cx);
        assert!(w.find("marlow-dialog").visible());
        w.click("cancel", cx);
        w.click("orders-row-0", cx);
        assert!(w.find("receipt").visible());
        w.click("console-back", cx);
        assert!(w.find("page-orders").visible());
        w.click("console-forward", cx);
        assert!(w.find("receipt").visible());
        w.press("alt-left", cx);
        assert!(w.find("page-orders").visible());
        w.press("alt-right", cx);
        assert!(w.find("receipt").visible());
        w.click("console-back", cx);
        w.click("marlow-customers", cx);
        assert_eq!(w.find("console-forward").disabled(), Some(true));
        w.press("ctrl-k", cx);
        w.input("export", cx);
        w.press("enter", cx);
        assert!(w.find("submit").visible());
        w.click("cancel", cx);
        w.click("console-home", cx);
        assert_eq!(w.find("console-up").disabled(), Some(true));
        w.click("marlow-orders/abandoned", cx);
        w.click("console-up", cx);
        assert!(w.find("page-orders").visible());
        w.press("alt-up", cx);
        assert_eq!(w.find("console-up").disabled(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn console_refresh_keeps_the_open_order_and_rejects_invalid_data(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, _) = operator_window(service, dir.path(), 900., cx).await;
    cx.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        w.render_frame(cx);
        w.click("mode.console", cx);
        w.click("marlow-orders", cx);
        w.click("orders-row-0", cx);
        let path = dir.path().join("marlow-console.json");
        let mut rows: serde_json::Value =
            serde_json::from_str(include_str!("../../assets/marlow/store.json")).unwrap();
        rows["orders"][0][7] = "Ready to ship".into();
        rows["orders"].as_array_mut().unwrap().swap(0, 1);
        let data = serde_json::json!([rows, "KEMXTRI", []]);
        std::fs::write(&path, serde_json::to_vec(&data).unwrap()).unwrap();
        w.click("console-refresh", cx);
        assert_eq!(w.find("breadcrumb-current").label(), Some("MS-1403"));
        assert_eq!(w.find("advance-order").label(), Some("Ship order"));
        std::fs::write(&path, b"invalid").unwrap();
        w.press("f5", cx);
        assert_eq!(w.find("advance-order").label(), Some("Ship order"));
        assert_eq!(std::fs::read(&path).unwrap(), b"invalid");
    })
    .unwrap();
}

#[gpui_kit::test]
async fn console_search_and_compact_dialogs_share_geometry(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, _) = operator_window(service, dir.path(), 1600., cx).await;
    cx.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        w.render_frame(cx);
        w.click("mode.console", cx);
        w.click("marlow-orders/abandoned", cx);
        let mut check_field = |id: &'static str, placeholder: &str| {
            let frame = w.find(id).bounds();
            let icon = w.within(id).find("search-icon").bounds();
            let input = w.within(id).find("input-state");
            assert_eq!(frame.size.height, px(32.));
            assert_eq!(input.placeholder(), Some(placeholder));
            assert_eq!(frame.center().y, icon.center().y);
            assert!((input.bounds().center().y - frame.center().y).abs() <= px(1.));
            if id == "marlow-search" {
                icon.left() - input.bounds().right()
            } else {
                input.bounds().left() - icon.right()
            }
        };
        assert_eq!(
            check_field("marlow-search", "Search Abandoned checkouts"),
            check_field("marlow-filter", "Search checkouts")
        );
        w.click("marlow-filter", cx);
        w.input("aisha", cx);
        w.render_frame(cx);
        assert!(w.try_find("orders/abandoned-row-1").is_none());
        w.click("orders/abandoned-row-0", cx);
        assert_eq!(w.find("dialog-total").label(), Some("$245.00"));
        w.click("cancel", cx);
        w.click("marlow-orders/drafts", cx);
        assert_eq!(
            w.within("marlow-filter").find("input-state").placeholder(),
            Some("Search drafts")
        );
        w.click("orders/drafts-row-0", cx);
        assert_eq!(w.find("dialog-total").label(), Some("$378.00"));
        let dialog = w.find("marlow-dialog").bounds();
        assert!((dialog.center().y - w.find("marlow-console").bounds().center().y).abs() <= px(1.));
        assert!(dialog.size.height < px(460.));
        w.click("draft-invoice", cx);
        assert!(w.find("document-wordmark").visible());
        assert!(w.find("receipt-download").visible());
        w.click("invoice-back", cx);
        w.click("submit", cx);
        w.click("marlow-payments", cx);
        w.click("payments-row-0", cx);
        assert!(w.find("document-wordmark").visible());
        assert!(w.find("receipt-print").visible());
        w.click("dismiss", cx);
        w.click("marlow-team", cx);
        w.click("team-row-0", cx);
        assert!(w.find("marlow-dialog").bounds().size.height < px(360.));
        w.press("escape", cx);
        assert!(w.try_find("marlow-dialog").is_none());
    })
    .unwrap();
    let saved = std::fs::read(dir.path().join("marlow-console.json")).unwrap();
    let fixture: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(fixture[0]["orders/drafts"][0][3], "Invoice sent");
}

#[gpui_kit::test]
async fn stock_preview_uses_reorder_threshold_and_only_save_changes_stock(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, _) = operator_window(service, dir.path(), 900., cx).await;
    cx.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        w.render_frame(cx);
        w.click("mode.console", cx);
        w.click("marlow-inventory", cx);
        w.click("inventory-row-0", cx);
        assert_eq!(w.find("stock-decrease").disabled(), Some(true));
        assert_eq!(w.find("stock-preview").label(), Some("Out of stock"));
        w.click("cancel", cx);
        w.click("inventory-row-2", cx);
        w.click("stock-increase", cx);
        assert_eq!(w.find("stock-change").label(), Some("+1"));
        w.click("cancel", cx);
        w.click("inventory-row-2", cx);
        assert_eq!(w.find("stock-change").label(), Some("No change"));
        w.click("stock-input", cx);
        w.press("ctrl-a", cx);
        w.input("-1", cx);
        w.render_frame(cx);
        assert!(w.find("stock-error").visible());
        assert_eq!(w.find("submit").disabled(), Some(true));
        w.press("ctrl-a", cx);
        w.input("12", cx);
        w.render_frame(cx);
        assert_eq!(w.find("stock-preview").label(), Some("Low stock"));
        w.click("stock-increase", cx);
        assert_eq!(w.find("stock-preview").label(), Some("In stock"));
        assert_eq!(w.find("stock-change").label(), Some("+10"));
        w.click("submit", cx);
    })
    .unwrap();
    let saved = std::fs::read(dir.path().join("marlow-console.json")).unwrap();
    let fixture: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(fixture[0]["inventory"][2][2], "13");
    assert_eq!(fixture[0]["inventory"][2][4], "In stock");
}

#[gpui_kit::test]
async fn console_sheets_and_collection_edits_stay_local(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, _) = operator_window(service.clone(), dir.path(), 1600., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click("mode.console", cx);
        w.click("notifications", cx);
        w.click("read-all", cx);
        w.click("notify-settings", cx);
        assert!(w.find("page-settings").visible());
        assert!(w.try_find("assistant").is_none());
        w.click("profile-menu", cx);
        w.click("profile-account", cx);
        w.click("profile-assistant", cx);
        w.click(("prompt", 0usize), cx);
        w.click("new-chat", cx);
        w.click("close-assistant", cx);
        assert!(w.try_find("assistant").is_none());
        assert!(w.find("marlow-profile").visible());
        w.click("marlow-orders", cx);
        w.click("orders-row-0", cx);
        w.click("receipt", cx);
        assert!(w.find("document-wordmark").visible());
        assert!(w.find("receipt-download").visible());
        w.click("dismiss", cx);
        w.click("marlow-collections", cx);
        w.click(("collection", 0usize), cx);
        w.click(("choose", 0usize), cx);
        w.click("cancel", cx);
        w.click(("collection", 0usize), cx);
        w.click(("choose", 1usize), cx);
        w.click("submit", cx);
        w.click(("visibility", 0usize), cx);
    })
    .unwrap();
    let saved = std::fs::read(dir.path().join("marlow-console.json")).unwrap();
    let fixture: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(fixture[0]["collections"][0][5], "0,1,3,7,8,10,29");
    assert_eq!(fixture[0]["collections"][0][3], "Hidden");
    assert!(fixture[2].as_array().unwrap().iter().any(|t| t == "read-0"));
    assert!(service.list_projects().unwrap().is_empty());
}

#[gpui_kit::test]
async fn marlow_store_pages_render_and_filter_demo_orders(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, _) = operator_window(service, dir.path(), 1600., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click("mode.console", cx);
        assert!(w.try_find("rail-assistant").is_none());
        assert!(w.try_find("assistant").is_none());
        assert!(w.find("marlow-home").visible());
        assert_eq!(
            w.find("console-sidebar-toggle").label(),
            Some("Hide sidebar")
        );
        w.click("console-sidebar-toggle", cx);
        assert_eq!(w.find("console-title").bounds().left(), px(24.));
        assert_eq!(
            w.find("console-sidebar-toggle").label(),
            Some("Show sidebar")
        );
        assert!(w.try_find("marlow-orders").is_none());
        w.click("console-sidebar-toggle", cx);
        let title = w.find("console-title").bounds();
        let subtitle = w.find("console-subtitle").bounds();
        assert_eq!(title.left(), px(248. + 24.));
        assert_eq!(title.size.height, px(24.));
        assert_eq!(subtitle.top(), title.bottom());
        assert_eq!(subtitle.size.height, px(20.));
        for key in [
            "products",
            "customers",
            "orders/drafts",
            "orders/abandoned",
            "fulfilment",
            "returns",
            "collections",
            "inventory",
            "reviews",
            "discounts",
            "analytics",
            "payments",
            "channels",
            "team",
            "settings",
            "help",
            "orders",
        ] {
            w.click(SharedString::from(format!("marlow-{key}")), cx);
            assert!(
                w.find(SharedString::from(format!("page-{key}"))).visible(),
                "{key}"
            );
            let heading = w.find("console-title").bounds();
            assert_eq!(heading.origin, title.origin, "{key}");
            assert_eq!(
                w.find("console-subtitle").bounds().origin,
                subtitle.origin,
                "{key}"
            );
            assert!(w.try_find("assistant").is_none(), "{key}");
        }
        w.click(("marlow-tab", 1usize), cx);
        assert!(w.try_find("orders-row-0").is_none());
        assert!(w.find("orders-row-1").visible());
        w.click(("marlow-tab", 0usize), cx);
        w.click("next-page", cx);
        assert!(w.find("orders-row-12").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn marlow_console_navigates_and_saves_demo_changes_separately(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, _) = operator_window(service.clone(), dir.path(), 900., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click("mode.console", cx);
        assert!(w.find("marlow-console").visible());
        w.click("marlow-orders", cx);
        w.click("orders-row-0", cx);
        assert_eq!(w.find("advance-order").label(), Some("Mark packed"));
        w.click("advance-order", cx);
        assert_eq!(w.find("advance-order").label(), Some("Ship order"));
        w.click("advance-order", cx);
        assert!(w.find("marlow-dialog").visible());
        w.click("cancel", cx);
        w.click("marlow-products", cx);
        w.click(("product", 0usize), cx);
        assert!(w.find("product-save").visible());
        w.click("marlow-search", cx);
        w.input("Create order", cx);
        w.click(("search-result", 0usize), cx);
        w.click("cancel", cx);
        w.click("product-save", cx);
        assert!(w.find("new-product").visible());
        w.click("marlow-customers", cx);
        w.click("customers-row-0", cx);
        assert!(w.find("customer-order").visible());
        w.click("profile-menu", cx);
        w.click("profile-account", cx);
        w.click("marlow-studio", cx);
        assert_eq!(
            Settings::load(&dir.path().join("settings.json")).mode,
            AppMode::Studio
        );
    })
    .unwrap();
    let saved = std::fs::read(dir.path().join("marlow-console.json")).unwrap();
    let fixture: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(fixture[0]["orders"][0][7], "Ready to ship");
    assert_eq!(fixture[0]["products"][0][0], "Linen Boxy Shirt");
    assert!(service.list_projects().unwrap().is_empty());
}

#[gpui_kit::test]
async fn only_new_console_is_reachable_from_studio(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    assert_eq!(Settings::load(&path).mode, AppMode::Console);
    let service = Service::new(test_state(dir.path()));
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1200., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click("mode.console", cx);
        assert_eq!(Settings::load(&path).mode, AppMode::Console);
        w.click("profile-menu", cx);
        assert!(w.try_find("marlow-wristbands").is_none());
        assert!(w.try_find_by_label("Wristband Order").is_none());
        assert!(w.try_find("app-sidebar").is_none());
        w.click("profile-notifications", cx);
        assert!(w.find("marlow-dialog").visible());
        w.press("escape", cx);
        w.click("profile-menu", cx);
        w.click("profile-billing", cx);
        assert!(w.find("page-settings").visible());
        w.click("profile-menu", cx);
        w.click("profile-logout", cx);
        assert!(w.find("demo-login").visible());
        assert!(w.try_find("console-page").is_none());
        w.press("escape", cx);
        w.click("demo-continue", cx);
        assert!(w.try_find("demo-login").is_none());
        assert_eq!(
            w.within("marlow-search").find("input-state").placeholder(),
            Some("Search Overview")
        );
        w.click("profile-menu", cx);
        w.click("profile-account", cx);
        w.click("marlow-studio", cx);
        assert_eq!(Settings::load(&path).mode, AppMode::Studio);
        assert!(shell.read(cx).nav_back.is_empty());
        assert!(w.find("projects-title").visible());
    })
    .unwrap();
    assert!(service.list_projects().unwrap().is_empty());
}

#[gpui_kit::test]
async fn isolated_review_fixture_holds_the_whole_order(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _) = cx
        .update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                        Default::default(),
                        gpui_kit::size(px(1280.), px(1200.)),
                    ))),
                    ..Default::default()
                },
                cx,
                |w, cx| cx.new(|cx| orders::Demo::new(w, cx)),
            )
        })
        .await
        .unwrap();
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("orders-list").visible());
        w.click("orders-query", cx);
        w.input("1048", cx);
        w.render_frame(cx);
        assert!(w.try_find("WO-1047").is_none());
        w.click("open-WO-1048", cx);
        assert_eq!(w.find("order-status").label(), Some("Needs review"));
        w.click(("order-approve", 0usize), cx);
        assert_eq!(w.find("order-status").label(), Some("Needs review"));
        w.click(("order-revise", 1usize), cx);
        assert_eq!(w.find("order-status").label(), Some("Revision requested"));
        w.click(("order-approve", 1usize), cx);
        assert_eq!(w.find("order-status").label(), Some("Ready for production"));
        w.click("order-reset", cx);
        assert_eq!(w.find("order-status").label(), Some("Needs review"));
        w.click("orders-return", cx);
        assert!(w.find("orders-list").visible());
        w.click("orders-query", cx);
        w.press("ctrl-a", cx);
        w.input("ruang main", cx);
        w.render_frame(cx);
        assert!(w.find("open-WO-1046").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn wristband_workspace_opens_recent_projects_and_skips_archived_ones(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let current = service
        .create_project("City Run".into(), String::new(), String::new())
        .unwrap();
    let archived = service
        .create_project("Old show".into(), String::new(), String::new())
        .unwrap();
    service.set_project_archived(&archived.id, true).unwrap();
    let (handle, shell) = operator_window(service, dir.path(), 900., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        let sidebar = w.within("app-sidebar");
        assert!(sidebar.try_find_by_label("Old show").is_none());
        assert!(sidebar.try_find_by_label("Orders").is_none());
        let row = sidebar.find_by_label("City Run");
        w.within(row.path()[row.path().len() - 2].clone())
            .click("sidebar-item", cx);
        assert_eq!(shell.read(cx).open_project.as_ref(), Some(&current.id));
        assert_eq!(
            w.within("app-sidebar").find_by_label("City Run").selected(),
            Some(true)
        );
        w.click("nav-back", cx);
        assert!(shell.read(cx).open_project.is_none());
        w.click("sidebar-settings", cx);
        assert_eq!(shell.read(cx).section, SidebarSection::Settings);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn studio_navigation_keeps_compact_insets_at_zoom(cx: &mut TestAppContext) {
    use gpui_kit::component::theme::Theme;

    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project_name = "Midnight Market Production West Wing".repeat(3);
    let wristband_name = "Weekend Wristband Premium Credential".repeat(3);
    let project = service
        .create_project(project_name.clone(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, &wristband_name, 2);

    for (width, height) in [(1024., 680.), (1440., 900.)] {
        let (handle, shell) = operator_window_at_size(
            service.clone(),
            dir.path(),
            gpui_kit::size(px(width), px(height)),
            cx,
        )
        .await;
        cx.update_window(handle, |_, w, cx| {
            for (base, scale) in [(16., 1.0), (16., 1.25), (20., 1.5)] {
                let base = px(base);
                let device_px = |length: Pixels| (f32::from(length) * scale).round() as i32;
                // GPUI snaps lengths to the device grid, rounding ties down.
                let snapped = |length: Pixels| (f32::from(length) * scale - 0.5).ceil() as i32;
                let gap = snapped(base * 0.25);
                Theme::update(cx, |theme| theme.font_size = base);
                w.set_scale_factor(scale);
                w.render_frame(cx);

                let pane = w.find("sidebar-pane").bounds();
                let module = w.find("current-module").bounds();
                let sidebar = w.within("app-sidebar");
                let [projects, registry, history] = ["Projects", "Code registry", "History"]
                    .map(|name| sidebar.find_by_label(name).bounds());
                let inset = snapped(base * 0.75);
                let studio = sidebar.find_by_label("Production").bounds();
                assert_eq!(device_px(module.top() - pane.top()), inset);
                assert_eq!(device_px(studio.top() - module.bottom()), inset);
                assert_eq!(device_px(projects.top() - studio.top()), snapped(base * 2.));
                for row in [projects, registry, history] {
                    assert_eq!(device_px(row.left() - pane.left()), inset);
                    assert_eq!(
                        device_px(pane.right() - row.right()),
                        inset + snapped(px(1.))
                    );
                    assert_eq!(device_px(row.size.height), snapped(base * 1.75));
                }
                assert_eq!(device_px(registry.top() - projects.bottom()), gap);
                assert_eq!(device_px(history.top() - registry.bottom()), gap);

                let short_projects = w.find(("nav-crumb", 1usize)).bounds();
                shell.update(cx, |s, cx| s.open_wristband(band.id.clone(), cx));
                w.render_frame(cx);

                let frame = w.find("nav-breadcrumb").bounds();
                let search = w.find("nav-search").bounds();
                assert_eq!(frame.top(), search.top());
                assert_eq!(frame.bottom(), search.bottom());
                assert_eq!(device_px(frame.size.height), snapped(base * 2.));

                let back = w.find("nav-back").bounds();
                let forward = w.find("nav-forward").bounds();
                let bar_top = w.find("title-bar").bounds().top();
                let bar_bottom = bar_top + TITLE_BAR_H;
                let center_y = device_px(frame.top() + frame.bottom());
                for control in [back, forward, frame, search] {
                    assert_eq!(device_px(control.size.height), snapped(base * 2.));
                    assert_eq!(device_px(control.top() + control.bottom()), center_y);
                }
                // The bar's bottom border sits inside its 56 px height, so the
                // content box the fields center in is 1 px shorter. GPUI snaps
                // the resulting half-pixel insets down, so the bottom inset can
                // measure 1 device px above the top one.
                let top_inset = device_px(frame.top() - bar_top);
                let bottom_inset = device_px(bar_bottom - TITLE_BAR_BORDER_H - frame.bottom());
                let inset = snapped((TITLE_BAR_H - TITLE_BAR_BORDER_H - base * 2.) / 2.);
                assert_eq!(top_inset, inset);
                assert!((inset..=inset + 1).contains(&bottom_inset));

                let root = w.find(("nav-crumb", 1usize));
                assert_eq!(root.label(), Some("Projects"));
                let mut previous = root.bounds();
                let leading = device_px(previous.left() - frame.left());
                assert_eq!(leading, gap);
                assert_eq!(previous.left(), short_projects.left());
                let home_height = device_px(previous.size.height);
                for (index, label) in [&project_name, &wristband_name].into_iter().enumerate() {
                    let index = index + 2;
                    let separator = w.find(("nav-chevron", index)).bounds();
                    let segment = w.find(("nav-crumb", index));
                    assert_eq!(segment.label(), Some(label.as_str()));
                    let segment = segment.bounds();
                    assert_eq!(device_px(segment.top() + segment.bottom()), center_y);
                    // Clickable and current segments share the field's inner height.
                    assert_eq!(device_px(segment.size.height), home_height);
                    assert_eq!(device_px(separator.top() + separator.bottom()), center_y);
                    assert_eq!(device_px(separator.left() - previous.right()), gap);
                    assert_eq!(device_px(segment.left() - separator.right()), gap);
                    assert!(segment.size.width > base);
                    previous = segment;
                }
                assert_eq!(device_px(frame.right() - previous.right()), leading);

                w.click(("nav-crumb", 1usize), cx);
                assert!(shell.read(cx).open_project.is_none());
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
async fn projects_toolbar_and_wordmark_fit_at_minimum_window_size(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let minimum = gpui_kit::size(px(1024.), px(680.));
    let (handle, shell) = operator_window_at_size(service.clone(), dir.path(), minimum, cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.viewport_size(), minimum);
        let title_bar = w.find("title-bar").bounds();
        let brand = w.find("title-bar-brand").bounds();
        let wordmark = w.find("title-bar-wordmark").bounds();
        assert_eq!(brand.left(), title_bar.left());
        assert_eq!(brand.top(), title_bar.top());
        assert_eq!(brand.bottom(), title_bar.bottom() - TITLE_BAR_BORDER_H);
        assert_eq!(brand.size.width, SIDE_PANE_WIDTH);
        assert_eq!(wordmark.size.height, LOGO_HEIGHT);
        assert_eq!(wordmark.left() - brand.left(), px(20.));
        let toggle = w.find("window-sidebar-toggle").bounds();
        assert!(toggle.left() > wordmark.right());
        assert!(toggle.right() <= brand.right());

        let check_layout = |w: &Window| {
            let page = w.find("app-page").bounds();
            let projects = w.find("projects-card").bounds();
            let wristbands = w.find("wristbands-card").bounds();
            let sheets = w.find("sheets-card").bounds();
            let chart = w.find("projects-chart-card").bounds();
            assert_eq!(projects.top(), wristbands.top());
            assert_eq!(projects.bottom(), sheets.bottom());
            assert_eq!(projects.left(), chart.left());
            assert_eq!(sheets.right(), chart.right());
            assert!(chart.top() > projects.bottom());

            let columns = w.find_by_label("Columns").bounds();
            assert!(columns.top() > chart.bottom());
            let mut previous_right = page.left();
            for label in ["Columns", "Add"] {
                let button = w.find_by_label(label);
                let bounds = button.bounds();
                assert!(button.visible(), "{label}");
                assert_eq!(button.role(), Some(gpui_kit::Role::Button), "{label}");
                assert!(button.disabled().is_none(), "{label}");
                assert_eq!(bounds.top(), columns.top(), "{label}");
                assert_eq!(bounds.size.height, px(32.), "{label}");
                assert!(bounds.left() > previous_right, "{label}");
                assert!(
                    bounds.bottom() <= page.bottom() && bounds.right() <= page.right(),
                    "{label} bounds {bounds} outside page {page}, cards {projects}, chart {chart}",
                );
                previous_right = bounds.right();
            }
            chart.size.height
        };
        let empty_chart_height = check_layout(w);
        let project = service
            .create_project("Friday".into(), String::new(), String::new())
            .unwrap();
        test_band(&service, &project.id, "Guests", 20);
        shell.update(cx, |shell, cx| {
            shell.reload_overview();
            cx.notify();
        });
        w.render_frame(cx);
        assert!(check_layout(w) > empty_chart_height);

        // At the minimum window the header still sits flush inside the bordered
        // card, and Quantity keeps its extra spacing step before Status.
        let card = w.find("projects-table-card").bounds();
        let header = w.find("projects-header").bounds();
        assert_eq!(header.left(), card.left() + px(1.));
        assert_eq!(header.top(), card.top() + px(1.));
        assert_eq!(header.right(), card.right() - px(1.));
        assert_eq!(header.size.height, px(40.), "projects header height");
        let quantity_gap = |w: &Window, quantity: SharedString, status: SharedString| {
            w.find(status).bounds().left() - w.find(quantity).bounds().right()
        };
        assert_eq!(
            quantity_gap(
                w,
                "projects-quantity-header".into(),
                "projects-status-header".into()
            ),
            px(24.)
        );
        let row_quantity: SharedString = format!("projects-row-quantity-{}", project.id).into();
        let row_status: SharedString = format!("projects-row-status-{}", project.id).into();
        assert_eq!(quantity_gap(w, row_quantity, row_status), px(24.));
        assert_eq!(
            w.find(SharedString::from(format!("projects-row-{}", project.id)))
                .bounds()
                .size
                .height,
            px(40.),
            "projects row height"
        );

        tab_to(w, "projects-select-page", cx);
        w.press("space", cx);
        let delete = w.find("projects-delete");
        let columns = w.find_by_label("Columns").bounds();
        assert!(delete.visible());
        assert!(delete.bounds().right() < columns.left());
        assert_eq!(delete.bounds().top(), columns.top());
        assert_eq!(delete.bounds().size.height, columns.size.height);
        check_layout(w);

        assert!(w.try_find_by_label("Import").is_none());
        assert!(w.try_find_by_label("New Project").is_none());
        w.click("projects-add", cx);
        let add = w.find("projects-add").bounds();
        let menu = w.find("popup-menu").bounds();
        // The menu opens downward from the trigger with its right edge flush
        // with the button. At the minimum window height the kit clamps it to
        // the viewport margin, so its top can sit above the button's bottom
        // edge, but never above its top edge.
        assert!(
            menu.top() > add.top(),
            "Add menu {menu} does not open below the Add button {add}"
        );
        assert!(menu.bottom() > add.bottom(), "Add menu {menu} above {add}");
        assert_eq!(menu.right(), add.right());
        let new_item = w.within("popup-menu").find_by_label("New");
        assert!(new_item.visible());
        assert!(w.within("popup-menu").find_by_label("Import").visible());
        w.within("popup-menu")
            .click(new_item.path().last().unwrap().clone(), cx);
        assert!(shell.read(cx).project_form == Some(ProjectForm::New));
        w.render_frame(cx);
        assert_eq!(
            w.within("project-name-field")
                .find("input-state")
                .placeholder(),
            Some("For example Friday Festival")
        );
        assert_eq!(
            w.within("project-description-field")
                .find("input-state")
                .placeholder(),
            Some("Event, client or notes for the export team")
        );
        assert_eq!(
            w.within("project-organizer-field")
                .find("input-state")
                .placeholder(),
            Some("Type or choose an organizer")
        );
        assert!(w.try_find("project-name-required-mark").is_some());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn tables_inset_headers_and_separate_quantity_from_status(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Friday".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Guests", 20);
    let (handle, _) = operator_window(service, dir.path(), 1500., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        // The header paints flush inside the card border (1px inset), so its
        // rounded top corners meet the border arc. Quantity to Status is the
        // standard gap_3 plus one extra ml_3 step: 24px at the base rem size.
        let assert_table = |w: &Window,
                            card: &'static str,
                            header: &'static str,
                            quantity: &'static str,
                            status: &'static str| {
            let card = w.find(card).bounds();
            let header = w.find(header).bounds();
            assert_eq!(header.left(), card.left() + px(1.), "{header} left inset");
            assert_eq!(header.top(), card.top() + px(1.), "{header} top inset");
            assert_eq!(
                header.right(),
                card.right() - px(1.),
                "{header} right inset"
            );
            assert_eq!(header.size.height, px(40.), "{header} height");
            assert_eq!(
                w.find(status).bounds().left() - w.find(quantity).bounds().right(),
                px(24.),
                "{header} quantity to status"
            );
        };
        assert_table(
            w,
            "projects-table-card",
            "projects-header",
            "projects-quantity-header",
            "projects-status-header",
        );
        let row_quantity: SharedString = format!("projects-row-quantity-{}", project.id).into();
        let row_status: SharedString = format!("projects-row-status-{}", project.id).into();
        assert_eq!(
            w.find(row_status.clone()).bounds().left() - w.find(row_quantity).bounds().right(),
            px(24.),
            "projects row quantity to status"
        );
        assert_eq!(
            w.find(SharedString::from(format!("projects-row-{}", project.id)))
                .bounds()
                .size
                .height,
            px(40.),
            "projects row height"
        );

        w.click(
            SharedString::from(format!("projects-row-open-{}", project.id)),
            cx,
        );
        w.render_frame(cx);
        assert_table(
            w,
            "detail-table-card",
            "detail-header",
            "detail-quantity-header",
            "detail-status-header",
        );
        let row_quantity: SharedString = format!("detail-row-quantity-{}", band.id).into();
        let row_status: SharedString = format!("detail-row-status-{}", band.id).into();
        assert_eq!(
            w.find(row_status.clone()).bounds().left() - w.find(row_quantity).bounds().right(),
            px(24.),
            "wristbands row quantity to status"
        );
        assert_eq!(
            w.find(SharedString::from(format!("detail-row-{}", band.id)))
                .bounds()
                .size
                .height,
            px(40.),
            "wristbands row height"
        );

        // Hiding Quantity drops the extra step: Status returns to the normal gap.
        w.click("detail-customize-columns", cx);
        let option = w.within("popup-menu").find_by_label("Quantity");
        w.within("popup-menu")
            .click(option.path().last().unwrap().clone(), cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(2), |w, _| {
        w.try_find("detail-quantity-header").is_none()
            && w.find("detail-status-header").bounds().left()
                - w.find("detail-material-header").bounds().right()
                == px(12.)
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("detail-status-header").bounds().left()
                - w.find("detail-material-header").bounds().right(),
            px(12.),
            "status falls back to the normal gap without quantity"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn project_detail_matches_projects_page_geometry(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let empty = service
        .create_project("Empty".into(), String::new(), String::new())
        .unwrap();
    let project = service
        .create_project("Friday".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Guests", 20);
    let (handle, shell) = operator_window(service, dir.path(), 1500., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        let metric_height = w.find("wristbands-card").bounds().size.height;
        w.click(
            SharedString::from(format!("projects-row-open-{}", project.id)),
            cx,
        );
        w.render_frame(cx);

        let title = w.find("project-detail-title").bounds();
        let subtitle = w.find("project-detail-subtitle").bounds();
        assert_eq!(title.size.height, px(24.), "detail title height");
        assert_eq!(subtitle.size.height, px(20.), "detail subtitle height");
        assert_eq!(
            subtitle.top() - title.bottom(),
            px(0.),
            "title to subtitle gap"
        );

        // Detail stat cards use the Projects metric geometry minus the one
        // description line they intentionally do not carry (20px + 2px gap).
        let first = w.find("detail-wristbands-card").bounds().size.height;
        assert_eq!(first, metric_height - px(22.), "detail stat card height");
        assert_eq!(
            w.find("detail-quantity-card").bounds().size.height,
            first,
            "detail quantity card height"
        );
        assert_eq!(
            w.find("detail-exported-card").bounds().size.height,
            first,
            "detail exported card height"
        );

        for id in [
            "project-export",
            "detail-add-wristband",
            "detail-customize-columns",
        ] {
            assert_eq!(
                w.find(id).bounds().size.height,
                px(32.),
                "{id} height matches the Projects toolbar buttons"
            );
        }
        assert_eq!(
            w.find("project-export").label(),
            Some("Export project"),
            "Export project carries no ellipsis"
        );
        assert_eq!(
            w.find("detail-add-wristband").label(),
            Some("Add wristband"),
            "Add wristband carries no ellipsis"
        );
        assert_eq!(
            w.find("detail-customize-columns").label(),
            Some("Columns"),
            "Columns is text with its dropdown caret, no leading icon"
        );
        let columns = w.find("detail-customize-columns").bounds();
        let export = w.find("project-export").bounds();
        let add = w.find("detail-add-wristband").bounds();
        assert!(columns.right() < export.left(), "Export follows Columns");
        assert!(export.right() < add.left(), "Add Wristband follows Export");
        assert_eq!(export.top(), columns.top());
        assert_eq!(add.top(), columns.top());

        assert!(w.try_find("detail-header").is_some());
        let row_open: SharedString = format!("detail-row-open-{}", band.id).into();
        assert_eq!(
            w.find(row_open).role(),
            Some(gpui_kit::Role::Button),
            "wristband name keeps button semantics as plain text"
        );
    })
    .unwrap();

    shell.update(cx, |s, cx| s.open_project(empty.id.clone(), cx));
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("detail-table-card").bounds().size.height,
            px(102.),
            "empty detail table is the 100px area plus card borders"
        );
        assert!(
            w.try_find("detail-header").is_none(),
            "empty detail table draws no header"
        );
        assert!(
            w.try_find("detail-page-next").is_none(),
            "empty detail table draws no footer"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn wristband_detail_header_stepper_and_dropzone_geometry(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Friday".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Guests", 20);

    let (handle, shell) = operator_window(service.clone(), dir.path(), 900., cx).await;
    shell.update(cx, |s, cx| s.open_wristband(band.id.clone(), cx));
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);

        let title = w.find("wristband-detail-title").bounds();
        let subtitle = w.find("wristband-detail-subtitle").bounds();
        assert_eq!(title.size.height, px(24.), "wristband detail title height");
        assert_eq!(
            subtitle.size.height,
            px(20.),
            "wristband detail subtitle height"
        );
        assert_eq!(
            subtitle.top() - title.bottom(),
            px(0.),
            "title to subtitle gap"
        );

        let page = w.find("app-page").bounds();
        for (ix, step) in WizardStep::ALL.iter().enumerate() {
            let segment = w.find(("wizard-step", ix));
            assert_eq!(
                segment.label(),
                Some(control_label(step.label_key()).as_ref()),
                "step {ix} accessibility label"
            );
            assert_eq!(
                segment.checked(),
                Some(ix == 0),
                "step {ix} checked follows the current step"
            );
            let bounds = segment.bounds();
            assert_eq!(bounds.size.height, px(32.), "step {ix} segment height");
            assert!(
                bounds.size.width > px(48.),
                "step {ix} segment not collapsed"
            );
        }

        assert!(
            w.try_find("wizard-back").is_none(),
            "no Back button beside the steps"
        );
        assert!(
            w.try_find("wizard-continue").is_none(),
            "no Continue button beside the steps"
        );
        let scroll = w.find("wizard-artwork-scroll").bounds();
        assert!(
            f32::from(scroll.bottom() - page.bottom()).abs() <= 1.,
            "step body fills to the bottom of the page with no wizard footer"
        );

        let dropzone = w.find("wristband-artwork-dropzone").bounds();
        assert!(
            f32::from(dropzone.left() - (scroll.left() + px(24.))).abs() <= 1.,
            "dropzone starts at the step padding, left inset {}",
            f32::from(dropzone.left() - scroll.left())
        );
        assert!(
            f32::from(dropzone.right() - (scroll.right() - px(24.))).abs() <= 1.,
            "dropzone ends at the step padding, right inset {}",
            f32::from(scroll.right() - dropzone.right())
        );
        assert!(
            f32::from(dropzone.top() - (scroll.top() + px(24.))).abs() <= 1.,
            "dropzone starts at the step padding top, top inset {}",
            f32::from(dropzone.top() - scroll.top())
        );
        assert!(
            f32::from(dropzone.bottom() - (scroll.bottom() - px(24.))).abs() <= 1.,
            "dropzone fills to the step padding bottom, bottom inset {}",
            f32::from(scroll.bottom() - dropzone.bottom())
        );

        let choose = w.find("wristband-artwork-choose-zone");
        assert_eq!(
            choose.label(),
            Some("Choose file"),
            "the text button below the hint is labelled Choose file, without an ellipsis"
        );
        let choose = choose.bounds();
        assert_eq!(
            choose.size.height,
            px(32.),
            "choose button is medium height"
        );
        assert!(
            choose.size.width > px(36.),
            "choose button shows its label text, width {}",
            f32::from(choose.size.width)
        );
        let icon = w.find("wristband-artwork-drop-icon").bounds();
        let title = w.find("wristband-artwork-drop-title").bounds();
        let hint = w.find("wristband-artwork-drop-hint").bounds();
        assert!(
            f32::from(title.top() - icon.bottom()).abs() - 12. <= 1.
                && f32::from(title.top() - icon.bottom()).abs() - 12. >= -1.,
            "decorative icon sits above the dropzone title"
        );
        assert!(
            f32::from(hint.top() - title.bottom()).abs() - 4. <= 1.
                && f32::from(hint.top() - title.bottom()).abs() - 4. >= -1.,
            "hint sits right under the title"
        );
        assert!(
            f32::from(choose.top() - hint.bottom()).abs() - 12. <= 1.
                && f32::from(choose.top() - hint.bottom()).abs() - 12. >= -1.,
            "choose button sits below the hint"
        );
        let dropzone_center = (dropzone.left() + dropzone.right()) / 2.;
        assert!(
            f32::from((choose.left() + choose.right()) / 2. - dropzone_center).abs() <= 1.,
            "choose button centred in the dropzone"
        );
        assert!(
            f32::from((title.left() + title.right()) / 2. - dropzone_center).abs() <= 1.,
            "title centred in the dropzone"
        );
        assert!(
            f32::from((icon.left() + icon.right()) / 2. - dropzone_center).abs() <= 1.,
            "decorative icon centred in the dropzone"
        );
        w.click("wristband-artwork-choose-zone", cx);
    })
    .unwrap();
    assert_hover_cursor(
        cx,
        handle,
        "wristband-artwork-choose-zone",
        CursorStyle::PointingHand,
        |w| w.find("wristband-artwork-choose-zone").bounds().center(),
    );
    cx.simulate_path_prompt_response(|_| Some(vec![dir.path().join("missing.pdf")]));
    cx.wait_for(handle, Duration::from_secs(3), |_, cx| {
        shell.read(cx).artwork_error.is_some()
    })
    .await;

    let (handle, shell) =
        operator_window_at_size(service, dir.path(), gpui_kit::size(px(1024.), px(680.)), cx).await;
    shell.update(cx, |s, cx| s.open_wristband(band.id.clone(), cx));
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.viewport_size(), gpui_kit::size(px(1024.), px(680.)));
        let page = w.find("app-page").bounds();
        let preview = w.find(("wizard-step", 3usize));
        assert!(preview.visible(), "Preview step is visible at 1024px");
        assert_eq!(
            preview.label(),
            Some(control_label(WizardStep::Preview.label_key()).as_ref()),
            "Preview label is intact at 1024px"
        );
        let preview = preview.bounds();
        assert_eq!(
            preview.size.height,
            px(32.),
            "Preview segment height at 1024px"
        );
        assert!(preview.left() >= page.left(), "Preview step starts in page");
        assert!(
            preview.right() <= page.right(),
            "Preview segment stays in the bar at 1024px"
        );
        w.click(("wizard-step", 2usize), cx);
        w.render_frame(cx);
        assert!(
            w.try_find("wizard-back").is_none() && w.try_find("wizard-continue").is_none(),
            "no Back/Continue beside the steps at 1024px"
        );
    })
    .unwrap();

    shell.update(cx, |s, cx| s.open_section(SidebarSection::CodeRegistry, cx));
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        let page = w.find("records-page").bounds();
        let heading = w.find("records-heading").bounds();
        let title = w.find("records-title").bounds();
        let subtitle = w.find("records-subtitle").bounds();
        assert_eq!(title.size.height, px(24.), "records title height");
        assert_eq!(subtitle.size.height, px(20.), "records subtitle height");
        assert_eq!(
            subtitle.top() - title.bottom(),
            px(0.),
            "records title to subtitle gap"
        );
        assert_eq!(
            title.top() - page.top(),
            px(24.),
            "records page top padding"
        );
        assert_eq!(
            heading.left() - page.left(),
            px(24.),
            "records page left padding"
        );
        assert_eq!(title.left(), heading.left());
        assert_eq!(title.left(), subtitle.left());
        let query = w.find("registry-query").bounds();
        assert_eq!(
            query.top() - subtitle.bottom(),
            px(16.),
            "records header to search row gap"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn panel_forms_use_default_control_sizes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Friday".into(), String::new(), String::new())
        .unwrap();
    let (handle, shell) = operator_window(service, dir.path(), 1500., cx).await;
    cx.update_window(handle, |_, w, cx| {
        shell.update(cx, |s, cx| s.open_new_project_form(w, cx));
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(2), |w, _| {
        w.try_find("project-form-title")
            .is_some_and(|title| title.visible())
            && w.find("panel-pane").bounds().size.width > px(300.)
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("project-form-title").bounds().size.height, px(24.));
        assert_eq!(
            w.find("project-form-description").bounds().size.height,
            px(20.)
        );
        for id in [
            "project-name-field",
            "project-organizer-field",
            "project-form-cancel",
            "project-form-create",
        ] {
            assert_eq!(w.find(id).bounds().size.height, px(32.), "{id}");
        }
        assert_eq!(
            w.find("project-description-field").bounds().size.height,
            px(76.),
            "project description textarea"
        );
    })
    .unwrap();

    cx.update_window(handle, |_, w, cx| {
        shell.update(cx, |s, cx| {
            s.cancel_project_form(cx);
            s.open_project(project.id.clone(), cx);
            s.open_wristband_form(w, cx);
        });
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(2), |w, _| {
        w.try_find("wristband-form-title")
            .is_some_and(|title| title.visible())
            && w.find("panel-pane").bounds().size.width > px(300.)
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("wristband-form-title").bounds().size.height, px(24.));
        assert_eq!(
            w.find("wristband-form-subtitle").bounds().size.height,
            px(20.)
        );
        for id in [
            "wristband-name-field",
            "wristband-category-field",
            "wristband-material-field",
            "wristband-quantity-field",
            "wristband-form-cancel",
            "wristband-form-create",
        ] {
            assert_eq!(w.find(id).bounds().size.height, px(32.), "{id}");
        }
        assert_eq!(
            w.find("wristband-description-field").bounds().size.height,
            px(76.),
            "wristband description textarea"
        );
        for (field, placeholder) in [
            ("wristband-name-field", "For example VIP Day 1"),
            (
                "wristband-description-field",
                "Optional, for example the gate or the day",
            ),
            ("wristband-category-field", "For example VVIP, Crew, GA"),
            ("wristband-material-field", "Type or choose a material"),
            ("wristband-quantity-field", "For example 10,000"),
        ] {
            assert_eq!(
                w.within(field).find("input-state").placeholder(),
                Some(placeholder),
                "{field} placeholder"
            );
        }
    })
    .unwrap();
}

#[gpui_kit::test]
async fn operator_selects_project_pages_and_changes_columns(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    for n in 1..=11 {
        service
            .create_project(format!("Show {n}"), String::new(), String::new())
            .unwrap();
    }
    let (handle, shell) = operator_window(service, dir.path(), 1800., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        tab_to(w, "projects-select-page", cx);
        w.press("space", cx);
        let selected = &shell.read(cx).project_table.selected;
        assert_eq!(selected.len(), 10);
        let id = selected.iter().next().unwrap().clone();
        w.click(SharedString::from(format!("projects-row-check-{id}")), cx);
        assert_eq!(shell.read(cx).project_table.selected.len(), 9);
        w.click("projects-select-page", cx);
        assert_eq!(shell.read(cx).project_table.selected.len(), 10);

        w.click("dashboard-page-next", cx);
        assert_eq!(w.find("dashboard-page-next").disabled(), Some(true));
        w.click("projects-select-page", cx);
        assert_eq!(shell.read(cx).project_table.selected.len(), 11);
        w.click("dashboard-page-first", cx);
        w.click("projects-select-page", cx);
        assert_eq!(shell.read(cx).project_table.selected.len(), 1);

        w.click("projects-customize-columns", cx);
        let option = w.within("popup-menu").find_by_label("Material");
        w.within("popup-menu")
            .click(option.path().last().unwrap().clone(), cx);
        assert!(!shell.read(cx).project_table.shows(Column::Material));
        assert!(shell.read(cx).wristband_table.shows(Column::Material));
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(2), |w, _| {
        w.try_find_by_label("Material").is_none()
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.click("projects-customize-columns", cx);
        assert!(
            w.within("popup-menu")
                .try_find_by_label("Material")
                .is_some()
        );
        w.press("escape", cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(2), |w, _| {
        w.try_find_by_label("Material").is_none()
    })
    .await;
}

#[test]
fn data_cell_imported_edits_respect_locks_and_stale_values() {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Gate".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Friday", 2);
    let csv = dir.path().join("tickets.csv");
    std::fs::write(&csv, "Name\nGuest\nGuest\n").unwrap();
    service.preview_data_file(csv.to_str().unwrap()).unwrap();
    service
        .import_data_file(&band.id, csv.to_str().unwrap(), true)
        .unwrap();
    service
        .update_data_cell(&band.id, 2, "Name", "Guest", "Friday")
        .unwrap();
    assert!(
        service
            .update_data_cell(&band.id, 2, "Name", "Guest", "Saturday")
            .is_err()
    );
    service.set_data_locked(&band.id, true).unwrap();
    assert!(
        service
            .update_data_cell(&band.id, 2, "Name", "Friday", "Saturday")
            .is_err()
    );
    let rows = service.data_rows(&band.id, 0, 2).unwrap().rows;
    assert_eq!(rows[0].cells, ["Guest"]);
    assert_eq!(rows[1].cells, ["Friday"]);
}

#[gpui_kit::test]
async fn data_cell_edit_and_navigation(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Gate".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Friday", 21);
    service
        .create_data(
            &band.id,
            vec![ColumnInput {
                name: "Ticket".into(),
                kind: ColumnKindDto::Sequential {
                    prefix: "A".into(),
                    digits: 3,
                    start: 1,
                },
            }],
            None,
        )
        .unwrap();
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1100., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click(
            SharedString::from(format!("projects-row-open-{}", project.id)),
            cx,
        );
        w.click(
            SharedString::from(format!("detail-row-open-{}", band.id)),
            cx,
        );
        w.click(("wizard-step", 1usize), cx);
        assert_eq!(w.find("data-page-prev").disabled(), Some(true));
        w.click("data-page-next", cx);
        assert_eq!(shell.read(cx).detail_rows[0].no, 11);
        w.click("data-cell-11-0", cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(3), |w, _| {
        w.try_find("data-cell-save").is_some()
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.press("ctrl-a", cx);
        w.input("A-001", cx);
        w.click("data-cell-save", cx);
        assert!(w.try_find("data-cell-error").is_some());
        w.press("ctrl-a", cx);
        w.input("A-099", cx);
        w.click("data-cell-save", cx);
        assert_eq!(shell.read(cx).detail_rows[0].cells, ["A-099"]);
        w.click("data-page-last", cx);
        assert_eq!(w.find("data-page-next").disabled(), Some(true));
        assert_eq!(shell.read(cx).detail_rows.len(), 1);
        w.click("data-page-prev", cx);
        assert_eq!(shell.read(cx).detail_rows[0].cells, ["A-099"]);
        w.click("data-page-first", cx);
        assert_eq!(shell.read(cx).detail_rows[0].cells, ["A-001"]);
    })
    .unwrap();
    assert_eq!(
        service.data_rows(&band.id, 10, 1).unwrap().rows[0].cells,
        ["A-099"]
    );
}

#[gpui_kit::test]
async fn operator_checks_the_header_before_importing_data(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Gate".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Friday", 20);
    let csv = dir.path().join("tickets.csv");
    std::fs::write(&csv, "ticket,ticket\nA-1,B-1\nA-2,B-2\nA-3,B-3\nA-4,B-4\n").unwrap();
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1100., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click(
            SharedString::from(format!("projects-row-open-{}", project.id)),
            cx,
        );
        w.click(
            SharedString::from(format!("detail-row-open-{}", band.id)),
            cx,
        );
        w.click(("wizard-step", 1usize), cx);
        w.click("wristband-data-choose", cx);
    })
    .unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![csv.clone()]));
    cx.wait_for(handle, Duration::from_secs(3), |w, _| {
        w.try_find("data-import-summary").is_some()
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        assert_eq!(
            w.find("data-import-summary").label(),
            Some("5 rows · 2 columns")
        );
        tab_to(w, "wristband-data-header-toggle", cx);
        w.press("space", cx);
        assert_eq!(
            w.find("data-import-summary").label(),
            Some("4 rows · 2 columns")
        );
        let preview = &shell.read(cx).pending_data.as_ref().unwrap().preview;
        assert_eq!(preview.columns, ["ticket", "ticket 2"]);
        w.press("space", cx);
        assert_eq!(
            shell
                .read(cx)
                .pending_data
                .as_ref()
                .unwrap()
                .preview
                .columns,
            ["Column A", "Column B"]
        );
        w.press("space", cx);
        w.click("wristband-data-import", cx);
        assert!(shell.read(cx).pending_data.is_none());
        assert_eq!(shell.read(cx).wristbands[0].quantity, 4);
    })
    .unwrap();
    let data = service.data(&band.id).unwrap();
    assert_eq!(data.row_count, 4);
    assert_eq!(data.columns[1].name, "ticket 2");
    assert_eq!(
        service.data_rows(&band.id, 0, 1).unwrap().rows[0].cells,
        ["A-1", "B-1"]
    );
    assert_eq!(service.get_wristband(&band.id).unwrap().quantity, 4);

    std::fs::write(&csv, "Ticket\n").unwrap();
    cx.update_window(handle, |_, w, cx| w.click("wristband-data-choose", cx))
        .unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![csv.clone()]));
    cx.wait_for(handle, Duration::from_secs(3), |w, _| {
        w.try_find("data-import-summary").is_some()
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        assert_eq!(
            w.find("wristband-data-import").label(),
            Some("Replace data")
        );
        w.click("wristband-data-header-toggle", cx);
        assert_eq!(
            w.find("data-import-summary").label(),
            Some("0 rows · 1 column")
        );
        assert_eq!(w.find("wristband-data-import").disabled(), Some(true));
        w.click(("wizard-step", 3usize), cx);
        assert_eq!(shell.read(cx).wizard_step, WizardStep::Data);
        assert!(shell.read(cx).data_error.is_none());
        w.click("wristband-data-cancel", cx);
    })
    .unwrap();
    assert_eq!(service.data(&band.id).unwrap().row_count, 4);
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
    let csv = dir.join("tickets.csv");
    let rows: Vec<_> = (1..=65).map(|n| format!("{n:06}")).collect();
    std::fs::write(&csv, format!("Code\n{}", rows.join("\n"))).unwrap();
    let csv = csv.to_str().unwrap();
    service.preview_data_file(csv).unwrap();
    service.import_data_file(&band.id, csv, true).unwrap();
    let (handle, shell) = operator_window(service.clone(), dir, 1700., cx).await;

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        tab_to(window, &format!("projects-row-check-{}", project.id), cx);
        window.press("space", cx);
        assert!(shell.read(cx).project_table.selected.contains(&project.id));
        window.press("tab", cx);
        window.press("enter", cx);
        assert_eq!(shell.read(cx).open_project.as_ref(), Some(&project.id));
        tab_to(window, &format!("detail-row-check-{}", band.id), cx);
        window.press("space", cx);
        assert!(shell.read(cx).wristband_table.selected.contains(&band.id));
        window.press("tab", cx);
        window.press("enter", cx);
        assert_eq!(shell.read(cx).open_wristband.as_ref(), Some(&band.id));
        window.click("wristband-artwork-choose-zone", cx);
    })
    .unwrap();

    cx.simulate_path_prompt_response(|_| Some(vec![artwork.clone()]));
    cx.wait_for(handle, Duration::from_secs(3), |_, cx| {
        shell
            .read(cx)
            .pending_artwork
            .as_ref()
            .is_some_and(|draft| draft.image.is_some())
    })
    .await;
    cx.update_window(handle, |_, window, cx| {
        assert!(shell.read(cx).detail_artwork.is_none());
        window.click("wristband-artwork-save", cx);
        assert_eq!(
            shell.read(cx).detail_artwork.as_ref().unwrap().file_name,
            "template.pdf"
        );
        assert!(shell.read(cx).pending_artwork.is_none());
        window.click(("wizard-step", 3usize), cx);
        assert_eq!(window.find("wristband-merge-run").disabled(), Some(true));
        window.click(("wizard-step", 2usize), cx);
        choose_canvas_preset(window, "QR Code", cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(3), |w, _| {
        w.try_find("canvas-inspector")
            .is_some_and(|pane| pane.bounds().size.width == px(PANEL_MIN_WIDTH))
            && w.try_find("canvas-add-source-Code")
                .is_some_and(|add| add.visible())
    })
    .await;
    cx.update_window(handle, |_, window, cx| {
        window.click("canvas-add-source-Code", cx);
        assert!(
            !shell.read(cx).canvas_elements.is_empty(),
            "QR preset did not reach the canvas: {:?}",
            shell.read(cx).canvas_error
        );
        // Keep the QR out of the cached artwork so scaling never leaves a raster copy.
        let s = shell.read(cx);
        let backdrop: &[u8] = &s.canvas_backdrop.as_ref().unwrap().1.bytes;
        assert_eq!(
            backdrop,
            s.service
                .preview_png(s.open_wristband.as_deref().unwrap(), 1600)
                .unwrap()
                .as_slice()
        );
        assert_ne!(backdrop, &s.canvas_preview.as_ref().unwrap().bytes[..]);
        let draft = shell.read(cx).canvas_elements.clone();
        assert!(shell.read(cx).canvas_saved.is_empty());
        window.click("nav-back", cx);
        assert!(shell.read(cx).open_wristband.is_none());
        window.click("nav-forward", cx);
        assert_eq!(shell.read(cx).canvas_elements, draft);
        window.click(("nav-crumb", 1usize), cx);
        assert!(shell.read(cx).open_project.is_none());
        let search = shell.read(cx).nav_search_input.clone();
        window.focus(&search.focus_handle(cx), cx);
        window.input("Friday", cx);
        assert_eq!(search.read(cx).value().as_ref(), "Friday");
        window.press("enter", cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(3), |_, cx| {
        shell.read(cx).open_wristband.as_ref() == Some(&band.id)
    })
    .await;
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(shell.read(cx).open_project.as_ref(), Some(&project.id));
        assert_eq!(shell.read(cx).canvas_elements.len(), 1);
        assert!(service.canvas_layout(&band.id).unwrap().elements.is_empty());
        window.click(("wizard-step", 3usize), cx);
        assert_eq!(shell.read(cx).wizard_step, WizardStep::Preview);
        assert_eq!(service.canvas_layout(&band.id).unwrap().elements.len(), 1);
        window.click(("wizard-step", 2usize), cx);
        choose_canvas_preset(window, "Sequence", cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(3), |w, _| {
        w.try_find("canvas-inspector")
            .is_some_and(|pane| pane.bounds().size.width == px(PANEL_MIN_WIDTH))
            && w.try_find("canvas-add-source-Code")
                .is_some_and(|add| add.visible())
    })
    .await;
    cx.update_window(handle, |_, window, cx| {
        window.click("canvas-add-source-Code", cx);
        assert_eq!(shell.read(cx).canvas_elements.len(), 2);
        window.click(("wizard-step", 3usize), cx);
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
    let project_button: SharedString = format!("projects-row-open-{}", project.id).into();
    cx.wait_for(handle, Duration::from_secs(1), |w, _| {
        w.find(project_button.clone()).focused() == Some(true)
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        let row = w.find_by_label("History");
        w.within(row.path()[row.path().len() - 2].clone())
            .click("sidebar-item", cx);
    })
    .unwrap();
    let runs = service.export_history().unwrap();
    assert!(runs.len() >= 2);
    let history_id = SharedString::from(format!("history-run-{}", runs[0].id));
    cx.wait_for(handle, Duration::from_secs(5), |w, _| {
        w.try_find(history_id.clone()).is_some()
    })
    .await;
    cx.update_window(handle, |_, w, _| {
        assert!(
            w.find(history_id)
                .label()
                .unwrap()
                .contains("Gate · Friday")
        );
    })
    .unwrap();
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
    let saved_band = test_band(&service, &project.id, "Original", 3);
    service
        .create_data(
            &saved_band.id,
            vec![ColumnInput {
                name: "Code".into(),
                kind: ColumnKindDto::Uid {
                    prefix: String::new(),
                    length: 8,
                },
            }],
            None,
        )
        .unwrap();
    let (handle, shell) = operator_window(service.clone(), dir, 1600., cx).await;
    shell.update(cx, |s, cx| {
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
    let extra = test_band(&service, &project.id, "Later addition", 1);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |s, cx| {
            s.refresh_overview();
            s.open_wristband(saved_band.id.clone(), cx);
            s.add_canvas_element("Code".into(), PresetDto::QrPanel, window, cx);
            let draft = s.canvas_elements.clone();
            assert_eq!(draft.len(), 1);
            s.open_wristband(extra.id.clone(), cx);
            assert!(s.canvas_elements.is_empty());
            s.open_wristband(saved_band.id.clone(), cx);
            assert_eq!(s.canvas_elements, draft);
            s.open_section(SidebarSection::Projects, cx);
            assert!(s.canvas_drafts.contains_key(&saved_band.id));
        });
    })
    .unwrap();
    for confirm in [false, true] {
        cx.update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            w.click("projects-add", cx);
            let import_item = w.within("popup-menu").find_by_label("Import");
            w.within("popup-menu")
                .click(import_item.path().last().unwrap().clone(), cx);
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
            assert!(info.exists && info.wristbands == 1);
            assert_eq!(info.existing_name.as_deref(), Some("Gate"));
        });
        assert_eq!(service.list_wristbands(&project.id).unwrap().len(), 2);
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
    assert_eq!(service.list_wristbands(&project.id).unwrap().len(), 1);
    assert!(shell.read_with(cx, |s, _| !s.canvas_drafts.contains_key(&saved_band.id)));
    shell.read_with(cx, |s, _| {
        assert!(matches!(
            s.project_transfer,
            ProjectTransfer::Finished(Ok(_))
        ));
        assert_eq!(s.open_project.as_ref(), Some(&project.id));
    });
}

#[gpui_kit::test]
async fn generator_validates_each_visible_field_before_writing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Tickets".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Gate", 3);
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1400., cx).await;
    shell.update(cx, |s, cx| s.open_wristband(band.id.clone(), cx));
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click(("wizard-step", 3usize), cx);
        for step in 0..3usize {
            assert!(w.try_find(("step-complete", step)).is_none());
        }
        assert_eq!(w.find("wristband-merge-run").disabled(), Some(true));
        w.click(("wizard-step", 1usize), cx);
        w.click("wristband-data-create-open", cx);
        let s = shell.read(cx);
        let [name, length, digits, start] = [
            &s.data_column_name_input,
            &s.data_length_input,
            &s.data_digits_input,
            &s.data_start_input,
        ]
        .map(Clone::clone);
        assert_eq!(
            [&length, &digits, &start].map(|i| i.read(cx).value().to_string()),
            ["8", "6", "1"]
        );
        // Confirming with no draft column asks for one and focuses Name.
        w.render_frame(cx);
        w.click("wristband-data-create-confirm", cx);
        assert_eq!(
            shell.read(cx).data_error.as_deref(),
            Some(control_label("projects.detail.addColumnFirst").as_ref())
        );
        assert!(name.focus_handle(cx).is_focused(w));
        assert!(
            w.try_find("wristband-data-create-columns-empty").is_some(),
            "the draft table shows its empty state before any column is added"
        );
        name.update(cx, |i, cx| i.set_value("Code", w, cx));
        for (field, key, value, kind) in [
            (&length, "error.data.hexLength", "", DataCreateKind::Uid),
            (&length, "error.data.hexLength", "11", DataCreateKind::Uid),
            (
                &digits,
                "error.data.digits",
                "0",
                DataCreateKind::Sequential,
            ),
            (
                &start,
                "error.data.firstNumber",
                "12x",
                DataCreateKind::Sequential,
            ),
            (
                &start,
                "error.data.firstNumber",
                "1000000",
                DataCreateKind::Sequential,
            ),
        ] {
            shell.update(cx, |s, cx| s.set_data_create_kind(kind, cx));
            digits.update(cx, |i, cx| i.set_value("6", w, cx));
            field.update(cx, |i, cx| i.set_value(value, w, cx));
            w.render_frame(cx);
            w.click("wristband-data-add-column", cx);
            assert_eq!(shell.read(cx).generator_error, Some(key));
            assert_eq!(
                w.find("generator-field-error").label(),
                Some(control_label(key).as_ref())
            );
            assert_eq!(field.read(cx).value().as_ref(), value);
            assert!(field.focus_handle(cx).is_focused(w));
            assert!(service.data(&band.id).unwrap().source.is_none());
        }
        start.update(cx, |i, cx| i.set_value("0", w, cx));
        w.click("wristband-data-add-column", cx);
        assert_eq!(shell.read(cx).data_create_drafts.len(), 1);
        assert_eq!(name.read(cx).value().as_ref(), "");
        assert!(
            w.try_find(("wristband-data-draft-delete", 0usize))
                .is_some(),
            "the added draft row carries its delete button"
        );
        w.click(("wristband-data-draft-delete", 0usize), cx);
        assert!(shell.read(cx).data_create_drafts.is_empty());
        name.update(cx, |i, cx| i.set_value("Code", w, cx));
        w.click("wristband-data-add-column", cx);
        assert_eq!(shell.read(cx).data_create_drafts.len(), 1);
        w.click("wristband-data-create-confirm", cx);
        assert_eq!(
            service.data_rows(&band.id, 0, 1).unwrap().rows[0].cells[0],
            "000000"
        );
        w.click(("wizard-step", 3usize), cx);
        assert!(w.try_find(("step-complete", 0usize)).is_none());
        assert!(w.find(("step-complete", 1usize)).visible());
        assert!(w.try_find(("step-complete", 2usize)).is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn create_data_labels_prefix_limit_and_generated_preview(cx: &mut TestAppContext) {
    assert_eq!(
        control_label("projects.detail.uidPrefix").as_ref(),
        "Prefix (Max. 4 characters)"
    );
    assert_eq!(
        control_label("projects.detail.sequencePrefix").as_ref(),
        "Sequence Number Prefix (Max. 4 characters)"
    );
    assert_eq!(
        control_label("projects.detail.length").as_ref(),
        "Length (Max. 10 hexadecimal characters)"
    );
    assert_eq!(
        control_label("projects.detail.digits").as_ref(),
        "Length (Max. 6-digit)"
    );
    assert_eq!(
        control_label("projects.detail.start").as_ref(),
        "Start from Number"
    );
    assert_eq!(
        control_label("projects.detail.kindSequential").as_ref(),
        "Sequence"
    );
    assert_eq!(
        control_label("projects.detail.kindStatic").as_ref(),
        "Static"
    );
    // Generated preview cells mirror created-data formatting.
    assert_eq!(
        super::data::sample_cell(
            &ColumnKindDto::Sequential {
                prefix: "AB".into(),
                digits: 4,
                start: 7,
            },
            1,
        ),
        "AB-0008"
    );
    assert_eq!(
        super::data::sample_cell(
            &ColumnKindDto::Static {
                value: "Gate A".into()
            },
            2
        ),
        "Gate A"
    );
    assert_eq!(
        super::data::sample_cell(
            &ColumnKindDto::Uid {
                prefix: "AB".into(),
                length: 6,
            },
            3,
        ),
        "AB-000003"
    );
    assert_eq!(
        super::data::sample_cell(
            &ColumnKindDto::Uid {
                prefix: String::new(),
                length: 4,
            },
            0,
        ),
        "0000"
    );

    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Tickets".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Gate", 3);
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1400., cx).await;
    shell.update(cx, |s, cx| s.open_wristband(band.id.clone(), cx));
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click(("wizard-step", 1usize), cx);
        w.click("wristband-data-create-open", cx);
        assert_eq!(
            w.find(("wristband-data-kind", 1usize)).label(),
            Some("Sequence")
        );
        assert_eq!(
            w.find(("wristband-data-kind", 2usize)).label(),
            Some("Static")
        );
        assert!(
            w.try_find("wristband-data-create-columns-empty").is_some(),
            "preview table starts empty"
        );
        assert!(
            w.try_find("wristband-data-choose").is_none(),
            "no Choose file while Create Data is open"
        );
        let s = shell.read(cx);
        let name = s.data_column_name_input.clone();
        let prefix = s.data_prefix_input.clone();
        name.update(cx, |i, cx| i.set_value("Code", w, cx));
        prefix.update(cx, |i, cx| i.set_value("ABCDE", w, cx));
        w.render_frame(cx);
        w.click("wristband-data-add-column", cx);
        assert_eq!(shell.read(cx).generator_error, Some("error.data.prefix"));
        assert!(shell.read(cx).data_create_drafts.is_empty());
        assert!(prefix.focus_handle(cx).is_focused(w));
        prefix.update(cx, |i, cx| i.set_value("AB", w, cx));
        shell.update(cx, |s, cx| {
            s.set_data_create_kind(DataCreateKind::Sequential, cx)
        });
        let digits = shell.read(cx).data_digits_input.clone();
        let start = shell.read(cx).data_start_input.clone();
        digits.update(cx, |i, cx| i.set_value("4", w, cx));
        start.update(cx, |i, cx| i.set_value("7", w, cx));
        w.render_frame(cx);
        w.click("wristband-data-add-column", cx);
        assert_eq!(shell.read(cx).data_create_drafts.len(), 1);
        assert!(
            w.try_find("wristband-data-create-columns-empty").is_none(),
            "generated preview rows replace the empty state"
        );
        assert!(
            w.try_find(("wristband-data-draft-delete", 0usize))
                .is_some()
        );
        w.click(("wristband-data-draft-delete", 0usize), cx);
        assert!(shell.read(cx).data_create_drafts.is_empty());
        assert!(w.try_find("wristband-data-create-columns-empty").is_some());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn pdf_artwork_previews_before_save_and_replacement(cx: &mut TestAppContext) {
    use kemxtri_engine::wristband::{WristbandScene, render_wristband_pdf};
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Gate".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Friday", 3);
    let first = dir.path().join("first.pdf");
    let second = dir.path().join("second.pdf");
    let bytes = render_wristband_pdf(&WristbandScene::default(), false).unwrap();
    std::fs::write(&first, &bytes).unwrap();
    std::fs::write(&second, &bytes).unwrap();
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1400., cx).await;
    shell.update(cx, |s, cx| s.open_wristband(band.id.clone(), cx));
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("wristband-artwork-choose-zone").label(),
            Some(control_label("projects.detail.chooseFile").as_ref())
        );
        s_handle(&shell, &first, cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(4), |_, cx| {
        shell
            .read(cx)
            .pending_artwork
            .as_ref()
            .is_some_and(|draft| draft.image.is_some())
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        let draft = shell.read(cx).pending_artwork.as_ref().unwrap();
        let image = draft.image.clone().unwrap();
        assert_eq!(shell.read(cx).pending_fit, ArtworkFitDto::Exact);
        assert!(service.get_artwork(&band.id).unwrap().is_none());
        assert_eq!(w.find("wristband-artwork-save").label(), Some("Save"));
        assert!(w.try_find("wristband-artwork-change").is_none());
        assert!(w.try_find("wristband-artwork-remove").is_none());
        for step in 1..=3usize {
            w.click(("wizard-step", step), cx);
            assert_eq!(shell.read(cx).wizard_step, WizardStep::Artwork);
            assert!(service.get_artwork(&band.id).unwrap().is_none());
        }
        for (ix, fit) in [
            (1usize, ArtworkFitDto::Fill),
            (2, ArtworkFitDto::Fit),
            (0, ArtworkFitDto::Exact),
        ] {
            w.click(("wristband-fit-option", ix), cx);
            assert_eq!(shell.read(cx).pending_fit, fit);
        }
        w.click("wristband-artwork-save", cx);
        let stored = service.get_artwork(&band.id).unwrap().unwrap();
        assert_eq!(stored.fit, ArtworkFitDto::Exact);
        assert_eq!(stored.file_name, "first.pdf");
        assert_eq!(service.preview_png(&band.id, 1600).unwrap(), image.bytes());
        assert!(w.try_find("wristband-artwork-save").is_none());
        assert_eq!(w.find("wristband-artwork-change").label(), Some("Replace"));
        assert_eq!(w.find("wristband-artwork-remove").label(), Some("Delete"));
        for (ix, fit) in [
            (1usize, ArtworkFitDto::Fill),
            (2, ArtworkFitDto::Fit),
            (0, ArtworkFitDto::Exact),
        ] {
            w.click(("wristband-fit-option", ix), cx);
            assert_eq!(service.get_artwork(&band.id).unwrap().unwrap().fit, fit);
        }
        w.click(("wristband-security-cut-option", 1usize), cx);
        assert_eq!(
            service.get_wristband(&band.id).unwrap().security_cut,
            SecurityCutDto::Right
        );
        w.click("wristband-artwork-change", cx);
    })
    .unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![second.clone()]));
    cx.wait_for(handle, Duration::from_secs(3), |_, cx| {
        shell.read(cx).pending_artwork.is_some()
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.click("wristband-artwork-cancel", cx);
        assert_eq!(
            service.get_artwork(&band.id).unwrap().unwrap().file_name,
            "first.pdf"
        );
        s_handle(&shell, &second, cx);
        w.render_frame(cx);
        w.click(("wristband-fit-option", 1usize), cx);
        w.click("wristband-artwork-save", cx);
        let stored = service.get_artwork(&band.id).unwrap().unwrap();
        assert_eq!(stored.file_name, "second.pdf");
        assert_eq!(stored.fit, ArtworkFitDto::Fill);
        w.click("wristband-artwork-remove", cx);
        assert!(service.get_artwork(&band.id).unwrap().is_none());
        assert!(w.try_find("wristband-artwork-choose-zone").is_some());
    })
    .unwrap();
}

fn s_handle(shell: &Entity<Shell>, path: &Path, cx: &mut App) {
    let path = path.to_string_lossy().into_owned();
    shell.update(cx, |s, cx| s.handle_artwork_path(path, cx));
}

#[gpui_kit::test]
async fn artwork_png_placements_match_print_and_save_failure_preserves_draft(
    cx: &mut TestAppContext,
) {
    use kemxtri_engine::wristband::{WristbandScene, render_wristband_pdf};
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Gate".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Friday", 3);
    // The bundled square brand PNG is not 225x20mm, so it imports as Fill.
    let png = dir.path().join("art.png");
    std::fs::write(&png, include_bytes!("../../assets/brand/favicon.png")).unwrap();
    let pdf = dir.path().join("template.pdf");
    std::fs::write(
        &pdf,
        render_wristband_pdf(&WristbandScene::default(), false).unwrap(),
    )
    .unwrap();
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1400., cx).await;
    shell.update(cx, |s, cx| s.open_wristband(band.id.clone(), cx));
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        s_handle(&shell, &png, cx);
        assert_eq!(shell.read(cx).pending_fit, ArtworkFitDto::Fill);
        assert!(shell.read(cx).detail_artwork.is_none());
        w.render_frame(cx);
        w.click(("wristband-fit-option", 2usize), cx);
        w.click(("wristband-fit-option", 0usize), cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(4), |_, cx| {
        shell
            .read(cx)
            .pending_artwork
            .as_ref()
            .is_some_and(|draft| draft.image.is_some())
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        let draft_image = shell
            .read(cx)
            .pending_artwork
            .as_ref()
            .unwrap()
            .image
            .clone()
            .unwrap();
        w.click("wristband-artwork-save", cx);
        let artwork = service.get_artwork(&band.id).unwrap().unwrap();
        assert_eq!(artwork.fit, ArtworkFitDto::Exact);
        assert_eq!(artwork.kind, ArtworkKindDto::Png);
        let exact = service.preview_png(&band.id, 1600).unwrap();
        assert_eq!(exact, draft_image.bytes());
        w.click(("wristband-fit-option", 1usize), cx);
        let fill = service.preview_png(&band.id, 1600).unwrap();
        w.click(("wristband-fit-option", 2usize), cx);
        let fit = service.preview_png(&band.id, 1600).unwrap();
        assert!(exact != fill && exact != fit && fill != fit);
        s_handle(&shell, &pdf, cx);
        w.render_frame(cx);
        service.set_data_locked(&band.id, true).unwrap();
        w.click("wristband-artwork-save", cx);
        {
            let s = shell.read(cx);
            let pending = s
                .pending_artwork
                .as_ref()
                .expect("failed import keeps the pending file for retry");
            assert!(pending.path.ends_with("template.pdf"));
            assert!(s.artwork_error.is_some(), "the lock failure is shown");
            assert_eq!(
                s.detail_artwork.as_ref().unwrap().file_name,
                "art.png",
                "the saved artwork is untouched by the failed import"
            );
        }
        w.render_frame(cx);
        assert!(w.try_find("wristband-artwork-save").is_some());
        assert!(w.try_find("wristband-artwork-cancel").is_some());
        assert!(w.try_find("wristband-artwork-remove").is_none());
    })
    .unwrap();
    service.set_data_locked(&band.id, false).unwrap();
    shell.update(cx, |s, cx| s.confirm_import_artwork(cx));
    shell.read_with(cx, |s, _| {
        assert_eq!(s.detail_artwork.as_ref().unwrap().file_name, "template.pdf");
        assert!(s.pending_artwork.is_none());
        assert!(s.artwork_error.is_none());
    });
}

#[gpui_kit::test]
async fn preview_step_opens_the_preview_panel(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Gate".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Friday", 3);
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1400., cx).await;
    shell.update(cx, |s, cx| s.open_wristband(band.id.clone(), cx));
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("preview-panel").is_none());
        w.click(("wizard-step", 3usize), cx);
        w.render_frame(cx);
        assert!(
            shell.read(cx).panel_open,
            "entering Preview opens the panel"
        );
        assert!(w.try_find("preview-panel").is_some());
        let generate = w.find("wristband-merge-run");
        assert_eq!(generate.label(), Some("Generate"));
        assert_eq!(generate.disabled(), Some(true));
        let panel = w.find("panel-pane").bounds();
        let button = generate.bounds();
        assert!(
            button.left() >= panel.left() && button.right() <= panel.right() + px(1.),
            "Generate sits in the panel footer"
        );
        // The title-bar panel toggle hides and re-shows the Preview panel.
        w.click("window-panel-toggle", cx);
        assert!(!shell.read(cx).panel_open);
        w.click("window-panel-toggle", cx);
        assert!(shell.read(cx).panel_open);
        // Leaving Preview closes the panel it opened.
        w.click(("wizard-step", 0usize), cx);
        assert!(!shell.read(cx).panel_open);
        assert!(w.try_find("preview-panel").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn delete_dialog_cancels_and_retries_only_failed_objects(cx: &mut TestAppContext) {
    use gpui_kit::component::WindowExt as _;
    let dir = tempfile::tempdir().unwrap();
    let state = test_state(dir.path());
    let service = Service::new(state.clone());
    let one = service
        .create_project("Friday".into(), String::new(), String::new())
        .unwrap();
    let two = service
        .create_project("Saturday".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &one.id, "VIP", 2);
    let (handle, shell) = operator_window_at_size(
        service.clone(),
        dir.path(),
        gpui_kit::size(px(1600.), px(1250.)),
        cx,
    )
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click(
            SharedString::from(format!("projects-row-open-{}", one.id)),
            cx,
        );
        w.click(
            SharedString::from(format!("detail-row-check-{}", band.id)),
            cx,
        );
        assert!(
            w.try_find("detail-delete").is_none(),
            "no bulk delete on the wristband toolbar"
        );
        let menu: SharedString = format!("detail-row-menu-{}", band.id).into();
        let choose_delete = |w: &mut Window, cx: &mut App| {
            w.click(menu.clone(), cx);
            let mut popup = w.within("popup-menu");
            let item = popup.find_by_label("Delete");
            popup.click(item.path().last().unwrap().clone(), cx);
        };
        choose_delete(w, cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(1), |w, cx| {
        w.has_active_dialog(cx)
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        assert!(w.has_active_dialog(cx));
        assert!(w.find("ok").label().unwrap().contains("Delete wristband"));
        w.click("cancel", cx);
        assert_eq!(service.list_wristbands(&one.id).unwrap().len(), 1);
        let menu: SharedString = format!("detail-row-menu-{}", band.id).into();
        w.click(menu, cx);
        let mut popup = w.within("popup-menu");
        let item = popup.find_by_label("Delete");
        popup.click(item.path().last().unwrap().clone(), cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(1), |w, cx| {
        w.has_active_dialog(cx)
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.click("ok", cx);
        assert!(service.list_wristbands(&one.id).unwrap().is_empty());
        w.click("nav-back", cx);
        w.click(SharedString::from(format!("projects-row-check-{}",one.id)), cx);
        w.click(SharedString::from(format!("projects-row-check-{}",two.id)), cx);
        w.click("projects-delete", cx);
        assert!(w.find("ok").label().unwrap().contains("Delete projects"));
        w.press("escape", cx);
        assert_eq!(service.list_projects().unwrap().len(), 2);
        shell.update(cx, |s, cx| {
            s.open_edit_project_form(&two.id, w, cx);
            s.project_name_input.update(cx, |input, cx| input.set_value("Saturday draft", w, cx));
        });
        state.db.lock().unwrap().execute_batch("CREATE TRIGGER fail_one BEFORE DELETE ON projects_projects WHEN OLD.name = 'Saturday' BEGIN SELECT RAISE(ABORT, 'busy'); END;").unwrap();
        w.click("projects-delete", cx);
        w.click("ok", cx);
        assert_eq!(service.list_projects().unwrap().len(), 1);
        let s = shell.read(cx);
        assert_eq!(s.project_table.selected, HashSet::from([two.id.clone()]));
        assert!(matches!(&s.project_form, Some(ProjectForm::Edit(id)) if id == &two.id));
        assert_eq!(s.project_name_input.read(cx).value().as_ref(), "Saturday draft");
        assert!(s.delete_failure.as_ref().unwrap().message.contains("Saturday"));
        assert!(w.find("delete-error").visible());
        state.db.lock().unwrap().execute_batch("DROP TRIGGER fail_one").unwrap();
        w.click("projects-delete", cx);
        w.click("ok", cx);
        assert!(service.list_projects().unwrap().is_empty());
        assert!(shell.read(cx).project_form.is_none());
        assert!(w.try_find("delete-error").is_none());
    }).unwrap();
}

#[gpui_kit::test]
async fn studio_navigation_registry_and_theme_are_keyboard_operable(cx: &mut TestAppContext) {
    use gpui_kit::component::theme::ThemeMode;
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Festival".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Guest", 2);
    service
        .create_data(
            &band.id,
            vec![ColumnInput {
                name: "Code".into(),
                kind: ColumnKindDto::Uid {
                    prefix: "VIP".into(),
                    length: 8,
                },
            }],
            None,
        )
        .unwrap();
    let code = service.data_rows(&band.id, 0, 1).unwrap().rows[0].cells[0].clone();
    let (handle, shell) = operator_window(service, dir.path(), 1000., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        let tree = w
            .find_all_by_role(gpui_kit::Role::Tree)
            .into_iter()
            .find(|t| t.visible())
            .unwrap();
        for _ in 0..100 {
            if w.find(tree.path().last().unwrap().clone()).focused() == Some(true) {
                break;
            }
            w.press("tab", cx);
        }
        let tree_id = tree.path().last().unwrap().clone();
        assert_eq!(
            w.find(tree_id).focused(),
            Some(true),
            "sidebar tree did not receive Tab focus"
        );
        w.press("home", cx);
        w.press("down", cx);
        w.press("enter", cx);
        assert_eq!(shell.read(cx).section, SidebarSection::CodeRegistry);
        assert_eq!(
            w.within("app-sidebar")
                .find_by_label("Code registry")
                .selected(),
            Some(true)
        );
        assert_eq!(
            w.within("app-sidebar").find_by_label("Projects").selected(),
            Some(false)
        );
        w.click("registry-query", cx);
        w.input(&code, cx);
        w.press("enter", cx);
    })
    .unwrap();
    let id = SharedString::from(format!("issued-code-{code}"));
    cx.wait_for(handle, Duration::from_secs(5), |w, _| {
        w.try_find(id.clone()).is_some()
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        let label = w.find(id).label().unwrap().to_owned();
        assert!(label.contains("Active") && label.contains("Festival") && label.contains("Guest"));
        tab_to(w, "appearance-menu", cx);
        w.press("enter", cx);
        assert!(w.try_find_by_label("Dark").is_some());
        w.press("escape", cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(2), |w, _| {
        w.try_find_by_label("Dark").is_none()
    })
    .await;
    for choice in [ThemeChoice::Dark, ThemeChoice::Light, ThemeChoice::System] {
        cx.update_window(handle, |_, w, cx| w.click("appearance-menu", cx))
            .unwrap();
        cx.wait_for(handle, Duration::from_secs(2), |w, _| {
            w.try_find_by_label(theme_label(choice).as_ref()).is_some()
        })
        .await;
        cx.update_window(handle, |_, w, cx| {
            let option = w.find_by_label(theme_label(choice).as_ref());
            w.within("popup-menu")
                .click(option.path().last().unwrap().clone(), cx);
            let dark = choice.is_dark(w.appearance());
            assert_eq!(shell.read(cx).theme, choice);
            assert_eq!(
                Settings::load(&dir.path().join("settings.json")).theme,
                choice
            );
            let t = cx.theme();
            assert_eq!(t.mode == ThemeMode::Dark, dark);
            assert_eq!(
                t.background,
                gpui_kit::Hsla::from(gpui_kit::rgb(if dark { 0x121314 } else { 0xf8f7f4 }))
            );
            let palette = crate::theme::Palette::new(dark);
            assert_eq!(t.sidebar, palette.side);
            assert_eq!(t.tokens.sidebar.color, palette.side);
            assert_eq!(t.tokens.button_primary.background, palette.primary.into());
            assert_eq!(t.button_primary_foreground, palette.on_primary);
            assert!(!t.tokens.sidebar_accent.background.is_transparent());
            assert_eq!(t.sidebar_accent, t.accent);
            assert!(!t.sidebar_accent.is_transparent());
            assert_eq!(t.sidebar_border, t.border);
            assert_eq!(t.popover, t.group_box);
            assert_eq!(t.input.a, 1.);
            assert_eq!(
                t.primary,
                gpui_kit::Hsla::from(gpui_kit::rgb(if dark { 0xb3a1c6 } else { 0x205a61 }))
            );
            assert_eq!(t.radius, px(8.));
            assert_eq!(t.radius_lg, t.radius);
        })
        .unwrap();
        cx.wait_for(handle, Duration::from_secs(2), |w, _| {
            w.try_find_by_label("Dark").is_none()
        })
        .await;
    }
    cx.update_window(handle, |_, w, cx| {
        let row = w.find_by_label("Projects");
        w.within(row.path()[row.path().len() - 2].clone())
            .click("sidebar-item", cx);
        tab_to(w, "projects-add", cx);
        w.press("enter", cx);
        let new_item = w.within("popup-menu").find_by_label("New");
        w.within("popup-menu")
            .click(new_item.path().last().unwrap().clone(), cx);
        assert!(shell.read(cx).project_form == Some(ProjectForm::New));
        shell.update(cx, |s, cx| s.cancel_project_form(cx));
        w.render_frame(cx);
        assert_eq!(w.find("projects-add").focused(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn three_part_shell_opens_and_toggles(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, shell) = operator_window(service, dir.path(), 800., cx).await;

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();

    shell.read_with(cx, |s, _| {
        assert!(s.sidebar_open);
        assert!(!s.panel_open);
        assert_eq!(s.panel_width, PANEL_MAX_WIDTH);
        assert_eq!(s.section, SidebarSection::Projects);
        assert_eq!(s.status_context.as_ref(), "Projects");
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
            s.save_project_from_form(window, cx);
            assert!(s.project_form_error.as_deref().unwrap().contains("120"));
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
            s.save_project_from_form(window, cx);
        });
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();

    shell.read_with(cx, |s, _| {
        assert!(!s.panel_open);
        assert!(s.project_form.is_none());
        assert_eq!(s.projects.len(), 1);
        assert_eq!(s.projects[0].name, "Form Project");
        assert_eq!(s.projects[0].description, "Form Desc");
        assert_eq!(s.projects[0].organizer, "Form Org");
        assert_eq!(s.project_table.selected.len(), 1);
    });

    let created_id = shell.read_with(cx, |s, _| s.projects[0].id.clone());
    shell.update(cx, |s, cx| s.open_project(created_id.clone(), cx));
    shell.read_with(cx, |s, _| assert!(s.open_project.is_some()));

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |s, cx| {
            s.open_wristband_form(window, cx);
            assert!(matches!(s.wristband_form, Some(WristbandForm::New)));
            s.wristband_name_input
                .update(cx, |state, cx| state.set_value("New Band", window, cx));
            s.wristband_category_input
                .update(cx, |state, cx| state.set_value("Wristband", window, cx));
            s.wristband_material_input
                .update(cx, |state, cx| state.set_value("Art Paper", window, cx));
            s.wristband_quantity_input
                .update(cx, |state, cx| state.set_value("25", window, cx));
            s.save_wristband_from_form(window, cx);
        });
    })
    .unwrap();
    shell.read_with(cx, |s, _| {
        assert!(s.wristband_form.is_none());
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
            s.add_data_column_from_form(window, cx);
            s.create_data_from_form(window, cx);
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

    // Projects is the first stop after startup.
    shell.update(cx, |s, cx| s.go_back_nav(cx));
    shell.read_with(cx, |s, _| {
        assert!(s.open_project.is_none());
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
        s.open_section(SidebarSection::History, cx);
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();

    shell.read_with(cx, |s, _| {
        assert_eq!(s.status_context.as_ref(), "History");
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
        assert_eq!(s.status_context.as_ref(), "Code registry");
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
}

#[test]
fn dashboard_overview_aggregates_materials_and_sheets() {
    let dir = tempfile::tempdir().unwrap();
    let state = test_state(dir.path());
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
}

#[gpui_kit::test]
async fn title_bar_settings_gear_sits_beside_theme_menu(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, shell) =
        operator_window_at_size(service, dir.path(), gpui_kit::size(px(1024.), px(680.)), cx).await;

    let assert_gear_beside_theme = |w: &Window| {
        let title_bar = w.find("title-bar").bounds();
        let theme = w.find("appearance-menu").bounds();
        let gear = w.find("window-settings");
        assert!(gear.visible());
        assert_eq!(gear.role(), Some(gpui_kit::Role::Button));
        assert_eq!(gear.label(), Some("Settings"));
        let gear = gear.bounds();
        assert_eq!(gear.left(), theme.right());
        assert_eq!(gear.top(), theme.top());
        assert_eq!(gear.size.height, theme.size.height);
        assert!(
            gear.top() >= title_bar.top(),
            "gear {gear:?} theme {theme:?} title_bar {title_bar:?}"
        );
        assert!(gear.bottom() <= title_bar.bottom());
        assert!(gear.right() < w.find("window-minimize").bounds().left());
        // Window controls span the header. The sidebar toggle stays square beside the logo.
        let content_h = TITLE_BAR_H - TITLE_BAR_BORDER_H;
        for id in [
            "appearance-menu",
            "window-settings",
            "window-minimize",
            "window-maximize",
            "window-close",
        ] {
            let bounds = w.find(id).bounds();
            assert_eq!(bounds.size.height, content_h, "{id} height");
            assert_eq!(bounds.size.width, CONTROL_WIDTH, "{id} width");
        }
        assert_eq!(theme.size, gpui_kit::size(CONTROL_WIDTH, content_h));
        assert_eq!(gear.size, gpui_kit::size(CONTROL_WIDTH, content_h));
    };

    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert_gear_beside_theme(w);
    })
    .unwrap();

    // The gear stays in the title bar with the sidebar closed or peeking.
    shell.update(cx, |s, cx| {
        s.toggle_sidebar(cx);
    });
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert!(!shell.read(cx).sidebar_open);
        assert_gear_beside_theme(w);
    })
    .unwrap();

    shell.update(cx, |s, cx| {
        s.peek_sidebar = true;
        cx.notify();
    });
    cx.wait_for(handle, Duration::from_secs(2), |w, _| {
        w.try_find("peek-sidebar-pane")
            .is_some_and(|pane| pane.bounds().size.width == SIDE_PANE_WIDTH)
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert_gear_beside_theme(w);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn title_bar_settings_gear_opens_settings_and_persists_theme(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let (handle, shell) = operator_window(service, dir.path(), 680., cx).await;
    let settings = "window-settings";

    let title_theme = cx
        .update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            let title_theme = w.find("appearance-menu").bounds();
            let gear = w.find(settings).bounds();
            assert_eq!(gear.left(), title_theme.right());
            assert_eq!(gear.top(), title_theme.top());
            assert_eq!(gear.size.height, title_theme.size.height);
            tab_to(w, settings, cx);
            w.press("enter", cx);
            w.render_frame(cx);
            assert_eq!(shell.read(cx).section, SidebarSection::Settings);
            assert_eq!(shell.read(cx).status_context.as_ref(), "Settings");
            assert!(w.find("settings-page").visible());
            assert_eq!(w.find_by_label("Light").checked(), Some(true));
            assert_eq!(w.find_by_label("Dark").checked(), Some(false));
            title_theme
        })
        .unwrap();
    assert_hover_cursor(
        cx,
        handle,
        "settings-theme-dark",
        CursorStyle::PointingHand,
        |w| w.find("settings-theme-dark").bounds().center(),
    );
    cx.update_window(handle, |_, w, cx| {
        w.click("settings-theme-dark", cx);
        assert_eq!(shell.read(cx).theme, ThemeChoice::Dark);
        assert_eq!(
            Settings::load(&dir.path().join("settings.json")).theme,
            ThemeChoice::Dark
        );
        assert!(cx.theme().is_dark());
        assert_eq!(w.find_by_label("Dark").checked(), Some(true));
        assert_eq!(w.find("appearance-menu").bounds(), title_theme);

        w.click("nav-back", cx);
        assert_eq!(shell.read(cx).section, SidebarSection::Projects);
        w.click("nav-forward", cx);
        assert_eq!(shell.read(cx).section, SidebarSection::Settings);
        assert!(w.find("settings-page").visible());
    })
    .unwrap();
    cx.update_window(handle, |_, w, cx| {
        w.click("appearance-menu", cx);
        assert_eq!(
            w.within("popup-menu").find_by_label("Dark").checked(),
            Some(true)
        );
        w.press("escape", cx);

        shell.update(cx, |s, cx| {
            s.toggle_sidebar(cx);
            cx.notify();
        });
    })
    .unwrap();

    // The title bar gear stays reachable with the sidebar closed.
    assert_hover_cursor(cx, handle, settings, CursorStyle::PointingHand, |w| {
        w.find(settings).bounds().center()
    });
    for choice in [ThemeChoice::Light, ThemeChoice::System] {
        cx.update_window(handle, |_, w, cx| {
            w.click(settings, cx);
            assert_eq!(shell.read(cx).section, SidebarSection::Settings);
            assert!(w.find("settings-page").visible());
            w.click(
                SharedString::from(format!("settings-theme-{}", choice.code())),
                cx,
            );
            assert_eq!(shell.read(cx).theme, choice);
            assert_eq!(
                Settings::load(&dir.path().join("settings.json")).theme,
                choice
            );
            assert_eq!(cx.theme().is_dark(), choice.is_dark(w.appearance()));
            assert_eq!(
                w.find_by_label(theme_label(choice).as_ref()).checked(),
                Some(true)
            );
        })
        .unwrap();
    }

    // The gear also works while the sidebar is peeking.
    shell.update(cx, |s, cx| {
        s.peek_sidebar = true;
        cx.notify();
    });
    cx.wait_for(handle, Duration::from_secs(2), |w, _| {
        w.try_find("peek-sidebar-pane")
            .is_some_and(|pane| pane.bounds().size.width == SIDE_PANE_WIDTH)
    })
    .await;
    cx.update_window(handle, |_, w, cx| {
        w.click(settings, cx);
        assert_eq!(shell.read(cx).section, SidebarSection::Settings);
        assert!(w.find("settings-page").visible());
    })
    .unwrap();
}

#[test]
fn canvas_snap_pure_cases() {
    use canvas::canvas_snap;
    // Area edge: box min at 10 proposed to 1 snaps onto x=0.
    let (dx, _, line_x, _) = canvas_snap(
        10.0,
        5.0,
        30.0,
        15.0,
        -9.0,
        0.0,
        &[0.0, 225.0],
        &[],
        2.0,
        2.0,
    );
    assert_eq!(dx, -10.0);
    assert_eq!(line_x, Some(0.0));
    // Guide centre: proposed centre 111 snaps onto the wristband centre.
    let (dx, _, line_x, _) =
        canvas_snap(90.0, 5.0, 110.0, 15.0, 11.0, 0.0, &[112.5], &[], 2.0, 2.0);
    assert_eq!(dx, 12.5);
    assert_eq!(line_x, Some(112.5));
    // Object edge: proposed min 48 snaps onto another element's left edge 50.
    let (dx, _, line_x, _) = canvas_snap(40.0, 5.0, 60.0, 15.0, 8.0, 0.0, &[50.0], &[], 2.0, 2.0);
    assert_eq!(dx, 10.0);
    assert_eq!(line_x, Some(50.0));
    // Exactly at the threshold snaps; just beyond it does not.
    let (dx, _, line_x, _) = canvas_snap(0.0, 5.0, 20.0, 15.0, 5.0, 0.0, &[7.0], &[], 2.0, 2.0);
    assert_eq!((dx, line_x), (7.0, Some(7.0)));
    let (dx, _, line_x, _) = canvas_snap(0.0, 5.0, 20.0, 15.0, 5.0, 0.0, &[7.1], &[], 2.0, 2.0);
    assert_eq!((dx, line_x), (5.0, None));
    // No candidates (every snap toggle off) leaves the delta untouched.
    let (dx, dy, line_x, line_y) =
        canvas_snap(10.0, 5.0, 30.0, 15.0, 3.0, -1.0, &[], &[], 2.0, 2.0);
    assert_eq!((dx, dy, line_x, line_y), (3.0, -1.0, None, None));
}

#[test]
fn canvas_rotation_and_color_pure_cases() {
    use canvas::{
        canvas_cmyk_to_hsla, canvas_hsla_to_cmyk, canvas_normalize_deg, canvas_rotation_for_pointer,
    };
    assert_eq!(canvas_normalize_deg(270.0), -90.0);
    assert_eq!(canvas_normalize_deg(-180.0), 180.0);
    assert_eq!(canvas_normalize_deg(180.0), 180.0);
    // Positive rotation is counter-clockwise on screen: moving the pointer
    // from the right of the centre to above it rotates +90 degrees.
    assert_eq!(canvas_rotation_for_pointer(0.0, 0.0, -90.0, false), 90.0);
    assert_eq!(canvas_rotation_for_pointer(0.0, 0.0, 90.0, false), -90.0);
    assert_eq!(canvas_rotation_for_pointer(30.0, 10.0, 40.0, false), 0.0);
    // With snap on, the result lands on a 15 degree step.
    assert_eq!(canvas_rotation_for_pointer(0.0, 0.0, -80.0, true), 75.0);
    assert_eq!(canvas_rotation_for_pointer(0.0, 0.0, -83.0, true), 90.0);

    let black = canvas_hsla_to_cmyk(gpui_kit::hsla(0.0, 0.0, 0.0, 1.0));
    assert_eq!(
        black,
        ColorDto {
            c: 0.0,
            m: 0.0,
            y: 0.0,
            k: 100.0
        }
    );
    let white = canvas_hsla_to_cmyk(gpui_kit::hsla(0.0, 0.0, 1.0, 1.0));
    assert_eq!(
        white,
        ColorDto {
            c: 0.0,
            m: 0.0,
            y: 0.0,
            k: 0.0
        }
    );
    let red = canvas_cmyk_to_hsla(ColorDto {
        c: 0.0,
        m: 100.0,
        y: 100.0,
        k: 0.0,
    });
    let back = canvas_hsla_to_cmyk(red);
    assert!((back.c - 0.0).abs() < 0.5 && (back.m - 100.0).abs() < 0.5);
    assert!((back.y - 100.0).abs() < 0.5 && back.k.abs() < 0.5);
}

#[test]
fn canvas_grid_snap_and_eyedropper_pure_cases() {
    use canvas::{
        canvas_mm_to_pixel, canvas_png_size, canvas_rgb_to_cmyk, canvas_sample_png,
        canvas_snap_grid_axis, canvas_wheel_zoom_factor,
    };
    // Windows reports a positive wheel delta for a roll up, so up zooms in.
    assert_eq!(canvas_wheel_zoom_factor(1.0), 1.1);
    assert_eq!(canvas_wheel_zoom_factor(2.5), 1.1);
    assert_eq!(canvas_wheel_zoom_factor(-1.0), 1.0 / 1.1);
    // Grid: the min edge snaps to the nearest spacing multiple in threshold.
    let (dx, line) = canvas_snap_grid_axis(10.0, 3.4, 2.0, 5.0);
    assert_eq!(line, Some(15.0));
    assert!((dx - 5.0).abs() < 1e-9);
    let (dx, line) = canvas_snap_grid_axis(10.0, 3.4, 1.0, 5.0);
    assert_eq!((dx, line), (3.4, None));
    // A 10 mm spacing snaps the same proposal to a different multiple.
    let (dx, line) = canvas_snap_grid_axis(10.0, 7.4, 3.0, 5.0);
    assert_eq!(line, Some(15.0));
    assert!((dx - 5.0).abs() < 1e-9);
    let (dx, line) = canvas_snap_grid_axis(10.0, 7.4, 3.0, 10.0);
    assert_eq!(line, Some(20.0));
    assert!((dx - 10.0).abs() < 1e-9);
    // RGB to CMYK for the preset colours.
    assert_eq!(
        canvas_rgb_to_cmyk([0, 0, 0]),
        ColorDto {
            c: 0.0,
            m: 0.0,
            y: 0.0,
            k: 100.0
        }
    );
    assert_eq!(
        canvas_rgb_to_cmyk([255, 255, 255]),
        ColorDto {
            c: 0.0,
            m: 0.0,
            y: 0.0,
            k: 0.0
        }
    );
    let red = canvas_rgb_to_cmyk([255, 0, 0]);
    assert!((red.m - 100.0).abs() < 0.5 && (red.y - 100.0).abs() < 0.5 && red.c.abs() < 0.5);
    // mm to pixel on a 1600x142 preview (225x20 mm).
    assert_eq!(canvas_mm_to_pixel((112.5, 10.0), (1600, 142)), (800, 71));
    assert_eq!(canvas_mm_to_pixel((225.0, 20.0), (1600, 142)), (1599, 141));
    assert_eq!(canvas_mm_to_pixel((-5.0, -5.0), (1600, 142)), (0, 0));
    // A real rendered PNG: size from IHDR and a white sample at the centre.
    use kemxtri_engine::raster::{HayroRasterizer, Rasterizer};
    use kemxtri_engine::wristband::{WristbandScene, render_wristband_pdf};
    let pdf = render_wristband_pdf(&WristbandScene::default(), false).unwrap();
    let png = HayroRasterizer.render_png(&pdf, 0, 1600).unwrap();
    assert_eq!(canvas_png_size(&png.png), Some((1600, png.height_px)));
    let sampled = canvas_sample_png(&png.png, (112.5, 10.0)).expect("white sample");
    assert_eq!(
        sampled,
        ColorDto {
            c: 0.0,
            m: 0.0,
            y: 0.0,
            k: 0.0
        }
    );
    assert!(canvas_png_size(b"not a png").is_none());
}

#[gpui_kit::test]
async fn empty_data_step_is_a_full_page_dropzone(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Tickets".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Gate", 3);
    let (handle, shell) = operator_window(service, dir.path(), 1400., cx).await;
    shell.update(cx, |s, cx| s.open_wristband(band.id.clone(), cx));
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click(("wizard-step", 1usize), cx);
        w.render_frame(cx);
        let scroll = w.find("wizard-data-scroll").bounds();
        let zone = w.find("wristband-data-dropzone").bounds();
        assert!(
            (f32::from(zone.left() - (scroll.left() + px(24.))).abs() <= 1.),
            "zone left inset"
        );
        assert!(
            (f32::from(zone.right() - (scroll.right() - px(24.))).abs() <= 1.),
            "zone right inset"
        );
        assert!(
            (f32::from(zone.top() - (scroll.top() + px(24.))).abs() <= 1.),
            "zone top inset"
        );
        assert!(
            (f32::from(zone.bottom() - (scroll.bottom() - px(24.))).abs() <= 1.),
            "zone fills to bottom inset {}",
            f32::from(scroll.bottom() - zone.bottom())
        );
        let choose = w.find("wristband-data-choose");
        assert_eq!(
            choose.label(),
            Some(control_label("projects.detail.chooseFile").as_ref())
        );
        assert_eq!(
            w.find("wristband-data-create-open").label(),
            Some("Create Data"),
            "the create button is labelled Create Data"
        );
        let choose = choose.bounds();
        assert_eq!(
            choose.size.height,
            px(32.),
            "choose button is medium height"
        );
        let icon = w.find("wristband-data-drop-icon").bounds();
        let title = w.find("wristband-data-drop-title").bounds();
        let hint = w.find("wristband-data-drop-hint").bounds();
        let generate = w.find("wristband-data-create-open").bounds();
        assert!(
            title.top() > icon.bottom(),
            "title below the decorative icon"
        );
        assert!(hint.top() > title.bottom(), "hint below the title");
        assert!(choose.top() > hint.bottom(), "buttons below the hint");
        assert!(
            f32::from(generate.top() - choose.top()).abs() <= 1.,
            "create button shares the choose button row"
        );
        assert!(
            generate.left() > choose.right(),
            "create button follows choose file in the row"
        );
        let zone_center = (zone.left() + zone.right()) / 2.;
        assert!(
            f32::from((icon.left() + icon.right()) / 2. - zone_center).abs() <= 1.,
            "decorative icon centred"
        );
        assert!(
            f32::from((choose.left() + generate.right()) / 2. - zone_center).abs() <= 1.,
            "button row centred as a group"
        );
    })
    .unwrap();
    for id in ["wristband-data-choose", "wristband-data-create-open"] {
        assert_hover_cursor(cx, handle, id, CursorStyle::PointingHand, |w| {
            w.find(id).bounds().center()
        });
    }
}

#[gpui_kit::test]
async fn canvas_panel_and_type_toolbar_edit_the_selected_text(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Tickets".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Gate", 3);
    service
        .create_data(
            &band.id,
            vec![
                ColumnInput {
                    name: "Code".into(),
                    kind: ColumnKindDto::Uid {
                        prefix: String::new(),
                        length: 8,
                    },
                },
                ColumnInput {
                    name: "Name".into(),
                    kind: ColumnKindDto::Static {
                        value: "Guest".into(),
                    },
                },
            ],
            None,
        )
        .unwrap();
    let (handle, shell) = operator_window(service, dir.path(), 1500., cx).await;
    shell.update(cx, |s, cx| s.open_wristband(band.id.clone(), cx));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(("wizard-step", 2usize), cx);
        window.render_frame(cx);
        assert!(
            window.try_find("wristband-canvas-strip").is_some(),
            "paper strip without artwork (step {:?}, editor {})",
            shell.read(cx).wizard_step,
            window.try_find("wristband-canvas-editor").is_some()
        );
        assert!(
            window.try_find("wristband-artwork-choose").is_none(),
            "no choose file in the editor"
        );
        choose_canvas_preset(window, "Static", cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(3), |w, _| {
        w.try_find("canvas-inspector")
            .is_some_and(|pane| pane.bounds().size.width == px(PANEL_MIN_WIDTH))
            && w.try_find("canvas-add-source-Name")
                .is_some_and(|add| add.visible())
    })
    .await;
    cx.update_window(handle, |_, window, cx| {
        assert!(window.try_find("canvas-add-source-Code").is_none());
        window.click("canvas-add-source-Name", cx);
        assert_eq!(shell.read(cx).canvas_elements.len(), 1);
        assert!(!shell.read(cx).panel_open);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(3), |w, _| {
        w.try_find("canvas-panel-title")
            .is_some_and(|t| t.visible())
            && w.find("canvas-inspector").bounds().size.width == px(PANEL_MIN_WIDTH)
    })
    .await;
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let (rotation, size, color_state) = {
            let s = shell.read(cx);
            assert_eq!(s.canvas_elements[0].column, "Name");
            (
                s.canvas_rotation_input.clone(),
                s.canvas_size_input.clone(),
                s.canvas_color_state.clone(),
            )
        };
        // The harness does not flush input observers for set_value, so run
        // the same handler the blur/enter subscription calls.
        rotation.update(cx, |i, cx| i.set_value("30", window, cx));
        shell.update(cx, |s, cx| s.apply_canvas_rotation(true, cx));
        assert_eq!(shell.read(cx).canvas_elements[0].rotation_deg, 30.0);
        size.update(cx, |i, cx| i.set_value("20", window, cx));
        shell.update(cx, |s, cx| s.apply_canvas_size(true, cx));
        match &shell.read(cx).canvas_elements[0].kind {
            ElementKindDto::Text { size_pt, .. } => assert_eq!(*size_pt, 20.0),
            other => panic!("expected text, got {other:?}"),
        }
        // Font through the toolbar dropdown.
        window.click("canvas-font", cx);
        window.render_frame(cx);
        let item = window
            .within("dropdown-menu:Name(\"canvas-font\")")
            .find_by_label("Geist Mono");
        window
            .within("dropdown-menu:Name(\"canvas-font\")")
            .click(item.path().last().unwrap().clone(), cx);
        match &shell.read(cx).canvas_elements[0].kind {
            ElementKindDto::Text { font, .. } => assert_eq!(*font, FontDto::GeistMonoBold),
            other => panic!("expected text, got {other:?}"),
        }
        // Alignment through the segmented group.
        window.click(("canvas-text-align-option", 1usize), cx);
        match &shell.read(cx).canvas_elements[0].kind {
            ElementKindDto::Text { align, .. } => assert_eq!(*align, AlignDto::Center),
            other => panic!("expected text, got {other:?}"),
        }
        // Color through the picker change handler (the harness does not
        // flush the state subscription for a programmatic select).
        color_state.update(cx, |state, cx| {
            state.select_color(gpui_kit::hsla(0.0, 1.0, 0.5, 1.0), window, cx)
        });
        shell.update(cx, |s, cx| {
            s.apply_canvas_color(gpui_kit::hsla(0.0, 1.0, 0.5, 1.0), cx)
        });
        let color = shell.read(cx).canvas_elements[0].color;
        assert!(
            (color.m - 100.0).abs() < 1.0 && (color.y - 100.0).abs() < 1.0 && color.c.abs() < 1.0,
            "red picker colour became {color:?}"
        );
        assert_ne!(
            shell.read(cx).canvas_elements,
            shell.read(cx).canvas_saved,
            "edits mark the layout dirty"
        );
        // Column through the panel dropdown.
        window.press("escape", cx);
        window.render_frame(cx);
        window.click("canvas-column-select", cx);
        window.render_frame(cx);
        let scope = "dropdown-menu:Name(\"canvas-column-select\")";
        let item = window.within(scope).find_by_label("Code");
        window
            .within(scope)
            .click(item.path().last().unwrap().clone(), cx);
        assert_eq!(shell.read(cx).canvas_elements[0].column, "Code");
        window.render_frame(cx);
        let strip = window.find("wristband-canvas-strip").bounds();
        let viewport = window.find("wristband-canvas-viewport").bounds();
        window.click("window-panel-toggle", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("canvas-inspector").is_none());
        assert_eq!(window.find("wristband-canvas-strip").bounds(), strip);
        assert_eq!(
            window.find("wristband-canvas-viewport").bounds().right(),
            viewport.right() + px(PANEL_MIN_WIDTH)
        );
        assert_eq!(shell.read(cx).canvas_selected, Some(0));
        assert!(shell.read(cx).canvas_dirty());
        window.click("window-panel-toggle", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(window.find("wristband-canvas-strip").bounds(), strip);
        assert_eq!(shell.read(cx).canvas_elements[0].column, "Code");
        // Selection and the Add list share the independent inspector.
        shell.update(cx, |s, cx| s.deselect_canvas(window, cx));
        assert!(!shell.read(cx).panel_open);
        window.render_frame(cx);
        assert!(window.find("canvas-inspector").visible());
        assert!(window.try_find(("canvas-selection-box", 0usize)).is_none());
        window.click(("canvas-element", 0usize), cx);
        window.render_frame(cx);
        let outline = window.find(("canvas-selection-box", 0usize));
        assert!(outline.visible());
        assert_eq!(
            outline.bounds(),
            window.find(("canvas-element", 0usize)).bounds()
        );
        assert!(window.find("canvas-column-select").visible());
        window.click(("canvas-element-chip", 0usize), cx);
        assert!(shell.read(cx).canvas_selected.is_some());
        assert!(!shell.read(cx).panel_open);
        window.render_frame(cx);
        let resize_bounds = std::array::from_fn::<_, 8, _>(|i| {
            let handle = window.find(("canvas-scale", i));
            assert!(handle.visible());
            handle.bounds()
        });
        let before = shell.read(cx).canvas_elements.clone();
        // A second, independent click can enter rotation without a double-click deadline.
        window.click(("canvas-element", 0usize), cx);
        window.render_frame(cx);
        assert!(window.find(("canvas-turn", 0usize)).visible());
        window.click(("canvas-element", 0usize), cx);
        window.render_frame(cx);
        assert!(window.find(("canvas-scale", 0usize)).visible());
        window.double_click(("canvas-element", 0usize), cx);
        window.render_frame(cx);
        for (i, expected) in resize_bounds.into_iter().enumerate() {
            let handle = window.find(("canvas-turn", i));
            assert!(handle.visible());
            assert_eq!(handle.bounds(), expected, "handle {i} moved");
        }
        assert!(window.try_find(("canvas-scale", 0usize)).is_none());
        assert_eq!(shell.read(cx).canvas_elements, before);
        // Passive pointer movement after double-click must not rotate.
        assert!(shell.read(cx).canvas_rotate.is_none());
        // Start a corner drag right of centre, then move above it.
        let strip = window.find("wristband-canvas-strip").bounds();
        let element = shell.read(cx).canvas_elements[0].clone();
        let centre = gpui_kit::point(
            strip.left()
                + px((((element.x_mm + element.width_mm / 2.0) / 225.0)
                    * f64::from(strip.size.width)) as f32),
            strip.top()
                + px((((element.y_mm + element.height_mm / 2.0) / 20.0)
                    * f64::from(strip.size.height)) as f32),
        );
        let right = gpui_kit::point(centre.x + px(60.), centre.y);
        let above = gpui_kit::point(centre.x, centre.y - px(60.));
        shell.update(cx, |s, cx| s.begin_canvas_rotate(0, right, window, cx));
        assert!(shell.read(cx).canvas_rotate.is_some());
        shell.update(cx, |s, cx| s.rotate_canvas_to(above, cx));
        // Starts from the 30 degrees set through the panel field above.
        assert_eq!(shell.read(cx).canvas_elements[0].rotation_deg, 120.0);
        shell.update(cx, |s, cx| s.end_canvas_rotate(window, cx));
        assert!(shell.read(cx).canvas_rotate.is_none());
        let rotation = shell.read(cx).canvas_rotation_input.clone();
        assert_eq!(rotation.read(cx).value().as_ref(), "120");
    })
    .unwrap();
}

#[gpui_kit::test]
async fn preview_step_shows_the_imposition_sheet(cx: &mut TestAppContext) {
    use kemxtri_engine::wristband::{WristbandScene, render_wristband_pdf};
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Gate".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Friday", 65);
    let empty = test_band(&service, &project.id, "Empty", 1);
    let artwork = dir.path().join("template.pdf");
    std::fs::write(
        &artwork,
        render_wristband_pdf(&WristbandScene::default(), false).unwrap(),
    )
    .unwrap();
    let csv = dir.path().join("tickets.csv");
    std::fs::write(
        &csv,
        format!(
            "Code\n{}\n",
            (1..=65)
                .map(|n| format!("A{n}"))
                .collect::<Vec<_>>()
                .join("\n")
        ),
    )
    .unwrap();
    service.preview_data_file(csv.to_str().unwrap()).unwrap();
    service
        .import_data_file(&band.id, csv.to_str().unwrap(), true)
        .unwrap();
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1500., cx).await;
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |s, cx| {
            s.open_wristband(band.id.clone(), cx);
            s.handle_artwork_path(artwork.to_string_lossy().into_owned(), cx);
            s.confirm_import_artwork(cx);
            s.add_canvas_element("Code".into(), PresetDto::StaticText, window, cx);
            s.save_canvas_layout(cx);
        });
        window.click(("wizard-step", 3usize), cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(3), |_, cx| {
        shell.read(cx).merge_preview.is_some()
    })
    .await;
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let area = window.find("merge-preview-area").bounds();
        let sheet = window.find("merge-preview-sheet").bounds();
        assert!(
            sheet.left() >= area.left() && sheet.right() <= area.right() + px(1.),
            "sheet fits the area width"
        );
        assert!(
            sheet.top() >= area.top() && sheet.bottom() <= area.bottom() + px(1.),
            "sheet fits the area height"
        );
        assert!(
            sheet.size.width > px(400.),
            "sheet uses the available width beside the open Preview panel: {}",
            f32::from(sheet.size.width)
        );
        let ratio = f32::from(sheet.size.width) / f32::from(sheet.size.height);
        assert!(
            (1.35..1.55).contains(&ratio),
            "sheet keeps the 455x315 aspect, got {ratio}"
        );
        assert!(
            f32::from(sheet.size.width - area.size.width).abs() <= 1.,
            "sheet spans the full content width"
        );
        assert!(window.find("wristband-merge-run").visible());
        // 65 rows at 30 per sheet is 3 imposed sheets; the preview image
        // is a sheet (much taller than one wristband strip).
        assert_eq!(shell.read(cx).preview_sheet, 0);
        let image = shell.read(cx).merge_preview.clone().expect("sheet preview");
        let (_, img_h) = canvas::canvas_png_size(&image.bytes).expect("sheet PNG size");
        assert!(img_h > 300, "preview is an imposed sheet, height {img_h}");
        assert_eq!(window.find("preview-page-prev").disabled(), Some(true));
        assert_eq!(window.find("preview-page-first").disabled(), Some(true));
        assert!(
            window.find("preview-page-next").disabled().is_none(),
            "Next is enabled on the first sheet"
        );
        window.click("preview-page-next", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).preview_sheet, 1);
        assert!(
            window.find("preview-page-prev").disabled().is_none(),
            "Previous is enabled after Next"
        );
        window.click("preview-page-last", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).preview_sheet, 2);
        assert_eq!(
            window.find("preview-page-next").disabled(),
            Some(true),
            "Next is disabled on the last sheet"
        );
        assert_eq!(window.find("preview-page-last").disabled(), Some(true));
        window.click("preview-page-first", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).preview_sheet, 0);
    })
    .unwrap();
    assert_hover_cursor(
        cx,
        handle,
        "preview-page-next",
        CursorStyle::PointingHand,
        |w| w.find("preview-page-next").bounds().center(),
    );
    // Empty state: the paper sheet stays, with its message.
    shell.update(cx, |s, cx| {
        s.open_wristband(empty.id.clone(), cx);
    });
    cx.update_window(handle, |_, window, cx| {
        window.click(("wizard-step", 3usize), cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        assert!(shell.read(cx).merge_preview.is_none());
        let area = window.find("merge-preview-area").bounds();
        let sheet = window.find("merge-preview-sheet").bounds();
        assert!(
            sheet.left() >= area.left()
                && sheet.right() <= area.right() + px(1.)
                && sheet.top() >= area.top()
                && sheet.bottom() <= area.bottom() + px(1.),
            "empty sheet stays fully inside the preview area"
        );
        assert!(sheet.size.width > px(400.), "empty sheet is still laid out");
        assert!(
            window.try_find("merge-preview-empty").is_some(),
            "empty sheet shows its message"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn preview_sheet_fits_the_area_at_window_sizes(cx: &mut TestAppContext) {
    use kemxtri_engine::wristband::{WristbandScene, render_wristband_pdf};
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Gate".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Friday", 3);
    let empty = test_band(&service, &project.id, "Empty", 1);
    let artwork = dir.path().join("template.pdf");
    std::fs::write(
        &artwork,
        render_wristband_pdf(&WristbandScene::default(), false).unwrap(),
    )
    .unwrap();
    let csv = dir.path().join("tickets.csv");
    std::fs::write(&csv, "Code\nA1\nA2\nA3\n").unwrap();
    service.preview_data_file(csv.to_str().unwrap()).unwrap();
    service
        .import_data_file(&band.id, csv.to_str().unwrap(), true)
        .unwrap();

    // 1440x900, filled preview: the whole sheet and the Generate button fit.
    let (handle, shell) = operator_window_at_size(
        service.clone(),
        dir.path(),
        gpui_kit::size(px(1440.), px(900.)),
        cx,
    )
    .await;
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |s, cx| {
            s.open_wristband(band.id.clone(), cx);
            s.handle_artwork_path(artwork.to_string_lossy().into_owned(), cx);
            s.confirm_import_artwork(cx);
            s.add_canvas_element("Code".into(), PresetDto::StaticText, window, cx);
            s.save_canvas_layout(cx);
        });
        window.click(("wizard-step", 3usize), cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(3), |_, cx| {
        shell.read(cx).merge_preview.is_some()
    })
    .await;
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let area = window.find("merge-preview-area").bounds();
        let sheet = window.find("merge-preview-sheet").bounds();
        assert!(
            f32::from(sheet.size.width - area.size.width).abs() <= 1.,
            "1440x900 sheet spans the full content width ({} vs {})",
            f32::from(sheet.size.width),
            f32::from(area.size.width)
        );
        let ratio = f32::from(sheet.size.width) / f32::from(sheet.size.height);
        assert!(
            (1.35..1.55).contains(&ratio),
            "1440x900 sheet keeps the 455x315 aspect, got {ratio}"
        );
        assert!(
            window.try_find("wristband-merge-run").is_some(),
            "1440x900 Generate is in the scrollable preview page"
        );
    })
    .unwrap();

    // 1024x720, filled then empty: sheet stays inside, actions stay visible.
    let (handle, shell) = operator_window_at_size(
        service.clone(),
        dir.path(),
        gpui_kit::size(px(1024.), px(720.)),
        cx,
    )
    .await;
    shell.update(cx, |s, cx| s.open_wristband(band.id.clone(), cx));
    cx.update_window(handle, |_, window, cx| {
        window.click(("wizard-step", 3usize), cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(3), |_, cx| {
        shell.read(cx).merge_preview.is_some()
    })
    .await;
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let area = window.find("merge-preview-area").bounds();
        let sheet = window.find("merge-preview-sheet").bounds();
        assert!(
            f32::from(sheet.size.width - area.size.width).abs() <= 1.,
            "1024x720 sheet spans the full content width ({} vs {})",
            f32::from(sheet.size.width),
            f32::from(area.size.width)
        );
        let ratio = f32::from(sheet.size.width) / f32::from(sheet.size.height);
        assert!(
            (1.35..1.55).contains(&ratio),
            "1024x720 sheet keeps the 455x315 aspect, got {ratio}"
        );
        assert!(
            window.try_find("wristband-merge-run").is_some(),
            "1024x720 Generate is in the scrollable preview page"
        );
    })
    .unwrap();
    shell.update(cx, |s, cx| s.open_wristband(empty.id.clone(), cx));
    cx.update_window(handle, |_, window, cx| {
        window.click(("wizard-step", 3usize), cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        assert!(shell.read(cx).merge_preview.is_none());
        let area = window.find("merge-preview-area").bounds();
        let sheet = window.find("merge-preview-sheet").bounds();
        assert!(
            f32::from(sheet.size.width - area.size.width).abs() <= 1.,
            "1024x720 empty sheet spans the full content width"
        );
        assert!(window.try_find("merge-preview-empty").is_some());
        assert!(
            window.try_find("wristband-merge-run").is_some(),
            "1024x720 empty Generate is in the scrollable preview page"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn canvas_toolbar_wraps_at_minimum_width(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Tickets".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Gate", 3);
    service
        .create_data(
            &band.id,
            vec![ColumnInput {
                name: "Code".into(),
                kind: ColumnKindDto::Uid {
                    prefix: String::new(),
                    length: 8,
                },
            }],
            None,
        )
        .unwrap();
    let (handle, shell) =
        operator_window_at_size(service, dir.path(), gpui_kit::size(px(1024.), px(720.)), cx).await;
    shell.update(cx, |s, cx| s.open_wristband(band.id.clone(), cx));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(("wizard-step", 2usize), cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        assert_eq!(window.viewport_size(), gpui_kit::size(px(1024.), px(720.)));
        assert_eq!(window.find("panel-pane").bounds().size.width, px(0.));
        assert!(window.find("window-panel-toggle").visible());
        window.press("ctrl-shift-r", cx);
        window.render_frame(cx);
        assert!(window.try_find("canvas-inspector").is_none());
        window.click("window-panel-toggle", cx);
        window.render_frame(cx);
        let inspector = window.find("canvas-inspector").bounds();
        assert_eq!(inspector.size.width, px(PANEL_MIN_WIDTH));
        assert!(!shell.read(cx).panel_open);
        let grip = gpui_kit::point(inspector.left() + px(4.), inspector.center().y);
        window.drag(grip, gpui_kit::point(grip.x - px(PANEL_STEP), grip.y), cx);
        assert_eq!(
            window.find("canvas-inspector").bounds().size.width,
            px(PANEL_MIN_WIDTH + PANEL_STEP)
        );
        assert_eq!(shell.read(cx).panel_width, PANEL_MAX_WIDTH);
        window.click(("wizard-step", 1usize), cx);
        assert!(window.try_find("canvas-inspector").is_none());
        window.click(("wizard-step", 2usize), cx);
        assert_eq!(
            window.find("canvas-inspector").bounds().size.width,
            px(PANEL_MIN_WIDTH)
        );
        assert!(
            window.try_find("canvas-tool-select").is_none(),
            "the Pick tool button is gone (V selects)"
        );
        assert!(
            window.try_find("canvas-tool-hand").is_none(),
            "the Pan tool button is gone (H pans)"
        );
        let toolbar = window.find("canvas-editor-toolbar").bounds();
        assert!(
            toolbar.size.height > px(48.),
            "toolbar wrapped beyond one row at 1024px, height {}",
            f32::from(toolbar.size.height)
        );
        for id in [
            "canvas-font",
            "canvas-size-preset",
            "canvas-bold",
            "canvas-italic",
            "canvas-underline",
            "canvas-text-color",
            "canvas-snap",
            "canvas-grid",
            "canvas-add-element",
            "canvas-zoom-out",
            "canvas-zoom-in",
            "canvas-fit-view",
            "canvas-actual-size",
            "wristband-canvas-save",
        ] {
            let bounds = window.find(id).bounds();
            assert!(
                bounds.left() >= px(0.) - px(1.)
                    && bounds.right() <= px(1024.) + px(1.)
                    && bounds.bottom() <= px(720.),
                "{id} outside the 1024x720 viewport: left {} right {} bottom {}",
                f32::from(bounds.left()),
                f32::from(bounds.right()),
                f32::from(bounds.bottom())
            );
        }
        let field = window.find("canvas-size-field").bounds();
        let preset = window.find("canvas-size-preset").bounds();
        assert!(field.contains(&preset.center()));
        assert_eq!(field.size.height, px(32.));
        let align = window.find(("canvas-text-align-option", 0usize)).bounds();
        assert!(align.right() <= px(1024.) + px(1.), "align group in view");
        let grid = window.find("canvas-grid").bounds();
        let snap = window.find("canvas-snap").bounds();
        assert_eq!(
            grid.size.height, snap.size.height,
            "Grid matches Snap height"
        );
        assert_eq!(grid.size.height, px(32.), "Grid is medium height");
        // Add is the first toolbar control, before Font, and icon-only:
        // found by its preserved accessible name at icon width.
        let add = window.find("canvas-add-element").bounds();
        let font = window.find("canvas-font").bounds();
        assert!(
            add.left() < font.left(),
            "Add sits before Font at {} vs {}",
            f32::from(add.left()),
            f32::from(font.left())
        );
        assert!(
            add.size.width <= px(40.),
            "Add is icon-only at {}",
            f32::from(add.size.width)
        );
        assert!(
            window.try_find_by_label("Add").is_some(),
            "Add keeps its accessible name"
        );
        assert!(
            snap.size.width <= px(48.) && grid.size.width <= px(48.),
            "Snap and Grid are icon-only with caret"
        );
        assert!(window.try_find_by_label("Snap").is_some());
        assert!(window.try_find_by_label("Grid").is_some());
        // Zoom and Save live in the bottom bar now, Save last in its order.
        let zoom_in = window.find("canvas-zoom-in").bounds();
        let save = window.find("wristband-canvas-save").bounds();
        assert!(
            save.top() > toolbar.bottom(),
            "Save layout sits in the bottom bar, below the toolbar"
        );
        assert!(
            save.left() > zoom_in.left(),
            "Save layout follows the zoom pill in the bottom bar"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
async fn canvas_type_styles_presets_and_keybinds(cx: &mut TestAppContext) {
    use kemxtri_engine::wristband::{WristbandScene, render_wristband_pdf};
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Tickets".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Gate", 3);
    service
        .create_data(
            &band.id,
            vec![ColumnInput {
                name: "Code".into(),
                kind: ColumnKindDto::Static {
                    value: "Guest".into(),
                },
            }],
            None,
        )
        .unwrap();
    let artwork = dir.path().join("template.pdf");
    std::fs::write(
        &artwork,
        render_wristband_pdf(&WristbandScene::default(), false).unwrap(),
    )
    .unwrap();
    let (handle, shell) = operator_window(service, dir.path(), 1500., cx).await;
    shell.update(cx, |s, cx| {
        s.open_wristband(band.id.clone(), cx);
        s.handle_artwork_path(artwork.to_string_lossy().into_owned(), cx);
        s.confirm_import_artwork(cx);
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(("wizard-step", 2usize), cx);
        window.render_frame(cx);
        choose_canvas_preset(window, "Static", cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(3), |w, _| {
        w.try_find("canvas-inspector")
            .is_some_and(|pane| pane.bounds().size.width == px(PANEL_MIN_WIDTH))
            && w.try_find("canvas-add-source-Code")
                .is_some_and(|add| add.visible())
    })
    .await;
    cx.update_window(handle, |_, window, cx| {
        window.click("canvas-add-source-Code", cx);
        assert_eq!(shell.read(cx).canvas_elements.len(), 1);
        window.render_frame(cx);
        let text_state = |cx: &App| match &shell.read(cx).canvas_elements[0].kind {
            ElementKindDto::Text {
                font,
                size_pt,
                underline,
                ..
            } => (*font, *size_pt, *underline),
            other => panic!("expected text, got {other:?}"),
        };
        assert_eq!(text_state(cx).0, FontDto::GeistMonoBold);
        // Bold off, underline on, italic on.
        window.click("canvas-bold", cx);
        assert_eq!(text_state(cx).0, FontDto::GeistMono);
        window.click("canvas-underline", cx);
        assert!(text_state(cx).2, "underline toggle sets the field");
        window.click("canvas-italic", cx);
        assert_eq!(text_state(cx).0, FontDto::GeistMonoItalic);
        // Colour preset swatch (red is the third preset). Runs before the
        // font/size dropdowns below: a harness menu click leaves the menu
        // overlay open over the popover presets.
        window.click("canvas-text-color", cx);
        window.render_frame(cx);
        assert!(window.try_find("canvas-color-popover").is_some());
        assert!(
            window.try_find_by_label("Eyedropper").is_some(),
            "Eyedropper keeps its accessible name"
        );
        assert!(
            window.find("canvas-eyedropper").bounds().size.width <= px(40.),
            "Eyedropper is icon-only"
        );
        window.click(("canvas-color-preset", 2usize), cx);
        let color = shell.read(cx).canvas_elements[0].color;
        assert!(
            (color.m - 100.0).abs() < 1.0 && (color.y - 100.0).abs() < 1.0 && color.c.abs() < 1.0,
            "red preset became {color:?}"
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(
            !shell.read(cx).canvas_color_open,
            "Escape closes the colour popover (editor focused {})",
            window.focused(cx) == Some(shell.read(cx).canvas_focus.clone())
        );
        // Switching family keeps the italic combination.
        window.click("canvas-font", cx);
        window.render_frame(cx);
        let font_scope = "dropdown-menu:Name(\"canvas-font\")";
        let item = window.within(font_scope).find_by_label("Geist");
        window
            .within(font_scope)
            .click(item.path().last().unwrap().clone(), cx);
        assert_eq!(text_state(cx).0, FontDto::GeistItalic);
        // Size preset applies through the same clamp as typed input.
        window.click("canvas-size-preset", cx);
        window.render_frame(cx);
        let size_scope = "dropdown-menu:Name(\"canvas-size-preset\")";
        let item = window.within(size_scope).find_by_label("12 pt");
        window
            .within(size_scope)
            .click(item.path().last().unwrap().clone(), cx);
        assert_eq!(text_state(cx).1, 12.0);
        // Arrow nudges move the selection 1 mm (Shift: 10 mm), rounded to 0.1.
        let round1 = |v: f64| (v * 10.0).round() / 10.0;
        let x0 = shell.read(cx).canvas_elements[0].x_mm;
        window.press("right", cx);
        assert_eq!(shell.read(cx).canvas_elements[0].x_mm, round1(x0 + 1.0));
        window.press("shift-right", cx);
        assert_eq!(shell.read(cx).canvas_elements[0].x_mm, round1(x0 + 11.0));
        // Copy, delete, paste with a fresh id and a +5 mm cascading bias.
        window.press("ctrl-c", cx);
        assert!(shell.read(cx).canvas_clipboard.is_some());
        let source = shell.read(cx).canvas_clipboard.clone().unwrap();
        window.press("delete", cx);
        assert!(
            shell.read(cx).canvas_elements.is_empty(),
            "Delete removes the element"
        );
        window.press("ctrl-v", cx);
        assert_eq!(shell.read(cx).canvas_elements.len(), 1);
        let pasted = shell.read(cx).canvas_elements[0].clone();
        assert_ne!(pasted.id, source.id, "paste mints a new id");
        assert_eq!(pasted.x_mm, source.x_mm + 5.0);
        // Undo and redo the paste.
        window.press("ctrl-z", cx);
        assert!(
            shell.read(cx).canvas_elements.is_empty(),
            "undo removes the paste"
        );
        window.press("ctrl-shift-z", cx);
        assert_eq!(
            shell.read(cx).canvas_elements.len(),
            1,
            "redo restores the paste"
        );
        // Cut then paste back; Ctrl+D duplicates.
        window.press("ctrl-x", cx);
        assert!(
            shell.read(cx).canvas_elements.is_empty(),
            "cut removes the element"
        );
        window.press("ctrl-v", cx);
        assert_eq!(shell.read(cx).canvas_elements.len(), 1);
        window.press("ctrl-d", cx);
        assert_eq!(shell.read(cx).canvas_elements.len(), 2, "Ctrl+D duplicates");
        // V and H switch the persistent tool.
        window.press("h", cx);
        assert_eq!(shell.read(cx).canvas_tool, CanvasTool::Hand);
        window.press("v", cx);
        assert_eq!(shell.read(cx).canvas_tool, CanvasTool::Select);
        // Holding Space pans temporarily without moving the element.
        window.press("ctrl-z", cx);
        assert_eq!(shell.read(cx).canvas_elements.len(), 1);
        tab_to(window, "canvas-column-select", cx);
        window.key_down("space", false, cx);
        assert!(shell.read(cx).canvas_space_held);
        window.key_up("space", cx);
        assert!(!shell.read(cx).canvas_space_held);
        window.key_down("space", false, cx);
        assert!(shell.read(cx).canvas_space_held);
        window.render_frame(cx);
        let element = window.find(("canvas-element", 0usize)).bounds();
        let centre = element.center();
        let before = shell.read(cx).canvas_elements[0].x_mm;
        let moved = gpui_kit::point(centre.x + px(50.), centre.y);
        window.pointer_down(centre, MouseButton::Left, cx);
        window.pointer_move(moved, Some(MouseButton::Left), cx);
        assert!(
            shell.read(cx).canvas_pan_x.abs() > 1.0,
            "Space-held drag pans (pan {})",
            shell.read(cx).canvas_pan_x
        );
        assert_eq!(
            shell.read(cx).canvas_elements[0].x_mm,
            before,
            "Space-held drag does not move the element"
        );
        window.key_up("space", cx);
        assert!(!shell.read(cx).canvas_space_held);
        assert!(shell.read(cx).canvas_pan_drag.is_none());
        let stopped = shell.read(cx).canvas_pan_x;
        window.pointer_move(centre, Some(MouseButton::Left), cx);
        assert_eq!(shell.read(cx).canvas_pan_x, stopped);
        window.pointer_up(centre, MouseButton::Left, cx);
        assert_eq!(
            shell.read(cx).canvas_tool,
            CanvasTool::Select,
            "releasing Space returns to the persistent tool"
        );
        // Moving focus to the font dropdown while Space is held ends the
        // temporary pan, so the Space release dispatched along the new
        // focus path cannot leave it stuck.
        window.focus(&shell.read(cx).canvas_focus.clone(), cx);
        window.key_down("space", false, cx);
        assert!(shell.read(cx).canvas_space_held);
        window.click("canvas-font", cx);
        window.render_frame(cx);
        window.key_up("space", cx);
        assert!(
            !shell.read(cx).canvas_space_held,
            "Space release after the focus move ends the held pan"
        );
        assert_eq!(shell.read(cx).canvas_tool, CanvasTool::Select);
        window.press("escape", cx);
        window.render_frame(cx);
        // A later non-Space Canvas keydown also drops a stuck pan, and V
        // still selects the persistent Pick tool.
        window.focus(&shell.read(cx).canvas_focus.clone(), cx);
        window.key_down("space", false, cx);
        assert!(shell.read(cx).canvas_space_held);
        window.press("v", cx);
        assert_eq!(shell.read(cx).canvas_tool, CanvasTool::Select);
        assert!(
            !shell.read(cx).canvas_space_held,
            "non-Space keydown clears the held pan"
        );
        // Middle-button pan uses the same forced pan with no tool change.
        let strip = window.find("wristband-canvas-strip").bounds();
        let pan_before = shell.read(cx).canvas_pan_x;
        let moved = gpui_kit::point(strip.center().x + px(40.), strip.center().y);
        window.pointer_down(strip.center(), MouseButton::Middle, cx);
        window.pointer_move(moved, Some(MouseButton::Middle), cx);
        window.pointer_up(moved, MouseButton::Middle, cx);
        assert!(shell.read(cx).canvas_pan_drag.is_none());
        assert!(
            shell.read(cx).canvas_pan_x > pan_before + 10.0,
            "forced (middle-button) pan moved the viewport"
        );
        assert_eq!(shell.read(cx).canvas_tool, CanvasTool::Select);
        // Shift chooses the initial axis and stays locked even if the drag crosses the diagonal.
        shell.update(cx, |s, cx| {
            let original = s.canvas_elements[0].clone();
            let mut second = original.clone();
            second.id = "extra".into();
            second.x_mm += 20.037;
            s.canvas_elements.push(second.clone());
            s.canvas_selected = Some(0);
            let start = strip.center();
            let ppmm = f32::from(s.canvas_bounds.borrow().unwrap().size.width) / 225.;
            s.canvas_grid_visible = true;
            s.canvas_grid_spacing_mm = 1.;
            s.begin_canvas_drag(0, start, window, cx);
            s.drag_canvas_to(
                start + gpui::point(px(20.037 * ppmm + 0.5), px(0.)),
                false,
                cx,
            );
            assert!(s.canvas_snap_x.is_some());
            assert!((s.canvas_elements[0].x_mm - second.x_mm).abs() < 1e-7);
            s.end_canvas_drag(window, cx);
            s.canvas_undo(window, cx);
            s.canvas_grid_visible = false;
            s.canvas_grid_spacing_mm = 5.;
            s.toggle_canvas_selection(1, window, cx);
            assert_eq!(s.canvas_selection_indices(), vec![0, 1]);
            let start = strip.center();
            s.begin_canvas_drag(0, start, window, cx);
            s.drag_canvas_to(start + gpui::point(px(25.), px(3.)), true, cx);
            s.drag_canvas_to(start + gpui::point(px(30.), px(55.)), true, cx);
            assert_ne!(s.canvas_elements[0].x_mm, original.x_mm);
            assert_ne!(s.canvas_elements[1].x_mm, second.x_mm);
            assert_eq!(s.canvas_elements[0].y_mm, original.y_mm);
            assert_eq!(s.canvas_elements[1].y_mm, second.y_mm);
            s.drag_canvas_to(start + gpui::point(px(30.), px(18.)), false, cx);
            assert_ne!(s.canvas_elements[0].y_mm, original.y_mm);
            s.end_canvas_drag(window, cx);
            s.canvas_undo(window, cx);
            s.canvas_elements.pop();
            s.canvas_selected = Some(0);
            s.refresh_canvas_preview();
        });
        window.render_frame(cx);
        let zoom = shell.read(cx).canvas_zoom;
        window.scroll(
            "wristband-canvas-strip",
            ScrollDelta::Lines(gpui::point(0., 1.)),
            cx,
        );
        assert!(shell.read(cx).canvas_zoom > zoom);
        window.render_frame(cx);
        window.scroll(
            "wristband-canvas-strip",
            ScrollDelta::Lines(gpui::point(0., -1.)),
            cx,
        );
        assert!((shell.read(cx).canvas_zoom - zoom).abs() < 1e-6);
        window.render_frame(cx);
        let before = (shell.read(cx).canvas_pan_x, shell.read(cx).canvas_pan_y);
        window.scroll(
            "wristband-canvas-strip",
            ScrollDelta::Pixels(gpui::point(px(7.5), px(-4.25))),
            cx,
        );
        assert_eq!(shell.read(cx).canvas_pan_x, before.0 + 7.5);
        assert_eq!(shell.read(cx).canvas_pan_y, before.1 - 4.25);
        assert!((shell.read(cx).canvas_zoom - zoom).abs() < 1e-6);
        window.render_frame(cx);
        let position = window.find("wristband-canvas-strip").bounds().center();
        for (delta, factor) in [(0.25, 1.25), (-0.2, 1.)] {
            window.dispatch_event(
                gpui::PlatformInput::Pinch(gpui::PinchEvent {
                    position,
                    delta,
                    modifiers: Default::default(),
                    phase: gpui::TouchPhase::Moved,
                }),
                cx,
            );
            assert!((shell.read(cx).canvas_zoom - zoom * factor).abs() < 1e-6);
            window.render_frame(cx);
        }
        assert!((shell.read(cx).canvas_pan_x - before.0 - 7.5).abs() < 1e-4);
        assert!((shell.read(cx).canvas_pan_y - before.1 + 4.25).abs() < 1e-4);
        // Grid lives beside Snap now: Show grid toggles the overlay, the
        // spacing item picks 10 mm, and Snap no longer carries Grid.
        assert!(!shell.read(cx).canvas_grid_visible);
        assert!(window.try_find("canvas-grid-overlay").is_none());
        // A preset menu picked earlier can still be mounted over the
        // toolbar in the harness; a canvas click dismisses it first.
        window.click("wristband-canvas-strip", cx);
        window.render_frame(cx);
        window.click("canvas-grid", cx);
        window.render_frame(cx);
        let grid_scope = "dropdown-menu:Name(\"canvas-grid\")";
        for label in ["1 mm", "2.5 mm", "5 mm"] {
            assert!(window.within(grid_scope).find_by_label(label).visible());
        }
        let show = window.within(grid_scope).find_by_label("Show grid");
        window
            .within(grid_scope)
            .click(show.path().last().unwrap().clone(), cx);
        window.render_frame(cx);
        assert!(shell.read(cx).canvas_grid_visible);
        assert!(window.try_find("canvas-grid-overlay").is_some());
        // The picked menu can stay mounted in the harness; reopen only
        // when its items are not already presented.
        if window
            .within(grid_scope)
            .try_find_by_label("10 mm")
            .is_none()
        {
            window.click("canvas-grid", cx);
            window.render_frame(cx);
        }
        let ten = window.within(grid_scope).find_by_label("10 mm");
        window
            .within(grid_scope)
            .click(ten.path().last().unwrap().clone(), cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).canvas_grid_spacing_mm, 10.0);
        window.click("canvas-snap", cx);
        window.render_frame(cx);
        let snap_scope = "dropdown-menu:Name(\"canvas-snap\")";
        assert!(
            window
                .within(snap_scope)
                .try_find_by_label("Object")
                .is_some(),
            "Snap menu lists Object"
        );
        assert!(
            window
                .within(snap_scope)
                .try_find_by_label("Grid")
                .is_none(),
            "Snap menu has no Grid item"
        );
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    // Hover cursors: toolbar Add, the bottom-bar zoom group, the size
    // preset item, a colour swatch, and the eyedropper button.
    cx.update_window(handle, |_, window, cx| {
        window.click(("canvas-element-chip", 0usize), cx);
        window.render_frame(cx);
        assert_eq!(cx.cursor_hide_mode(), gpui_kit::CursorHideMode::Never);
        let viewport = window.find("wristband-canvas-viewport").bounds();
        let blank = viewport.origin + gpui_kit::point(px(40.), px(40.));
        window.simulate_mouse_move(blank, cx);
        window.key_down("space", false, cx);
        window.key_down("space", true, cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_current_cursor(cx, "Space repeat", canvas::PAN_CURSOR);
    cx.update_window(handle, |_, window, cx| {
        window.key_up("space", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_current_cursor(cx, "Space released without moving", CursorStyle::Arrow);
    for id in [
        "canvas-add-element",
        "canvas-zoom-out",
        "canvas-zoom-in",
        "canvas-fit-view",
        "canvas-actual-size",
    ] {
        assert_hover_cursor(cx, handle, id, CursorStyle::PointingHand, |w| {
            w.find(id).bounds().center()
        });
    }
    cx.update_window(handle, |_, window, cx| {
        window.click("canvas-size-preset", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_hover_cursor(
        cx,
        handle,
        "size preset item",
        CursorStyle::PointingHand,
        |w| {
            w.within("dropdown-menu:Name(\"canvas-size-preset\")")
                .find_by_label("12 pt")
                .bounds()
                .center()
        },
    );
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.click("canvas-text-color", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_hover_cursor(
        cx,
        handle,
        "canvas-color-preset",
        CursorStyle::PointingHand,
        |w| w.find(("canvas-color-preset", 2usize)).bounds().center(),
    );
    assert_hover_cursor(
        cx,
        handle,
        "canvas-eyedropper",
        CursorStyle::PointingHand,
        |w| w.find("canvas-eyedropper").bounds().center(),
    );
}

#[gpui_kit::test]
async fn canvas_guides_context_menu_and_eyedropper(cx: &mut TestAppContext) {
    use kemxtri_engine::wristband::{WristbandScene, render_wristband_pdf};
    let dir = tempfile::tempdir().unwrap();
    let service = Service::new(test_state(dir.path()));
    let project = service
        .create_project("Tickets".into(), String::new(), String::new())
        .unwrap();
    let band = test_band(&service, &project.id, "Gate", 3);
    service
        .create_data(
            &band.id,
            vec![ColumnInput {
                name: "Code".into(),
                kind: ColumnKindDto::Static {
                    value: "Guest".into(),
                },
            }],
            None,
        )
        .unwrap();
    let artwork = dir.path().join("template.pdf");
    std::fs::write(
        &artwork,
        render_wristband_pdf(&WristbandScene::default(), false).unwrap(),
    )
    .unwrap();
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1500., cx).await;
    shell.update(cx, |s, cx| {
        s.open_wristband(band.id.clone(), cx);
        s.handle_artwork_path(artwork.to_string_lossy().into_owned(), cx);
        s.confirm_import_artwork(cx);
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(("wizard-step", 2usize), cx);
        window.render_frame(cx);
        choose_canvas_preset(window, "Static", cx);
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(3), |w, _| {
        w.try_find("canvas-inspector")
            .is_some_and(|pane| pane.bounds().size.width == px(PANEL_MIN_WIDTH))
            && w.try_find("canvas-add-source-Code")
                .is_some_and(|add| add.visible())
    })
    .await;
    cx.update_window(handle, |_, window, cx| {
        window.click("canvas-add-source-Code", cx);
        assert_eq!(shell.read(cx).canvas_elements.len(), 1);
        window.render_frame(cx);
        // Guide from the top ruler: drag into the strip centre (y = 10 mm).
        let strip = window.find("wristband-canvas-strip").bounds();
        let ruler = window.find("canvas-ruler-top").bounds();
        let from = gpui_kit::point(strip.center().x, ruler.center().y);
        let to = strip.center();
        window.drag(from, to, cx);
        window.render_frame(cx);
        let guides = shell.read(cx).canvas_guides.clone();
        assert_eq!(guides.len(), 1, "ruler drag creates one guide: {guides:?}");
        assert!(!guides[0].vertical, "top ruler creates a horizontal guide");
        assert!(
            (guides[0].position_mm - 10.0).abs() <= 1.0,
            "guide at the drop point, got {}",
            guides[0].position_mm
        );
        // Move it to a quarter of the strip height (y = 5 mm).
        let quarter = gpui_kit::point(strip.center().x, strip.top() + strip.size.height / 4.0);
        window.drag(to, quarter, cx);
        window.render_frame(cx);
        let guides = shell.read(cx).canvas_guides.clone();
        assert!(
            (guides[0].position_mm - 5.0).abs() <= 1.0,
            "guide moved to {}, got {}",
            5.0,
            guides[0].position_mm
        );
        // Guides persist with the layout.
        shell.update(cx, |s, cx| s.save_canvas_layout(cx));
        let saved = service.canvas_layout(&band.id).unwrap();
        assert_eq!(saved.guides.len(), 1, "guide saved with the layout");
        assert!(
            (saved.guides[0].position_mm - 5.0).abs() <= 1.0,
            "saved guide position {}",
            saved.guides[0].position_mm
        );
        assert!(!shell.read(cx).canvas_dirty(), "save clears the dirty flag");
        // Double-click deletes; undo brings it back.
        window.double_click(("canvas-guide", 0usize), cx);
        window.render_frame(cx);
        assert!(
            shell.read(cx).canvas_guides.is_empty(),
            "double-click deletes the guide"
        );
        window.click(("canvas-element-chip", 0usize), cx);
        window.press("ctrl-z", cx);
        assert_eq!(
            shell.read(cx).canvas_guides.len(),
            1,
            "undo restores the deleted guide"
        );
        window.double_click(("canvas-guide", 0usize), cx);
        window.render_frame(cx);
        assert!(shell.read(cx).canvas_guides.is_empty());
        // Element context menu: cut works from the menu.
        window.right_click(("canvas-element", 0usize), cx);
        window.render_frame(cx);
        for id in [
            "canvas-context-edit",
            "canvas-context-cut",
            "canvas-context-copy",
            "canvas-context-paste",
            "canvas-context-duplicate",
            "canvas-context-to-front",
            "canvas-context-rotate",
            "canvas-context-delete",
        ] {
            assert!(
                window.try_find((id, 0usize)).is_some(),
                "element menu carries {id} (context {:?})",
                shell.read(cx).canvas_context.map(|ctx| ctx.element)
            );
        }
        // Edit selects the element and focuses the panel column control.
        window.click(("canvas-context-edit", 0usize), cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("canvas-column-select").focused(),
            Some(true),
            "Edit focuses the column control"
        );
        window.right_click(("canvas-element", 0usize), cx);
        window.render_frame(cx);
        window.click(("canvas-context-cut", 0usize), cx);
        assert!(
            shell.read(cx).canvas_elements.is_empty(),
            "menu Cut removes the element"
        );
        // Empty-area menu: add static text at the click point.
        window.right_click("wristband-canvas-strip", cx);
        window.render_frame(cx);
        assert!(window.try_find("canvas-context-add-static").is_some());
        assert!(window.try_find("canvas-context-add-qr").is_some());
        assert!(window.try_find("canvas-context-paste").is_some());
        assert!(window.try_find("canvas-context-add-sequence").is_some());
        window.click("canvas-context-add-static", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).canvas_elements.is_empty());
        window.click("canvas-add-source-Code", cx);
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).canvas_elements.len(),
            1,
            "Static creates an element after choosing a source"
        );
        assert!(window.find("canvas-inspector").visible());
        assert!(!shell.read(cx).panel_open);
        // Eyedropper through the colour popover, sampled on the preview.
        window.click("canvas-text-color", cx);
        window.render_frame(cx);
        assert!(window.try_find("canvas-eyedropper").is_some());
        window.click("canvas-eyedropper", cx);
        assert!(shell.read(cx).canvas_eyedropper, "eyedropper mode is on");
        let strip = window.find("wristband-canvas-strip").bounds();
        let sample_at = gpui_kit::point(strip.left() + strip.size.width / 10.0, strip.center().y);
        let applied = shell.update(cx, |s, cx| s.canvas_sample_at(sample_at, window, cx));
        assert!(applied, "sample applied a colour");
        assert!(
            !shell.read(cx).canvas_eyedropper,
            "sampling leaves eyedropper mode"
        );
        let color = shell.read(cx).canvas_elements[0].color;
        assert!(
            color.c.abs() < 2.0 && color.k.abs() < 2.0,
            "white artwork samples near {color:?}"
        );
        // A real click on the wristband also samples and leaves the mode.
        window.click("canvas-text-color", cx);
        window.click("canvas-eyedropper", cx);
        assert!(shell.read(cx).canvas_eyedropper);
        window.click("wristband-canvas-strip", cx);
        assert!(
            !shell.read(cx).canvas_eyedropper,
            "clicking the wristband samples and leaves eyedropper mode"
        );
        // Escape cancels a fresh eyedropper session unchanged.
        window.click("canvas-text-color", cx);
        window.click("canvas-eyedropper", cx);
        assert!(shell.read(cx).canvas_eyedropper);
        window.press("escape", cx);
        assert!(
            !shell.read(cx).canvas_eyedropper,
            "Escape cancels the eyedropper"
        );
    })
    .unwrap();
}
