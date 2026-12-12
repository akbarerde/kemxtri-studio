//! Compact record details and edit previews for Console dialogs.
use super::*;

impl Console {
    fn identity(&self, image: impl IntoElement, title: &str, detail: &str, status: &str) -> Div {
        row()
            .w_full()
            .gap_3()
            .p_3()
            .rounded(crate::theme::RADIUS)
            .bg(self.p.bg)
            .border_1()
            .border_color(self.p.line)
            .child(image)
            .child(
                col()
                    .flex_1()
                    .gap(px(2.))
                    .child(strong(text(title)).text_size(px(14.)))
                    .when(!detail.is_empty(), |d| d.child(self.note(text(detail)))),
            )
            .when(!status.is_empty(), |d| d.child(self.pill(status)))
    }

    fn person_summary(&self, person: &str, status: &str) -> Div {
        let customer = if person.contains('\n') {
            person
        } else {
            self.rows["customers"]
                .iter()
                .find(|r| name(&r[0]) == person)
                .map_or(person, |r| r[0].as_str())
        };
        self.identity(
            self.person_avatar(customer, 40.),
            name(customer),
            customer.lines().nth(1).unwrap_or_default(),
            status,
        )
    }

    pub(super) fn record_details(&self) -> Div {
        let key = self.location.page;
        let r = &self.rows[key][self.active];
        let headings = tables::columns(key);
        let (person, status, details, total): (usize, usize, &[usize], Option<usize>) = match key {
            "orders/drafts" => (1, 3, &[0, 4, 2], Some(5)),
            "orders/abandoned" => (0, 4, &[1, 2, 3], Some(5)),
            "team" => (0, 2, &[1, 3], None),
            _ => return col(),
        };
        col()
            .gap_4()
            .child(self.person_summary(&r[person], &r[status]))
            .child(col().gap_3().children(details.iter().map(|&ix| {
                let heading = headings[ix];
                let value = r[ix].clone();
                row()
                    .justify_between()
                    .gap_2()
                    .child(self.note(heading))
                    .child(
                        label(value)
                            .when(heading == "Draft", |d| d.font_family(crate::theme::MONO)),
                    )
            })))
            .when_some(total, |panel, ix| {
                panel.child(self.line()).child(
                    row()
                        .justify_between()
                        .gap_3()
                        .child(strong(headings[ix]))
                        .child(
                            display(r[ix].clone())
                                .text_size(px(24.))
                                .line_height(px(28.))
                                .font_features(crate::theme::tabular_numbers())
                                .id("dialog-total")
                                .test_support()
                                .aria_label(r[ix].clone()),
                        ),
                )
            })
    }

    pub(super) fn order_context(&self) -> Div {
        let r = &self.rows["orders"][self.active];
        self.identity(
            self.person_avatar(&r[3], 40.),
            name(&r[3]),
            &format!("{} · {}", r[1], r[8]),
            &r[7],
        )
    }

    pub(super) fn review_context(&self) -> Div {
        let r = &self.rows["reviews"][self.active];
        col()
            .gap_2()
            .child(self.identity(
                self.product_image(&r[7], 40.),
                &r[2],
                &format!("{} · {}", r[7], r[8]),
                "",
            ))
            .child(strong(r[5].clone()))
            .child(div().text_color(self.p.muted).child(r[6].clone()))
    }

    pub(super) fn stock_status(qty: u32, threshold: u32) -> &'static str {
        if qty == 0 {
            "Out of stock"
        } else if qty <= threshold {
            "Low stock"
        } else {
            "In stock"
        }
    }

    fn stock_step(&self, more: bool, value: Option<u32>) -> impl IntoElement + use<> {
        let (id, glyph, title, next) = if more {
            (
                "stock-increase",
                CatalogIcon::Plus,
                "console.stock.increase",
                value.and_then(|n| n.checked_add(1)),
            )
        } else {
            (
                "stock-decrease",
                CatalogIcon::Minus,
                "console.stock.decrease",
                value.and_then(|n| n.checked_sub(1)),
            )
        };
        let field = self.fields[12].clone();
        let title = control_label(title);
        Button::new(id)
            .outline()
            .size_8()
            .flex_shrink_0()
            .icon(glyph)
            .disabled(next.is_none())
            .when(next.is_some(), |b| b.cursor_pointer())
            .accessibility_label(title.clone())
            .tooltip(title)
            .on_click(move |_, w, cx| {
                if let Some(next) = next {
                    field.update(cx, |input, cx| input.set_value(next.to_string(), w, cx));
                }
            })
    }

    pub(super) fn stock_editor(&self, next: Option<u32>) -> Div {
        let item = &self.rows["inventory"][self.active];
        let product = &item[1];
        let current = item[2].parse::<u32>().unwrap_or_default();
        let threshold = self.rows["products"]
            .iter()
            .find(|p| p[0] == name(product))
            .and_then(|p| p[12].parse::<u32>().ok())
            .unwrap_or(10);
        let title = control_label("console.stock.new");
        let mut body = col()
            .gap_4()
            .child(self.identity(
                self.product_image(product, 52.),
                name(product),
                product.lines().nth(1).unwrap_or_default(),
                &item[4],
            ))
            .child(
                col()
                    .gap_2()
                    .child(
                        row().justify_between().child(strong(title.clone())).child(
                            row()
                                .gap_2()
                                .child(self.note(control_label("console.stock.current")))
                                .child(strong(item[2].clone()).font_family(crate::theme::MONO)),
                        ),
                    )
                    .child(
                        row()
                            .gap_2()
                            .child(self.stock_step(false, next))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .id("stock-input")
                                    .test_support()
                                    .child(Input::new(&self.fields[12]).aria_label(title)),
                            )
                            .child(self.stock_step(true, next)),
                    ),
            );
        let Some(qty) = next else {
            return body.child(
                self.note(control_label("console.stock.invalid"))
                    .text_color(self.p.red)
                    .id("stock-error")
                    .test_support(),
            );
        };
        let delta = i64::from(qty) - i64::from(current);
        let change = if delta == 0 {
            control_label("console.stock.same")
        } else {
            format!("{delta:+}").into()
        };
        let status = Self::stock_status(qty, threshold);
        let ink = match delta.cmp(&0) {
            std::cmp::Ordering::Less => self.p.orange,
            std::cmp::Ordering::Greater => self.p.green,
            _ => self.p.muted,
        };
        body = body.child(
            row()
                .gap_2()
                .child(self.note(control_label("console.stock.change")))
                .child(
                    strong(change.clone())
                        .text_color(ink)
                        .font_features(crate::theme::tabular_numbers())
                        .id("stock-change")
                        .test_support()
                        .aria_label(change),
                )
                .child(space())
                .child(self.note(control_label("console.stock.after")))
                .child(
                    self.pill(status)
                        .id("stock-preview")
                        .test_support()
                        .aria_label(status),
                ),
        );
        body
    }
}
