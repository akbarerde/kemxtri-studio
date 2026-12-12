//! Standalone wristband review fixture for UI tests. No route in Console or Studio.
use super::*;
use gpui_kit::component::tab::{Tab, TabBar};
mod samples;
use samples::ORDERS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Review {
    Pending,
    Revision,
    Approved,
}

#[derive(Debug, PartialEq, Eq)]
struct Design {
    name: &'static str,
    material: &'static str,
    quantity: u32,
    file: &'static str,
    color: u32,
    addons: &'static [&'static str],
    note: &'static str,
    initial: Review,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Order {
    pub(super) id: &'static str,
    placed: &'static str,
    activity: &'static str,
    kind: &'static str,
    organizer: &'static str,
    email: &'static str,
    billing: &'static str,
    shipping: &'static str,
    courier: &'static str,
    payment: &'static str,
    total: &'static str,
    designs: &'static [Design],
}

impl Order {
    fn matches(&self, query: &str) -> bool {
        [self.id, self.organizer, self.activity, self.kind]
            .iter()
            .any(|s| s.to_lowercase().contains(query))
    }

    fn quantity(&self) -> u32 {
        self.designs.iter().map(|d| d.quantity).sum()
    }
}

pub(super) struct Demo {
    order: Option<&'static Order>,
    reviews: Reviews,
}

struct OrderView<'a> {
    reviews: &'a Reviews,
    compact_orders: bool,
}

impl Demo {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            order: None,
            reviews: Reviews::new(window, cx),
        }
    }

    fn open(&mut self, order: Option<&'static Order>, cx: &mut Context<Self>) {
        self.order = order;
        cx.notify();
    }
}

pub(super) struct Reviews {
    decisions: HashMap<(&'static str, usize), Review>,
    filter: usize,
    query: Entity<InputState>,
    _observe: Subscription,
    hidden: HashSet<&'static str>,
}

impl Reviews {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Demo>) -> Self {
        let query =
            cx.new(|cx| InputState::new(window, cx).placeholder(control_label("orders.search")));
        let observe = cx.observe(&query, |_, _, cx| cx.notify());
        Self {
            decisions: HashMap::new(),
            filter: 0,
            query,
            _observe: observe,
            hidden: HashSet::new(),
        }
    }

    fn decision(&self, order: &Order, ix: usize) -> Review {
        self.decisions
            .get(&(order.id, ix))
            .copied()
            .unwrap_or(order.designs[ix].initial)
    }

    fn status(&self, order: &Order) -> Review {
        let mut approved = 0;
        for ix in 0..order.designs.len() {
            match self.decision(order, ix) {
                Review::Revision => return Review::Revision,
                Review::Approved => approved += 1,
                Review::Pending => {}
            }
        }
        if approved > 0 && approved == order.designs.len() {
            Review::Approved
        } else {
            Review::Pending
        }
    }
}

fn badge(status: Review, order: bool, cx: &App) -> impl IntoElement {
    let (key, color) = match status {
        Review::Pending => ("orders.pending", cx.theme().warning),
        Review::Revision => ("orders.revision", cx.theme().danger),
        Review::Approved if order => ("orders.ready", cx.theme().success),
        Review::Approved => ("orders.approved", cx.theme().success),
    };
    let label = control_label(key);
    div()
        .id(if order {
            "order-status"
        } else {
            "design-status"
        })
        .test_support()
        .role(gpui_kit::Role::Group)
        .aria_label(label.clone())
        .flex_shrink_0()
        .child(status_badge(label, color))
}

pub(super) fn demo_label(cx: &App) -> gpui_kit::Div {
    div()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .px_2()
        .py_0p5()
        .rounded(cx.theme().radius_tokens().sm)
        .text_color(cx.theme().info)
        .bg(cx.theme().info.opacity(0.12))
        .child(control_label("orders.demo"))
}

const TABS: [(&str, Option<Review>); 4] = [
    ("orders.all", None),
    ("orders.pending", Some(Review::Pending)),
    ("orders.revision", Some(Review::Revision)),
    ("orders.ready", Some(Review::Approved)),
];
const OPTIONAL: [&str; 4] = [
    "orders.placed",
    "projects.table.organizer",
    "orders.payment",
    "orders.total",
];

