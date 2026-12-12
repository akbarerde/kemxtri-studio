use super::*;
const SIZES: [&str; 5] = ["XS", "S", "M", "L", "XL"];
impl Console {
    pub(super) fn pick_field(
        &self,
        idx: usize,
        title: &'static str,
        placeholder: &'static str,
        choices: Vec<String>,
        cx: &App,
    ) -> Div {
        let field = self.fields[12 + idx].clone();
        let selected = self.value(12 + idx, cx);
        let weak = self.this.clone();
        let reset = title == "Product";
        col().flex_1().gap_1().child(strong(title)).child(
            Button::new(("pick", idx))
                .outline()
                .w_full()
                .disabled(choices.is_empty())
                .label(if selected.is_empty() {
                    placeholder.to_string()
                } else {
                    selected.clone()
                })
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _, _| {
                    for value in &choices {
                        let field = field.clone();
                        let v = value.clone();
                        let weak = weak.clone();
                        menu = menu.item(
                            PopupMenuItem::new(v.clone())
                                .checked(v == selected)
                                .on_click(move |_, w, cx| {
                                    field.update(cx, |input, cx| input.set_value(v.clone(), w, cx));
                                    let _ = weak.update(cx, |s, cx| {
                                        if reset {
                                            s.fields[14].update(cx, |x, cx| x.set_value("", w, cx));
                                        }
                                        s.toast = None;
                                        cx.notify()
                                    });
                                }),
                        );
                    }
                    menu
                }),
        )
    }
    pub(super) fn order_form(&self, draft: bool, cx: &App) -> Div {
        let product = self.rows["products"]
            .iter()
            .find(|r| r[0] == self.value(13, cx));
        let qty = self.value(15, cx).parse::<u32>().unwrap_or(1);
        let step = |plus| {
            self.hit(
                if plus { "increase" } else { "decrease" },
                if plus { "Increase" } else { "Decrease" },
                move |s, w, cx| {
                    let n = if plus {
                        qty.saturating_add(1)
                    } else {
                        qty.saturating_sub(1).max(1)
                    };
                    s.fields[15].update(cx, |v, cx| v.set_value(n.to_string(), w, cx));
                },
            )
            .size_7()
            .justify_center()
            .child(icon(if plus { "plus" } else { "minus" }, 14.))
        };
        let sizes = product
            .map(|p| {
                SIZES
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| draft || p[7 + *i] != "0")
                    .map(|(_, s)| s.to_string())
                    .collect()
            })
            .unwrap_or_default();
        let total = product.map(|p| format!("${:.2}", num(&p[1]) * f64::from(qty)));
        let names = self.rows["customers"]
            .iter()
            .map(|r| name(&r[0]).to_owned())
            .collect();
        let products = self.rows["products"]
            .iter()
            .filter(|r| r[3] == "Active")
            .map(|p| p[0].clone())
            .collect();
        col()
            .gap_3()
            .child(div().text_color(self.p.muted).child(if draft {
                "Save an order to finish later or send an invoice."
            } else {
                "Add an order taken by phone, message or in person. It joins the fulfilment queue."
            }))
            .child(self.pick_field(0, "Customer", "Choose a customer", names, cx))
            .child(self.pick_field(1, "Product", "Choose a product", products, cx))
            .child(
                row()
                    .gap_3()
                    .child(self.pick_field(2, "Size", "Size", sizes, cx))
                    .child(
                        col().flex_1().gap_1().child(strong("Quantity")).child(
                            row()
                                .w_full()
                                .h_8()
                                .rounded(crate::theme::RADIUS)
                                .border_1()
                                .border_color(self.p.line)
                                .child(step(false))
                                .child(
                                    div().flex_1().min_w_0().child(
                                        Input::new(&self.fields[15])
                                            .small()
                                            .aria_label("Quantity")
                                            .appearance(false)
                                            .bordered(false),
                                    ),
                                )
                                .child(step(true)),
                        ),
                    ),
            )
            .child(self.pick_field(
                4,
                "Channel",
                "Channel",
                CHANNELS.iter().map(|v| v.to_string()).collect(),
                cx,
            ))
            .when_some(total, |d, t| d.child(row().justify_end().child(strong(t))))
    }
    pub(super) fn record_event(&mut self, ix: usize, action: &str) {
        let code = self.rows["orders"][ix][1].clone();
        self.rows
            .entry("events".into())
            .or_default()
            .insert(0, vec![code, action.into()]);
    }
    pub(super) fn advance(&mut self, ix: usize, status: &str, cx: &mut Context<Self>) {
        self.rows.get_mut("orders").unwrap()[ix][7] = status.into();
        self.record_event(
            ix,
            match status {
                "Packing" => "Picking started",
                "Ready to ship" => "Packed and labelled",
                "Shipped" => "Handed to carrier",
                s => s,
            },
        );
        self.save(cx);
    }
    pub(super) fn change_units(&mut self, product: &str, size: &str, delta: i64) -> bool {
        let Some(slot) = SIZES.iter().position(|v| *v == size) else {
            return false;
        };
        let Some(p) = self
            .rows
            .get_mut("products")
            .unwrap()
            .iter_mut()
            .find(|p| p[0] == product)
        else {
            return false;
        };
        let current = p[7 + slot].parse::<u32>().unwrap_or(0);
        let Ok(new) = u32::try_from(i64::from(current) + delta) else {
            return false;
        };
        p[7 + slot] = new.to_string();
        let qty = p[7..12]
            .iter()
            .filter_map(|s| s.parse::<u64>().ok())
            .sum::<u64>();
        let low = qty <= p[12].parse::<u64>().unwrap_or(10);
        p[4] = format!("{qty} in stock{}", if low { " · Low" } else { "" });
        if let Some(r) = self
            .rows
            .get_mut("inventory")
            .unwrap()
            .iter_mut()
            .find(|r| name(&r[1]) == product)
        {
            r[2] = qty.to_string();
            r[4] = if qty == 0 {
                "Out of stock"
            } else if low {
                "Low stock"
            } else {
                "In stock"
            }
            .into();
        }
        true
    }
    pub(super) fn line_items(&self, code: &str) -> Vec<[String; 4]> {
        let mut items = Vec::new();
        if let Some((part, _)) = self
            .details
            .get(code)
            .and_then(|d| d.0.split_once("\nItems\n"))
            .and_then(|(_, s)| s.split_once("\nSubtotal"))
        {
            for group in part
                .lines()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .as_chunks::<4>()
                .0
            {
                items.push(group.map(str::to_owned));
            }
        } else if let Some(v) = self
            .rows
            .get("order_items")
            .and_then(|a| a.iter().find(|r| r[0] == code))
        {
            items.push([
                v[1].clone(),
                v[2].clone(),
                format!("{} × ${:.2}", v[3], num(&v[4]) / num(&v[3]).max(1.)),
                v[4].clone(),
            ]);
        }
        items
    }
    pub(super) fn credits(&self, code: &str) -> f64 {
        self.rows
            .get("credits")
            .into_iter()
            .flatten()
            .filter(|r| r[0] == code)
            .map(|r| num(&r[1]))
            .sum()
    }
    pub(super) fn balance(&self, ix: usize) -> f64 {
        let order = &self.rows["orders"][ix];
        if order[6] == "Refunded" {
            0.
        } else {
            (num(&order[8]) - self.credits(&order[1])).max(0.)
        }
    }
    pub(super) fn refund(&mut self, ix: usize, f: &[String]) -> bool {
        let Ok(amount) = f[0].parse::<f64>() else {
            return false;
        };
        let available = self.balance(ix);
        if !(amount >= 0.01
            && amount <= available
            && (amount * 100. - (amount * 100.).round()).abs() < 1e-6)
            || f[1].is_empty()
        {
            return false;
        }
        let code = self.rows["orders"][ix][1].clone();
        if self.toggles.remove("restock") && !self.toggles.contains(&format!("returned-{code}")) {
            for [product, variant, quantity, _] in self.line_items(&code) {
                let size = variant.split(" · ").nth(1).unwrap_or(&variant);
                let qty = quantity
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                self.change_units(&product, size, qty);
            }
            self.toggles.insert(format!("returned-{code}"));
        }
        self.rows.entry("credits".into()).or_default().push(vec![
            code.clone(),
            format!("{amount:.2}"),
            f[1].clone(),
        ]);
        self.rows.get_mut("orders").unwrap()[ix][6] = if available - amount < 0.005 {
            "Refunded"
        } else {
            "Partially refunded"
        }
        .into();
        self.record_event(ix, &format!("Refunded ${amount:.2} · {}", f[1]));
        true
    }
}
