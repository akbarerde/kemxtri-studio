use super::*;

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
                .h_9()
                .px_3()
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
                .h_8()
                .px_3()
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
                    .px_3()
                    .py_2()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(control_label_n("projects.detail.moreRows", remaining)),
            )
        })
}

pub(super) fn render(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let choose_shell = shell.clone();
    let create_open_shell = shell.clone();
    let drop_shell = shell.clone();
    let import_shell = shell.clone();
    let cancel_shell = shell.clone();
    let header_shell = shell.clone();
    let create_cancel_shell = shell.clone();
    let create_shell = shell.clone();

    let locked = view.canvas_locked;
    let has_data = view.detail_data.and_then(|data| data.source).is_some();

    let field = |label: SharedString, input: &Entity<InputState>| {
        let error = view.generator_error.filter(|key| match *key {
            "error.data.hexLength" => input == view.data_length_input,
            "error.data.digits" => input == view.data_digits_input,
            "error.data.firstNumber" => input == view.data_start_input,
            "projects.panel.nameRequired" => input == view.data_column_name_input,
            _ => false,
        });
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .child(div().text_xs().text_color(muted).child(label.clone()))
            .child(
                InputGroup::new(ElementId::View(input.entity_id()))
                    .small()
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
                        .text_xs()
                        .text_color(cx.theme().danger)
                        .child(control_label(key)),
                )
            })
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
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .icon(CatalogIcon::Plus)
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
            .gap(px(12.))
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
            .gap(px(12.))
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
            .when(!view.detail_rows.is_empty(), |body| {
                body.child(data_sample(
                    data.columns.iter().map(|c| c.name.as_str()),
                    view.detail_rows
                        .iter()
                        .map(|r| r.cells.as_slice())
                        .collect(),
                    data.row_count,
                    cx,
                ))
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
        div()
            .text_sm()
            .text_color(muted)
            .child(control_label("projects.detail.dropData"))
            .child(div().child(control_label("projects.detail.createDesc")))
    };

    div()
        .flex()
        .flex_col()
        .gap(px(12.))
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

impl Shell {
    pub(super) fn load_wristband_rows(&mut self) {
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
        self.data_error = None;
        cx.notify();
    }

    fn close_data_create(&mut self, cx: &mut Context<Self>) {
        self.data_create_open = false;
        self.data_error = None;
        cx.notify();
    }

    pub(super) fn set_data_create_kind(&mut self, kind: DataCreateKind, cx: &mut Context<Self>) {
        self.generator_error = None;
        self.data_error = None;
        self.data_create_kind = kind;
        cx.notify();
    }

    pub(super) fn create_data_from_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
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
            return;
        }
        let prefix = self.data_prefix_input.read(cx).value().trim().to_owned();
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
        let kind = match kind {
            Ok(kind) => kind,
            Err((field, key)) => {
                self.generator_error = Some(key);
                window.focus(&field.focus_handle(cx), cx);
                cx.notify();
                return;
            }
        };
        match self
            .service
            .create_data(&id, vec![ColumnInput { name, kind }], None)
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
        self.data_error = None;
        self.load_wristband_rows();
        self.refresh_canvas_preview();
    }
}
