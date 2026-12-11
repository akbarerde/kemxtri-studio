use super::*;

const PAGE_SIZE: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Column {
    Organizer,
    Description,
    Category,
    Material,
    Quantity,
    Status,
}

impl Column {
    fn label(self) -> SharedString {
        control_label(match self {
            Self::Organizer => "projects.table.organizer",
            Self::Description => "projects.panel.description",
            Self::Category => "error.label.category",
            Self::Material => "projects.table.material",
            Self::Quantity => "projects.table.quantity",
            Self::Status => "projects.table.status",
        })
    }

    fn width(self) -> Option<Pixels> {
        match self {
            Self::Category => Some(px(140.)),
            Self::Quantity => Some(px(100.)),
            Self::Status => Some(px(130.)),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(super) struct TableState {
    pub(super) page: usize,
    pub(super) selected: HashSet<String>,
    hidden: HashSet<Column>,
}

impl TableState {
    pub(super) fn shows(&self, column: Column) -> bool {
        !self.hidden.contains(&column)
    }

    pub(super) fn last_page(total: usize) -> usize {
        total.saturating_sub(1) / PAGE_SIZE
    }

    pub(super) fn visible_rows<'a, T>(&self, rows: &'a [T]) -> &'a [T] {
        let start = self.page.min(Self::last_page(rows.len())) * PAGE_SIZE;
        &rows[start..rows.len().min(start + PAGE_SIZE)]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TableKind {
    Projects,
    Wristbands,
}

impl TableKind {
    pub(super) fn prefix(self) -> &'static str {
        match self {
            Self::Projects => "projects",
            Self::Wristbands => "detail",
        }
    }

    fn columns(self) -> &'static [Column] {
        use Column::*;
        match self {
            Self::Projects => &[Organizer, Material, Quantity, Status],
            Self::Wristbands => &[Description, Category, Material, Quantity, Status],
        }
    }

    fn state_mut(self, shell: &mut Shell) -> &mut TableState {
        match self {
            Self::Projects => &mut shell.project_table,
            Self::Wristbands => &mut shell.wristband_table,
        }
    }

    pub(super) fn actions(self, state: &TableState, shell: &Entity<Shell>) -> gpui_kit::Div {
        let prefix = self.prefix();
        let menu_shell = shell.clone();
        let hidden = state.hidden.clone();
        let columns = Button::new(SharedString::from(format!("{prefix}-customize-columns")))
            .outline()
            .small()
            .icon(CatalogIcon::Columns3)
            .label(control_label("projects.table.customize"))
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for &column in self.columns() {
                    let shell = menu_shell.clone();
                    menu = menu.item(
                        PopupMenuItem::new(column.label())
                            .checked(!hidden.contains(&column))
                            .on_click(move |_, _, cx| {
                                shell.update(cx, |shell, cx| {
                                    let hidden = &mut self.state_mut(shell).hidden;
                                    if !hidden.remove(&column) {
                                        hidden.insert(column);
                                    }
                                    cx.notify();
                                });
                            }),
                    );
                }
                menu
            });
        div().flex().items_center().gap_2().child(columns).when(
            !state.selected.is_empty(),
            |actions| {
                let shell = shell.clone();
                actions.child(
                    Button::new(SharedString::from(format!("{prefix}-delete")))
                        .small()
                        .outline()
                        .icon(CatalogIcon::Trash)
                        .label(control_label("projects.table.delete"))
                        .on_click(move |_, window, cx| {
                            shell.update(cx, |s, cx| s.request_delete(self, None, window, cx));
                        }),
                )
            },
        )
    }

    pub(super) fn header(
        self,
        state: &TableState,
        ids: Vec<String>,
        cx: &App,
        shell: &Entity<Shell>,
    ) -> impl IntoElement {
        let selected = ids.iter().filter(|id| state.selected.contains(*id)).count();
        let shell = shell.clone();
        let select = Checkbox::new(SharedString::from(format!("{}-select-page", self.prefix())))
            .small()
            .accessibility_label(control_label("table.selectAll"))
            .checked(!ids.is_empty() && selected == ids.len())
            .indeterminate(selected > 0 && selected < ids.len())
            .disabled(ids.is_empty())
            .on_change(move |checked, _, cx| {
                shell.update(cx, |shell, cx| {
                    let selected = &mut self.state_mut(shell).selected;
                    for id in &ids {
                        if *checked {
                            selected.insert(id.clone());
                        } else {
                            selected.remove(id);
                        }
                    }
                    cx.notify();
                });
            });
        let name = match self {
            Self::Projects => "projects.table.project",
            Self::Wristbands => "projects.panel.name",
        };
        div()
            .flex()
            .items_center()
            .h(px(44.))
            .px_4()
            .gap_3()
            .bg(cx.theme().secondary)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(select)
            .child(table_header_cell(control_label(name), None, cx))
            .children(
                self.columns()
                    .iter()
                    .filter(|col| state.shows(**col))
                    .map(|col| table_header_cell(col.label(), col.width(), cx)),
            )
            .child(div().w(px(32.)).flex_shrink_0())
    }

    pub(super) fn row_checkbox(
        self,
        id: &str,
        name: &str,
        checked: bool,
        shell: &Entity<Shell>,
    ) -> Checkbox {
        let shell = shell.clone();
        let id = id.to_owned();
        Checkbox::new(SharedString::from(format!(
            "{}-row-check-{id}",
            self.prefix()
        )))
        .small()
        .accessibility_label(control_label_with("print.selectRow", "name", name))
        .checked(checked)
        .on_change(move |checked, _, cx| {
            shell.update(cx, |shell, cx| {
                let selected = &mut self.state_mut(shell).selected;
                if *checked {
                    selected.insert(id.clone());
                } else {
                    selected.remove(&id);
                }
                cx.notify();
            });
        })
    }

    pub(super) fn footer(
        self,
        state: &TableState,
        total: usize,
        cx: &App,
        shell: &Entity<Shell>,
    ) -> impl IntoElement {
        let last = TableState::last_page(total);
        let page = state.page.min(last);
        let selected = i18n::translate(
            Lang::En,
            "table.selected",
            &[
                ("selected", i18n::P::N(state.selected.len() as f64)),
                ("total", i18n::P::N(total as f64)),
            ],
        );
        let page_label = i18n::translate(
            Lang::En,
            "table.page",
            &[
                ("page", i18n::P::N((page + 1) as f64)),
                ("pages", i18n::P::N((last + 1) as f64)),
            ],
        );
        let prefix = match self {
            Self::Projects => "dashboard",
            Self::Wristbands => "detail",
        };
        let buttons = [
            ("first", "table.firstPage", CatalogIcon::ChevronsLeft, 0),
            (
                "prev",
                "table.previousPage",
                CatalogIcon::ChevronLeft,
                page.saturating_sub(1),
            ),
            (
                "next",
                "table.nextPage",
                CatalogIcon::ChevronRight,
                last.min(page + 1),
            ),
            ("last", "table.lastPage", CatalogIcon::ChevronsRight, last),
        ]
        .map(|(id, key, icon, target)| {
            let shell = shell.clone();
            Button::new(SharedString::from(format!("{prefix}-page-{id}")))
                .small()
                .icon(icon)
                .accessibility_label(control_label(key))
                .tooltip(control_label(key))
                .disabled(target == page)
                .on_click(move |_, _, cx| {
                    shell.update(cx, |shell, cx| {
                        self.state_mut(shell).page = target;
                        cx.notify();
                    })
                })
        });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .px_4()
            .py_2()
            .w_full()
            .border_t_1()
            .border_color(cx.theme().border)
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(selected)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(control_label_n("table.fixedPageSize", PAGE_SIZE as u32))
                    .child(page_label)
                    .child(div().flex().gap_1().children(buttons)),
            )
    }
}
