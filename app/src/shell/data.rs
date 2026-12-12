use super::*;
use gpui_kit::component::{
    WindowExt as _,
    dialog::{Cancel, Confirm, DialogEntrance, DialogFooter},
};

fn data_table(
    view: &PageView,
    data: &DataDto,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement + use<> {
    let border = cx.theme().border;
    let corner = (cx.theme().radius - px(1.)).max(px(0.));
    let row = || div().flex().items_center().h_10().px_4().gap_3();
    let header = row()
        .bg(cx.theme().secondary)
        .rounded_tl(corner)
        .rounded_tr(corner)
        .border_b_1()
        .border_color(border)
        .children(
            data.columns
                .iter()
                .map(|column| table_header_cell(column.name.clone().into(), None, cx).truncate()),
        );
    let rows = view.detail_rows.iter().enumerate().map(|(ix, record)| {
        let no = record.no;
        row()
            .when(ix > 0, |row| row.border_t_1().border_color(border))
            .children(data.columns.iter().enumerate().map(|(index, column)| {
                let value = record
                    .cells
                    .get(index)
                    .map(String::as_str)
                    .unwrap_or_default();
                let text = div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_left()
                    .child(value.to_owned());
                if data.locked || view.print_busy {
                    return text.into_any_element();
                }
                let label = i18n::translate(
                    Lang::En,
                    "data.cell.label",
                    &[
                        ("column", i18n::P::S(&column.name)),
                        ("row", i18n::P::N(no.into())),
                        ("value", i18n::P::S(value)),
                    ],
                );
                let shell = shell.clone();
                Button::new(SharedString::from(format!("data-cell-{no}-{index}")))
                    .ghost()
                    .cursor_pointer()
                    .flex_1()
                    .min_w_0()
                    .px_0()
                    .justify_start()
                    .accessibility_label(label)
                    .child(text)
                    .on_click(move |_, window, cx| {
                        shell.update(cx, |s, cx| s.edit_data_cell(no, index, window, cx));
                    })
                    .into_any_element()
            }))
    });
    div()
        .id("wristband-data-table")
        .test_support()
        .flex()
        .flex_col()
        .w_full()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(border)
        .overflow_hidden()
        .child(
            div()
                .id("data-table-scroll")
                .w_full()
                .overflow_x_scroll()
                .child(
                    div()
                        .w_full()
                        .min_w(rems(data.columns.len() as f32 * 9.))
                        .flex()
                        .flex_col()
                        .child(header)
                        .children(rows),
                ),
        )
}

fn data_sample<'a>(
    columns: impl Iterator<Item = &'a str>,
    rows: Vec<&[String]>,
    total: u32,
    cx: &App,
) -> impl IntoElement {
    let border = cx.theme().border;
    let remaining = total.saturating_sub(rows.len() as u32);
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
                .h_10()
                .px_4()
                .gap_3()
                .bg(cx.theme().secondary)
                .border_b_1()
                .border_color(border)
                .children(columns.map(|name| table_header_cell(name.to_owned().into(), None, cx))),
        )
        .children(rows.into_iter().enumerate().map(|(ix, row)| {
            div()
                .flex()
                .items_center()
                .h_10()
                .px_4()
                .gap_3()
                .when(ix > 0, |row| row.border_t_1().border_color(border))
                .children(row.iter().map(|cell| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .child(cell.clone())
                }))
        }))
        .when(remaining > 0, |body| {
            body.child(
                div()
                    .px_4()
                    .py_2()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(control_label_n("projects.detail.moreRows", remaining)),
            )
        })
}

/// One generated preview cell for zero-based row `ix`, formatted the way
/// created data is: `prefix-` plus padded number or hex digits.
pub(super) fn sample_cell(kind: &ColumnKindDto, ix: u32) -> String {
    match kind {
        ColumnKindDto::Uid { prefix, length } => {
            let hex = format!("{ix:0width$X}", width = *length as usize);
            if prefix.is_empty() {
                hex
            } else {
                format!("{prefix}-{hex}")
            }
        }
        ColumnKindDto::Sequential {
            prefix,
            digits,
            start,
        } => {
            let number = start + ix;
            if prefix.is_empty() {
                format!("{number:0width$}", width = *digits as usize)
            } else {
                format!("{prefix}-{number:0width$}", width = *digits as usize)
            }
        }
        ColumnKindDto::Static { value } => value.clone(),
        ColumnKindDto::Imported => String::new(),
    }
}

