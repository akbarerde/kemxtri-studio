use super::*;
use gpui_kit::Task;
use kemxtri_dataset::{CodeStatusDto, CodeTotalsDto};
use kemxtri_host::workflows::history::{CodeSearchDto, HistoryRunDto};

enum Data {
    Registry(CodeTotalsDto, CodeSearchDto),
    History(Vec<HistoryRunDto>),
}

pub(super) struct Records {
    service: Service,
    section: SidebarSection,
    input: Entity<InputState>,
    query: String,
    data: Option<Result<Data, String>>,
    page: usize,
    load: Option<Task<()>>,
    _submit: Subscription,
}

impl Records {
    pub(super) fn new(service: Service, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(control_label("registry.searchPlaceholder"))
        });
        let submit = cx.subscribe(&input, |this, _, event, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.open(SidebarSection::CodeRegistry, cx);
            }
        });
        Self {
            service,
            input,
            query: String::new(),
            section: SidebarSection::Projects,
            data: None,
            page: 0,
            load: None,
            _submit: submit,
        }
    }

    pub(super) fn open(&mut self, section: SidebarSection, cx: &mut Context<Self>) {
        self.load = None;
        self.section = section;
        self.data = None;
        self.page = 0;
        if !matches!(
            section,
            SidebarSection::CodeRegistry | SidebarSection::History
        ) {
            return;
        }
        self.query = self.input.read(cx).value().trim().to_owned();
        let service = self.service.clone();
        let query = self.query.clone();
        let history = section == SidebarSection::History;
        self.load = Some(cx.spawn(async move |this, cx| {
            let data = cx
                .background_executor()
                .spawn(async move {
                    if history {
                        service.export_history().map(Data::History)
                    } else {
                        service.code_totals().and_then(|totals| {
                            service
                                .search_codes(&query)
                                .map(|found| Data::Registry(totals, found))
                        })
                    }
                })
                .await
                .map_err(|error| i18n::translate_error(&error, Lang::En));
            this.update(cx, |this, cx| {
                this.data = Some(data);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }
}

fn record(
    id: String,
    primary: String,
    detail: String,
    status: SharedString,
    code: bool,
    cx: &App,
) -> impl IntoElement {
    div()
        .id(SharedString::from(id))
        .test_support()
        .role(gpui_kit::Role::Group)
        .aria_label(SharedString::from(format!(
            "{primary} · {status} · {detail}"
        )))
        .flex()
        .items_center()
        .gap_3()
        .py_3()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(rems(0.8125))
                        .font_weight(FontWeight::MEDIUM)
                        .when(code, |text| {
                            text.font_family(cx.theme().mono_font_family.clone())
                        })
                        .child(primary),
                )
                .when(!detail.is_empty(), |row| {
                    row.child(
                        div()
                            .text_xs()
                            .font_features(crate::theme::tabular_numbers())
                            .text_color(cx.theme().muted_foreground)
                            .child(detail),
                    )
                }),
        )
        .child(status_badge(status, cx.theme().muted_foreground))
}

fn records_empty(title: SharedString, description: SharedString, cx: &App) -> impl IntoElement {
    Empty::new()
        .flex_none()
        .border_1()
        .bg(cx.theme().group_box)
        .header(
            EmptyHeader::new()
                .title(EmptyTitle::new().child(title))
                .description(EmptyDescription::new().child(description)),
        )
}

impl Render for Records {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut page = div()
            .id("records-page")
            .test_support()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                page_heading(
                    "records",
                    control_label(self.section.title_key()),
                    control_label(self.section.description_key()),
                    cx,
                )
                .id("records-heading")
                .test_support(),
            )
            .p_6()
            .flex()
            .flex_col()
            .gap_4();
        if self.section == SidebarSection::CodeRegistry {
            page = page.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        search_field(&self.input, control_label("registry.search"), false, cx)
                            .id("registry-query")
                            .test_support()
                            .flex_1(),
                    )
                    .child(
                        Button::new("registry-search")
                            .cursor_pointer()
                            .outline()
                            .label(control_label("registry.search"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open(SidebarSection::CodeRegistry, cx)
                            })),
                    ),
            );
        }
        match &self.data {
            None => page.child(control_label("app.loading")),
            Some(Err(error)) => page
                .child(div().text_color(cx.theme().danger).child(error.clone()))
                .child(
                    Button::new("records-retry")
                        .cursor_pointer()
                        .outline()
                        .label(control_label("common.retry"))
                        .on_click(cx.listener(|this, _, _, cx| this.open(this.section, cx))),
                ),
            Some(Ok(Data::Registry(totals, found))) => {
                page = page.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(i18n::translate(
                            Lang::En,
                            "gpui.registry.totals",
                            &[
                                ("active", i18n::P::N(totals.active.into())),
                                ("retired", i18n::P::N(totals.retired.into())),
                            ],
                        )),
                );
                if self.query.is_empty() {
                    return page.child(records_empty(
                        control_label("registry.findTitle"),
                        control_label("registry.searchHelp"),
                        cx,
                    ));
                }
                if found.matches.is_empty() {
                    return page.child(records_empty(
                        control_label("registry.noMatchTitle"),
                        control_label_with("registry.noMatch", "query", &self.query),
                        cx,
                    ));
                }
                page.child(
                    div()
                        .flex()
                        .flex_col()
                        .children(found.matches.iter().map(|item| {
                            let status = match item.status {
                                CodeStatusDto::Active => "registry.active",
                                CodeStatusDto::Retired => "registry.retired",
                            };
                            let mut parts = Vec::new();
                            parts.extend(
                                [item.project_name.clone(), item.wristband_name.clone()]
                                    .into_iter()
                                    .flatten(),
                            );
                            if let Some(row) = item.row {
                                parts.push(control_label_n_row(row));
                            }
                            record(
                                format!("issued-code-{}", item.code),
                                item.code.clone(),
                                parts.join(" · "),
                                control_label(status),
                                true,
                                cx,
                            )
                        })),
                )
                .when(found.more, |p| {
                    p.child(control_label("gpui.registry.moreMatches"))
                })
            }
            Some(Ok(Data::History(runs))) => {
                if runs.is_empty() {
                    return page.child(records_empty(
                        control_label("history.emptyTitle"),
                        control_label("history.emptyDescription"),
                        cx,
                    ));
                }
                const PAGE_SIZE: usize = 20;
                page.child(
                    div().flex().flex_col().children(
                        runs.iter()
                            .skip(self.page * PAGE_SIZE)
                            .take(PAGE_SIZE)
                            .map(|run| {
                                let scope = match run.scope {
                                    ScopeDto::All => "history.scope.all",
                                    ScopeDto::NewRows => "history.scope.newRows",
                                    ScopeDto::Reprint => "history.scope.reprint",
                                };
                                record(
                                    format!("history-run-{}", run.id),
                                    format!("{} · {}", run.project_name, run.wristband_name),
                                    format!(
                                        "{} · {} {}–{} · {} {}–{}",
                                        i18n::day_month(run.generated_at_ms, Lang::En),
                                        control_label("history.sheets"),
                                        run.first_sheet,
                                        run.last_sheet,
                                        control_label("history.rows"),
                                        run.first_row,
                                        run.last_row
                                    ),
                                    control_label(scope),
                                    false,
                                    cx,
                                )
                            }),
                    ),
                )
                .when(runs.len() > PAGE_SIZE, |p| {
                    p.child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                Button::new("runs-previous")
                                    .outline()
                                    .label(control_label("table.previousPage"))
                                    .disabled(self.page == 0)
                                    .when(self.page > 0, |button| button.cursor_pointer())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.page = this.page.saturating_sub(1);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("runs-next")
                                    .outline()
                                    .label(control_label("table.nextPage"))
                                    .disabled(self.page + 1 >= runs.len().div_ceil(PAGE_SIZE))
                                    .when(
                                        self.page + 1 < runs.len().div_ceil(PAGE_SIZE),
                                        |button| button.cursor_pointer(),
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.page += 1;
                                        cx.notify();
                                    })),
                            ),
                    )
                })
            }
        }
    }
}

fn control_label_n_row(row: u32) -> String {
    i18n::translate(
        Lang::En,
        "gpui.registry.rowNumber",
        &[("row", i18n::P::N(row.into()))],
    )
}
