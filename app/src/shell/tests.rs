use super::*;
use gpui_kit::test::{TestAppContextExt as _, TestQueryExt as _, TestWindowExt};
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
        tab_to(window, &format!("projects-row-open-{}", project.id), cx);
        window.press("enter", cx);
        assert_eq!(shell.read(cx).open_project.as_ref(), Some(&project.id));
        tab_to(window, &format!("detail-row-check-{}", band.id), cx);
        window.press("space", cx);
        assert!(shell.read(cx).wristband_table.selected.contains(&band.id));
        tab_to(window, &format!("detail-row-open-{}", band.id), cx);
        window.press("enter", cx);
        assert_eq!(shell.read(cx).open_wristband.as_ref(), Some(&band.id));
        window.click(("wizard-step", 2usize), cx);
        window.click("wristband-artwork-choose", cx);
    })
    .unwrap();

    cx.simulate_path_prompt_response(|_| Some(vec![artwork.clone()]));
    cx.wait_for(handle, Duration::from_secs(3), |w, _| {
        w.try_find("wristband-artwork-import").is_some()
    })
    .await;
    cx.update_window(handle, |_, window, cx| {
        window.click(("wizard-step", 0usize), cx);
        window.click("wristband-artwork-import", cx);
        assert_eq!(
            shell.read(cx).detail_artwork.as_ref().unwrap().file_name,
            "template.pdf"
        );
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
            w.click("wristband-data-create-confirm", cx);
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
    let (handle, shell) = operator_window(service.clone(), dir.path(), 1250., cx).await;
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        w.click(SharedString::from(format!("projects-row-open-{}",one.id)), cx);
        w.click(SharedString::from(format!("detail-row-check-{}",band.id)), cx);
        w.click(SharedString::from(format!("detail-row-delete-{}",band.id)), cx);
        assert!(w.has_active_dialog(cx));
        assert!(w.find("ok").label().unwrap().contains("Delete wristband"));
        w.click("cancel", cx);
        assert_eq!(service.list_wristbands(&one.id).unwrap().len(), 1);
        w.click("detail-delete", cx);
        w.click("ok", cx);
        assert!(service.list_wristbands(&one.id).unwrap().is_empty());
        w.click("nav-back", cx);
        w.click(SharedString::from(format!("projects-row-check-{}",one.id)), cx);
        w.click(SharedString::from(format!("projects-row-check-{}",two.id)), cx);
        w.click("projects-delete", cx);
        assert!(w.find("ok").label().unwrap().contains("Delete projects"));
        w.press("escape", cx);
        assert_eq!(service.list_projects().unwrap().len(), 2);
        state.db.lock().unwrap().execute_batch("CREATE TRIGGER fail_one BEFORE DELETE ON projects_projects WHEN OLD.name = 'Saturday' BEGIN SELECT RAISE(ABORT, 'busy'); END;").unwrap();
        w.click("projects-delete", cx);
        w.click("ok", cx);
        assert_eq!(service.list_projects().unwrap().len(), 1);
        let s = shell.read(cx);
        assert_eq!(s.project_table.selected, HashSet::from([two.id.clone()]));
        assert!(s.delete_failure.as_ref().unwrap().message.contains("Saturday"));
        assert!(w.find("delete-error").visible());
        state.db.lock().unwrap().execute_batch("DROP TRIGGER fail_one").unwrap();
        w.click("projects-delete", cx);
        w.click("ok", cx);
        assert!(service.list_projects().unwrap().is_empty());
        assert!(w.try_find("delete-error").is_none());
    }).unwrap();
}

#[gpui_kit::test]
async fn studio_navigation_registry_and_theme_are_keyboard_operable(cx: &mut TestAppContext) {
    use gpui_kit::component::theme::{ThemeMode, oklch};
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
        assert_eq!(w.find_by_label("Code registry").selected(), Some(true));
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
                if dark {
                    oklch(0.141, 0.005, 285.823)
                } else {
                    oklch(1., 0., 0.)
                }
            );
            assert_eq!(
                t.sidebar,
                if dark {
                    oklch(0.21, 0.006, 285.885)
                } else {
                    oklch(0.985, 0., 0.)
                }
            );
            assert_eq!(t.popover, if dark { t.sidebar } else { t.background });
            assert_eq!(t.input.a, if dark { 0.15 } else { 1. });
            assert_eq!(t.radius_lg, px(10.));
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
        assert!(shell.read(cx).show_new_project_form);
        shell.update(cx, |s, cx| s.cancel_new_project(cx));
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
        assert_eq!(s.project_table.selected.len(), 1);
    });

    let created_id = shell.read_with(cx, |s, _| s.projects[0].id.clone());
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
fn dashboard_percentages_require_a_baseline_and_a_change() {
    assert_eq!(rate_badge(3., 0.), None);
    assert_eq!(rate_badge(3., 3.), None);
    assert_eq!(rate_badge(3., 2.), Some(("+50.0%".into(), true)));
    assert_eq!(rate_badge(1., 2.), Some(("-50.0%".into(), false)));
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
