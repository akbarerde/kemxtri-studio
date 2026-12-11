use super::*;

pub(super) fn render(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let border = cx.theme().border;
    let merge_shell = shell.clone();
    let reprint_shell = shell.clone();
    let reprint_sheets = view.merge_plan.and_then(|plan| plan.reprint_sheets);
    let ready = view.merge_plan.is_some_and(|p| p.missing_input.is_none())
        && view.merge_problems.is_empty()
        && view.merge_preview.is_some()
        && !view.print_busy;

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
                                    .unwrap_or("print.previewUnavailable"),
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
                    .child(detail_value(
                        cx,
                        control_label("canvas.rows"),
                        SharedString::from(i18n::count_format(Lang::En, f64::from(plan.row_count))),
                        false,
                    ))
                    .child(detail_value(
                        cx,
                        control_label("canvas.sheets"),
                        SharedString::from(i18n::count_format(
                            Lang::En,
                            f64::from(plan.sheets_all),
                        )),
                        false,
                    ))
                    .child(detail_value(
                        cx,
                        control_label("print.pdf"),
                        SharedString::from(format!("{}.pdf", plan.file_base)),
                        false,
                    ))
                    .child(detail_value(
                        cx,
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

impl Shell {
    pub(super) fn refresh_merge_preview(&mut self) {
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
                    if this.section != SidebarSection::Projects {
                        this.records.update(cx, |r, cx| r.open(this.section, cx));
                    }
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
}
