use super::*;

pub(super) fn columns(key: &str) -> &'static [&'static str] {
    match key {
        "orders" => &[
            "", "Order", "Placed", "Customer", "Channel", "Items", "Payment", "Status", "Total",
        ],
        "customers" => &[
            "Customer",
            "Segment",
            "Location",
            "Orders",
            "Last order",
            "Lifetime spend",
        ],
        "inventory" => &["", "Product", "Stock", "Price", "Status"],
        "orders/drafts" => &[
            "Draft", "Customer", "Items", "Status", "Created", "Total", "",
        ],
        "orders/abandoned" => &[
            "Shopper",
            "Cart",
            "Got as far as",
            "Started",
            "Reminder",
            "Cart value",
            "",
        ],
        "team" => &["Person", "Role", "Status", "Last active"],
        "payments" => &["", "Customer", "Status", "Method", "Date", "Amount"],
        "discounts" => &["Code", "Discount", "Used", "Ends", "Active"],
        _ => &[],
    }
}
impl Console {
    pub(super) fn person(&self, customer: &str) -> Div {
        self.person_avatar(customer, 28.)
    }
    pub(super) fn person_avatar(&self, customer: &str, size: f32) -> Div {
        self.person_tile(customer, size, px(size / 2.))
    }
    pub(super) fn person_tile(&self, customer: &str, size: f32, radius: Pixels) -> Div {
        let team_key = customer
            .lines()
            .nth(1)
            .and_then(|email| email.strip_suffix("@kemxtri.com"))
            .map(|user| format!("team-{user}"));
        let photo = team_key
            .as_deref()
            .filter(|key| self.photos.contains_key(*key))
            .or_else(|| {
                self.rows["avatars"]
                    .iter()
                    .find(|r| r[0] == name(customer))
                    .map(|r| r[1].as_str())
            });
        if let Some(image) = photo.and_then(|key| self.photos.get(key)) {
            return div().size(px(size)).flex_shrink_0().child(
                img(ImageSource::Image(image.clone()))
                    .size_full()
                    .rounded(radius)
                    .object_fit(ObjectFit::Cover),
            );
        }
        let initials: String = name(customer)
            .split_whitespace()
            .take(2)
            .filter_map(|part| part.chars().next())
            .collect();
        row()
            .size(px(size))
            .flex_shrink_0()
            .rounded(radius)
            .justify_center()
            .bg(self.p.highlight)
            .text_size(px(size * 0.36))
            .font_weight(FontWeight::SEMIBOLD)
            .child(initials.to_uppercase())
    }
    pub(super) fn payment_method(raw: &str) -> String {
        match raw.rsplit_once("\nending in\n") {
            Some((method, last)) => format!(
                "{} ••{}",
                method.lines().last().unwrap_or_default(),
                last.trim()
            ),
            None => raw.to_owned(),
        }
    }
    pub(super) fn product_image(&self, s: &str, size: f32) -> Div {
        let photo = self.rows["products"]
            .iter()
            .find(|item| item[0] == name(s))
            .map_or("", |r| r[5].as_str());
        div()
            .size(px(size))
            .overflow_hidden()
            .rounded(crate::theme::RADIUS)
            .child(self.photo(photo, size, size))
    }
    fn checkbox(&self, ix: usize, ids: Vec<usize>) -> impl IntoElement + use<> {
        let weak = self.this.clone();
        let checked = !ids.is_empty() && ids.iter().all(|id| self.selected.contains(id));
        Checkbox::new(("select", ix))
            .checked(checked)
            .small()
            .on_click(move |checked, _, cx| {
                let _ = weak.update(cx, |s, cx| {
                    for id in &ids {
                        if *checked {
                            s.selected.insert(*id);
                        } else {
                            s.selected.remove(id);
                        }
                    }
                    cx.notify()
                });
            })
    }
    fn activate_row(
        &mut self,
        key: &'static str,
        ix: usize,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active = ix;
        match key {
            "orders" | "customers" => self.open(key, ix, cx),
            "inventory" => self.popup("Adjust stock", w, cx),
            "orders/drafts" => self.popup("Draft order", w, cx),
            "orders/abandoned" => self.popup("Checkout", w, cx),
            "payments" => self.popup("Payment details", w, cx),
            "team" => self.popup("Team member", w, cx),
            "discounts" => {
                let code = &mut self.rows.get_mut(key).unwrap()[ix][4];
                *code = if code == "On" { "Off" } else { "On" }.into();
                self.save(cx);
            }
            _ => {}
        }
    }
    pub(super) fn filtered(&self, cx: &App) -> Vec<usize> {
        let key = self.location.page;
        let query = self.query.read(cx).value().trim().to_lowercase();
        let mut ids: Vec<usize> = self.rows[key]
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                if self
                    .location
                    .channel
                    .is_some_and(|c| key == "orders" && r[4] != c)
                {
                    return false;
                }
                let sku_match = key == "products"
                    && !query.is_empty()
                    && self.rows["inventory"]
                        .iter()
                        .any(|v| name(&v[1]) == r[0] && v[1].to_lowercase().contains(&query));
                if !query.is_empty()
                    && !sku_match
                    && !r.iter().any(|s| s.to_lowercase().contains(&query))
                {
                    return false;
                }
                if self.filter == 0 {
                    return true;
                }
                match key {
                    "orders" => {
                        r[7] == [
                            "",
                            "Unfulfilled",
                            "Packing",
                            "Ready to ship",
                            "Shipped",
                            "Delivered",
                            "Returned",
                        ]
                        .get(self.filter)
                        .copied()
                        .unwrap_or("")
                    }
                    "customers" => r[1] == ["", "VIP", "Returning", "New", "At risk"][self.filter],
                    "payments" => {
                        r[2] == ["", "Succeeded", "Processing", "Failed", "Refunded"][self.filter]
                    }
                    "inventory" => r[4] == ["", "Low stock", "Out of stock"][self.filter],
                    "products" => r[3] == ["", "Active", "Draft", "Archived"][self.filter],
                    _ => true,
                }
            })
            .map(|(ix, _)| ix)
            .collect();
        if let Some((column, reverse)) = self.sort {
            let kind = columns(key)[column];
            ids.sort_by(|&a, &b| {
                let x = &self.rows[key][a][column];
                let y = &self.rows[key][b][column];
                let ord = match kind {
                    "Placed" | "Last order" | "Date" | "Created" => b.cmp(&a),
                    "Price" | "Total" | "Amount" | "Cart value" | "Orders" | "Lifetime spend"
                    | "Stock" | "Items" => num(x).total_cmp(&num(y)),
                    _ => x.cmp(y),
                };
                if reverse { ord.reverse() } else { ord }
            });
        }
        ids
    }
    fn payment_cards(&self) -> Div {
        let mut cards = self
            .card()
            .flex_1()
            .gap_3()
            .p_5()
            .child(strong("Cards on file"));
        for (i, card) in self.rows["cards"].iter().enumerate() {
            let id = card[1].clone();
            cards = cards.child(
                row()
                    .gap_2()
                    .child(
                        self.hit(("use-card", i), format!("Use {}", id), move |s, _, cx| {
                            s.rows.get_mut("cards").unwrap().swap(0, i);
                            s.save(cx);
                        })
                        .flex_1()
                        .gap_2()
                        .child(icon("credit-card", 16.))
                        .child(
                            col()
                                .child(strong(format!("{} ••{}", card[0], card[1])))
                                .child(self.note(format!("Expires {}", card[2]))),
                        ),
                    )
                    .when(i == 0, |r| r.child(self.pill("Default")))
                    .child(self.btn(("remove-card", i), "Remove", "", move |s, _, cx| {
                        s.rows.get_mut("cards").unwrap().remove(i);
                        s.save(cx);
                    })),
            );
        }
        let methods = self.breakdown(
            "Cards used",
            &[
                ("Visa", "48 payments · $10,156"),
                ("Mastercard", "48 payments · $11,686"),
                ("American Express", "24 payments · $5,827"),
            ],
        );
        let payouts = self.breakdown(
            "Payouts to Checking ••4021",
            &[
                ("$3,043.49", "Thu, 10 Dec · Scheduled"),
                ("$2,490.13", "Mon, 7 Dec · In transit"),
                ("$4,812.40", "Fri, 4 Dec · Paid"),
            ],
        );
        col()
            .gap_3()
            .child(row().gap_3().items_start().child(methods).child(cards))
            .child(payouts.flex_none())
    }
    pub(super) fn table(&self, cx: &App) -> impl IntoElement {
        let key = self.location.page;
        let records = &self.rows[key];
        let count = records.len();
        let title = link(key).1;
        let (desc, tabs, field, action): (String, &[&str], usize, &str) = match key {
            "orders" => (
                format!(
                    "{} orders · {} to fulfil",
                    count,
                    records.iter().filter(|r| r[7] == "Unfulfilled").count()
                ),
                &[
                    "All",
                    "Unfulfilled",
                    "Packing",
                    "Ready to ship",
                    "Shipped",
                    "Delivered",
                    "Returned",
                ],
                7,
                "Create order",
            ),
            "customers" => (
                format!(
                    "{} customers · {} VIP",
                    count,
                    records.iter().filter(|r| r[1] == "VIP").count()
                ),
                &["All", "VIP", "Returning", "New", "At risk"],
                1,
                "",
            ),
            "inventory" => (
                format!(
                    "{} live products · {} low or out",
                    count,
                    records.iter().filter(|r| r[4] != "In stock").count()
                ),
                &["All", "Low stock", "Out of stock"],
                4,
                "",
            ),
            "orders/drafts" => (
                format!(
                    "{count} drafts · ${:.2} waiting",
                    records.iter().map(|r| num(&r[5])).sum::<f64>()
                ),
                &[],
                0,
                "New draft",
            ),
            "orders/abandoned" => (
                "7 waiting · $1,944 left in carts".into(),
                &[],
                0,
                "Remind shoppers",
            ),
            "team" => (
                format!("{count} people · fulfilment and support"),
                &[],
                0,
                "Invite someone",
            ),
            "discounts" => (
                format!(
                    "{} active codes",
                    records.iter().filter(|r| r[4] == "On").count()
                ),
                &[],
                0,
                "Create code",
            ),
            _ => (
                "Charges, refunds and failed attempts".into(),
                &["All", "Succeeded", "Processing", "Failed", "Refunded"],
                2,
                "Add a card",
            ),
        };
        let ids = self.filtered(cx);
        let total = ids.len();
        let pages = total.div_ceil(12).max(1);
        let page = self.page_no.min(pages - 1);
        let start = page * 12;
        let end = (start + 12).min(total);
        let visible = &ids[start..end];
        let header = self.heading(title, desc).when(!action.is_empty(), |d| {
            d.child(self.primary(self.btn(
                if key == "orders" {
                    "create-order"
                } else {
                    "section-action"
                },
                action,
                "plus",
                move |s, w, cx| s.popup(action, w, cx),
            )))
        });
        let headings = columns(key);
        let weights: &[f32] = match key {
            "orders" => &[44., 101., 168., 146., 134., 100., 125., 162., 108.],
            "customers" => &[322., 135., 173., 116., 144., 187.],
            "inventory" => &[44., 442., 315., 136., 152.],
            "orders/abandoned" => &[320., 106., 160., 136., 145., 136., 44.],
            "orders/drafts" => &[120., 300., 98., 165., 142., 125., 44.],
            "team" => &[384., 150., 164., 152.],
            "payments" => &[44., 348., 160., 189., 176., 161.],
            _ => &[],
        };
        let cell = |ix: usize| {
            let col = headings[ix];
            let weight = weights.get(ix).copied().unwrap_or(140.);
            row()
                .flex_1()
                .min_w_0()
                .flex_grow(weight)
                .h_full()
                .px(px(12.))
                .gap_2()
                .when(col.is_empty(), |c| {
                    c.w(px(44.)).flex_none().justify_center()
                })
                .when(
                    matches!(
                        col,
                        "Items"
                            | "Total"
                            | "Lifetime spend"
                            | "Amount"
                            | "Price"
                            | "Cart value"
                            | "Orders"
                    ),
                    |c| c.justify_end(),
                )
        };
        let mut head = row()
            .h(px(37.))
            .flex_shrink_0()
            .text_color(self.p.muted)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(12.));
        for (ix, &title) in headings.iter().enumerate() {
            if self.hidden.contains(&ix) {
                continue;
            }
            if title.is_empty() {
                head = head.child(cell(ix).when(ix == 0, |d| {
                    d.child(self.checkbox(usize::MAX, visible.to_vec()))
                }));
                continue;
            }
            let sort = self.sort.or((key == "orders").then_some((2, true)));
            let glyph = match sort {
                Some((c, r)) if c == ix => {
                    if r {
                        "arrow-down"
                    } else {
                        "arrow-up"
                    }
                }
                _ => "chevrons-up-down",
            };
            head = head.child(
                cell(ix).child(
                    self.hit(("sort", ix), title, move |s, _, _| {
                        s.sort = Some((ix, sort == Some((ix, false))));
                        s.page_no = 0
                    })
                    .gap_1()
                    .child(label(title))
                    .child(icon(glyph, 12.)),
                ),
            );
        }
        let table = self
            .card()
            .w_full()
            .min_w(px(match key {
                "orders" => 910.,
                "orders/abandoned" | "payments" => 900.,
                "orders/drafts" | "customers" | "inventory" => 800.,
                _ => 650.,
            }))
            .overflow_hidden()
            .child(head)
            .children(visible.iter().map(|&ix| {
                let record = &records[ix];
                let title = record
                    .iter()
                    .find(|s| !s.is_empty())
                    .cloned()
                    .unwrap_or_default();
                let mut r = self
                    .hit(id(format!("{key}-row-{ix}")), title, move |s, w, cx| {
                        s.activate_row(key, ix, w, cx)
                    })
                    .h(px(
                        if matches!(
                            key,
                            "customers" | "team" | "payments" | "inventory" | "orders/abandoned"
                        ) {
                            60.
                        } else {
                            41.
                        },
                    ))
                    .w_full()
                    .border_t_1()
                    .border_color(self.p.line.opacity(0.7))
                    .when(self.selected.contains(&ix), |d| d.bg(self.p.soft));
                for (j, &h) in headings.iter().enumerate() {
                    if self.hidden.contains(&j) {
                        continue;
                    }
                    let v = record[j].as_str();
                    let body = match h {
                        "" if j == 0 => cell(j).child(self.checkbox(ix, vec![ix])),
                        "" => cell(j).child(icon("ellipsis", 16.)),
                        "Status" | "Segment" | "Active" | "Reminder" => cell(j).child(self.pill(v)),
                        "Payment" => cell(j)
                            .gap_1()
                            .child(div().size(px(6.)).rounded_full().bg(self.p.muted))
                            .child(self.note(text(v)).text_color(self.p.fg)),
                        "Order" | "Draft" | "Code" => cell(j).child(
                            strong(text(v))
                                .font_family(cx.theme().mono_font_family.clone())
                                .text_size(px(12.)),
                        ),
                        "Method" => cell(j).child(label(Self::payment_method(v))),
                        "Customer" | "Shopper" | "Person" | "Product" if v.contains('\n') => {
                            cell(j)
                                .child(if h == "Product" {
                                    self.product_image(v, 36.)
                                } else {
                                    self.person(v)
                                })
                                .child(
                                    col().flex_1().child(strong(text(name(v)))).child(
                                        self.note(text(v.lines().nth(1).unwrap_or_default())),
                                    ),
                                )
                        }
                        "Customer" | "Total" | "Lifetime spend" | "Amount" | "Cart value" => {
                            cell(j).child(strong(text(v)))
                        }
                        _ => cell(j).child(label(text(v)).text_color(self.p.muted)),
                    };
                    r = r.child(body);
                }
                r
            }))
            .when(total == 0, |d| d.child(self.note("No matches found").p_6()));
        let toolbar = row()
            .w_full()
            .gap_2()
            .child(self.filter_box(cx))
            .child(space())
            .when(!self.selected.is_empty(), |r| {
                r.child(self.note(format!("{} selected", self.selected.len())))
            })
            .when(key == "orders", |r| {
                r.child(self.btn("orders-export", "Export", "download", |s, w, cx| {
                    s.export(w, cx)
                }))
            })
            .child(self.btn("column-menu", "Columns", "columns-3", |s, w, cx| {
                s.popup("Columns", w, cx)
            }));
        let mut footer = row()
            .w_full()
            .gap_1()
            .child(strong(format!(
                "{}–{end}",
                if total == 0 { 0 } else { start + 1 }
            )))
            .child(self.note(format!("of {total}")))
            .child(space())
            .child(
                self.hit("prev-page", "Previous page", |s, _, _| {
                    s.page_no = s.page_no.saturating_sub(1)
                })
                .gap_1()
                .px_2()
                .h_8()
                .opacity(if page == 0 { 0.4 } else { 1. })
                .child(icon("chevron-left", 14.))
                .child("Previous"),
            );
        let mut gap = false;
        for ix in 0..pages {
            if pages > 7
                && ix != 0
                && ix != pages - 1
                && ix.abs_diff(page) > 2
                && !(page < 3 && ix < 5)
                && !(page + 4 >= pages && ix + 5 >= pages)
            {
                if !gap {
                    footer = footer.child(self.note("…").px_2());
                    gap = true;
                }
                continue;
            }
            gap = false;
            let t = (ix + 1).to_string();
            footer = footer.child(
                self.hit(("page-num", ix), format!("Page {t}"), move |s, _, _| {
                    s.page_no = ix
                })
                .size_8()
                .justify_center()
                .rounded(crate::theme::RADIUS)
                .when(ix == page, |b| {
                    b.bg(self.p.primary).text_color(self.p.on_primary)
                })
                .child(t),
            );
        }
        footer = footer.child(
            self.hit("next-page", "Next page", move |s, _, _| {
                s.page_no = (page + 1).min(pages - 1)
            })
            .gap_1()
            .px_2()
            .h_8()
            .opacity(if page + 1 == pages { 0.4 } else { 1. })
            .child("Next")
            .child(icon("chevron-right", 14.)),
        );
        div()
            .id(id(format!("page-{key}")))
            .test_support()
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .child(
                col()
                    .p_6()
                    .gap_4()
                    .child(header.mb_2())
                    .when(matches!(key, "payments" | "orders/abandoned"), |b| {
                        b.child(self.summaries(key))
                    })
                    .when(key == "payments", |b| b.child(self.payment_cards()))
                    .when(!tabs.is_empty(), |b| {
                        b.child(
                            self.tabs(
                                tabs.iter()
                                    .enumerate()
                                    .map(|(i, &t)| {
                                        (
                                            t.to_string(),
                                            Some(if i == 0 {
                                                count
                                            } else {
                                                records.iter().filter(|r| r[field] == t).count()
                                            }),
                                        )
                                    })
                                    .collect(),
                            ),
                        )
                    })
                    .child(toolbar)
                    .child(div().id("table-scroll").overflow_x_scroll().child(table))
                    .child(footer),
            )
    }
}
