use super::*;

pub(super) const ACCENTS: [u32; 5] = [
    MOONLIT_POOL,
    BERRY_FRAPPE,
    LIGHT_YOUTH,
    CARBON[9],
    CARBON[1],
];
pub(super) fn accent_ink(c: u32) -> Hsla {
    color(if c == MOONLIT_POOL || c == CARBON[9] {
        LIGHT_YOUTH
    } else {
        CARBON[9]
    })
}
const QUESTIONS: [&str; 5] = [
    "How did we do this week?",
    "What should I restock?",
    "Create a 15% discount for customers who haven't ordered in a while",
    "Which products get returned most?",
    "Find order MS-1042",
];
pub(super) const EVENTS: [(&str, &str, &str, &str, &str); 8] = [
    (
        "Ava Hart New order from MS-1403",
        "8m ago",
        "orders",
        "shopping-bag",
        "New",
    ),
    (
        "Cashmere Cardigan is running low",
        "40m ago",
        "inventory",
        "boxes",
        "Low stock",
    ),
    (
        "Tomás Ruiz refunded a credit line on MS-1367",
        "2h ago",
        "returns",
        "undo-2",
        "Refunded",
    ),
    (
        "Leo Brandt packed MS-1396",
        "4h ago",
        "fulfilment",
        "package-check",
        "Ready",
    ),
    (
        "Iris Ahmed left a 5-star review on Linen Boxy Shirt",
        "5h ago",
        "reviews",
        "star",
        "Review",
    ),
    (
        "Jonah Sato asked to return Slip Midi Dress",
        "Yesterday",
        "returns",
        "undo-2",
        "Return",
    ),
    (
        "Payout of $4,812.40 sent to Checking ••4021",
        "Yesterday",
        "payments",
        "wallet",
        "Paid",
    ),
    (
        "Knit Column Dress is out of stock",
        "Yesterday",
        "inventory",
        "boxes",
        "Out of stock",
    ),
];

