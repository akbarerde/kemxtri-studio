use super::*;
impl Console {
    pub(super) fn valid(rows: &Rows) -> bool {
        if ["events", "credits"].iter().any(|k| {
            rows.get(*k)
                .is_some_and(|items| items.iter().any(|r| r.len() < 2))
        }) {
            return false;
        }
        if rows.get("returns").is_none_or(Vec::is_empty)
            || rows.get("team").is_none_or(Vec::is_empty)
            || rows
                .get("order_items")
                .is_some_and(|r| r.iter().any(|v| v.len() < 5))
            || rows
                .get("cards")
                .is_some_and(|r| r.iter().any(|v| v.len() < 3))
        {
            return false;
        }
        Self::seed().iter().all(|(key, reference)| {
            rows.get(key).is_some_and(|r| {
                r.iter().all(|v| {
                    v.len()
                        >= reference[0]
                            .len()
                            .min(if key == "reviews" { 11 } else { usize::MAX })
                })
            })
        })
    }
    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        let Ok(json) = serde_json::to_vec(&(&self.rows, &self.store_name, &self.toggles)) else {
            return;
        };
        if std::fs::write(&self.file, json).is_err() {
            self.toast = Some("Could not save the local demo.".into());
        }
        cx.notify();
    }
    pub(super) fn activate_result(
        &mut self,
        loc: Location,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        w.focus(&self.root_focus, cx);
        match loc.page {
            "create-order" => self.popup("Create order", w, cx),
            "export-data" => self.popup("Export data", w, cx),
            _ => self.pending_navigation(loc, cx),
        }
    }
    pub(super) fn hits(&self, cx: &App) -> Vec<(String, Location)> {
        let q = self.search.read(cx).value().trim().to_lowercase();
        let mut hits = Vec::new();
        if q.is_empty() && self.search_scope == 0 {
            return [
                ("orders", "Orders"),
                ("products", "Products"),
                ("inventory", "Inventory"),
                ("customers", "Customers"),
                ("reviews", "Reviews"),
                ("create-order", "Create order"),
                ("products/new", "New product"),
                ("export-data", "Export data"),
            ]
            .into_iter()
            .map(|(page, t)| {
                (
                    t.to_string(),
                    Location {
                        page,
                        ..Default::default()
                    },
                )
            })
            .collect();
        }
        for &(page, title, _) in NAV.iter().chain(&[
            ("create-order", "Create order", "plus"),
            ("export-data", "Export data", "download"),
        ]) {
            if self.search_scope == 0 && title.to_lowercase().contains(&q) {
                hits.push((
                    title.into(),
                    Location {
                        page,
                        ..Default::default()
                    },
                ));
            }
        }
        {
            for (i, key) in ["orders", "products", "customers"].into_iter().enumerate() {
                if self.search_scope != 0 && self.search_scope != i + 1 {
                    continue;
                }
                for (ix, r) in self.rows[key]
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.iter().any(|v| v.to_lowercase().contains(&q)))
                    .take(if self.search_scope == 0 { 4 } else { 10 })
                {
                    let title = if key == "orders" {
                        format!("{} · {} · {}", r[1], r[3], r[8])
                    } else {
                        name(&r[0]).to_string()
                    };
                    hits.push((
                        title,
                        Location {
                            page: key,
                            detail: Some(ix),
                            channel: None,
                        },
                    ));
                }
            }
        }
        hits.truncate(10);
        hits
    }
    pub(super) fn export(&self, _w: &mut Window, cx: &mut Context<Self>) {
        let dialog = self.overlay.as_deref() == Some("Export data");
        let key = if dialog {
            match self.value(12, cx).as_str() {
                "Products and stock" => "products",
                "Customers" => "customers",
                _ => "orders",
            }
        } else {
            self.location.page
        };
        let days = match self.value(13, cx).as_str() {
            "Last 7 days" if dialog => 7,
            "Last 30 days" if dialog => 30,
            _ => 0,
        };
        let ids = if !dialog {
            self.filtered(cx)
        } else {
            (0..self.rows[key].len())
                .filter(|i| {
                    if days == 0 || key == "products" {
                        return true;
                    }
                    let date = &self.rows[key][*i][if key == "orders" { 2 } else { 4 }];
                    if date.contains("Dec")
                        || date.contains("ago")
                        || date == "Yesterday"
                        || date == "Just now"
                    {
                        return true;
                    }
                    days == 30
                        && date.contains("Nov")
                        && date
                            .split_whitespace()
                            .next()
                            .and_then(|s| s.parse::<usize>().ok())
                            .is_some_and(|d| d >= 8)
                })
                .collect()
        };
        let headers: &[&str] = if key == "products" {
            &[
                "Product",
                "Price",
                "Category / Colour",
                "Status",
                "Stock",
                "",
                "Cost",
                "XS",
                "S",
                "M",
                "L",
                "XL",
                "Reorder at",
            ]
        } else {
            tables::columns(key)
        };
        let line = |row: &[String]| {
            row.iter()
                .enumerate()
                .filter(|(i, _)| headers.get(*i).is_some_and(|name| !name.is_empty()))
                .map(|(_, v)| {
                    let guard = if v.starts_with(['=', '+', '-', '@']) {
                        "'"
                    } else {
                        ""
                    };
                    format!("\"{guard}{}\"", v.replace('"', "\"\""))
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        let mut lines = vec![line(
            &headers.iter().map(|h| h.to_string()).collect::<Vec<_>>(),
        )];
        for ix in ids {
            if dialog || self.selected.is_empty() || self.selected.contains(&ix) {
                lines.push(line(&self.rows[key][ix]));
            }
        }
        let path = cx.prompt_for_new_path(
            Path::new("."),
            Some(&format!("kemxtri-{}.csv", key.replace('/', "-"))),
        );
        cx.spawn(async move |s, cx| {
            if let Ok(Ok(Some(path))) = path.await {
                let ok = cx
                    .background_executor()
                    .spawn(async move { std::fs::write(path, lines.join("\r\n")).is_ok() })
                    .await;
                let _ = s.update(cx, |s, cx| {
                    s.announce(
                        if ok {
                            "CSV exported"
                        } else {
                            "Could not write CSV"
                        },
                        cx,
                    )
                });
            }
        })
        .detach();
    }
    pub(super) fn value(&self, i: usize, cx: &App) -> String {
        self.fields[i].read(cx).value().trim().to_string()
    }
    pub(super) fn values(&self, values: &[&str], w: &mut Window, cx: &mut Context<Self>) {
        for (ix, value) in values.iter().enumerate() {
            self.fields[ix].update(cx, |input, cx| input.set_value(value.to_string(), w, cx));
        }
    }
    pub(super) fn field(&self, idx: usize, title: &'static str) -> Div {
        col()
            .gap_1()
            .flex_1()
            .child(label(title).font_weight(FontWeight::MEDIUM))
            .child(Input::new(&self.fields[idx]).aria_label(title))
    }
    // Dialogs must not overwrite the product or store currently being edited.
    pub(super) fn dialog_values(&self, values: &[&str], w: &mut Window, cx: &mut Context<Self>) {
        for (field, value) in self.fields[12..].iter().zip(values) {
            field.update(cx, |input, cx| input.set_value(value.to_string(), w, cx));
        }
    }
    pub(super) fn popup(&mut self, title: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.toast = None;
        if title == "Ask Assistant" {
            self.overlay = None;
            self.assistant = !self.assistant;
            if self.assistant {
                w.focus(&self.question.focus_handle(cx), cx);
            }
            cx.notify();
            return;
        }
        self.cancel_shipment();
        self.overlay = Some(title.into());
        match title {
            "Lanyard" => {
                let parent = self.this.clone();
                self.badge = Some(cx.new(|_| lanyard::Lanyard::new(parent)));
            }
            "Export data" => self.dialog_values(
                &[
                    match self.location.page {
                        "products" | "inventory" => "Products and stock",
                        "customers" => "Customers",
                        _ => "Orders",
                    },
                    "All time",
                ],
                w,
                cx,
            ),
            "Create order" | "New draft" => {
                self.dialog_values(&["", "", "", "1", "Online store"], w, cx)
            }
            "Invite someone" => self.dialog_values(&["", "", "Member"], w, cx),
            "Create code" => self.dialog_values(&["", "15% off", "No end date"], w, cx),
            "New collection" | "Collection" => self.edit_collection(title == "Collection", w, cx),
            "Refund" => {
                self.toggles.remove("restock");
                self.dialog_values(&[&format!("{:.2}", self.balance(self.active)), ""], w, cx)
            }
            "Ship order" => self.dialog_values(&["UPS", ""], w, cx),
            "Adjust stock" => self.dialog_values(&[&self.rows["inventory"][self.active][2]], w, cx),
            "Reply" => {
                let r = &self.rows["reviews"][self.active];
                self.dialog_values(
                    &[r.get(10)
                        .filter(|_| r.len() > 11)
                        .map_or("", String::as_str)],
                    w,
                    cx,
                )
            }
            "Contact support" => self.dialog_values(&[""], w, cx),
            _ => {}
        }
        cx.notify();
    }
    fn commit(&mut self, k: &str, w: &mut Window, cx: &mut Context<Self>) {
        let mut f = (12..17).map(|i| self.value(i, cx)).collect::<Vec<_>>();
        let ix = self.active;
        if f[0].is_empty()
            && matches!(
                k,
                "Create order"
                    | "New draft"
                    | "Invite someone"
                    | "Create code"
                    | "New collection"
                    | "Collection"
                    | "Reply"
                    | "Contact support"
            )
        {
            self.toast = Some("Complete the required fields.".into());
            return;
        }
        match k {
            "Export data" => {
                self.export(w, cx);
                self.overlay = None;
                return;
            }
            "Create order" | "New draft" => {
                let Some(product) = self.rows["products"]
                    .iter()
                    .find(|r| r[0].eq_ignore_ascii_case(&f[1]))
                else {
                    self.toast = Some("Choose a product from the catalog.".into());
                    return;
                };
                let Some(qty) = f[3].parse::<u32>().ok().filter(|n| *n > 0) else {
                    self.toast = Some("Enter a positive quantity.".into());
                    return;
                };
                let total = format!("${:.2}", num(&product[1]) * qty as f64);
                if f[2].is_empty() {
                    self.toast = Some("Choose a size.".into());
                    return;
                }
                if k == "Create order" && !self.change_units(&f[1], &f[2], -i64::from(qty)) {
                    self.toast = Some("Not enough stock in that size.".into());
                    return;
                }

                if k == "New draft" {
                    let drafts = self.rows.get_mut("orders/drafts").unwrap();
                    let code = format!("D-{}", drafts.len() + 1);
                    drafts.insert(
                        0,
                        vec![
                            code.clone(),
                            f[0].clone(),
                            f[3].clone(),
                            "Draft".into(),
                            "Just now".into(),
                            total.clone(),
                            String::new(),
                        ],
                    );
                    self.rows
                        .entry("order_items".into())
                        .or_default()
                        .push(vec![code, f[1].clone(), f[2].clone(), f[3].clone(), total]);
                    self.go("orders/drafts", cx)
                } else {
                    let orders = self.rows.get_mut("orders").unwrap();
                    let order = format!("MS-{}", orders.len() + 1001);
                    orders.insert(
                        0,
                        vec![
                            String::new(),
                            order.clone(),
                            "Just now".into(),
                            f[0].clone(),
                            f[4].clone(),
                            f[3].clone(),
                            "Paid".into(),
                            "Unfulfilled".into(),
                            total.clone(),
                        ],
                    );
                    self.rows
                        .entry("order_items".into())
                        .or_default()
                        .push(vec![order, f[1].clone(), f[2].clone(), f[3].clone(), total]);
                    for loc in self
                        .history
                        .iter_mut()
                        .chain(std::iter::once(&mut self.location))
                    {
                        if loc.page == "orders"
                            && let Some(i) = &mut loc.detail
                        {
                            *i += 1;
                        }
                    }
                    self.forward.clear();
                    self.record_event(0, "Order placed");
                    self.record_event(0, "Payment captured");
                    self.go("orders", cx)
                }
            }
            "Adjust stock" => {
                let Ok(qty) = f[0].parse::<u32>() else {
                    self.toast = Some(control_label("console.stock.invalid").to_string());
                    return;
                };
                let item = &mut self.rows.get_mut("inventory").unwrap()[ix];
                item[2] = qty.to_string();
                item[4] = Self::stock_status(qty, 10).into();
                let title = name(&item[1]).to_string();
                if let Some(p) = self
                    .rows
                    .get_mut("products")
                    .unwrap()
                    .iter_mut()
                    .find(|r| r[0] == title)
                {
                    let mut left = qty;
                    for size in &mut p[7..12] {
                        let keep = size.parse::<u32>().unwrap_or(0).min(left);
                        left -= keep;
                        *size = keep.to_string();
                    }
                    p[9] = (p[9].parse::<u32>().unwrap_or(0) + left).to_string();
                    let threshold = p[12].parse::<u32>().unwrap_or(10);
                    let low = qty <= threshold;
                    let status = Self::stock_status(qty, threshold);
                    p[4] = format!("{qty} in stock{}", if low { " · Low" } else { "" });
                    self.rows.get_mut("inventory").unwrap()[ix][4] = status.into();
                }
            }
            "Invite someone" => {
                if !f[1].contains('@') {
                    self.toast = Some("Enter an email address.".into());
                    return;
                }
                self.rows.get_mut("team").unwrap().push(vec![
                    format!("{}\n{}", f[0], f[1]),
                    f[2].clone(),
                    "Invited".into(),
                    "Never".into(),
                ]);
            }
            "Create code" => {
                self.rows.get_mut("discounts").unwrap().push(vec![
                    f[0].to_uppercase(),
                    f[1].clone(),
                    "0".into(),
                    f[2].clone(),
                    "On".into(),
                ]);
            }
            "New collection" | "Collection" => {
                if !self.save_collection(k == "Collection", &f) {
                    return;
                }
            }
            "Reply" => {
                let author = format!("{} replied · Just now", name(&self.rows["team"][0][0]));
                let r = &mut self.rows.get_mut("reviews").unwrap()[ix];
                r.truncate(9);
                r.extend([author, f.remove(0), "Edit".into()]);
            }
            "Draft order" => {
                self.rows.get_mut("orders/drafts").unwrap()[ix][3] = "Invoice sent".into()
            }
            "Checkout" => self.rows.get_mut("orders/abandoned").unwrap()[ix][4] = "Sent".into(),
            "Remind shoppers" => {
                for r in self.rows.get_mut("orders/abandoned").unwrap() {
                    if r[4] == "Not sent" {
                        r[4] = "Sent".into();
                    }
                }
            }
            "Ship order" => {
                if f[1].is_empty() {
                    self.toast = Some("Enter the tracking number.".into());
                    return;
                }
                self.finish_shipment(ix);
                self.advance(ix, "Shipped", cx);
                let order = &self.rows["orders"][ix][1];
                self.toggles
                    .insert(format!("tracking:{order}:{} · {}", f[0], f[1]));
            }
            "Refund" => {
                if !self.refund(ix, &f) {
                    self.toast = Some("Enter a valid amount and choose a reason.".into());
                    return;
                }
            }
            "Reset demo data" => {
                self.rows = Self::seed();
                self.rows.insert("cards".into(), Self::sample_cards());
                self.conversation.clear();
                self.toggles.clear();
                self.store_name = "KEMXTRI".into();
                self.go("overview", cx);
                self.history.clear();
                self.forward.clear();
            }
            "Contact support" => {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(f.remove(0)));
                self.announce("Message copied", cx);
                return;
            }
            "Add a card" => {
                let cards = self.rows.entry("cards".into()).or_default();
                let number = (6000..)
                    .map(|n| n.to_string())
                    .find(|n| !cards.iter().any(|r| r[1] == *n))
                    .unwrap();
                cards.push(vec!["Visa".into(), number, "08/28".into()]);
            }
            "Upgrade" => {
                self.toggles.insert("Pro".into());
            }

            _ => {}
        }
        self.save(cx);
        self.announce("Updated in this demo", cx);
        let _ = w;
    }
    fn profile(&self) -> Div {
        col()
            .gap_2()
            .child(self.profile_identity())
            .child(self.line())
            .child(
                row()
                    .gap_2()
                    .child(icon("palette", 14.))
                    .child(self.note("Appearance")),
            )
            .child(self.appearance())
            .child(self.line())
            .child(
                self.hit(
                    "profile-assistant",
                    if self.assistant {
                        "Close assistant"
                    } else {
                        "Ask Assistant"
                    },
                    |s, w, cx| s.popup("Ask Assistant", w, cx),
                )
                .h(px(34.))
                .px_3()
                .gap_3()
                .rounded(crate::theme::RADIUS)
                .child(icon("sparkles", 16.))
                .child(if self.assistant {
                    "Close assistant"
                } else {
                    "Ask Assistant"
                }),
            )
            .children(
                [
                    ("Store settings", "settings", "settings", 0),
                    ("Team", "team", "users", 0),
                    ("Integrations", "channels", "plug", 0),
                ]
                .map(|(t, target, g, ix)| {
                    self.hit(t, t, move |s, _, cx| {
                        s.go(target, cx);
                        s.active = ix;
                        if target == "settings" {
                            s.settings_scroll.scroll_to_top_of_item(ix);
                        }
                    })
                    .h(px(34.))
                    .px_3()
                    .gap_3()
                    .rounded(crate::theme::RADIUS)
                    .child(icon(g, 16.))
                    .child(t)
                }),
            )
            .child(self.line())
            .child(self.btn("marlow-studio", "Studio", "printer", |s, _, cx| {
                s.overlay = None;
                let _ = s.parent.update(cx, |p, cx| p.set_mode(AppMode::Studio, cx));
            }))
    }

    pub(super) fn overlay_view(&self, k: &str, cx: &App) -> impl IntoElement {
        let mut body = col().gap_3();
        let document = receipt::DocumentKind::for_dialog(k);
        let mut can_submit = true;
        let mut submit = "";
        let mut fields: &[&str] = &[];
        match k {
            "Export data" => {
                body = body
                    .child(self.note("Download a CSV you can open in Excel, Numbers or Sheets."))
                    .child(
                        self.pick_field(
                            0,
                            "What to export",
                            "Orders",
                            ["Orders", "Products and stock", "Customers"]
                                .map(String::from)
                                .to_vec(),
                            cx,
                        ),
                    )
                    .child(
                        self.pick_field(
                            1,
                            "Date range",
                            "All time",
                            ["Last 7 days", "Last 30 days", "All time"]
                                .map(String::from)
                                .to_vec(),
                            cx,
                        ),
                    );
                submit = "Download CSV";
            }
            "Account" => body = self.profile(),
            "Order summary" => body = self.order_summary(),
            "Search" => {
                let hits = self.hits(cx);
                let initial = self.search.read(cx).value().is_empty() && self.search_scope == 0;
                body = col()
                    .child(
                        row()
                            .gap_1()
                            .pb_2()
                            .children(
                                ["All", "Orders", "Products", "Customers"]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, t)| {
                                        self.hit(("scope", i), t, move |s, w, cx| {
                                            s.search_scope = i;
                                            s.highlight = 0;
                                            w.focus(&s.search.focus_handle(cx), cx);
                                        })
                                        .px_2()
                                        .h_7()
                                        .rounded(crate::theme::RADIUS)
                                        .when(self.search_scope == i, |d| d.bg(self.p.soft))
                                        .child(t)
                                    }),
                            )
                            .child(space())
                            .child(
                                self.note("↑↓ to move · Enter to open · Esc to close")
                                    .text_size(px(11.)),
                            ),
                    )
                    .child(self.line());
                if hits.is_empty() {
                    body = body.child(self.note("No results found").p_3())
                }
                for (i, (title, loc)) in hits.into_iter().enumerate() {
                    if initial && matches!(i, 0 | 5) {
                        body = body.child(
                            self.note(if i == 0 { "JUMP TO" } else { "ACTIONS" })
                                .mt_2()
                                .px_2()
                                .text_size(px(11.)),
                        )
                    }
                    body = body.child(
                        self.hit(("search-result", i), title.clone(), move |s, w, cx| {
                            s.activate_result(loc, w, cx);
                        })
                        .h_9()
                        .gap_3()
                        .rounded(crate::theme::RADIUS)
                        .px_3()
                        .when(i == self.highlight, |r| r.bg(self.p.soft))
                        .child(icon(
                            match loc.page {
                                "export-data" => "download",
                                "create-order" | "products/new" => "plus",
                                _ => link(loc.page).2,
                            },
                            16.,
                        ))
                        .child(label(title))
                        .child(space())
                        .when(loc.detail.is_some(), |d| {
                            d.child(self.note(link(loc.page).1))
                        }),
                    );
                }
            }
            "Columns" => {
                body = body.children(
                    tables::columns(self.location.page)
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| !t.is_empty())
                        .map(|(ix, &t)| {
                            self.hit(("col", ix), t, move |s, _, _| {
                                if !s.hidden.remove(&ix) {
                                    s.hidden.insert(ix);
                                }
                            })
                            .h_7()
                            .justify_between()
                            .child(t)
                            .when(!self.hidden.contains(&ix), |d| d.child(icon("check", 16.)))
                        }),
                )
            }
            "Notifications" => body = self.notifications(),
            "Create order" | "New draft" => {
                body = self.order_form(k == "New draft", cx);
                submit = if k == "New draft" {
                    "Save draft"
                } else {
                    "Create order"
                }
            }
            "Invite someone" => {
                fields = &["Name", "Email", "Role"];
                submit = "Invite"
            }
            "Create code" => {
                fields = &["Code", "Discount", "Ends"];
                submit = "Create code"
            }
            "New collection" | "Collection" => {
                body = self.collection_form(cx);
                submit = if k == "Collection" {
                    "Save changes"
                } else {
                    "Create collection"
                };
            }
            "Adjust stock" => {
                let next = self.value(12, cx).parse::<u32>().ok();
                can_submit = next.is_some();
                body = self.stock_editor(next);
                submit = "Save"
            }
            "Ship order" => {
                body = body.child(self.order_context());
                fields = &["Carrier", "Tracking number"];
                submit = "Ship order"
            }
            "Reply" => {
                body = body.child(self.review_context());
                fields = &["Your reply"];
                submit = "Reply"
            }
            "Contact support" => {
                fields = &["Message"];
                submit = "Copy message"
            }
            "Refund" => {
                body = body
                    .child(self.order_context())
                    .child(self.info(
                        &control_label("console.order.available"),
                        &format!("${:.2}", self.balance(self.active)),
                    ))
                    .child(self.field(12, "Amount"))
                    .child(
                        self.pick_field(
                            1,
                            "Reason",
                            "Choose a reason",
                            [
                                "Return",
                                "Order cancelled",
                                "Damaged item",
                                "Price adjustment",
                                "Other",
                            ]
                            .map(String::from)
                            .to_vec(),
                            cx,
                        ),
                    )
                    .child(self.switch("restock", "Return the items to stock", false))
                    .child(
                        div()
                            .text_xs()
                            .text_color(self.p.muted)
                            .child(control_label("console.order.refundNote")),
                    );
                submit = "Refund";
            }
            "Remind shoppers" | "Reset demo data" | "Upgrade" => {
                body = body.child(match k {
                    "Reset demo data" => {
                        "Restore the demo store? This replaces local store changes."
                    }
                    "Upgrade" => "Pro plan · Trial ends in 9 days.",

                    _ => "Mark outstanding reminders as sent in this demo?",
                });
                submit = "Confirm"
            }
            "Draft order" | "Checkout" | "Team member" => {
                body = self.record_details();
                submit = match k {
                    "Draft order" => "Send invoice",
                    "Checkout" => "Send reminder",
                    _ => "",
                }
            }
            _ => {}
        }
        if let Some(kind) = document {
            body = self.document_preview(kind);
        }
        for (ix, &title) in fields.iter().enumerate() {
            body = body.child(self.field(12 + ix, title));
        }
        if matches!(k, "New draft" | "Create order") {
            can_submit = (12..17).all(|i| !self.value(i, cx).is_empty())
                && self.value(15, cx).parse::<u32>().is_ok_and(|q| q > 0);
        }
        let key = k.to_owned();
        let profile = k == "Account";
        let sheet = matches!(k, "Order summary" | "Notifications");
        let anchored = matches!(k, "Columns" | "Search");
        let footer = || {
            row()
                .flex_shrink_0()
                .px_5()
                .py_3()
                .border_t_1()
                .border_color(self.p.line)
                .bg(self.p.bg)
                .justify_end()
                .gap_2()
        };
        let panel =
            self.card()
                .id("marlow-dialog")
                .test_support()
                .occlude()
                .overflow_hidden()
                .shadow_lg()
                .w(px(if document.is_some() {
                    568.
                } else if k == "Order summary" {
                    462.
                } else if profile {
                    344.
                } else if sheet {
                    422.
                } else if k == "Search" {
                    562.
                } else if anchored {
                    368.
                } else {
                    482.
                }))
                .when(sheet, |d| d.h_full())
                .when(!sheet, |d| d.max_h(relative(0.90)))
                .when(k != "Search", |d| {
                    d.child(
                        row()
                            .flex_shrink_0()
                            .h(px(58.))
                            .pl_5()
                            .pr_4()
                            .border_b_1()
                            .border_color(self.p.line)
                            .justify_between()
                            .child(
                                display(if k == "Order summary" {
                                    text(&self.rows["orders"][self.active][1])
                                } else if k == "Refund" {
                                    text("Refund order")
                                } else if k == "Collection" {
                                    text("Edit collection")
                                } else {
                                    text(k)
                                })
                                .text_size(px(16.)),
                            )
                            .child(
                                self.hit("dismiss", "Close", |s, _, _| s.overlay = None)
                                    .size_7()
                                    .rounded(crate::theme::RADIUS)
                                    .text_color(self.p.muted)
                                    .justify_center()
                                    .child(icon("x", 16.)),
                            ),
                    )
                })
                .child(
                    div()
                        .id(id(format!("dialog-body-{k}")))
                        .min_h_0()
                        .overflow_y_scroll()
                        .when(k == "Search", |d| d.p_2())
                        .when(k != "Search", |d| d.p_5())
                        .child(
                            col()
                                .gap_4()
                                .when(k == "Notifications", |p| {
                                    p.child(self.note(format!("{} unread", self.unread())))
                                })
                                .child(body.flex_shrink_0()),
                        ),
                )
                .when_some(self.toast.clone(), |p, msg| {
                    p.child(self.note(msg).px_5().pb_3().text_color(self.p.red))
                })
                .when_some(document, |p, kind| {
                    p.child(footer().child(self.document_actions(kind).flex_1()))
                })
                .when(!submit.is_empty(), |p| {
                    p.child(
                        footer()
                            .when(k == "Draft order", |r| {
                                r.child(self.btn(
                                    "draft-invoice",
                                    control_label("console.doc.viewInvoice"),
                                    "file-text",
                                    |s, w, cx| s.popup("View invoice", w, cx),
                                ))
                                .child(space())
                            })
                            .child(self.btn("cancel", "Cancel", "", |s, _, _| s.overlay = None))
                            .child(if can_submit {
                                let title = if k == "Refund" {
                                    format!("Refund ${}", self.value(12, cx))
                                } else {
                                    submit.into()
                                };
                                self.primary(self.btn("submit", title, "", move |s, w, cx| {
                                    s.commit(&key, w, cx)
                                }))
                                .into_any_element()
                            } else {
                                Button::new("submit")
                                    .primary()
                                    .label(submit)
                                    .disabled(true)
                                    .into_any_element()
                            }),
                    )
                });
        let weak = self.this.clone();
        div()
            .absolute()
            .inset_0()
            .flex()
            .when(k == "Columns", |d| {
                d.pt_2().pr_5().justify_end().items_start()
            })
            .when(k == "Search", |d| {
                // The dropdown belongs to the page. Keep sidebar commands reachable.
                d.left(px(self.sidebar_width()))
                    .pt_2()
                    .pr_3()
                    .justify_end()
                    .items_start()
            })
            .when(sheet, |d| d.p_2().justify_end())
            .when(profile, |d| d.pl(px(SIDEBAR_WIDTH + 12.)).items_center())
            .when(!anchored && !sheet && !profile, |d| {
                d.items_center().justify_center()
            })
            .child(
                div()
                    .id("modal-scrim")
                    .test_support()
                    .absolute()
                    .inset_0()
                    .when(profile, |d| d.left(SIDE_PANE_WIDTH))
                    .occlude()
                    .when(!anchored, |d| d.bg(color(0).opacity(0.55)))
                    .on_click(move |_, _, cx| {
                        let _ = weak.update(cx, |s, cx| {
                            s.overlay = None;
                            cx.notify()
                        });
                    }),
            )
            .child(panel.with_animation(
                id(format!("panel-{k}")),
                motion::ease(if sheet { 210 } else { 150 }),
                move |d, t| {
                    d.relative()
                        .opacity(0.45 + t * 0.55)
                        .when(sheet, |r| r.left(px(28. * (1. - t))))
                        .when(!sheet, |r| r.top(px(6. * (1. - t))))
                },
            ))
    }
}
