use super::*;

impl Console {
    pub(super) fn summaries(&self, key: &str) -> Div {
        let waiting = self.rows["reviews"]
            .iter()
            .filter(|r| r[9] == "Needs reply")
            .count();
        let rate = format!(
            "{:.0}%",
            100. - waiting as f32 * 100. / self.rows["reviews"].len().max(1) as f32
        );
        let waiting = waiting.to_string();
        let boxes = match key {
            "payments" => [
                ("Collected", "$27,668", "+8.4%"),
                ("Refunded", "$532", "−2.1%"),
                ("Failed attempts", "2", "−25.0%"),
                ("Next payout", "$3,043", "+6.2%"),
            ],
            "channels" => [
                ("Live products", "32", "connected channels"),
                ("Orders imported", "130", "last 30 days"),
                ("Needs attention", "4", "sync issues"),
                ("Stock count", "Shared", "all channels"),
            ],
            "reviews" => [
                ("Average rating", "4.0", "52 verified buyers"),
                ("How people rated", "14", "5 stars"),
                ("Waiting for a reply", waiting.as_str(), "reviews"),
                ("Reply rate", rate.as_str(), "of reviews"),
            ],
            _ => [
                ("Left in carts", "$1,944", "+6.2%"),
                ("Abandoned checkouts", "9", "−8.0%"),
                ("Recovery rate", "22%", "+4.0%"),
                ("Recovered", "$476", "+11.0%"),
            ],
        };
        row().gap_3().children(boxes.map(|(k, v, a)| {
            self.card()
                .p_4()
                .flex_1()
                .gap_2()
                .child(self.note(k))
                .child(display(v).text_size(px(24.)).line_height(px(28.)))
                .child(self.note(a))
        }))
    }
    fn detail_frame(&self, body: Div, aside: Div) -> Div {
        row()
            .flex_1()
            .min_h_0()
            .items_start()
            .child(
                div()
                    .id("detail-main")
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .overflow_y_scroll()
                    .child(body),
            )
            .child(
                div()
                    .id("detail-info")
                    .w(px(if self.width < 952. { 248. } else { 320. }))
                    .h_full()
                    .border_l_1()
                    .border_color(self.p.line)
                    .overflow_y_scroll()
                    .child(aside),
            )
    }
    pub(super) fn info(&self, k: &str, v: &str) -> Div {
        row()
            .gap_2()
            .justify_between()
            .child(self.note(text(k)))
            .child(label(text(v)))
    }
    fn back(&self, target: &'static str) -> Hit {
        self.hit("detail-back", "Back", move |s, _, cx| s.go(target, cx))
            .size_8()
            .flex_shrink_0()
            .rounded(crate::theme::RADIUS)
            .bg(self.p.card)
            .border_1()
            .border_color(self.p.line)
            .justify_center()
            .child(icon("arrow-left", 16.))
    }
    pub(super) fn order(&self, ix: usize, _cx: &App) -> Div {
        let order = &self.rows["orders"][ix];
        let code = &order[1];
        let status = &order[7];
        let details = self.details.get(code).map_or("", |d| d.0.as_str());
        let after = |key: &str| {
            details
                .split_once(key)
                .and_then(|(_, s)| s.trim().lines().next())
                .unwrap_or("—")
        };
        let next = match status.as_str() {
            "Unfulfilled" => "Start packing",
            "Packing" => "Mark packed",
            "Ready to ship" => "Ship order",
            "Shipped" => "Mark delivered",
            _ => "Refund",
        };
        let mut items = self.card().overflow_hidden();
        let lines = self.line_items(code);
        if lines.is_empty() {
            items = items.child(
                row()
                    .p_4()
                    .child(strong(format!("{} items", order[5])))
                    .child(space())
                    .child(self.note("Item details unavailable")),
            );
        }
        for [product, variant, qty, price] in lines {
            items = items.child(
                row()
                    .px_4()
                    .py_3()
                    .gap_3()
                    .child(self.product_image(&product, 40.))
                    .child(col().child(strong(product)).child(self.note(variant)))
                    .child(space())
                    .child(self.note(qty))
                    .child(strong(price).w(px(94.)).text_right()),
            );
        }
        let totals = details
            .split_once("\nSubtotal\n")
            .and_then(|(_, v)| v.split_once("\nTimeline"))
            .map(|(v, _)| format!("Subtotal\n{v}"))
            .unwrap_or_else(|| format!("Total\n{}", order[8]));
        let mut summary = col().px_4().py_3().gap(px(6.)).bg(self.p.soft.opacity(0.6));
        for pair in totals.lines().collect::<Vec<_>>().as_chunks::<2>().0 {
            summary = summary.child(self.info(pair[0], pair[1]));
        }
        items = items.child(self.line()).child(summary);
        let mut history = Vec::new();
        if let Some(events) = self.rows.get("events") {
            for e in events.iter().filter(|e| e[0] == *code) {
                history.push(("Just now", e[1].as_str(), ""));
            }
        }
        if let Some((events, _)) = details
            .split_once("\nTimeline\n")
            .and_then(|(_, t)| t.split_once("\nCustomer"))
        {
            let mut events = events.lines().filter(|l| !l.is_empty()).peekable();
            while let (Some(date), Some(action)) = (events.next(), events.next()) {
                let by = events.next_if(|l| l.starts_with("by ")).unwrap_or("");
                history.push((date, action, by));
            }
        }
        if history.is_empty() {
            history.push((order[2].as_str(), "Order placed", ""));
        }
        let timeline = self.card().p_4().children(history.iter().enumerate().map(
            |(i, &(date, action, by))| {
                let payment = action.contains("Payment");
                let glyph = if payment {
                    "credit-card"
                } else if action.contains("Order placed") {
                    "shopping-bag"
                } else if action.contains("Handed") {
                    "truck"
                } else {
                    "package-check"
                };
                row()
                    .gap_3()
                    .relative()
                    .when(i + 1 < history.len(), |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(px(12.))
                                .top_5()
                                .bottom(px(-20.))
                                .w(px(1.))
                                .bg(self.p.line),
                        )
                    })
                    .child(
                        row()
                            .size(px(26.))
                            .justify_center()
                            .rounded_full()
                            .bg(self.p.card)
                            .border_1()
                            .border_color(self.p.line)
                            .when(payment, |r| r.text_color(self.p.green))
                            .child(icon(glyph, 14.)),
                    )
                    .child(
                        col()
                            .gap_1()
                            .child(self.note(text(date)))
                            .child(strong(text(action)))
                            .when(!by.is_empty(), |r| r.child(self.note(text(by)))),
                    )
                    .when(i + 1 < history.len(), |r| r.pb_8())
            },
        ));
        let head = row()
            .gap_3()
            .child(self.back("orders"))
            .child(
                self.heading_row(
                    row()
                        .gap_2()
                        .h(px(24.))
                        .child(
                            strong(code.clone())
                                .font_family(crate::theme::MONO)
                                .text_size(px(16.)),
                        )
                        .child(self.pill(status)),
                    format!("Placed {} · {}", order[2], order[4]),
                )
                .flex_1(),
            )
            .when(status == "Shipped" && order[6] != "Refunded", |r| {
                r.child(
                    self.btn("refund-order", "Refund", "undo-2", move |s, w, cx| {
                        s.active = ix;
                        s.popup("Refund", w, cx)
                    }),
                )
            })
            .when(order[6] != "Refunded", |r| {
                r.child(
                    self.primary(self.btn("advance-order", next, "check", move |s, w, cx| {
                        s.active = ix;
                        if matches!(next, "Ship order" | "Refund") {
                            s.popup(next, w, cx)
                        } else {
                            s.advance(
                                ix,
                                match next {
                                    "Start packing" => "Packing",
                                    "Mark packed" => "Ready to ship",
                                    _ => "Delivered",
                                },
                                cx,
                            );
                        }
                    })),
                )
            });
        let body = col()
            .p_6()
            .gap_3()
            .child(head.mb_3())
            .child(display("Items").text_size(px(15.)))
            .child(items.mb_3())
            .child(display("Timeline").text_size(px(15.)))
            .child(timeline);
        let customer = self.rows["customers"]
            .iter()
            .position(|r| name(&r[0]) == order[3]);
        let tracking = self.tracking(code);
        let (carrier, tracking) = tracking
            .split_once(" · ")
            .unwrap_or((after("\nCarrier\n"), tracking));
        let side = col()
            .p_5()
            .gap_3()
            .child(display("Customer").text_size(px(15.)))
            .child(
                row()
                    .gap_2()
                    .child(self.person(&order[3]))
                    .child(strong(order[3].clone())),
            )
            .when_some(customer, |d, i| {
                let c = &self.rows["customers"][i];
                d.child(self.note(text(c[0].lines().nth(1).unwrap_or_default())))
                    .child(self.note(c[2].clone()))
                    .child(
                        self.btn("view-customer", "View customer", "", move |s, _, cx| {
                            s.open("customers", i, cx)
                        }),
                    )
            })
            .child(self.line())
            .child(strong("Shipping"))
            .child(self.info("Carrier", carrier))
            .child(self.info("Tracking", tracking))
            .child(self.info("Packed by", after("\nPacked by\n")))
            .child(self.info("Channel", &order[4]))
            .child(self.line())
            .child(strong("Payment"))
            .child(self.info("Status", &order[6]))
            .child(self.info("Paid", &order[8]))
            .when(self.credits(code) > 0., |d| {
                d.child(self.info("Refunded", &format!("−${:.2}", self.credits(code))))
            })
            .child(self.info("Net", &format!("${:.2}", self.balance(ix))))
            .child(self.btn("receipt", "View receipt", "receipt", |s, w, cx| {
                s.popup("View receipt", w, cx)
            }))
            .child(self.btn(
                "order-invoice",
                control_label("console.doc.viewInvoice"),
                "file-text",
                |s, w, cx| s.popup("View invoice", w, cx),
            ));
        self.detail_frame(body, side)
    }
    pub(super) fn customer(&self, ix: usize, _cx: &App) -> Div {
        let c = &self.rows["customers"][ix];
        let title = name(&c[0]);
        let body = col()
            .gap_5()
            .p_6()
            .child(
                row().gap_3().child(self.back("customers")).child(
                    self.heading(text(title), format!("{} orders · {} lifetime", c[3], c[5]))
                        .flex_1(),
                ),
            )
            .child(strong("Order history"))
            .child(
                self.card().children(
                    self.rows["orders"]
                        .iter()
                        .enumerate()
                        .filter(|(_, o)| o[3] == title)
                        .map(|(i, r)| {
                            self.hit(("order-history", i), r[1].clone(), move |s, _, cx| {
                                s.open("orders", i, cx)
                            })
                            .p_4()
                            .gap_3()
                            .border_b_1()
                            .border_color(self.p.line)
                            .child(
                                col()
                                    .child(strong(r[1].clone()))
                                    .child(self.note(format!("{} · {}", r[2], r[4]))),
                            )
                            .child(space())
                            .child(self.pill(&r[7]))
                            .child(strong(r[8].clone()))
                        }),
                ),
            );
        let side = col()
            .gap_3()
            .p_5()
            .child(self.person(title))
            .child(strong(text(title)))
            .child(self.note(text(c[0].lines().nth(1).unwrap_or_default())))
            .child(self.note(c[2].clone()))
            .child(self.info("Segment", &c[1]))
            .child(self.info("Last order", &c[4]))
            .child(
                self.btn("customer-order", "Create order", "plus", move |s, w, cx| {
                    s.popup("Create order", w, cx);
                    s.dialog_values(&[name(&s.rows["customers"][ix][0])], w, cx);
                }),
            );
        self.detail_frame(body, side)
    }
    fn products(&self, cx: &App) -> Div {
        let list = self.toggles.contains("list");
        let cols = if list {
            1
        } else if self.width >= 1132. {
            4
        } else {
            3
        };
        let w = (self.width - 48. - (cols as f32 - 1.) * 16.) / cols as f32;
        let ids = self.filtered(cx);
        let controls = row()
            .gap_2()
            .child(
                self.heading(
                    "Products",
                    format!(
                        "{} products · {} live",
                        self.rows["products"].len(),
                        self.rows["products"]
                            .iter()
                            .filter(|r| r[3] == "Active")
                            .count()
                    ),
                )
                .flex_1(),
            )
            .child(
                self.hit("view-list", "List view", |s, _, _| {
                    s.toggles.insert("list".into());
                })
                .size_8()
                .justify_center()
                .rounded(crate::theme::RADIUS)
                .when(list, |d| d.bg(self.p.highlight))
                .child(icon("list", 16.)),
            )
            .child(
                self.hit("view-grid", "Grid view", |s, _, _| {
                    s.toggles.remove("list");
                })
                .size_8()
                .justify_center()
                .rounded(crate::theme::RADIUS)
                .when(!list, |d| d.bg(self.p.highlight))
                .child(icon("layout-grid", 16.)),
            )
            .child(
                self.primary(self.btn("new-product", "New product", "plus", |s, _, cx| {
                    s.go("products/new", cx)
                })),
            );
        let filter = row()
            .justify_between()
            .child(
                row()
                    .bg(self.p.soft)
                    .rounded(crate::theme::RADIUS)
                    .p(px(2.))
                    .children(
                        ["All", "Active", "Draft", "Archived"]
                            .into_iter()
                            .enumerate()
                            .map(|(i, t)| {
                                self.hit(("marlow-tab", i), t, move |s, _, _| s.filter = i)
                                    .h(px(24.))
                                    .px_2()
                                    .rounded(crate::theme::RADIUS)
                                    .text_size(px(12.))
                                    .text_color(self.p.muted)
                                    .when(self.filter == i, |b| {
                                        b.bg(if self.dark { self.p.line } else { self.p.bg })
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(self.p.fg)
                                    })
                                    .child(t)
                            }),
                    ),
            )
            .child(self.filter_box(cx));
        col()
            .gap_4()
            .child(controls.mb_2())
            .child(filter)
            .children(ids.chunks(cols).map(|chunk| {
                row().gap_4().children(chunk.iter().map(|&i| {
                    let p = &self.rows["products"][i];
                    let tw = if list { 52. } else { w - 26. };
                    let th = if list { 52. } else { tw * 1.25 };
                    self.hit(("product", i), p[0].clone(), move |s, _, cx| {
                        s.open("products", i, cx)
                    })
                    .w(px(w))
                    .bg(self.p.card)
                    .p_3()
                    .rounded(crate::theme::RADIUS)
                    .border_1()
                    .border_color(self.p.line)
                    .gap_3()
                    .when(!list, |b| b.flex_col())
                    .child(
                        div()
                            .w(px(tw))
                            .h(px(th))
                            .rounded(crate::theme::RADIUS)
                            .overflow_hidden()
                            .child(self.photo(&p[5], tw, th)),
                    )
                    .child(
                        col()
                            .gap_1()
                            .w_full()
                            .child(
                                row()
                                    .justify_between()
                                    .gap_1()
                                    .child(display(p[0].clone()).text_size(px(15.)))
                                    .child(strong(p[1].clone())),
                            )
                            .child(self.note(p[2].clone()))
                            .child(
                                row().justify_between().child(self.pill(&p[3])).child(
                                    self.note(p[4].clone())
                                        .when(p[4].contains('·'), |d| d.text_color(self.p.orange)),
                                ),
                            ),
                    )
                }))
            }))
    }

    pub(super) fn fill_fields(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.location.page == "settings" {
            let opts = ["USD", "150.00", "UPS"]
                .into_iter()
                .enumerate()
                .map(|(i, v)| {
                    self.toggles
                        .iter()
                        .find_map(|t| t.strip_prefix(&format!("setting-{}:", i + 1)))
                        .unwrap_or(v)
                })
                .collect::<Vec<_>>();
            self.values(&[&self.store_name, opts[0], opts[1], opts[2]], w, cx);
            return;
        }
        if let Some(ix) = self.location.detail {
            let p = &self.rows["products"][ix];
            let (cat, shade) = p[2].split_once(" · ").unwrap_or((&p[2], ""));
            self.values(
                &[
                    &p[0],
                    cat,
                    &p[3],
                    shade,
                    p[1].trim_start_matches('$'),
                    &p[6],
                    &p[7],
                    &p[8],
                    &p[9],
                    &p[10],
                    &p[11],
                    &p[12],
                ],
                w,
                cx,
            );
        } else {
            self.values(
                &[
                    "", "Tops", "Draft", "Oat", "0", "0", "0", "0", "0", "0", "0", "10",
                ],
                w,
                cx,
            );
        }
    }
    fn pick_cover(&self, cx: &mut Context<Self>) {
        let location = self.location;
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Upload photo".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picker.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let image = cx
                .background_executor()
                .spawn(async move {
                    use kemxtri_engine::artwork::{ImageKind, inspect_image};
                    if std::fs::metadata(&path).ok()?.len() > 16 * 1024 * 1024 {
                        return None;
                    }
                    let bytes = std::fs::read(path).ok()?;
                    let format = match inspect_image(&bytes).ok()?.kind {
                        ImageKind::Png => ImageFormat::Png,
                        ImageKind::Jpeg => ImageFormat::Jpeg,
                    };
                    Some(Arc::new(Image::from_bytes(format, bytes)))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if s.location != location {
                    return;
                }
                if let Some(image) = image {
                    s.cover = Some(image);
                    cx.notify()
                } else {
                    s.announce("Choose a valid PNG or JPEG up to 16 MB.", cx)
                }
            });
        })
        .detach();
    }
    fn save_product(&mut self, cx: &mut Context<Self>) {
        let f = (0..12).map(|i| self.value(i, cx)).collect::<Vec<_>>();
        let Ok(qty) = f[6..11].iter().try_fold(0u64, |acc, item| {
            item.parse::<u32>().map(|n| acc + u64::from(n))
        }) else {
            self.announce("Enter whole units for every size.", cx);
            return;
        };
        if f[0].is_empty()
            || self.rows["products"]
                .iter()
                .enumerate()
                .any(|(i, p)| Some(i) != self.location.detail && p[0].eq_ignore_ascii_case(&f[0]))
            || f[11].parse::<u32>().is_err()
            || !matches!(f[2].as_str(), "Draft" | "Active" | "Archived")
            || !f[4].parse::<f64>().is_ok_and(|n| n.is_finite() && n >= 0.)
        {
            self.announce("Check the product name, status and price.", cx);
            return;
        }
        let mut p = vec![
            f[0].clone(),
            format!("${:.2}", num(&f[4])),
            format!("{} · {}", f[1], f[3]),
            f[2].clone(),
            format!("{qty} in stock"),
            String::new(),
        ];
        if let Some(image) = &self.cover {
            let folder = self.file.with_file_name("marlow-covers");
            if std::fs::create_dir_all(&folder)
                .and_then(|_| std::fs::write(folder.join(image.id.to_string()), &image.bytes))
                .is_err()
            {
                self.announce("Could not save this photo.", cx);
                return;
            }
            p[5] = format!("cover-{}", image.id);
        }
        p.extend_from_slice(&f[5..]);
        let products = self.rows.get_mut("products").unwrap();
        let mut old = String::new();
        if let Some(ix) = self.location.detail {
            old = products[ix][0].clone();
            if p[5].is_empty() {
                p[5] = products[ix][5].clone();
            }
            products[ix] = p.clone();
        } else {
            products.push(p.clone())
        }
        let next_sku = products.len() + 100;
        let inv = self.rows.get_mut("inventory").unwrap();
        let existing = inv.iter().position(|r| name(&r[1]) == old);
        if p[3] == "Active" {
            let sku = existing
                .and_then(|i| inv[i][1].lines().nth(1))
                .and_then(|v| v.split_once(" · "))
                .map_or_else(|| format!("MS-NEW-{next_sku}"), |(a, _)| a.to_owned());
            let stock = if qty == 0 {
                "Out of stock"
            } else if qty as f64 <= num(&f[11]) {
                "Low stock"
            } else {
                "In stock"
            };
            let item = vec![
                "".into(),
                format!("{}\n{sku} · {}", f[0], f[3]),
                qty.to_string(),
                p[1].clone(),
                stock.into(),
            ];
            if let Some(i) = existing {
                inv[i] = item
            } else {
                inv.push(item)
            }
        } else if let Some(i) = existing {
            inv.remove(i);
        }
        self.refresh_collections();
        self.save(cx);
        self.go("products", cx);
        self.announce("Product saved", cx);
    }
    pub(super) fn editor(&self, cx: &App) -> impl IntoElement {
        let product = self.location.detail.map(|ix| &self.rows["products"][ix]);
        let title = product.map_or("New product", |p| p[0].as_str());
        let note = product
            .and_then(|p| self.rows["inventory"].iter().find(|r| name(&r[1]) == p[0]))
            .and_then(|r| r[1].lines().nth(1))
            .unwrap_or("Add the details, set stock per size, then publish.");
        let toolbar = row()
            .gap_3()
            .child(self.back("products"))
            .child(self.heading(text(title), text(note)).flex_1())
            .child(self.primary(self.btn(
                "product-save",
                if product.is_some() {
                    "Save changes"
                } else {
                    "Create product"
                },
                "check",
                |s, _, cx| s.save_product(cx),
            )));
        let sizes = row().gap_3().children(
            ["XS", "S", "M", "L", "XL"]
                .into_iter()
                .enumerate()
                .map(|(i, size)| self.field(6 + i, size)),
        );
        let total = (6..11)
            .filter_map(|i| self.value(i, cx).parse::<u32>().ok())
            .map(u64::from)
            .sum::<u64>();
        let hint = "KEMXTRI flags this product as low stock when total units drop to this number.";
        let stock = self
            .card()
            .p_5()
            .gap_4()
            .child(
                row()
                    .justify_between()
                    .child(strong("Stock by size"))
                    .child(self.note(format!("{total} units"))),
            )
            .child(sizes)
            .child(self.field(11, "Reorder at"))
            .child(self.note(hint));
        let price = num(&self.value(4, cx));
        let cost = self.value(5, cx);
        let margin = if price > 0. && !cost.is_empty() {
            format!("{:.1}%", (price - num(&cost)) * 100. / price)
        } else {
            "None yet".into()
        };
        let body = col()
            .gap_5()
            .p_6()
            .child(toolbar)
            .child(
                self.card()
                    .p_5()
                    .gap_4()
                    .child(strong("Details"))
                    .child(self.field(0, "Name"))
                    .child(
                        row()
                            .gap_3()
                            .child(self.field(1, "Category"))
                            .child(self.field(2, "Status")),
                    )
                    .child(
                        row()
                            .gap_2()
                            .children(["Draft", "Active", "Archived"].map(|v| {
                                self.btn(v, v, "", move |s, w, cx| {
                                    s.fields[2].update(cx, |input, cx| input.set_value(v, w, cx))
                                })
                            })),
                    )
                    .child(self.field(3, "Fabric colour")),
            )
            .child(
                self.card()
                    .p_5()
                    .gap_4()
                    .child(strong("Pricing"))
                    .child(
                        row()
                            .gap_3()
                            .child(self.field(4, "Price (USD)"))
                            .child(self.field(5, "Cost per item")),
                    )
                    .child(self.info("Margin", &margin)),
            )
            .child(stock);
        let width = if self.width < 952. { 206. } else { 278. };
        let h = width * 1.22;
        let photo = if let Some(image) = &self.cover {
            img(ImageSource::Image(image.clone()))
                .object_fit(ObjectFit::Cover)
                .rounded(crate::theme::RADIUS)
                .w(px(width))
                .h(px(h))
                .into_any_element()
        } else if let Some(product) = product.filter(|p| !p[5].is_empty()) {
            self.photo(&product[5], width, h)
        } else {
            row()
                .w(px(width))
                .h(px(h))
                .justify_center()
                .rounded(crate::theme::RADIUS)
                .bg(self.p.soft)
                .text_color(self.p.muted)
                .child(icon("shirt", 88.))
                .into_any_element()
        };
        let name = self.value(0, cx);
        let side = col()
            .gap_3()
            .p_5()
            .child(strong("Cover"))
            .child(self.note("Shown in the shop and on orders"))
            .child(photo)
            .child(self.btn(
                "upload-photo",
                if self.cover.is_some() {
                    "Replace photo"
                } else {
                    "Upload photo"
                },
                "upload",
                |s, _, cx| s.pick_cover(cx),
            ))
            .child(strong(if name.is_empty() {
                "Untitled product".into()
            } else {
                name
            }))
            .child(self.note(format!("{} · {}", self.value(1, cx), self.value(2, cx))))
            .child(strong(format!("${:.2}", num(&self.value(4, cx)))));
        self.detail_frame(body, side)
    }
    pub(super) fn carrier(&self, i: usize) -> &str {
        let o = &self.rows["orders"][i];
        self.tracking(&o[1])
            .split_once(" · ")
            .map(|v| v.0)
            .or_else(|| {
                self.details
                    .get(&o[1])?
                    .0
                    .split_once("\nCarrier\n")?
                    .1
                    .lines()
                    .next()
            })
            .unwrap_or("—")
    }
    pub(super) fn order_summary(&self) -> Div {
        let ix = self.active;
        let r = &self.rows["orders"][ix];
        let t = self.tracking(&r[1]);
        let next = match r[7].as_str() {
            "Unfulfilled" => "Start packing",
            "Packing" => "Mark packed",
            "Ready to ship" => "Ship order",
            _ => "Mark delivered",
        };
        let buyer = self.rows["customers"].iter().find(|v| name(&v[0]) == r[3]);
        col()
            .gap_4()
            .child(self.note(format!("{} · {} · placed {}", r[3], r[4], r[2])))
            .child(
                row()
                    .gap_2()
                    .child(self.pill(&r[7]))
                    .child(self.pill(&r[6])),
            )
            .child(
                row()
                    .gap_3()
                    .p_3()
                    .rounded(crate::theme::RADIUS)
                    .bg(self.p.soft)
                    .child(self.person(&r[3]))
                    .child(col().child(strong(r[3].clone())).when_some(buyer, |d, b| {
                        d.child(self.note(format!(
                            "{} · {}",
                            b[0].lines().nth(1).unwrap_or_default(),
                            b[2]
                        )))
                    })),
            )
            .child(self.note("Items"))
            .children(
                self.line_items(&r[1])
                    .into_iter()
                    .map(|[p, v, q, subtotal]| {
                        row()
                            .p_3()
                            .gap_3()
                            .border_1()
                            .border_color(self.p.line)
                            .rounded(crate::theme::RADIUS)
                            .child(self.product_image(&p, 48.))
                            .child(
                                col()
                                    .child(strong(p))
                                    .child(self.note(format!("{v} · {q}"))),
                            )
                            .child(space())
                            .child(strong(subtotal))
                    }),
            )
            .child(self.info("Total", &r[8]))
            .child(
                self.info(
                    "Packed by",
                    self.details
                        .get(&r[1])
                        .and_then(|d| d.0.split_once("\nPacked by\n")?.1.lines().next())
                        .unwrap_or("Not assigned"),
                ),
            )
            .child(self.info("Carrier", self.carrier(ix)))
            .child(self.info("Tracking", t.split_once(" · ").map_or(t, |v| v.1)))
            .child(self.line())
            .child(
                row()
                    .gap_2()
                    .child(
                        self.btn(
                            "open-order",
                            "Open full order",
                            "external-link",
                            move |s, _, cx| s.open("orders", ix, cx),
                        )
                        .flex_1(),
                    )
                    .child(
                        self.primary(
                            self.btn("advance-card", next, "", move |s, w, cx| {
                                if next == "Ship order" {
                                    s.popup(next, w, cx)
                                } else {
                                    s.advance(
                                        ix,
                                        match next {
                                            "Start packing" => "Packing",
                                            "Mark packed" => "Ready to ship",
                                            _ => "Delivered",
                                        },
                                        cx,
                                    );
                                    s.overlay = None;
                                }
                            })
                            .flex_1(),
                        ),
                    ),
            )
    }
    pub(super) fn returns(&self) -> Div {
        static DETAIL: std::sync::LazyLock<serde_json::Value> = std::sync::LazyLock::new(|| {
            serde_json::from_str(include_str!("../../../assets/marlow/returns.json")).unwrap()
        });
        let entries = &self.rows["returns"];
        let active = self.active.min(entries.len() - 1);
        let selected = &entries[active];
        let (reason, code) = selected[2].split_once(" · ").unwrap_or(("", ""));
        let order = self.rows["orders"].iter().position(|r| r[1] == code);
        let data = &DETAIL[code];
        let field = |key: &str| data[key].as_str().unwrap_or("—");
        let state = if self.toggles.contains(&format!("accept-{active}")) {
            "Approved"
        } else if self.toggles.contains(&format!("decline-{active}")) {
            "Declined"
        } else {
            "Needs a decision"
        };
        let section = |title: &'static str| {
            self.card()
                .p_4()
                .gap_3()
                .child(self.note(title).font_weight(FontWeight::SEMIBOLD))
        };
        let metric = |title: &'static str, key: &str| {
            col()
                .flex_1()
                .rounded(crate::theme::RADIUS)
                .bg(self.p.soft)
                .p_3()
                .gap_1()
                .child(self.note(title))
                .child(display(text(field(key))).text_size(px(15.)))
        };
        let list = col()
            .id("return-list")
            .track_scroll(&self.return_scroll)
            .children(entries.iter().enumerate().map(|(i, r)| {
                self.hit(("return", i), r[0].clone(), move |s, _, _| s.active = i)
                    .items_start()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(self.p.line)
                    .when(i == active, |d| d.bg(self.p.highlight))
                    .child(self.person(&r[0]))
                    .child(
                        col()
                            .flex_1()
                            .child(
                                row()
                                    .justify_between()
                                    .child(strong(r[0].clone()))
                                    .child(self.note(r[1].clone())),
                            )
                            .child(self.note(r[2].clone())),
                    )
            }));
        let mut refund = section("REFUND");
        let mut events = section("WHAT HAPPENED");
        for (key, part) in [("info", &mut refund), ("events", &mut events)] {
            if let Some(lines) = data[key].as_array() {
                for [name, val] in lines.as_chunks::<2>().0 {
                    let n = name.as_str().unwrap_or("");
                    let v = val.as_str().unwrap_or("");
                    *part = std::mem::replace(part, div()).child(if key == "info" {
                        self.info(n, v)
                    } else {
                        col().child(self.note(text(n))).child(strong(text(v)))
                    })
                }
            }
        }
        let actions = row()
            .gap_2()
            .when_some(order, |r, i| {
                r.child(self.btn(
                    "open-return",
                    "Open order",
                    "external-link",
                    move |s, _, cx| s.open("orders", i, cx),
                ))
            })
            .when(state == "Needs a decision", |d| {
                d.child(self.primary(self.btn(
                    "accept",
                    "Approve return",
                    "check",
                    move |s, _, cx| {
                        s.toggles.insert(format!("accept-{active}"));
                        if let Some(i) = order {
                            s.record_event(i, "Return approved")
                        }
                        s.save(cx)
                    },
                )))
                .child(self.btn("decline", "Decline", "x", move |s, _, cx| {
                    s.toggles.insert(format!("decline-{active}"));
                    if let Some(i) = order {
                        s.record_event(i, "Return declined")
                    }
                    s.save(cx)
                }))
            });
        let info = col()
            .gap_4()
            .p_5()
            .child(
                col()
                    .gap_1()
                    .child(
                        row()
                            .gap_2()
                            .child(
                                strong(text(code))
                                    .font_family(crate::theme::MONO)
                                    .text_size(px(15.)),
                            )
                            .child(self.pill(state)),
                    )
                    .child(self.note(text(field("desc")))),
            )
            .child(actions)
            .child(
                row()
                    .gap_3()
                    .child(metric("Refund", "refund"))
                    .child(metric("Order total", "total")),
            )
            .child(
                row()
                    .gap_3()
                    .child(metric("Items", "count"))
                    .child(metric("Restock", "restock")),
            )
            .child(
                section("WHY THEY ARE RETURNING IT")
                    .child(strong(text(reason)))
                    .child(
                        div()
                            .pl_3()
                            .border_l_2()
                            .border_color(self.p.line)
                            .text_color(self.p.muted)
                            .child(text(field("note"))),
                    ),
            )
            .child(
                section("ITEMS COMING BACK").children(self.line_items(code).into_iter().map(
                    |[p, v, q, total]| {
                        row()
                            .gap_3()
                            .child(self.product_image(&p, 48.))
                            .child(
                                col()
                                    .child(strong(p))
                                    .child(self.note(format!("{v} · {q}"))),
                            )
                            .child(space())
                            .child(strong(total))
                    },
                )),
            )
            .child(
                refund.child(self.note("The refund appears as a separate credit under the order.")),
            )
            .child(
                section("CUSTOMER").child(
                    row()
                        .gap_3()
                        .child(self.person(&selected[0]))
                        .child(strong(selected[0].clone()))
                        .child(self.note(text(field("city")))),
                ),
            )
            .child(events);
        col()
            .gap_4()
            .p_6()
            .flex_1()
            .min_h_0()
            .child(self.heading(
                "Returns",
                format!("{} returns · J and K to move through them", entries.len()),
            ))
            .child(
                row()
                    .min_h_0()
                    .flex_1()
                    .rounded(crate::theme::RADIUS)
                    .overflow_hidden()
                    .border_1()
                    .border_color(self.p.line)
                    .bg(self.p.card)
                    .child(
                        list.w(px(if self.width < 932. { 246. } else { 340. }))
                            .h_full()
                            .border_r_1()
                            .border_color(self.p.line)
                            .overflow_y_scroll(),
                    )
                    .child(
                        div()
                            .id(("return-info", active))
                            .h_full()
                            .min_w_0()
                            .flex_1()
                            .overflow_y_scroll()
                            .child(info)
                            .with_animation(("return-in", active), motion::ease(160), |d, t| {
                                d.opacity(0.55 + 0.45 * t)
                            }),
                    ),
            )
    }

    fn reviews(&self) -> Div {
        let reviews = &self.rows["reviews"];
        let pending = reviews.iter().filter(|r| r[9] == "Needs reply").count();
        let stars = |r: &Vec<String>| {
            if r[5].contains("pictured") {
                3
            } else if r[5].contains("hoped") {
                5
            } else {
                4
            }
        };
        let shown = reviews
            .iter()
            .enumerate()
            .filter(|(_, r)| match self.filter {
                1 => r[9] == "Needs reply",
                2 => stars(r) >= 4,
                3 => stars(r) <= 3,
                _ => true,
            })
            .collect::<Vec<_>>();
        col()
            .gap_5()
            .child(self.heading(
                "Reviews",
                format!("{} reviews · {pending} waiting for a reply", reviews.len()),
            ))
            .child(self.summaries("reviews"))
            .child(
                row()
                    .gap_4()
                    .child(
                        self.tabs(
                            ["All", "Needs reply", "4 to 5 stars", "1 to 3 stars"]
                                .map(|s| (s.into(), None))
                                .to_vec(),
                        ),
                    )
                    .child(space())
                    .child(self.note(format!("{} shown", shown.len()))),
            )
            .children(shown.into_iter().map(|(i, r)| {
                self.card()
                    .p_5()
                    .gap_2()
                    .child(
                        row()
                            .gap_2()
                            .child(self.person(&r[2]))
                            .child(strong(r[2].clone()))
                            .child(self.pill(&r[3]))
                            .child(self.note(r[4].clone()))
                            .child(space())
                            .child(
                                row()
                                    .gap_1()
                                    .text_color(self.p.orange)
                                    .children((0..stars(r)).map(|_| icon("star", 14.))),
                            ),
                    )
                    .child(strong(r[5].clone()))
                    .child(div().child(r[6].clone()))
                    .when(r.len() > 11, |d| {
                        d.child(
                            col()
                                .bg(self.p.soft)
                                .rounded(crate::theme::RADIUS)
                                .p_3()
                                .child(strong(r[9].clone()))
                                .child(label(r[10].clone())),
                        )
                    })
                    .child(
                        row()
                            .gap_2()
                            .child(self.product_image(&r[7], 30.))
                            .child(strong(r[7].clone()))
                            .child(self.note(r[8].clone()))
                            .child(space())
                            .when(r.len() == 11, |d| d.child(self.pill("Needs reply")))
                            .child(self.btn(
                                ("reply", i),
                                if r.len() == 11 { "Reply" } else { "Edit" },
                                "",
                                move |s, w, cx| {
                                    s.active = i;
                                    s.popup("Reply", w, cx)
                                },
                            )),
                    )
            }))
    }
    fn collections(&self) -> Div {
        let items = &self.rows["collections"];
        col()
            .gap_4()
            .child(
                self.heading("Collections", format!("{} collections", items.len()))
                    .child(self.primary(self.btn(
                        "new-collection",
                        "New collection",
                        "plus",
                        |s, w, cx| s.popup("New collection", w, cx),
                    ))),
            )
            .child(self.card().children(items.iter().enumerate().map(|(i, r)| {
                self.hit(("collection", i), r[0].clone(), move |s, w, cx| {
                    s.active = i;
                    s.popup("Collection", w, cx)
                })
                .p_4()
                .gap_4()
                .border_b_1()
                .border_color(self.p.line)
                .child(
                    col()
                        .flex_1()
                        .child(strong(r[0].clone()))
                        .child(self.note(r[1].clone())),
                )
                .child(self.pill(&r[2]))
                .child(
                    self.hit(
                        ("visibility", i),
                        "Toggle shop visibility",
                        move |s, _, cx| {
                            let item = &mut s.rows.get_mut("collections").unwrap()[i];
                            item[3] = if item[3] == "Hidden" {
                                "In the shop"
                            } else {
                                "Hidden"
                            }
                            .into();
                            item[4] = "Updated just now".into();
                            s.save(cx);
                        },
                    )
                    .child(self.pill(&r[3])),
                )
                .child(self.note(r[4].clone()).w(px(145.)))
                .child(icon("chevron-right", 16.))
            })))
    }
    fn analytics(&self) -> Div {
        let head = self
            .heading(
                "Analytics",
                format!(
                    "{} customers · 394 orders in the last 90 days",
                    self.rows["customers"].len()
                ),
            )
            .child(self.tabs(vec![("Sales".into(), None), ("Customers".into(), None)]))
            .child(self.ranges());
        let mut body = col().gap_5().child(head);
        if self.filter == 1 {
            let mut buyers = self.rows["customers"].iter().collect::<Vec<_>>();
            buyers.sort_by(|a, b| num(&b[5]).total_cmp(&num(&a[5])));
            return body.child(
                self.card()
                    .p_5()
                    .gap_4()
                    .child(strong("Top customers"))
                    .children(buyers.into_iter().take(12).map(|r| {
                        row()
                            .gap_3()
                            .child(self.person(name(&r[0])))
                            .child(strong(text(name(&r[0]))))
                            .child(space())
                            .child(self.note(r[1].clone()))
                            .child(strong(r[5].clone()))
                    })),
            );
        }
        body = body.child(self.stats(true));
        let categories = [
            ("Dresses", 21.7),
            ("Tops", 19.1),
            ("Outerwear", 18.5),
            ("Knitwear", 17.6),
            ("Denim", 10.8),
            ("Shoes", 9.1),
            ("Accessories", 5.1),
        ];
        body.child(
            row()
                .items_start()
                .gap_4()
                .child(
                    self.card()
                        .flex_1()
                        .gap_3()
                        .p_5()
                        .child(strong("Revenue by category"))
                        .child(self.note("All time in this demo"))
                        .children(categories.map(|(k, v)| {
                            row()
                                .gap_2()
                                .child(label(k).w(px(90.)))
                                .child(
                                    div().flex_1().child(
                                        div()
                                            .h_4()
                                            .rounded(crate::theme::RADIUS)
                                            .w(relative(v / 22.))
                                            .bg(self.p.accent),
                                    ),
                                )
                                .child(self.note(format!("${v}K")))
                        })),
                )
                .child(self.breakdown(
                    "Channel mix",
                    &[
                        ("Revenue", "$95.9K"),
                        ("Wholesale", "$27.9K    29%"),
                        ("Instagram", "$20.4K    21%"),
                        ("Point of sale", "$9.2K    10%"),
                        ("Online store", "$38.5K    40%"),
                    ],
                )),
        )
        .child(
            row()
                .items_start()
                .gap_4()
                .child(self.breakdown(
                    "Best sellers",
                    &[
                        ("Knit Column Dress", "$3.8K"),
                        ("Linen Boxy Shirt", "$2.8K"),
                        ("Slip Midi Dress", "$2.5K"),
                        ("Smocked Maxi Dress", "$2.4K"),
                        ("Wool Car Coat", "$2K"),
                        ("Straight Selvedge Jean", "$1.6K"),
                    ],
                ))
                .child(self.breakdown(
                    "When orders arrive",
                    &[
                        ("Current streak", "90 days"),
                        ("Longest streak", "90 days"),
                        ("Active days", "90"),
                        ("Total events", "394"),
                    ],
                )),
        )
    }
    pub(super) fn switch(&self, key: &'static str, title: &'static str, default: bool) -> Hit {
        let on = default ^ self.toggles.contains(key);
        self.hit(key, title, move |s, _, cx| {
            if !s.toggles.remove(key) {
                s.toggles.insert(key.into());
            }
            s.save(cx);
        })
        .gap_2()
        .py_1()
        .child(label(title))
        .child(space())
        .child(
            row()
                .w(px(32.))
                .h(px(18.))
                .rounded_full()
                .px(px(2.))
                .bg(if on { self.p.primary } else { self.p.muted })
                .child(
                    div()
                        .relative()
                        .size(px(14.))
                        .rounded_full()
                        .bg(if on { self.p.on_primary } else { self.p.bg })
                        .with_spring(
                            "thumb",
                            motion::spring(if on { 14. } else { 0. }),
                            |d, x| d.left(px(x)),
                        ),
                ),
        )
    }
    fn channels(&self) -> Div {
        let stores = [
            ("Your website", "kemxtri.com", "79"),
            ("Instagram Shopping", "@kemxtri", "51"),
            ("Facebook Shop", "Your catalogue on your Facebook page", "0"),
            (
                "Google Shopping",
                "A product feed for Google search and Shopping",
                "0",
            ),
        ];
        let connected = |i: usize| (i < 2) ^ self.toggles.contains(stores[i].0);
        let count = (0..4).filter(|&i| connected(i)).count();
        col()
            .gap_5()
            .child(
                self.heading(
                    "Sales channels",
                    format!("{count} of 4 connected · one stock count for all of them"),
                )
                .child(self.primary(self.btn(
                    "sync-all",
                    "Sync all",
                    "refresh-cw",
                    |s, _, cx| s.announce("Demo channels synced", cx),
                ))),
            )
            .child(self.summaries("channels"))
            .children(
                stores
                    .into_iter()
                    .enumerate()
                    .map(|(i, (title, desc, orders))| {
                        let live = connected(i);
                        self.card()
                            .p_5()
                            .gap_3()
                            .child(
                                row()
                                    .gap_2()
                                    .child(strong(title))
                                    .child(self.pill(if !live {
                                        "Not connected"
                                    } else if i == 1 {
                                        "Needs attention"
                                    } else {
                                        "Connected"
                                    }))
                                    .child(space())
                                    .when(live, |d| {
                                        d.child(self.btn(
                                            ("sync", i),
                                            "Sync now",
                                            "refresh-cw",
                                            |s, _, cx| s.announce("Demo channel synced", cx),
                                        ))
                                    }),
                            )
                            .child(self.note(desc))
                            .when(live, |d| {
                                d.child(
                                    self.info("Products live", if i == 1 { "30" } else { "32" }),
                                )
                                .child(self.info("Orders, 30 days", orders))
                                .child(self.switch(
                                    ["publish-web", "publish-ig", "publish-fb", "publish-google"]
                                        [i],
                                    "Send products, prices and stock",
                                    true,
                                ))
                                .child(self.switch(
                                    ["import-web", "import-ig", "import-fb", "import-google"][i],
                                    "Bring orders into KEMXTRI",
                                    true,
                                ))
                            })
                            .child(
                                row()
                                    .gap_2()
                                    .when(live, |d| {
                                        d.child(self.btn(
                                            ("see", i),
                                            "See its orders",
                                            "",
                                            move |s, _, cx| {
                                                s.visit(
                                                    Location {
                                                        page: "orders",
                                                        channel: Some(CHANNELS[i]),
                                                        detail: None,
                                                    },
                                                    cx,
                                                )
                                            },
                                        ))
                                    })
                                    .child(self.btn(
                                        ("connect", i),
                                        if live { "Disconnect" } else { "Connect" },
                                        "",
                                        move |s, _, cx| {
                                            if !s.toggles.remove(title) {
                                                s.toggles.insert(title.into());
                                            }
                                            s.save(cx)
                                        },
                                    )),
                            )
                    }),
            )
    }

    fn settings(&self, cx: &App) -> Div {
        let names = [
            "Store",
            "Shipping & tax",
            "Notifications",
            "Appearance",
            "Billing",
            "Danger zone",
        ];
        let filter = self.query.read(cx).value().to_lowercase();
        let tags = [
            "store name currency receipt",
            "shipping tax free default carrier",
            "notifications orders stock returns digest",
            "appearance accent theme colour empty",
            "billing plan upgrade",
            "danger zone reset demo data",
        ];
        let visible = |i: usize| tags[i].contains(&filter);
        let original = ["USD", "150.00", "UPS"]
            .into_iter()
            .enumerate()
            .map(|(i, v)| {
                self.toggles
                    .iter()
                    .find_map(|k| k.strip_prefix(&format!("setting-{}:", i + 1)))
                    .unwrap_or(v)
            })
            .collect::<Vec<_>>();
        let changed = self.store_name != self.value(0, cx)
            || original
                .iter()
                .enumerate()
                .any(|(i, v)| self.value(i + 1, cx) != *v);
        let header = self
            .heading(
                "Settings",
                "Your store, shipping, notifications and the look of this admin.",
            )
            .when(changed, |d| {
                d.child(self.primary(self.btn(
                    "save-store",
                    "Save changes",
                    "check",
                    |s, _, cx| {
                        let title = s.value(0, cx);
                        if title.is_empty()
                            || !s
                                .value(2, cx)
                                .parse::<f64>()
                                .is_ok_and(|v| v.is_finite() && v >= 0.)
                        {
                            s.announce("Check the store name and shipping amount.", cx);
                            return;
                        }
                        s.store_name = title;
                        for i in 1..4 {
                            let prefix = format!("setting-{i}:");
                            s.toggles.retain(|t| !t.starts_with(&prefix));
                            s.toggles.insert(format!("{prefix}{}", s.value(i, cx)));
                        }
                        s.save(cx);
                        s.announce("Changes saved", cx)
                    },
                )))
            })
            .child(self.filter_box(cx));
        let line = |title: &'static str, desc: &'static str, control: AnyElement| {
            row()
                .justify_between()
                .gap_3()
                .px_4()
                .py_3()
                .child(col().gap_1().child(strong(title)).child(self.note(desc)))
                .child(control)
        };
        let input = |idx: usize| {
            div()
                .w(px(206.))
                .child(Input::new(&self.fields[idx]).aria_label(if idx == 0 {
                    "Store name"
                } else {
                    "Free shipping over"
                }))
                .into_any_element()
        };
        let choice = |idx: usize, choices: &'static [&'static str]| {
            let field = self.fields[idx].clone();
            Button::new(("setting", idx))
                .outline()
                .label(self.value(idx, cx))
                .dropdown_caret(true)
                .dropdown_menu(move |mut m, _, _| {
                    for &value in choices {
                        let f = field.clone();
                        m = m.item(PopupMenuItem::new(value).on_click(move |_, w, cx| {
                            f.update(cx, |v, cx| v.set_value(value, w, cx))
                        }))
                    }
                    m
                })
                .into_any_element()
        };
        let switch = |k, t, desc, default| {
            col()
                .px_4()
                .py_3()
                .child(self.switch(k, t, default))
                .child(self.note(desc))
        };
        let store = self
            .card()
            .child(line(
                "Store name",
                "Shown at the top of every receipt.",
                input(0),
            ))
            .child(self.line())
            .child(line(
                "Currency",
                "Prices are stored in whole cents.",
                choice(1, &["USD", "EUR", "GBP", "IDR"]),
            ));
        let ship = self
            .card()
            .child(line(
                "Free shipping over",
                "Orders above this ship free.",
                input(2),
            ))
            .child(self.line())
            .child(line(
                "Default carrier",
                "Used when shipping an order.",
                choice(3, &["UPS", "DHL", "USPS", "FedEx"]),
            ))
            .child(self.line())
            .child(switch(
                "tax",
                "Prices include tax",
                "Tax is shown as part of the total.",
                true,
            ));
        let notify = self
            .card()
            .child(switch(
                "notify-orders",
                "New orders",
                "A message for every order.",
                true,
            ))
            .child(self.line())
            .child(switch(
                "notify-stock",
                "Low stock",
                "When a product reaches its reorder point.",
                true,
            ))
            .child(self.line())
            .child(switch(
                "notify-returns",
                "Returns",
                "When a customer asks to send something back.",
                true,
            ))
            .child(self.line())
            .child(switch(
                "digest",
                "Weekly digest",
                "A Monday summary of sales and stock.",
                false,
            ));
        let look = self
            .card()
            .p_4()
            .gap_3()
            .child(strong("Theme"))
            .child(self.appearance())
            .child(self.line())
            .child(self.switch("preview-empty", "Preview an empty store", false));
        let pro = self.toggles.contains("Pro");
        let billing = self.card().child(line(
            "Plan",
            if pro {
                "Pro plan active"
            } else {
                "Pro, on a 14-day trial. Ends in 9 days."
            },
            div()
                .when(!pro, |d| {
                    d.child(self.btn("upgrade-store", "Upgrade", "", |s, w, cx| {
                        s.popup("Upgrade", w, cx)
                    }))
                })
                .into_any_element(),
        ));
        let reset = self.card().child(line(
            "Reset demo data",
            "Puts orders, products and stock back to how they started.",
            self.btn("reset-store", "Reset", "", |s, w, cx| {
                s.popup("Reset demo data", w, cx)
            })
            .into_any_element(),
        ));
        let navigation = col()
            .gap_1()
            .w(px(if self.width < 1002. { 145. } else { 180. }))
            .children(
                names
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| visible(*i))
                    .map(|(i, t)| {
                        self.hit(("settings-nav", i), t, move |s, _, cx| {
                            s.active = i;
                            s.settings_scroll.scroll_to_top_of_item(i);
                            cx.notify();
                        })
                        .h_8()
                        .px(px(10.))
                        .rounded(crate::theme::RADIUS)
                        .when(i == self.active, |r| {
                            r.bg(self.p.highlight).font_weight(FontWeight::MEDIUM)
                        })
                        .child(t)
                    }),
            );
        let sections = col()
            .id("setting-sections")
            .track_scroll(&self.settings_scroll)
            .overflow_y_scroll()
            .h_full()
            .flex_1()
            .pr_2()
            .children(
                [store, ship, notify, look, billing, reset]
                    .into_iter()
                    .enumerate()
                    .map(|(i, c)| {
                        if !visible(i) {
                            return div();
                        }
                        col()
                            .gap_3()
                            .pb_6()
                            .flex_shrink_0()
                            .child(strong(names[i]))
                            .when(i == 0, |s| {
                                s.child(self.note("What customers see on receipts and emails."))
                            })
                            .child(c)
                    }),
            )
            .when(!(0..6).any(visible), |d| {
                d.child(self.note("No matching settings"))
            });
        col().flex_1().min_h_0().gap_5().p_6().child(header).child(
            row()
                .items_start()
                .flex_1()
                .min_h_0()
                .gap_8()
                .child(navigation)
                .child(sections),
        )
    }

    fn help(&self) -> Div {
        let steps = [
            (
                "Add your products",
                "Create a product with photos, sizes and stock, then group it into a collection.",
                "New product",
                "products/new",
            ),
            (
                "Take an order",
                "Create an order by hand, or start a draft and send the customer an invoice.",
                "Create order",
                "orders",
            ),
            (
                "Connect a sales channel",
                "Sync products and orders with Instagram, Facebook and your point of sale.",
                "Sales channels",
                "channels",
            ),
            (
                "Invite your team",
                "Give packers and managers their own sign-in and the access they need.",
                "Team",
                "team",
            ),
        ];
        let faq = [
            (
                "How do I fulfil an order?",
                "Open Fulfilment and drag the order from To pick to Packing, then Ready to ship.",
            ),
            (
                "How do I refund an order?",
                "Open a delivered order and choose Refund.",
            ),
            (
                "What is a draft order?",
                "A draft keeps the customer and product together until you send an invoice.",
            ),
            (
                "What are abandoned checkouts?",
                "These shoppers left before paying.",
            ),
            (
                "How do automatic collections work?",
                "They group products by category or price.",
            ),
            (
                "Where do I change my store name and currency?",
                "Go to Settings and open Store.",
            ),
            (
                "Is my data saved?",
                "Changes to this demo are saved on this PC.",
            ),
        ];
        col()
            .gap_5()
            .child(
                self.heading("Help", "Guides, answers and a way to reach us.")
                    .child(self.btn("contact", "Contact support", "mail", |s, w, cx| {
                        s.popup("Contact support", w, cx)
                    })),
            )
            .child(display("Getting started").text_size(px(15.)))
            .children(steps.chunks(2).enumerate().map(|(i, chunk)| {
                row()
                    .gap_4()
                    .items_stretch()
                    .children(chunk.iter().enumerate().map(
                        |(j, &(title, desc, action, target))| {
                            self.card()
                                .flex_1()
                                .p_5()
                                .gap_2()
                                .items_start()
                                .child(self.note(format!("Step {}", 2 * i + j + 1)))
                                .child(strong(title))
                                .child(div().text_color(self.p.muted).child(desc))
                                .child(space())
                                .child(self.btn(
                                    ("guide", 2 * i + j),
                                    action,
                                    "",
                                    move |s, w, cx| {
                                        if target == "orders" {
                                            s.popup("Create order", w, cx)
                                        } else {
                                            s.go(target, cx)
                                        }
                                    },
                                ))
                        },
                    ))
            }))
            .child(display("Common questions").text_size(px(15.)))
            .child(
                self.card()
                    .children(faq.into_iter().enumerate().map(|(i, (q, a))| {
                        let open = self.active == i + 1;
                        col()
                            .p_4()
                            .gap_2()
                            .border_b_1()
                            .border_color(self.p.line)
                            .child(
                                self.hit(("question", i), q, move |s, _, _| {
                                    s.active = if open { 0 } else { i + 1 }
                                })
                                .justify_between()
                                .child(strong(q))
                                .child(icon(if open { "minus" } else { "plus" }, 16.)),
                            )
                            .when(open, |d| d.child(div().text_color(self.p.muted).child(a)))
                    })),
            )
            .child(
                self.breakdown(
                    "Keyboard shortcuts",
                    &[
                        ("Open search and actions", "Ctrl K"),
                        ("Open the highlighted result", "Enter"),
                        ("Close search, a dialog or a panel", "Esc"),
                    ],
                )
                .flex_none(),
            )
    }
    pub(super) fn other(&self, cx: &App) -> impl IntoElement {
        let key = self.location.page;
        if matches!(key, "settings" | "returns") {
            return div()
                .id(id(format!("page-{key}")))
                .test_support()
                .flex()
                .flex_col()
                .min_h_0()
                .flex_1()
                .child(if key == "settings" {
                    self.settings(cx)
                } else {
                    self.returns()
                });
        }
        let body = match key {
            "products" => self.products(cx),
            "fulfilment" => self.board(),

            "collections" => self.collections(),
            "reviews" => self.reviews(),
            "analytics" => self.analytics(),
            "channels" => self.channels(),

            _ => self.help(),
        };
        div()
            .id(id(format!("page-{key}")))
            .test_support()
            .flex_1()
            .min_h_0()
            .when(key == "fulfilment", |d| {
                d.track_scroll(&self.board_state.vertical)
            })
            .overflow_y_scroll()
            .child(body.p_6())
    }
}