impl Console {
    pub(super) fn unread(&self) -> usize {
        (0..EVENTS.len())
            .filter(|i| !self.toggles.contains(&format!("read-{i}")))
            .count()
    }
    pub(super) fn activity_row(&self, i: usize, notification: bool) -> Hit {
        let (title, ago, key, glyph, state) = EVENTS[i];
        let color = match i {
            1 | 5 | 7 => self.p.orange,
            2 => self.p.red,
            4 | 6 => self.p.green,
            _ => self.p.accent,
        };
        let new = !self.toggles.contains(&format!("read-{i}"));
        self.hit(
            (if notification { "notice" } else { "activity" }, i),
            title,
            move |s, _, cx| {
                s.toggles.insert(format!("read-{i}"));
                s.save(cx);
                if i == 0
                    && let Some(ix) = s.rows["orders"].iter().position(|r| r[1] == "MS-1403")
                {
                    s.open("orders", ix, cx)
                } else {
                    s.go(key, cx)
                }
            },
        )
        .items_start()
        .px(px(10.))
        .py_3()
        .gap(px(10.))
        .rounded(crate::theme::RADIUS)
        .child(
            row()
                .size_8()
                .flex_shrink_0()
                .justify_center()
                .bg(color.opacity(0.14))
                .text_color(color)
                .rounded(crate::theme::RADIUS)
                .child(icon(glyph, 16.)),
        )
        .child(
            col()
                .flex_1()
                .gap_1()
                .child(div().font_weight(FontWeight::MEDIUM).child(title))
                .child(self.note(ago)),
        )
        .when(notification && new, |r| {
            r.child(div().size_2().rounded_full().bg(self.p.accent).mt_2())
        })
        .when(!notification, |r| r.child(self.pill(state)))
    }
    pub(super) fn notifications(&self) -> Div {
        col()
            .gap_1()
            .child(
                row()
                    .mb_2()
                    .child(
                        strong("8 recent")
                            .text_size(px(11.))
                            .bg(self.p.soft)
                            .rounded(crate::theme::RADIUS)
                            .px_1(),
                    )
                    .child(space())
                    .child(
                        self.hit("read-all", "Mark all read", |s, _, cx| {
                            for i in 0..EVENTS.len() {
                                s.toggles.insert(format!("read-{i}"));
                            }
                            s.save(cx)
                        })
                        .gap_1()
                        .h_7()
                        .child(icon("check-check", 16.))
                        .child("Mark all read"),
                    ),
            )
            .children((0..EVENTS.len()).map(|i| self.activity_row(i, true)))
            .child(self.line())
            .child(self.btn(
                "notify-settings",
                "Notification settings",
                "",
                |s, _, cx| {
                    s.go("settings", cx);
                    s.active = 2;
                    s.settings_scroll.scroll_to_top_of_item(2);
                },
            ))
    }
    pub(super) fn appearance(&self) -> Div {
        col()
            .gap_3()
            .child(
                row().gap_2().children(
                    [
                        (ThemeChoice::Light, "sun"),
                        (ThemeChoice::Dark, "moon"),
                        (ThemeChoice::System, "monitor"),
                    ]
                    .map(|(choice, g)| {
                        self.hit(choice.code(), theme_label(choice), move |s, w, cx| {
                            s.theme(choice, w, cx)
                        })
                        .flex_1()
                        .flex_col()
                        .justify_center()
                        .h(px(66.))
                        .gap_2()
                        .rounded(crate::theme::RADIUS)
                        .border_1()
                        .border_color(self.p.line)
                        .when(self.store_theme == choice, |b| {
                            b.border_2().border_color(self.p.accent)
                        })
                        .child(icon(g, 16.))
                        .child(label(theme_label(choice)).text_size(px(12.)))
                    }),
                ),
            )
            .child(
                row()
                    .gap_2()
                    .children(ACCENTS.iter().enumerate().map(|(i, &c)| {
                        let selected = self
                            .toggles
                            .iter()
                            .find_map(|v| v.strip_prefix("accent-")?.parse::<usize>().ok())
                            .unwrap_or(usize::from(self.dark))
                            == i;
                        self.hit(
                            ("accent", i),
                            [
                                "Moonlit Pool",
                                "Berry Frappé",
                                "Light Youth",
                                "Carbon",
                                "Carbon 100",
                            ][i],
                            move |s, _, cx| {
                                s.toggles.retain(|v| !v.starts_with("accent-"));
                                s.toggles.insert(format!("accent-{i}"));
                                s.save(cx)
                            },
                        )
                        .size_9()
                        .justify_center()
                        .rounded(crate::theme::RADIUS)
                        .when(selected, |b| b.border_2().border_color(self.p.fg))
                        .child(
                            row()
                                .size(px(30.))
                                .rounded(crate::theme::RADIUS)
                                .bg(color(c))
                                .justify_center()
                                .text_color(accent_ink(c))
                                .when(selected, |r| r.child(icon("check", 14.))),
                        )
                    })),
            )
    }
    pub(super) fn ask(&mut self, prompt: Option<&str>, w: &mut Window, cx: &mut Context<Self>) {
        let q = prompt
            .map(str::to_owned)
            .unwrap_or_else(|| self.question.read(cx).value().trim().to_string());
        if q.is_empty() {
            return;
        }
        self.question
            .update(cx, |input, cx| input.set_value("", w, cx));
        let query = q.to_lowercase();
        let answer = if let Some(o) = self.rows["orders"]
            .iter()
            .find(|r| query.contains(&r[1].to_lowercase()))
        {
            let tracking = self.tracking(&o[1]);
            format!(
                "{} is {} and {}. {} ordered {} items, {} after refunds.{}",
                o[1],
                o[7].to_lowercase(),
                o[6].to_lowercase(),
                o[3],
                o[5],
                if o[6] == "Refunded" { "$0.00" } else { &o[8] },
                if tracking == "—" {
                    String::new()
                } else {
                    format!(" Tracking {tracking}.")
                }
            )
        } else if query.contains("stock") {
            let out = self.rows["inventory"]
                .iter()
                .filter(|r| r[4] != "In stock")
                .map(|r| format!("{} · {} left", name(&r[1]), r[2]))
                .collect::<Vec<_>>();
            format!("{} products need attention.\n{}", out.len(), out.join("\n"))
        } else if query.contains("discount") {
            "Create a 15% discount code for returning customers? Review the code and expiry before saving.".into()
        } else if query.contains("return") {
            format!(
                "{} returns are on file. Open Returns to review the reasons and decide which to approve.",
                self.rows["returns"].len()
            )
        } else if query.contains("week") || query.contains("sales") || query.contains("revenue") {
            "This week brought in $8,597 across 36 orders. Revenue fell 3.9% from last week. Average order value rose 6.7% to $238.81.".into()
        } else if let Some(c) = self.rows["customers"]
            .iter()
            .find(|r| query.contains(&name(&r[0]).to_lowercase()))
        {
            format!(
                "{} · {} orders · {} lifetime spend",
                name(&c[0]),
                c[3],
                c[5]
            )
        } else if let Some(p) = self.rows["products"]
            .iter()
            .find(|r| query.contains(&r[0].to_lowercase()))
        {
            format!("{} · {} · {}", p[0], p[1], p[4])
        } else {
            "Try an order number, a product or customer name, or ask about sales, stock and returns.".into()
        };
        self.conversation.push((q, answer));
        cx.notify();
    }
    pub(super) fn assistant_panel(&self) -> impl IntoElement + use<> {
        let mut messages = col().gap_3().p_4();
        if self.conversation.is_empty() {
            messages = messages
                .child(display("What can I help with?").text_size(px(15.)))
                .child(div().text_color(self.p.muted).child(
                    "I read your orders, products and customers, and ask before I change anything.",
                ))
                .child(
                    col()
                        .gap_2()
                        .children(QUESTIONS.into_iter().enumerate().map(|(i, q)| {
                            self.hit(("prompt", i), q, move |s, w, cx| s.ask(Some(q), w, cx))
                                .border_1()
                                .border_color(self.p.line)
                                .bg(self.p.card)
                                .rounded(crate::theme::RADIUS)
                                .py_2()
                                .px_3()
                                .child(div().child(q))
                        })),
                );
        }
        for (ix, (q, a)) in self.conversation.iter().enumerate().rev() {
            messages = messages
                .child(
                    div()
                        .bg(self.p.soft)
                        .rounded(crate::theme::RADIUS)
                        .p_3()
                        .child(q.clone()),
                )
                .child(div().child(a.clone()).with_animation(
                    ("reply-in", ix),
                    motion::ease(175),
                    |d, t| d.relative().top(px(6. * (1. - t))).opacity(0.5 + 0.5 * t),
                ));
            if a.starts_with("Create a 15%") {
                messages = messages.child(self.btn(
                    "review-discount",
                    "Review discount",
                    "percent",
                    |s, w, cx| {
                        s.popup("Create code", w, cx);
                        s.dialog_values(&["WELCOME15", "15% off", "No end date"], w, cx)
                    },
                ));
                break;
            }
        }
        col()
            .w(px(ASSISTANT_WIDTH))
            .flex_shrink_0()
            .h_full()
            .bg(self.p.bg)
            .border_r_1()
            .border_color(self.p.line)
            .child(
                row()
                    .h(px(56.))
                    .px_4()
                    .gap_2()
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(self.p.line)
                    .child(display("Assistant").text_size(px(15.)))
                    .child(space())
                    .when(!self.conversation.is_empty(), |r| {
                        r.child(
                            self.hit("new-chat", "New chat", |s, _, _| s.conversation.clear())
                                .child("New chat"),
                        )
                    })
                    .child(
                        self.hit("close-assistant", "Close assistant", |s, _, _| {
                            s.assistant = false
                        })
                        .size_8()
                        .justify_center()
                        .child(icon("x", 16.)),
                    ),
            )
            .child(
                div()
                    .id("assistant-thread")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(messages),
            )
            .child(
                row()
                    .border_t_1()
                    .border_color(self.p.line)
                    .p_3()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.question).aria_label("Ask Assistant")),
                    )
                    .child(
                        self.hit("send", "Send", |s, w, cx| s.ask(None, w, cx))
                            .size_7()
                            .justify_center()
                            .bg(self.p.soft)
                            .rounded(crate::theme::RADIUS)
                            .child(icon("arrow-up", 16.)),
                    ),
            )
            .with_animation("assistant-in", motion::ease(190), |d, t| {
                d.relative()
                    .left(px(-14. * (1. - t)))
                    .opacity(0.45 + 0.55 * t)
            })
    }
    pub(super) fn tracking(&self, code: &str) -> &str {
        self.toggles
            .iter()
            .find_map(|s| s.strip_prefix(&format!("tracking:{code}:")))
            .or_else(|| {
                self.details
                    .get(code)?
                    .0
                    .split_once("\nTracking\n")?
                    .1
                    .lines()
                    .next()
            })
            .unwrap_or(if code == "MS-1042" {
                "1Z2452386761"
            } else {
                "—"
            })
    }
}