pub(super) fn render(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let choose_shell = shell.clone();
    let choose_zone_shell = shell.clone();
    let create_zone_shell = shell.clone();
    let create_open_shell = shell.clone();
    let drop_shell = shell.clone();
    let import_shell = shell.clone();
    let cancel_shell = shell.clone();
    let header_shell = shell.clone();
    let create_cancel_shell = shell.clone();
    let create_shell = shell.clone();

    let locked = view.canvas_locked;
    let has_data = view.detail_data.and_then(|data| data.source).is_some();
    let is_empty = !locked && !has_data && !view.data_create_open && view.pending_data.is_none();

    let field = |label: SharedString, input: &Entity<InputState>| {
        let error = view.generator_error.filter(|key| match *key {
            "error.data.hexLength" => input == view.data_length_input,
            "error.data.digits" => input == view.data_digits_input,
            "error.data.firstNumber" => input == view.data_start_input,
            "error.data.prefix" => input == view.data_prefix_input,
            "projects.panel.nameRequired" => input == view.data_column_name_input,
            _ => false,
        });
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .w_full()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(label.clone()),
            )
            .child(
                InputGroup::new(ElementId::View(input.entity_id()))
                    .invalid(error.is_some())
                    .input(Input::new(input).aria_label(label)),
            )
            .when_some(error, |field, key| {
                field.child(
                    div()
                        .id("generator-field-error")
                        .test_support()
                        .role(gpui_kit::Role::Alert)
                        .aria_label(control_label(key))
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(control_label(key)),
                )
            })
    };

    let header_actions = if locked {
        div()
            .flex()
            .items_center()
            .gap_1p5()
            .text_xs()
            .text_color(muted)
            .child(Icon::new(CatalogIcon::Lock).xsmall().text_color(muted))
            .child(control_label("projects.detail.locked"))
    } else if view.data_create_open {
        div()
    } else {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("wristband-data-choose")
                    .outline()
                    .cursor_pointer()
                    .label(control_label("projects.detail.chooseFile"))
                    .on_click(move |_, _, cx| {
                        choose_shell.update(cx, |this, cx| {
                            this.choose_wristband_file(WristbandFile::Data, cx)
                        });
                    }),
            )
            .when(
                !has_data && !view.data_create_open && view.pending_data.is_none(),
                |this| {
                    this.child(
                        Button::new("wristband-data-create-open")
                            .outline()
                            .cursor_pointer()
                            .label(control_label("projects.detail.generateData"))
                            .on_click(move |_, _, cx| {
                                create_open_shell.update(cx, |this, cx| this.open_data_create(cx));
                            }),
                    )
                },
            )
    };

    let body = if let Some(pending) = view.pending_data {
        let preview = &pending.preview;
        let file_name = Path::new(&pending.path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let row_count = preview.data_row_count();
        let summary = SharedString::from(format!(
            "{} · {}",
            control_label_n("projects.detail.rowCount", row_count),
            control_label_n("projects.detail.columnCount", preview.columns.len() as u32),
        ));
        let rows = (!preview.has_header)
            .then_some(&preview.first_row)
            .into_iter()
            .chain(&preview.samples)
            .take(3)
            .map(Vec::as_slice)
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(SharedString::from(file_name.into_owned())),
            )
            .child(
                div()
                    .id("data-import-summary")
                    .test_support()
                    .role(gpui_kit::Role::Status)
                    .aria_label(summary.clone())
                    .text_xs()
                    .text_color(muted)
                    .child(summary),
            )
            .child(
                Checkbox::new("wristband-data-header-toggle")
                    .cursor_pointer()
                    .small()
                    .label(control_label("projects.detail.hasHeader"))
                    .checked(preview.has_header)
                    .on_change(move |checked, _, cx| {
                        header_shell.update(cx, |s, cx| s.set_data_header(*checked, cx))
                    }),
            )
            .child(data_sample(
                preview.columns.iter().map(String::as_str),
                rows,
                row_count,
                cx,
            ))
            .when(has_data, |body| {
                body.child(control_label("projects.detail.replaceNotice"))
            })
            .when(
                view.open_wristband.is_some_and(|w| w.quantity != row_count) && row_count > 0,
                |body| body.child(control_label_n("projects.detail.importQuantity", row_count)),
            )
            .when(row_count == 0, |body| {
                body.child(control_label("projects.detail.headerOnly"))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("wristband-data-cancel")
                            .outline()
                            .cursor_pointer()
                            .label(control_label("common.cancel"))
                            .on_click(move |_, _, cx| {
                                cancel_shell.update(cx, |this, cx| this.cancel_pending_data(cx));
                            }),
                    )
                    .child(
                        Button::new("wristband-data-import")
                            .primary()
                            .when(row_count > 0 && !locked, |button| button.cursor_pointer())
                            .label(control_label(if has_data {
                                "projects.detail.replaceData"
                            } else {
                                "gpui.data.importButton"
                            }))
                            .disabled(row_count == 0 || locked)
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
        let kind_group = div().w_full().child(
            ToggleGroup::new("wristband-data-kind-group")
                .outline()
                .single()
                .segmented()
                .w_full()
                .children((0..3).map(|ix| {
                    Toggle::new(("wristband-data-kind", ix))
                        .flex_1()
                        .cursor_pointer()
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
        let add_column_shell = shell.clone();
        let draft_table = {
            let border = cx.theme().border;
            let corner = (cx.theme().radius - px(1.)).max(px(0.));
            let quantity = view.open_wristband.map(|band| band.quantity).unwrap_or(0);
            let sample_count = quantity.min(10);
            let sample_rows: Vec<Vec<String>> = (0..sample_count)
                .map(|ix| {
                    view.data_create_drafts
                        .iter()
                        .map(|draft| sample_cell(&draft.kind, ix))
                        .collect()
                })
                .collect();
            let remaining = quantity.saturating_sub(sample_count);
            let header = div()
                .flex()
                .items_center()
                .h_10()
                .px_4()
                .gap_3()
                .bg(cx.theme().secondary)
                .rounded_tl(corner)
                .rounded_tr(corner)
                .border_b_1()
                .border_color(border)
                .when(view.data_create_drafts.is_empty(), |row| {
                    row.child(div().flex_1().min_w_0())
                })
                .children(
                    view.data_create_drafts
                        .iter()
                        .enumerate()
                        .map(|(ix, draft)| {
                            let delete_shell = shell.clone();
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().muted_foreground)
                                        .child(SharedString::from(draft.name.clone())),
                                )
                                .child(
                                    Button::new(("wristband-data-draft-delete", ix))
                                        .ghost()
                                        .small()
                                        .flex_shrink_0()
                                        .cursor_pointer()
                                        .icon(CatalogIcon::Trash)
                                        .accessibility_label(control_label("projects.table.delete"))
                                        .tooltip(control_label("projects.table.delete"))
                                        .on_click(move |_, _, cx| {
                                            delete_shell.update(cx, |this, cx| {
                                                this.remove_data_create_draft(ix, cx)
                                            });
                                        }),
                                )
                        }),
                );
            div()
                .id("wristband-data-create-columns")
                .test_support()
                .w_full()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(border)
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(header)
                .when(view.data_create_drafts.is_empty(), |table| {
                    table.child(
                        div()
                            .id("wristband-data-create-columns-empty")
                            .test_support()
                            .h(rems(6.25))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .text_color(muted)
                            .child(control_label("projects.detail.noColumns")),
                    )
                })
                .children(sample_rows.into_iter().enumerate().map(|(ix, row)| {
                    div()
                        .flex()
                        .items_center()
                        .h_10()
                        .px_4()
                        .gap_3()
                        .when(ix > 0, |row| row.border_t_1().border_color(border))
                        .children(row.into_iter().map(|cell| {
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .text_color(fg)
                                .child(cell)
                        }))
                }))
                .when(
                    remaining > 0 && !view.data_create_drafts.is_empty(),
                    |table| {
                        table.child(
                            div()
                                .px_4()
                                .py_2()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(control_label_n("projects.detail.moreRows", remaining)),
                        )
                    },
                )
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(field(
                control_label("projects.panel.name"),
                view.data_column_name_input,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .w_full()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(fg)
                            .child(control_label("projects.detail.kindUid")),
                    )
                    .child(kind_group),
            )
            .when(view.data_create_kind == DataCreateKind::Uid, |this| {
                this.child(field(
                    control_label("projects.detail.uidPrefix"),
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
                        control_label("projects.detail.sequencePrefix"),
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
                div().flex().items_center().justify_end().gap_2().child(
                    Button::new("wristband-data-add-column")
                        .outline()
                        .cursor_pointer()
                        .label(control_label("projects.detail.addColumn"))
                        .on_click(move |_, window, cx| {
                            add_column_shell
                                .update(cx, |this, cx| this.add_data_column_from_form(window, cx));
                        }),
                ),
            )
            .child(draft_table)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("wristband-data-create-cancel")
                            .outline()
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
                            .cursor_pointer()
                            .label(control_label("projects.detail.confirmGenerate"))
                            .on_click(move |_, window, cx| {
                                create_shell.update(cx, |this, cx| {
                                    this.create_data_from_form(window, cx);
                                });
                            }),
                    ),
            )
    } else if let Some(data) = view.detail_data.filter(|data| data.source.is_some()) {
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
            .gap_3()
            .child(detail_value(
                cx,
                control_label("projects.detail.source"),
                source_label,
                false,
            ))
            .child(detail_value(
                cx,
                control_label("dashboard.wristbands"),
                SharedString::from(i18n::count_format(Lang::En, f64::from(data.row_count))),
                false,
            ))
            .child(detail_value(
                cx,
                control_label("projects.detail.columns"),
                SharedString::from(i18n::count_format(Lang::En, data.columns.len() as f64)),
                true,
            ))
            .when(data.row_count > 0, |body| {
                body.child(
                    div()
                        .flex()
                        .justify_end()
                        .text_xs()
                        .text_color(muted)
                        .child(tables::page_controls(
                            "data",
                            view.data_page,
                            data.row_count as usize,
                            shell,
                            Shell::set_data_page,
                        )),
                )
                .child(data_table(view, data, cx, shell))
            })
    } else if locked {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .py_6()
            .child(Icon::new(CatalogIcon::Lock).large().text_color(muted))
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(control_label("projects.detail.locked")),
            )
    } else {
        div()
            .text_sm()
            .text_color(muted)
            .child(control_label("projects.detail.dropData"))
            .child(div().child(control_label("projects.detail.createDesc")))
    };

    let error_row = |body: gpui_kit::Div| {
        body.when(view.data_error.is_some(), |this| {
            this.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(SharedString::from(
                        view.data_error.expect("data error present").to_owned(),
                    )),
            )
        })
    };

    if is_empty {
        return error_row(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .w_full()
                .flex_1()
                .min_h_0()
                .when(!locked, |body| {
                    body.on_drop::<ExternalPaths>(move |paths, _, cx| {
                        if let Some(path) = paths.0.first() {
                            let path = path.to_string_lossy().into_owned();
                            drop_shell.update(cx, |this, cx| this.handle_data_path(path, cx));
                        }
                    })
                }),
        )
        .child(
            div()
                .id("wristband-data-dropzone")
                .test_support()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .w_full()
                .flex_1()
                .min_h(rems(12.))
                .child(
                    div()
                        .id("wristband-data-drop-icon")
                        .test_support()
                        .child(Icon::new(CatalogIcon::FileUp).large().text_color(muted)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .id("wristband-data-drop-title")
                                .test_support()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(fg)
                                .child(control_label("projects.detail.dropData")),
                        )
                        .child(
                            div()
                                .id("wristband-data-drop-hint")
                                .test_support()
                                .text_sm()
                                .text_color(muted)
                                .child(control_label("projects.detail.createDesc")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .child(
                            Button::new("wristband-data-choose")
                                .outline()
                                .label(control_label("projects.detail.chooseFile"))
                                .accessibility_label(control_label("projects.detail.chooseFile"))
                                .tooltip(control_label("projects.detail.chooseFile"))
                                .disabled(locked)
                                .when(!locked, |button| button.cursor_pointer())
                                .on_click(move |_, _, cx| {
                                    choose_zone_shell.update(cx, |this, cx| {
                                        this.choose_wristband_file(WristbandFile::Data, cx)
                                    });
                                }),
                        )
                        .child(
                            Button::new("wristband-data-create-open")
                                .outline()
                                .cursor_pointer()
                                .label(control_label("projects.detail.generateData"))
                                .on_click(move |_, _, cx| {
                                    create_zone_shell
                                        .update(cx, |this, cx| this.open_data_create(cx));
                                }),
                        ),
                ),
        )
        .into_any_element();
    }

    error_row(
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .when(!locked, |body| {
                body.on_drop::<ExternalPaths>(move |paths, _, cx| {
                    if let Some(path) = paths.0.first() {
                        let path = path.to_string_lossy().into_owned();
                        drop_shell.update(cx, |this, cx| this.handle_data_path(path, cx));
                    }
                })
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(fg)
                            .child(control_label("projects.detail.data")),
                    )
                    .child(header_actions),
            ),
    )
    .child(body)
    .into_any_element()
}

impl Shell {
    pub(super) fn load_wristband_rows(&mut self) {
        self.detail_rows.clear();
        self.data_page = 0;
        self.set_data_page(0);
    }

    fn set_data_page(&mut self, page: usize) {
        let Some(data) = self
            .detail_data
            .as_ref()
            .filter(|data| data.source.is_some())
        else {
            return;
        };
        let page = page.min(TableState::last_page(data.row_count as usize));
        let limit = tables::PAGE_SIZE as u32;
        match self
            .service
            .data_rows(&data.wristband_id, page as u32 * limit, limit)
        {
            Ok(result) => {
                self.data_page = page;
                self.detail_rows = result.rows;
                self.data_error = None;
            }
            Err(error) => self.data_error = Some(i18n::translate_error(&error, Lang::En)),
        }
    }

    fn edit_data_cell(&self, no: u32, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(data) = self.detail_data.as_ref().filter(|data| !data.locked) else {
            return;
        };
        let Some(record) = self.detail_rows.iter().find(|record| record.no == no) else {
            return;
        };
        let id = data.wristband_id.clone();
        let column = data.columns[index].name.clone();
        let previous = record.cells.get(index).cloned().unwrap_or_default();
        let title = i18n::translate(
            Lang::En,
            "data.cell.edit",
            &[
                ("column", i18n::P::S(&column)),
                ("row", i18n::P::N(no.into())),
            ],
        );
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).default_value(previous.clone());
            input.select_all(window, cx);
            input
        });
        let shell = cx.entity();
        let failure = Rc::new(RefCell::new(None::<String>));
        window.open_dialog(cx, move |dialog, window, cx| {
            let shell = shell.clone();
            let id = id.clone();
            let column = column.clone();
            let previous = previous.clone();
            let input = input.clone();
            let failure = failure.clone();
            let error = failure.borrow().clone();
            dialog
                .entrance(DialogEntrance::Fade)
                .centered()
                .title(title.clone())
                .child(
                    InputGroup::new("data-cell-input")
                        .invalid(error.is_some())
                        .input(Input::new(&input).aria_label(title.clone())),
                )
                .when_some(error, |dialog, message| {
                    dialog.child(
                        div()
                            .id("data-cell-error")
                            .test_support()
                            .role(gpui_kit::Role::Alert)
                            .aria_label(message.clone())
                            .text_sm()
                            .text_color(cx.theme().danger)
                            .child(message),
                    )
                })
                .footer(
                    DialogFooter::new()
                        .child(dialog_action_button(
                            Button::new("data-cell-cancel").label(control_label("common.cancel")),
                            "data-cancel-focus",
                            Cancel,
                            window,
                            cx,
                        ))
                        .child(dialog_action_button(
                            Button::new("data-cell-save")
                                .primary()
                                .label(control_label("common.save")),
                            "data-confirm-focus",
                            Confirm { secondary: false },
                            window,
                            cx,
                        )),
                )
                .on_ok(move |_, window, cx| {
                    let value = input.read(cx).value();
                    shell.update(cx, |s, cx| {
                        if s.open_wristband.as_deref() != Some(&id) {
                            return true;
                        }
                        match s
                            .service
                            .update_data_cell(&id, no, &column, &previous, &value)
                        {
                            Ok(()) => {
                                s.set_data_page(s.data_page);
                                s.refresh_canvas_preview();
                                cx.notify();
                                true
                            }
                            Err(error) => {
                                *failure.borrow_mut() =
                                    Some(i18n::translate_error(&error, Lang::En));
                                window.focus(&input.focus_handle(cx), cx);
                                window.refresh();
                                false
                            }
                        }
                    })
                })
        });
    }

    pub(super) fn handle_data_path(&mut self, path: String, cx: &mut Context<Self>) {
        match self.service.preview_data_file(&path) {
            Ok(preview) => {
                self.pending_data = Some(PendingDataImport { preview, path });
                self.data_error = None;
            }
            Err(error) => {
                self.pending_data = None;
                self.data_error = Some(i18n::translate_error(&error, Lang::En));
            }
        }
        cx.notify();
    }

    fn set_data_header(&mut self, has_header: bool, cx: &mut Context<Self>) {
        if let Some(pending) = &mut self.pending_data {
            pending.preview.set_header_row(has_header);
        }
        cx.notify();
    }

    pub(super) fn confirm_import_data(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        let Some(pending) = self.pending_data.as_ref() else {
            return;
        };
        if pending.preview.data_row_count() == 0 {
            return;
        }
        match self
            .service
            .import_data_file(&id, &pending.path, pending.preview.has_header)
        {
            Ok(data) => self.show_committed_data(data),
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
        self.generator_error = None;
        self.data_create_open = true;
        self.data_create_drafts.clear();
        self.data_error = None;
        cx.notify();
    }

    fn close_data_create(&mut self, cx: &mut Context<Self>) {
        self.data_create_open = false;
        self.data_create_drafts.clear();
        self.data_error = None;
        cx.notify();
    }

    pub(super) fn set_data_create_kind(&mut self, kind: DataCreateKind, cx: &mut Context<Self>) {
        self.generator_error = None;
        self.data_error = None;
        self.data_create_kind = kind;
        cx.notify();
    }

    /// The column the form currently describes, validating each field the
    /// way creation always has. `None` leaves the offending field focused
    /// with its error shown.
    fn column_input_from_form(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<ColumnInput> {
        let name = self
            .data_column_name_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        self.generator_error = None;
        self.data_error = None;
        if name.is_empty() {
            self.generator_error = Some("projects.panel.nameRequired");
            window.focus(&self.data_column_name_input.focus_handle(cx), cx);
            cx.notify();
            return None;
        }
        let prefix = self.data_prefix_input.read(cx).value().trim().to_owned();
        // Mirrors the dataset service rule (at most 4 uppercase letters or
        // digits) so Add column and Create Data report one field error.
        let prefix_ok = prefix.chars().count() <= 4
            && prefix
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
        if self.data_create_kind != DataCreateKind::Static && !prefix_ok {
            self.generator_error = Some("error.data.prefix");
            window.focus(&self.data_prefix_input.focus_handle(cx), cx);
            cx.notify();
            return None;
        }
        let number = |input: &Entity<InputState>, range: std::ops::RangeInclusive<u32>, key| {
            input
                .read(cx)
                .value()
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|n| range.contains(n))
                .ok_or((input.clone(), key))
        };
        let kind = (|| {
            Ok(match self.data_create_kind {
                DataCreateKind::Uid => ColumnKindDto::Uid {
                    prefix,
                    length: number(&self.data_length_input, 4..=10, "error.data.hexLength")?,
                },
                DataCreateKind::Sequential => ColumnKindDto::Sequential {
                    prefix,
                    digits: number(&self.data_digits_input, 1..=6, "error.data.digits")?,
                    start: number(
                        &self.data_start_input,
                        0..=999_999,
                        "error.data.firstNumber",
                    )?,
                },
                DataCreateKind::Static => ColumnKindDto::Static {
                    value: self.data_value_input.read(cx).value().trim().to_owned(),
                },
            })
        })();
        match kind {
            Ok(kind) => Some(ColumnInput { name, kind }),
            Err((field, key)) => {
                self.generator_error = Some(key);
                window.focus(&field.focus_handle(cx), cx);
                cx.notify();
                None
            }
        }
    }

    pub(super) fn add_data_column_from_form(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(column) = self.column_input_from_form(window, cx) else {
            return;
        };
        self.data_create_drafts.push(column);
        self.data_column_name_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        window.focus(&self.data_column_name_input.focus_handle(cx), cx);
        cx.notify();
    }

    fn remove_data_create_draft(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.data_create_drafts.len() {
            self.data_create_drafts.remove(ix);
        }
        cx.notify();
    }

    pub(super) fn create_data_from_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        if self.data_create_drafts.is_empty() {
            self.data_error = Some(control_label("projects.detail.addColumnFirst").to_string());
            window.focus(&self.data_column_name_input.focus_handle(cx), cx);
            cx.notify();
            return;
        }
        self.generator_error = None;
        self.data_error = None;
        match self
            .service
            .create_data(&id, self.data_create_drafts.clone(), None)
        {
            Ok(data) => self.show_committed_data(data),
            Err(error) => self.data_error = Some(i18n::translate_error(&error, Lang::En)),
        }
        cx.notify();
    }

    fn show_committed_data(&mut self, data: DataDto) {
        if let Some(band) = self
            .wristbands
            .iter_mut()
            .find(|w| w.id == data.wristband_id)
            && let Ok(updated) = self.service.get_wristband(&band.id)
        {
            *band = updated;
        }
        self.detail_data = Some(data);
        self.pending_data = None;
        self.data_create_open = false;
        self.data_create_drafts.clear();
        self.data_error = None;
        self.load_wristband_rows();
        self.refresh_canvas_preview();
    }
}