pub(super) fn progress(reviews: &Reviews, cx: &App) -> impl IntoElement + use<> {
    let ready = ORDERS
        .iter()
        .filter(|o| reviews.status(o) == Review::Approved)
        .count();
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .w_full()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .child(control_label("orders.ready"))
                .child(format!("{ready} / {}", ORDERS.len())),
        )
        .child(
            div().h_1().rounded_full().bg(cx.theme().muted).child(
                div()
                    .h_full()
                    .rounded_full()
                    .bg(cx.theme().foreground)
                    .w(relative(ready as f32 / ORDERS.len() as f32)),
            ),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(control_label("orders.demoNote")),
        )
}

fn columns(review: &Reviews, compact: bool, shell: &Entity<Demo>) -> impl IntoElement {
    let hidden = review.hidden.clone();
    let shell = shell.clone();
    Button::new("order-columns")
        .outline()
        .cursor_pointer()
        .label(control_label("projects.table.customize"))
        .dropdown_caret(true)
        .dropdown_menu(move |mut menu, _, _| {
            for key in OPTIONAL {
                if compact && matches!(key, "orders.placed" | "orders.payment") {
                    continue;
                }
                let shell = shell.clone();
                menu = menu.item(
                    pointer_checked_menu_item(control_label(key), !hidden.contains(key), true)
                        .on_click(move |_, _, cx| {
                            shell.update(cx, |s, cx| {
                                if !s.reviews.hidden.remove(key) {
                                    s.reviews.hidden.insert(key);
                                }
                                cx.notify();
                            })
                        }),
                );
            }
            menu
        })
}

