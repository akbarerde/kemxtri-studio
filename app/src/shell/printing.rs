use super::*;

pub(super) fn render(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let paper: Hsla = gpui_kit::rgb(0xffffff).into();
    let ink: Hsla = gpui_kit::rgb(0x18181b).into();
    // The imposed sheet at full content width; its height follows the
    // engine's sheet ratio (455 x 315 mm) and the step scrolls when the
    // sheet is taller than the window.
    let total_sheets = view.merge_plan.map(|plan| plan.sheets_all).unwrap_or(0);
    let last_sheet = total_sheets.saturating_sub(1) as usize;
    let current_sheet = view.preview_sheet.min(last_sheet);
    let nav_shell = shell.clone();
    let page_buttons = [
        (
            "first",
            "table.firstPage",
            CatalogIcon::ChevronsLeft,
            0usize,
            current_sheet == 0,
        ),
        (
            "prev",
            "table.previousPage",
            CatalogIcon::ChevronLeft,
            current_sheet.saturating_sub(1),
            current_sheet == 0,
        ),
        (
            "next",
            "table.nextPage",
            CatalogIcon::ChevronRight,
            last_sheet.min(current_sheet + 1),
            current_sheet >= last_sheet,
        ),
        (
            "last",
            "table.lastPage",
            CatalogIcon::ChevronsRight,
            last_sheet,
            current_sheet >= last_sheet,
        ),
    ]
    .map(|(id, key, icon, target, at_limit)| {
        let shell = nav_shell.clone();
        let disabled = at_limit || view.merge_plan.is_none() || view.print_busy;
        Button::new(SharedString::from(format!("preview-page-{id}")))
            .small()
            .icon(icon)
            .accessibility_label(control_label(key))
            .tooltip(control_label(key))
            .disabled(disabled)
            .when(!disabled, |button| button.cursor_pointer())
            .on_click(move |_, _, cx| {
                shell.update(cx, |this, cx| this.set_preview_page(target, cx));
            })
    });
    let page_label = i18n::translate(
        Lang::En,
        "table.page",
        &[
            ("page", i18n::P::N((current_sheet + 1) as f64)),
            ("pages", i18n::P::N((last_sheet + 1) as f64)),
        ],
    );

    div()
        .flex()
        .flex_col()
        .gap_4()
        .w_full()
        .child(
            div()
                .id("merge-preview-area")
                .test_support()
                .w_full()
                .child(
                    div()
                        .id("merge-preview-sheet")
                        .test_support()
                        .w_full()
                        .aspect_ratio(455.0 / 315.0)
                        .rounded(crate::theme::RADIUS)
                        .bg(paper)
                        .shadow_md()
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when_some(view.merge_preview, |this, image| {
                            this.child(
                                img(ImageSource::Image(image.clone()))
                                    .w_full()
                                    .h_full()
                                    .object_fit(ObjectFit::Fill),
                            )
                        })
                        .when(view.merge_preview.is_none(), |this| {
                            this.child(
                                div()
                                    .id("merge-preview-empty")
                                    .test_support()
                                    .px_4()
                                    .text_sm()
                                    .text_color(ink)
                                    .child(control_label(
                                        view.merge_plan
                                            .and_then(|p| p.missing_input)
                                            .unwrap_or("print.previewUnavailable"),
                                    )),
                            )
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap_3()
                .w_full()
                .child(
                    div()
                        .id("preview-page-label")
                        .test_support()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(page_label),
                )
                .child(div().flex().gap_1().children(page_buttons)),
        )
}

impl Shell {
    /// The Preview step panel: plan details, reprint, problems and the
    /// Generate commit in a footer bar, like the project form panel.
    pub(super) fn render_preview_panel(&self, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
        let fg = cx.theme().foreground;
        let border = cx.theme().border;
        let merge_shell = shell.clone();
        let reprint_shell = shell.clone();
        let busy = self.printing.is_some();
        let reprint_sheets = self
            .merge_plan
            .as_ref()
            .and_then(|plan| plan.reprint_sheets);
        let ready = self
            .merge_plan
            .as_ref()
            .is_some_and(|p| p.missing_input.is_none())
            && self.merge_problems.is_empty()
            && self.merge_preview.is_some()
            && !busy;
        let merge_error = self.merge_error.clone().or_else(|| {
            self.open_wristband
                .as_ref()
                .and_then(|id| self.print_outcomes.get(id)?.as_ref().err().cloned())
        });
        let merge_result = self
            .open_wristband
            .as_ref()
            .and_then(|id| self.print_outcomes.get(id)?.as_ref().ok().cloned());

        let mut details = div().flex().flex_col().gap_4().child(
            div()
                .font_family(crate::theme::display_font())
                .text_size(rems(1.125))
                .line_height(rems(1.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .child(control_label("wizard.previewMerge")),
        );
        if let Some(plan) = self.merge_plan.as_ref() {
            let counts = [
                ("canvas.rows", plan.row_count),
                ("canvas.sheets", plan.sheets_all),
            ];
            let outputs = [
                (
                    "preview-pdf-name",
                    "print.pdf",
                    format!("{}.pdf", plan.file_base),
                ),
                (
                    "preview-data-name",
                    "print.dataFile",
                    format!("{}.{}", plan.file_base, plan.data_extension),
                ),
            ];
            details = details
                .child(div().flex().gap_2().children(counts.map(|(key, value)| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().secondary)
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(control_label(key)),
                        )
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .font_features(crate::theme::tabular_numbers())
                                .child(i18n::count_format(Lang::En, value.into())),
                        )
                })))
                .children(outputs.map(|(id, key, file)| {
                    let file = SharedString::from(file);
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(control_label(key)),
                        )
                        .child(
                            div()
                                .id(id)
                                .test_support()
                                .role(gpui_kit::Role::Group)
                                .aria_label(file.clone())
                                .text_sm()
                                .truncate()
                                .text_ellipsis_middle()
                                .child(file.clone())
                                .tooltip(move |window, cx| {
                                    Tooltip::new(file.clone()).build(window, cx)
                                }),
                        )
                }));
            if let Some(key) = plan.missing_input.filter(|_| self.merge_preview.is_some()) {
                details = details.child(div().text_sm().child(control_label(key)));
            }
        }
        if let Some(max) = reprint_sheets {
            let label = i18n::translate(
                Lang::En,
                "print.sheetNumber",
                &[("max", i18n::P::N(max.into()))],
            );
            details = details.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(div().text_sm().child(label.clone()))
                    .child(
                        div()
                            .w(rems(5.5))
                            .child(Input::new(&self.reprint_sheet_input).aria_label(label)),
                    )
                    .child(
                        Button::new("wristband-reprint-sheet")
                            .primary()
                            .label(control_label("print.reprintSheet"))
                            .disabled(!ready)
                            .when(ready, |button| button.cursor_pointer())
                            .on_click(move |_, _, cx| {
                                reprint_shell
                                    .update(cx, |this, cx| this.run_merge(ScopeDto::Reprint, cx))
                            }),
                    ),
            );
        }
        if !self.merge_problems.is_empty() {
            details = details.child(div().flex().flex_col().gap_0p5().children(
                self.merge_problems.iter().take(3).map(|problem| {
                    div()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(SharedString::from(i18n::translate_message(
                            problem,
                            Lang::En,
                        )))
                }),
            ));
        }
        if let Some(error) = &merge_error {
            details = details.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(SharedString::from(error.clone())),
            );
        }
        if let Some(result) = &merge_result {
            details = details.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().success)
                    .child(SharedString::from(result.clone())),
            );
        }

        div()
            .id("preview-panel")
            .test_support()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("preview-panel-scroll")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(details.p_4().w_full()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .w_full()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(border)
                    .bg(cx.theme().group_box)
                    .child(
                        Button::new("wristband-merge-run")
                            .when(reprint_sheets.is_none(), |button| button.primary())
                            .when(reprint_sheets.is_some(), |button| button.outline())
                            .when(ready, |button| button.cursor_pointer())
                            .label(control_label(if busy {
                                "print.inProgress"
                            } else if reprint_sheets.is_some() {
                                "print.allSheets"
                            } else {
                                "gpui.generate.start"
                            }))
                            .disabled(!ready)
                            .on_click(move |_, _, cx| {
                                merge_shell
                                    .update(cx, |this, cx| this.run_merge(ScopeDto::All, cx));
                            }),
                    ),
            )
    }

    /// Show imposed sheet `sheet` (zero-based) of the current plan.
    pub(super) fn set_preview_page(&mut self, sheet: usize, cx: &mut Context<Self>) {
        if self.printing.is_some() {
            return;
        }
        let Some(plan) = self.merge_plan.as_ref() else {
            return;
        };
        if plan.sheets_all == 0 {
            return;
        }
        let target = sheet.min(plan.sheets_all as usize - 1);
        if target == self.preview_sheet {
            return;
        }
        self.preview_sheet = target;
        self.refresh_merge_preview();
        cx.notify();
    }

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
        // Keep the selected sheet inside the plan the refresh just read.
        let sheets = self
            .merge_plan
            .as_ref()
            .map(|plan| plan.sheets_all)
            .unwrap_or(0);
        self.preview_sheet = if sheets == 0 {
            0
        } else {
            self.preview_sheet.min(sheets as usize - 1)
        };
        let rows = self
            .detail_data
            .as_ref()
            .map(|data| data.row_count)
            .unwrap_or(0);
        if rows > 0 {
            // The sheet as it prints: sheet_preview renders the imposed
            // sheet whose first row is (sheet - 1) * SLOTS_PER_SHEET + 1,
            // the same capacity the plan's sheet count uses.
            let sheet_no = self.preview_sheet as u32 + 1;
            match self
                .service
                .sheet_preview(&id, sheet_no, 1600, self.canvas_saved.clone())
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
