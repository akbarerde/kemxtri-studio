use super::*;

const CATEGORY: &str = "Category is";
const PRICE: &str = "Price up to";
const MANUAL: &str = "Picked by hand";

fn category(p: &[String]) -> &str {
    p[2].split(" · ").next().unwrap_or_default()
}

fn matches_rule(p: &[String], rule: &str, value: &str) -> bool {
    match rule {
        CATEGORY => category(p) == value,
        PRICE => value.parse::<f64>().is_ok_and(|limit| num(&p[1]) <= limit),
        _ => false,
    }
}

impl Console {
    pub(super) fn edit_collection(&mut self, edit: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.chosen.clear();
        if !edit {
            self.dialog_values(&["", "Manual", CATEGORY, "", ""], w, cx);
            return;
        }
        let r = &self.rows["collections"][self.active];
        let detail = r[1].split_once(" · ").map_or("", |(_, d)| d);
        let (rule, value) = if let Some(price) = detail.strip_prefix("Price up to $") {
            (PRICE, price)
        } else {
            (CATEGORY, detail.strip_prefix("Category is ").unwrap_or(""))
        };
        // Products keep their position in the local catalog, even when renamed.
        let selected = r.get(5).map_or_else(
            || match r[0].as_str() {
                "Summer linen" => "0,3,7,8,10,29",
                "New this season" => "12,16,18,21,26,28",
                "Gifts" => "28,29,30,31,32",
                _ => "",
            },
            String::as_str,
        );
        self.chosen = selected.split(',').filter_map(|v| v.parse().ok()).collect();
        self.dialog_values(&[&r[0], &r[2], rule, value, ""], w, cx);
    }

    pub(super) fn collection_form(&self, cx: &App) -> Div {
        let manual = self.value(13, cx) == "Manual";
        let rule = self.value(14, cx);
        let value = self.value(15, cx);
        let q = self.value(16, cx).to_lowercase();
        let mut form = col()
            .gap_3()
            .child(self.field(12, "Name"))
            .child(self.pick_field(
                1,
                "Type",
                "Collection type",
                vec!["Manual".into(), "Automatic".into()],
                cx,
            ));
        let products = &self.rows["products"];
        let count = if manual {
            self.chosen.len()
        } else {
            products
                .iter()
                .filter(|p| matches_rule(p, &rule, &value))
                .count()
        };
        if manual {
            form = form.child(self.field(16, "Search products"));
        } else {
            let mut categories = products
                .iter()
                .map(|p| category(p).to_string())
                .collect::<Vec<_>>();
            categories.sort();
            categories.dedup();
            form = form.child(
                row()
                    .gap_2()
                    .child(self.pick_field(
                        2,
                        "Rule",
                        "Select rule",
                        vec![CATEGORY.into(), PRICE.into()],
                        cx,
                    ))
                    .child(if rule == PRICE {
                        self.field(15, "Maximum price ($)")
                    } else {
                        self.pick_field(3, "Category", "Choose category", categories, cx)
                    }),
            );
        }
        let mut list = col();
        for (i, p) in products.iter().enumerate() {
            if manual && !p[0].to_lowercase().contains(&q)
                || !manual && !matches_rule(p, &rule, &value)
            {
                continue;
            }
            let info = row()
                .flex_1()
                .gap_3()
                .child(self.product_image(&p[0], 32.))
                .child(label(p[0].clone()))
                .child(space())
                .child(self.note(p[1].clone()));
            if manual {
                list = list.child(
                    self.hit(("choose", i), p[0].clone(), move |s, _, _| {
                        if !s.chosen.remove(&i) {
                            s.chosen.insert(i);
                        }
                    })
                    .h_10()
                    .gap_2()
                    .px_2()
                    .rounded(crate::theme::RADIUS)
                    .child(icon(
                        if self.chosen.contains(&i) {
                            "square-check"
                        } else {
                            "square"
                        },
                        16.,
                    ))
                    .child(info),
                );
            } else {
                list = list.child(info.py_1());
            }
        }
        form.child(strong(format!(
            "{count} {}",
            if count == 1 { "product" } else { "products" }
        )))
        .child(
            div()
                .id("collection-products")
                .h(px(215.))
                .overflow_y_scroll()
                .child(list),
        )
    }

    pub(super) fn save_collection(&mut self, edit: bool, f: &[String]) -> bool {
        let manual = f[1] == "Manual";
        let mut ids = self.chosen.iter().copied().collect::<Vec<_>>();
        ids.sort_unstable();
        let products = &self.rows["products"];
        let (rule, count) = if manual {
            (MANUAL.to_string(), ids.len())
        } else {
            if (f[2] == PRICE && !f[3].parse::<f64>().is_ok_and(|n| n.is_finite() && n >= 0.))
                || (f[2] == CATEGORY && !products.iter().any(|p| category(p) == f[3]))
            {
                self.toast = Some("Choose a category or enter a valid price.".into());
                return false;
            }
            let rule = if f[2] == PRICE {
                format!("Price up to ${}", f[3])
            } else {
                format!("Category is {}", f[3])
            };
            (
                rule,
                products
                    .iter()
                    .filter(|p| matches_rule(p, &f[2], &f[3]))
                    .count(),
            )
        };
        let rows = self.rows.get_mut("collections").unwrap();
        let status = if edit {
            rows[self.active][3].clone()
        } else {
            "In the shop".into()
        };
        let item = vec![
            f[0].clone(),
            format!(
                "{count} {} · {rule}",
                if count == 1 { "product" } else { "products" }
            ),
            f[1].clone(),
            status,
            "Updated just now".into(),
            ids.iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(","),
        ];
        if edit {
            rows[self.active] = item;
        } else {
            rows.push(item);
        }
        true
    }

    pub(super) fn refresh_collections(&mut self) {
        let Some(mut rows) = self.rows.remove("collections") else {
            return;
        };
        for r in rows.iter_mut().filter(|r| r[2] == "Automatic") {
            let Some((_, detail)) = r[1].split_once(" · ") else {
                continue;
            };
            let (rule, value) = if let Some(v) = detail.strip_prefix("Price up to $") {
                (PRICE, v)
            } else if let Some(v) = detail.strip_prefix("Category is ") {
                (CATEGORY, v)
            } else {
                continue;
            };
            let count = self.rows["products"]
                .iter()
                .filter(|p| matches_rule(p, rule, value))
                .count();
            r[1] = format!(
                "{count} {} · {detail}",
                if count == 1 { "product" } else { "products" }
            );
        }
        self.rows.insert("collections".into(), rows);
    }
}