fn list(view: &OrderView, cx: &App, shell: &Entity<Demo>) -> impl IntoElement {
    let reviews = view.reviews;
    let query = reviews.query.read(cx).value().trim().to_lowercase();
    let tab_shell = shell.clone();
    let rows: Vec<_> = ORDERS
        .iter()
        .filter(|o| {
            o.matches(&query)
                && TABS[reviews.filter]
                    .1
                    .is_none_or(|status| status == reviews.status(o))
        })
        .collect();
    let show = |key| {
        !reviews.hidden.contains(key)
            && (!view.compact_orders || !matches!(key, "orders.placed" | "orders.payment"))
    };
    let line = || {
        div()
            .flex()
            .items_center()
            .w_full()
            .gap_3()
            .px_4()
            .h_10()
            .flex_shrink_0()
            .text_sm()
    };
    let header = |key, width| table_header_cell(control_label(key), width, cx);
    let text = |value: &'static str, width: Option<Pixels>| {
        div()
            .truncate()
            .when_some(width, |cell, w| cell.w(w).flex_shrink_0())
            .when(width.is_none(), |cell| cell.flex_1().min_w_0())
            .child(value)
    };
    let tabs = TabBar::new("order-tabs")
        .underline()
        .selected_index(reviews.filter)
        .children(TABS.map(|(key, filter)| {
            let count = ORDERS
                .iter()
                .filter(|o| filter.is_none_or(|s| s == reviews.status(o)))
                .count();
            Tab::new().label(control_label(key)).suffix(
                div()
                    .px_1()
                    .rounded_sm()
                    .text_xs()
                    .bg(cx.theme().muted)
                    .child(count.to_string()),
            )
        }))
        .on_click(move |ix, _, cx| {
            tab_shell.update(cx, |s, cx| {
                s.reviews.filter = *ix;
                cx.notify();
            })
        });
    let table = div()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .overflow_hidden()
        .flex_none()
        .w_full()
        .bg(cx.theme().group_box)
        .child(
            line()
                .bg(cx.theme().muted.opacity(0.25))
                .child(header("orders.order", Some(px(85.))).pl_3())
                .when(show("orders.placed"), |r| {
                    r.child(header("orders.placed", Some(px(116.))))
                })
                .child(header("orders.activity", None))
                .when(show("projects.table.organizer"), |r| {
                    r.child(header("projects.table.organizer", None))
                })
                .child(header("projects.table.quantity", Some(px(66.))).justify_end())
                .when(show("orders.payment"), |r| {
                    r.child(header("orders.payment", Some(px(78.))))
                })
                .child(header("orders.status", Some(px(150.))))
                .when(show("orders.total"), |r| {
                    r.child(header("orders.total", Some(px(100.))).justify_end())
                }),
        )
        .children(rows.iter().map(|&order| {
            let open = shell.clone();
            let click = shell.clone();
            let hover = cx.theme().muted.opacity(0.5);
            line()
                .id(order.id)
                .test_support()
                .border_t_1()
                .border_color(cx.theme().border)
                .hover(move |r| r.bg(hover))
                .cursor_pointer()
                .on_click(move |_, _, cx| click.update(cx, |s, cx| s.open(Some(order), cx)))
                .child(
                    Button::new(SharedString::from(format!("open-{}", order.id)))
                        .ghost()
                        .w(px(85.))
                        .flex_shrink_0()
                        .cursor_pointer()
                        .label(order.id)
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            open.update(cx, |s, cx| s.open(Some(order), cx))
                        }),
                )
                .when(show("orders.placed"), |r| {
                    r.child(
                        text(order.placed, Some(px(116.))).text_color(cx.theme().muted_foreground),
                    )
                })
                .child(text(order.activity, None).font_weight(FontWeight::MEDIUM))
                .when(show("projects.table.organizer"), |r| {
                    r.child(text(order.organizer, None).text_color(cx.theme().muted_foreground))
                })
                .child(table_number_cell(
                    i18n::count_format(Lang::En, order.quantity().into()).into(),
                    px(66.),
                    cx,
                ))
                .when(show("orders.payment"), |r| {
                    r.child(
                        div()
                            .w(px(78.))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .child(
                                div()
                                    .size_1p5()
                                    .rounded_full()
                                    .bg(cx.theme().muted_foreground),
                            )
                            .child(control_label("orders.paid")),
                    )
                })
                .child(
                    div()
                        .w(px(150.))
                        .flex()
                        .child(badge(reviews.status(order), true, cx)),
                )
                .when(show("orders.total"), |r| {
                    r.child(
                        text(order.total, Some(px(100.)))
                            .text_right()
                            .font_weight(FontWeight::MEDIUM),
                    )
                })
        }))
        .when(rows.is_empty(), |t| {
            t.child(
                div()
                    .p_6()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(control_label("orders.noMatches")),
            )
        });
    div()
        .id("orders-list")
        .test_support()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p_6()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .pb_2()
                        .child(page_heading(
                            "orders",
                            control_label("orders.title"),
                            control_label("orders.description"),
                            cx,
                        ))
                        .child(demo_label(cx)),
                )
                .child(tabs)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div().id("orders-query").test_support().w_64().child(
                                Input::new(&reviews.query)
                                    .aria_label(control_label("orders.search"))
                                    .prefix(
                                        Icon::new(CatalogIcon::Search)
                                            .small()
                                            .text_color(cx.theme().muted_foreground),
                                    ),
                            ),
                        )
                        .child(columns(reviews, view.compact_orders, shell)),
                )
                .child(
                    div()
                        .id("orders-scroll")
                        .overflow_x_scroll()
                        .child(table.min_w(px(if view.compact_orders { 670. } else { 890. }))),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(control_label_n("orders.count", rows.len() as u32)),
                ),
        )
}

fn design_card(
    order: &'static Order,
    ix: usize,
    reviews: &Reviews,
    cx: &App,
    shell: &Entity<Demo>,
) -> impl IntoElement {
    let design = &order.designs[ix];
    let current = reviews.decision(order, ix);
    let action = |id: &'static str, key, choice| {
        let shell = shell.clone();
        Button::new((id, ix))
            .label(control_label(key))
            .cursor_pointer()
            .when(choice == Review::Approved, |b| b.primary())
            .when(choice == Review::Revision, |b| b.outline())
            .disabled(choice == current)
            .on_click(move |_, _, cx| {
                shell.update(cx, |s, cx| {
                    s.reviews.decisions.insert((order.id, ix), choice);
                    cx.notify();
                })
            })
    };
    let muted = cx.theme().muted_foreground;
    let qty = control_label_n("orders.units", design.quantity);
    let artwork = div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .w_full()
        .px_4()
        .h(px(56.))
        .bg(gpui_kit::rgb(design.color))
        .text_color(gpui_kit::rgb(0xffffff))
        .child(
            div()
                .text_lg()
                .font_weight(FontWeight::BOLD)
                .child(order.activity.to_uppercase()),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(design.name.to_uppercase()),
        )
        .child(
            div()
                .flex()
                .gap_1()
                .children((0..6).map(|_| div().w_1().h_8().bg(gpui_kit::white().opacity(0.65)))),
        );
    div()
        .id(("review-design", ix))
        .test_support()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .flex_none()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().group_box)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(design.name))
                .child(badge(current, false, cx)),
        )
        .child(div().text_sm().child(format!(
            "{} · {} · {qty}",
            control_label("orders.paper"),
            design.material
        )))
        .child(artwork)
        .child(div().text_xs().text_color(muted).child(design.file))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(control_label("orders.addons")),
                )
                .when(design.addons.is_empty(), |d| {
                    d.child(control_label("orders.none"))
                })
                .children(design.addons.iter().map(|&addon| {
                    div()
                        .text_xs()
                        .bg(cx.theme().secondary)
                        .rounded_sm()
                        .px_2()
                        .py_1()
                        .child(addon)
                })),
        )
        .child(div().text_sm().child(design.note))
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap_2()
                .child(action("order-revise", "orders.revise", Review::Revision))
                .child(action("order-approve", "orders.approve", Review::Approved)),
        )
}

