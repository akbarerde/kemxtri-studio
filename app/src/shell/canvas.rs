use super::*;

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

pub(super) fn render(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let border = cx.theme().border;
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let primary = cx.theme().primary;
    let paper: Hsla = gpui_kit::rgb(0xffffff).into();
    let ink: Hsla = gpui_kit::rgb(0x18181b).into();
    let locked = view.canvas_locked;
    let choose_shell = shell.clone();
    let remove_shell = shell.clone();
    let drop_shell = shell.clone();
    let fit_imported_shell = shell.clone();
    let save_shell = shell.clone();
    let add_toggle_shell = shell.clone();
    let delete_shell = shell.clone();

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
                        let toggle_enabled = !locked && current != ArtworkFitDto::Exact && ix > 0;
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
                .disabled(view.canvas_locked)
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
                    choose_shell.update(cx, |this, cx| {
                        this.choose_wristband_file(WristbandFile::Artwork, cx)
                    });
                }),
        );
        if view.detail_artwork.is_some() {
            header_actions = header_actions.child(
                Button::new("wristband-artwork-remove")
                    .disabled(view.canvas_locked)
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
    let pending_controls = view
        .pending_artwork
        .map(|pending| artwork::review(pending, view.pending_fit, cx, shell));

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
            .child(artwork::file_button(view.canvas_locked, shell))
    };

    let meta_rows = if let Some(artwork) = view.detail_artwork {
        div()
            .flex()
            .flex_col()
            .child(detail_value(
                cx,
                control_label("projects.detail.fileSize"),
                SharedString::from(format!(
                    "{} B",
                    i18n::count_format(Lang::En, f64::from(artwork.byte_size))
                )),
                false,
            ))
            .child(detail_value(
                cx,
                control_label("projects.detail.dimensions"),
                SharedString::from(artwork::dimensions(
                    artwork.width_px,
                    artwork.height_px,
                    artwork.width_mm,
                    artwork.height_mm,
                )),
                false,
            ))
            .child(detail_value(
                cx,
                control_label("artwork.imported"),
                i18n::day_month(artwork.imported_at_ms, Lang::En).into(),
                false,
            ))
            .child(detail_value(
                cx,
                SharedString::from(artwork::kind_label(artwork.kind)),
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
        .when(!view.canvas_locked, |body| {
            body.on_drop::<ExternalPaths>(move |paths, _, cx| {
                if let Some(path) = paths.0.first() {
                    let path = path.to_string_lossy().into_owned();
                    drop_shell.update(cx, |s, cx| s.handle_artwork_path(path, cx));
                }
            })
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
        .when_some(view.artwork_error, |body, error| {
            body.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(error.to_owned()),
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
        .children(pending_controls)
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

impl Shell {
    pub(super) fn canvas_locked(&self) -> bool {
        self.detail_data
            .as_ref()
            .map(|data| data.locked)
            .unwrap_or(false)
    }

    pub(super) fn refresh_canvas_preview(&mut self) {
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

    pub(super) fn apply_canvas_inputs(&mut self, refresh: bool, cx: &mut Context<Self>) {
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

    pub(super) fn add_canvas_element(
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

    pub(super) fn save_canvas_layout(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn drag_canvas_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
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

    pub(super) fn end_canvas_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn pan_canvas_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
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

    pub(super) fn end_canvas_pan(&mut self) {
        self.canvas_pan_drag = None;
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
}
