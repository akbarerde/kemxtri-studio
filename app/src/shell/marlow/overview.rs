use super::*;

fn graph(days: usize, mini: bool, p: Palette) -> impl IntoElement {
    static SERIES: std::sync::LazyLock<Vec<Vec<Vec<Vec<f32>>>>> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!("../../../assets/marlow/series.json")).unwrap()
    });
    let series = &SERIES[match days {
        7 => 0,
        90 => 2,
        _ => 1,
    }][usize::from(!mini)];
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let x0 = if mini { 0. } else { 48. };
            let width = if mini { 80. } else { 664. };
            let height = if mini { 28. } else { 184. };
            let map = |x: f32, y: f32| {
                point(
                    bounds.left() + bounds.size.width * ((x - x0) / width),
                    bounds.top() + bounds.size.height * (y / height),
                )
            };
            for (i, line) in series.iter().enumerate() {
                let mut curve = PathBuilder::stroke(px(1.8));
                curve.move_to(map(line[0], line[1]));
                for c in line[2..].as_chunks::<6>().0 {
                    curve.cubic_bezier_to(map(c[4], c[5]), map(c[0], c[1]), map(c[2], c[3]));
                }
                if let Ok(path) = curve.build() {
                    w.paint_path(path, if i == 0 { p.accent } else { p.comparison });
                }
            }
        },
    )
    .size_full()
}
fn ring(count: usize, p: Palette) -> impl IntoElement {
    row()
        .size(px(32.))
        .flex_shrink_0()
        .relative()
        .justify_center()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    for (ratio, c) in [(1., p.line), ((count as f32 / 12.).min(1.), p.accent)] {
                        let mut path = PathBuilder::stroke(px(3.));
                        for j in 0..=64 {
                            let t = std::f32::consts::TAU * (j as f32 / 64.) * ratio;
                            let pos = point(
                                b.center().x + px(14.5 * t.sin()),
                                b.center().y - px(14.5 * t.cos()),
                            );
                            if j == 0 {
                                path.move_to(pos)
                            } else {
                                path.line_to(pos)
                            }
                        }
                        if let Ok(path) = path.build() {
                            w.paint_path(path, c)
                        }
                    }
                },
            )
            .absolute()
            .size_full(),
        )
        .child(strong(count.to_string()).text_size(px(11.)))
}
impl Console {
    fn overlaps(&self, keys: &[&str], size: f32) -> Div {
        row().children(keys.iter().enumerate().map(|(ix, k)| {
            self.avatar(k, size)
                .border_1()
                .border_color(self.p.bg)
                .when(ix != 0, |d| d.ml(px(-7.)))
        }))
    }
    pub(super) fn ranges(&self) -> Div {
        row()
            .rounded(crate::theme::RADIUS)
            .bg(self.p.soft)
            .p(px(2.))
            .children([7, 30, 90].into_iter().map(|n| {
                let title = format!("{n} days");
                self.hit(("range", n), title.clone(), move |s, _, _| s.days = n)
                    .h(px(24.))
                    .px_2()
                    .rounded(crate::theme::RADIUS)
                    .text_size(px(12.))
                    .text_color(self.p.muted)
                    .when(self.days == n, |b| {
                        b.bg(if self.dark { self.p.line } else { self.p.bg })
                            .text_color(self.p.fg)
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(title)
            }))
    }
    pub(super) fn stats(&self, analytics: bool) -> Div {
        let values = match self.days {
            7 => [
                ("$8,597", "3.9%", false),
                ("36", "10.0%", false),
                ("$238.81", "6.7%", true),
            ],
            90 => [
                ("$95,106", "0.0%", true),
                ("393", "0.0%", true),
                ("$242.00", "0.0%", true),
            ],
            _ => [
                ("$32,547", "5.4%", true),
                ("149", "16.4%", true),
                ("$218.44", "9.5%", false),
            ],
        };
        let narrow = self.width < 1112. && !analytics;
        div()
            .flex()
            .gap_3()
            .w_full()
            .when(narrow, |d| d.flex_col())
            .children(
                values
                    .into_iter()
                    .enumerate()
                    .map(|(ix, (value, trend, up))| {
                        let c = if up { self.p.green } else { self.p.red };
                        self.card()
                            .when(!narrow, |d| d.flex_1())
                            .h(px(118.))
                            .p_4()
                            .justify_between()
                            .child(
                                self.note(
                                    [
                                        "Revenue",
                                        "Orders",
                                        if analytics {
                                            "Average order"
                                        } else {
                                            "Average order value"
                                        },
                                    ][ix],
                                )
                                .font_weight(FontWeight::MEDIUM),
                            )
                            .child(
                                row()
                                    .justify_between()
                                    .child(display(value).text_size(px(24.)).line_height(px(32.)))
                                    .when(ix == 0, |d| {
                                        d.child(
                                            div()
                                                .w(px(80.))
                                                .h(px(28.))
                                                .child(graph(self.days, true, self.p)),
                                        )
                                    }),
                            )
                            .child(
                                row()
                                    .gap_1()
                                    .child(
                                        row()
                                            .text_color(c)
                                            .text_size(px(12.))
                                            .child(icon(
                                                if up {
                                                    "arrow-up-right"
                                                } else {
                                                    "arrow-down-right"
                                                },
                                                14.,
                                            ))
                                            .child(trend),
                                    )
                                    .child(self.note("vs previous")),
                            )
                    }),
            )
            .when(analytics, |d| {
                d.child(
                    self.card()
                        .flex_1()
                        .p_4()
                        .gap_2()
                        .child(self.note("Return rate"))
                        .child(display("6.0%").text_size(px(24.)).line_height(px(32.))),
                )
            })
    }
    fn revenue(&self) -> Div {
        let scale = ["$3K", "$2.3K", "$1.5K", "$750", "$0"];
        let dates = if self.days == 7 {
            vec![
                "1 Dec", "2 Dec", "3 Dec", "4 Dec", "5 Dec", "6 Dec", "7 Dec",
            ]
        } else {
            vec![
                "10 Nov", "13 Nov", "16 Nov", "19 Nov", "22 Nov", "25 Nov", "28 Nov", "1 Dec",
                "4 Dec", "7 Dec",
            ]
        };
        self.card()
            .p_5()
            .gap_3()
            .child(col().child(strong("Revenue")).child(self.note(format!(
                "Last {} days against the {} before",
                self.days, self.days
            ))))
            .child(
                row()
                    .gap_4()
                    .children(["This period", "Previous"].into_iter().enumerate().map(
                        |(ix, title)| {
                            row()
                                .gap_2()
                                .child(div().size_2().rounded(crate::theme::RADIUS).bg(
                                    if ix == 0 {
                                        self.p.accent
                                    } else {
                                        self.p.comparison
                                    },
                                ))
                                .child(self.note(title))
                        },
                    )),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(204.))
                    .child(col().h_full().justify_between().children(scale.map(|s| {
                        row()
                            .child(self.note(s).text_right().w(px(46.)).pr_2())
                            .child(self.line().flex_1())
                    })))
                    .child(
                        div()
                            .absolute()
                            .top(px(10.))
                            .bottom(px(10.))
                            .left(px(46.))
                            .right_0()
                            .child(graph(self.days, false, self.p)),
                    ),
            )
            .child(
                row()
                    .ml(px(46.))
                    .justify_between()
                    .children(dates.into_iter().map(|s| self.note(s).text_size(px(11.)))),
            )
    }
    fn shop(&self) -> impl IntoElement {
        col()
            .id("shop-panel")
            .test_support()
            .w(px(320.))
            .h_full()
            .flex_shrink_0()
            .overflow_y_scroll()
            .border_l_1()
            .border_color(self.p.line)
            .p_5()
            .gap_5()
            .child(
                col()
                    .flex_shrink_0()
                    .child(
                        div()
                            .rounded(crate::theme::RADIUS)
                            .overflow_hidden()
                            .h(px(112.))
                            .w_full()
                            .child(self.photo("banner", 280., 112.)),
                    )
                    .child(
                        row()
                            .mt(px(-32.))
                            .ml_1()
                            .size(px(68.))
                            .bg(self.p.bg)
                            .rounded(crate::theme::RADIUS)
                            .justify_center()
                            .child(img("brand/favicon.png").size(px(64.))),
                    )
                    .child(
                        row()
                            .mt_2()
                            .ml_1()
                            .gap_2()
                            .child(display(self.store_name.clone()).text_size(px(15.)))
                            .child(self.pill("Open")),
                    )
                    .child(self.note("kemxtri.com").ml_1().text_size(px(13.))),
            )
            .child(
                row()
                    .gap_2()
                    .child(
                        self.btn("visit", "Visit", "external-link", |_, _, cx| {
                            cx.open_url("https://kemxtri.com")
                        })
                        .flex_1(),
                    )
                    .child(
                        self.btn("add", "Add", "plus", |s, _, cx| s.go("products/new", cx))
                            .flex_1(),
                    )
                    .child(
                        self.btn("copy", "Copy link", "copy", |s, _, cx| {
                            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                "https://kemxtri.com".to_string(),
                            ));
                            s.announce("Link copied", cx)
                        })
                        .flex_1()
                        .px_1(),
                    ),
            )
            .child(row().gap_2().children(
                [("Open since", "Mar 4, 2025"), ("Store time", "10:20 EST")].map(|(k, v)| {
                    col()
                        .p_3()
                        .gap_1()
                        .rounded(crate::theme::RADIUS)
                        .flex_1()
                        .bg(self.p.soft)
                        .child(self.note(k))
                        .child(strong(v))
                }),
            ))
            .child(
                col()
                    .p_3()
                    .bg(self.p.soft)
                    .gap_2()
                    .rounded(crate::theme::RADIUS)
                    .child(
                        row()
                            .justify_between()
                            .child(self.note("December goal"))
                            .child(strong("14%")),
                    )
                    .child(
                        div().h_1().bg(self.p.line).rounded_full().child(
                            div()
                                .h_full()
                                .bg(self.p.fg)
                                .rounded_full()
                                .w(relative(0.14)),
                        ),
                    )
                    .child(self.note("$8,997 of $65,000")),
            )
            .child(
                col()
                    .gap_3()
                    .child(display("Upcoming").text_size(px(15.)))
                    .children(
                        [
                            (
                                "truck",
                                "Carrier pickup cutoff",
                                "Today, 5:00 PM",
                                self.p.accent,
                                "fulfilment",
                            ),
                            (
                                "boxes",
                                "Restock: Cashmere Cardigan",
                                "Wed, 9 Dec",
                                self.p.orange,
                                "inventory",
                            ),
                            (
                                "wallet",
                                "Payout to Checking ••4021",
                                "Thu, 10 Dec",
                                self.p.green,
                                "payments",
                            ),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (g, t, d, c, target))| {
                            self.hit(("upcoming", i), t, move |s, _, cx| s.go(target, cx))
                                .gap_3()
                                .child(
                                    row()
                                        .size_9()
                                        .justify_center()
                                        .rounded(crate::theme::RADIUS)
                                        .text_color(c)
                                        .bg(c.opacity(0.14))
                                        .child(icon(g, 16.)),
                                )
                                .child(
                                    col()
                                        .child(label(t).font_weight(FontWeight::MEDIUM))
                                        .child(self.note(d)),
                                )
                        }),
                    ),
            )
    }

    pub(super) fn breakdown(&self, title: &'static str, data: &[(&str, &str)]) -> Div {
        self.card()
            .p_5()
            .gap_3()
            .flex_1()
            .child(strong(title))
            .children(data.iter().map(|(k, v)| {
                row()
                    .justify_between()
                    .child(self.note(text(k)))
                    .child(strong(text(v)))
            }))
    }
    pub(super) fn overview(&self, _cx: &App) -> Div {
        let heading = self
            .heading(
                "Overview",
                format!("{} · updated just now", self.store_name),
            )
            .child(self.overlaps(&["team-erde", "team-leo", "team-priya", "team-tomas"], 24.))
            .child(
                row()
                    .ml(px(-16.))
                    .size(px(24.))
                    .justify_center()
                    .rounded_full()
                    .bg(self.p.soft)
                    .text_size(px(10.))
                    .child("+1"),
            )
            .child(
                row()
                    .gap(px(6.))
                    .px_2()
                    .h(px(22.))
                    .border_1()
                    .rounded(crate::theme::RADIUS)
                    .border_color(self.p.line)
                    .child(div().size(px(6.)).bg(self.p.red).rounded_full())
                    .child(strong("Live").text_size(px(11.))),
            );
        let tabs = row()
            .h(px(36.))
            .w_full()
            .gap_1()
            .border_b_1()
            .border_color(self.p.line)
            .children(
                ["Summary", "Orders", "Products", "Customers", "Activity"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, t)| {
                        self.hit(("summary", i), t, move |s, _, cx| match i {
                            0 | 4 => s.filter = i,
                            _ => s.go(["", "orders", "products", "customers"][i], cx),
                        })
                        .px_3()
                        .h_full()
                        .text_color(self.p.muted)
                        .when(self.filter == i, |b| {
                            b.border_b_2()
                                .border_color(self.p.accent)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(self.p.fg)
                        })
                        .child(t)
                    }),
            );
        let top = col()
            .gap_3()
            .child(
                row()
                    .justify_between()
                    .child(display("Overview").text_size(px(15.)))
                    .child(self.ranges()),
            )
            .child(self.stats(false));
        let counts = ["Unfulfilled", "Packing", "Ready to ship", "Shipped"].map(|status| {
            self.rows["orders"]
                .iter()
                .filter(|r| r[7] == status)
                .count()
        });
        // Reserve space for both lines of text before adding the optional staff avatars.
        let summary_width = self.width - 48. - if self.width >= 952. { 320. } else { 0. };
        let fulfil = col()
            .gap_3()
            .child(
                row()
                    .justify_between()
                    .child(display("Fulfilment").text_size(px(15.)))
                    .child(
                        row()
                            .gap_2()
                            .text_color(self.p.muted)
                            .child(icon("clock", 14.))
                            .child(
                                self.note(format!(
                                    "{} to work on",
                                    counts[..3].iter().sum::<usize>()
                                )),
                            ),
                    ),
            )
            .child(
                row()
                    .border_1()
                    .border_color(self.p.line)
                    .rounded(crate::theme::RADIUS)
                    .children(
                        ["Unfulfilled", "Packing", "Ready to ship", "Shipped"]
                            .into_iter()
                            .enumerate()
                            .map(|(i, t)| {
                                self.hit(("bucket", i), t, move |s, _, cx| s.go("fulfilment", cx))
                                    .flex_1()
                                    .min_w_0()
                                    .h(px(64.))
                                    .px(px(if summary_width < 760. { 8. } else { 16. }))
                                    .gap(px(10.))
                                    .when(i > 0, |r| r.border_l_1().border_color(self.p.line))
                                    .child(ring(counts[i], self.p))
                                    .child(col().flex_1().child(strong(t)).child(self.note(
                                        [
                                            "Oldest Yesterday",
                                            "Oldest Yesterday",
                                            "Oldest 4 Dec",
                                            "Oldest 2 Dec",
                                        ][i],
                                    )))
                                    .when(i != 0 && summary_width >= 900., |d| {
                                        d.child(self.overlaps(&["team-leo", "team-priya"], 20.))
                                    })
                            }),
                    ),
            );
        let activity = self
            .card()
            .p_5()
            .gap_2()
            .child(
                row()
                    .child(display("Recent activity").text_size(px(15.)))
                    .child(space())
                    .children(
                        ["All", "Orders", "Stock", "Returns"]
                            .into_iter()
                            .enumerate()
                            .map(|(i, t)| {
                                self.hit(("activity-filter", i), t, move |s, _, _| {
                                    s.activity_filter = i
                                })
                                .px_2()
                                .h_7()
                                .rounded(crate::theme::RADIUS)
                                .when(self.activity_filter == i, |b| b.bg(self.p.soft))
                                .child(t)
                            }),
                    ),
            )
            .children(
                (0..panels::EVENTS.len())
                    .filter(|&i| match self.activity_filter {
                        1 => matches!(i, 0 | 3),
                        2 => matches!(i, 1 | 7),
                        3 => matches!(i, 2 | 5),
                        _ => true,
                    })
                    .map(|i| self.activity_row(i, false)),
            );
        let body = col()
            .gap_6()
            .p_6()
            .child(heading)
            .child(tabs)
            .when(self.filter != 4, |b| {
                b.child(top)
                    .child(fulfil)
                    .child(self.revenue())
                    .child(self.breakdown(
                        "Stock coverage",
                        &[
                            ("Healthy", "23"),
                            ("Running low", "7"),
                            ("Out of stock", "2"),
                        ],
                    ))
                    .child(self.breakdown(
                        "Sales by channel",
                        &[
                            ("Online store", "$12.7K · 39%"),
                            ("Instagram", "$9.4K · 29%"),
                            ("Point of sale", "$2.7K · 8%"),
                            ("Wholesale", "$7.7K · 24%"),
                        ],
                    ))
                    .child(self.breakdown(
                        "Best sellers",
                        &[
                            ("Knit Column Dress", "34 sold"),
                            ("Linen Boxy Shirt", "39 sold"),
                            ("Slip Midi Dress", "22 sold"),
                            ("Smocked Maxi Dress", "22 sold"),
                        ],
                    ))
            })
            .child(activity);
        row()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("overview-body")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .child(body),
            )
            .when(self.width >= 952., |d| d.child(self.shop()))
    }
}