fn information(order: &Order, compact: bool, cx: &App) -> impl IntoElement {
    let block = |key, lines: Vec<&'static str>| {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .pb_5()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(control_label(key)),
            )
            .children(lines.into_iter().map(|s| {
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(s)
            }))
    };
    div()
        .flex()
        .flex_col()
        .gap_5()
        .p_5()
        .flex_shrink_0()
        .when(!compact, |p| {
            p.w(px(320.)).border_l_1().border_color(cx.theme().border)
        })
        .child(block(
            "projects.table.organizer",
            vec![order.organizer, order.email],
        ))
        .child(block("orders.billing", vec![order.billing]))
        .child(block(
            "orders.shipping",
            vec![order.courier, order.shipping],
        ))
        .child(
            block("orders.payment", vec![order.payment]).child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(status_badge(
                        control_label("orders.paid"),
                        cx.theme().success,
                    ))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(order.total),
                    ),
            ),
        )
}

fn detail(
    order: &'static Order,
    view: &OrderView,
    cx: &App,
    shell: &Entity<Demo>,
) -> impl IntoElement {
    let reset = shell.clone();
    let back = shell.clone();
    let status = view.reviews.status(order);
    let heading = div()
        .flex()
        .items_center()
        .gap_3()
        .flex_wrap()
        .child(
            Button::new("orders-return")
                .outline()
                .icon(CatalogIcon::ArrowLeft)
                .cursor_pointer()
                .accessibility_label(control_label("orders.title"))
                .tooltip(control_label("orders.title"))
                .on_click(move |_, _, cx| back.update(cx, |s, cx| s.open(None, cx))),
        )
        .child(page_heading(
            "order",
            order.id.into(),
            format!("{} · {}", order.placed, order.kind).into(),
            cx,
        ))
        .child(badge(status, true, cx))
        .child(demo_label(cx))
        .child(div().flex_1())
        .child(
            Button::new("order-reset")
                .outline()
                .label(control_label("orders.reset"))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    reset.update(cx, |s, cx| {
                        s.reviews.decisions.retain(|(id, _), _| *id != order.id);
                        cx.notify();
                    })
                }),
        );
    let body = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap_4()
        .p_6()
        .child(heading)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{} · {}",
                    order.activity,
                    control_label_n("orders.units", order.quantity())
                )))
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(control_label(match status {
                            Review::Approved => "orders.allApproved",
                            Review::Revision => "orders.blocked",
                            Review::Pending => "orders.reviewHint",
                        })),
                ),
        )
        .children(
            (0..order.designs.len()).map(|ix| design_card(order, ix, view.reviews, cx, shell)),
        );
    div()
        .id(SharedString::from(format!("detail-{}", order.id)))
        .test_support()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .w_full()
                .when(view.compact_orders, |row| row.flex_col())
                .child(body)
                .child(information(order, view.compact_orders, cx)),
        )
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = OrderView {
            reviews: &self.reviews,
            compact_orders: window.viewport_size().width < px(932.),
        };
        let shell = cx.entity();
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(progress(&self.reviews, cx))
            .child(match self.order {
                None => list(&view, cx, &shell).into_any_element(),
                Some(order) => detail(order, &view, cx, &shell).into_any_element(),
            })
    }
}
