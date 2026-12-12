//! One local snapshot drives the preview, PDF download and print path.
use super::*;
mod print;

// Issuer details are independent of the editable demo storefront.
pub(super) const COMPANY: &str = "PT Muda Jaya Vakansi";
const STREET: &str = "Jl. Pluto Raya No.B4, Margasari, Kec. Buahbatu,";
const CITY: &str = "Kota Bandung, Jawa Barat 40286";
pub(super) const EMAIL: &str = "hi@kemxtri.com";
pub(super) const PHONE: &str = "+62 87777 230 552";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DocumentKind {
    Receipt,
    Invoice,
    Payment,
}

impl DocumentKind {
    pub(super) fn for_dialog(title: &str) -> Option<Self> {
        match title {
            "View receipt" => Some(Self::Receipt),
            "View invoice" => Some(Self::Invoice),
            "Payment details" => Some(Self::Payment),
            _ => None,
        }
    }

    fn title(self) -> SharedString {
        control_label(match self {
            Self::Receipt => "console.doc.receipt",
            Self::Invoice => "console.doc.invoice",
            Self::Payment => "console.doc.payment",
        })
    }
}

struct Document {
    kind: DocumentKind,
    merchant: String,
    reference: String,
    customer: String,
    email: String,
    created: String,
    status: String,
    source: Option<(String, String)>,
    items: Vec<[String; 4]>,
    totals: Vec<(String, String)>,
    amount_label: String,
    amount: String,
}

impl Document {
    fn merchant_caption(&self) -> String {
        let store = self.merchant.trim();
        if store.is_empty()
            || store.eq_ignore_ascii_case("KEMXTRI")
            || store.eq_ignore_ascii_case(COMPANY)
        {
            COMPANY.into()
        } else {
            format!("{COMPANY} · {store}")
        }
    }

    fn apply_order_totals(&mut self, details: &str, credits: f64) {
        let mut original = None;
        if let Some((totals, _)) = details
            .split_once("\nSubtotal\n")
            .and_then(|(_, t)| t.split_once("\nTimeline"))
        {
            let mut lines = totals.lines();
            if let Some(first) = lines.next() {
                self.totals.push(("Subtotal".into(), first.into()));
            }
            while let (Some(label), Some(amount)) = (lines.next(), lines.next()) {
                if label == "Total" {
                    original = Some(amount);
                } else {
                    self.totals.push((label.into(), amount.into()));
                }
            }
        }
        // Imported returned orders already carry the signed net. Local credits
        // are applied separately, including subsequent refunds on those orders.
        if credits > 0. || self.status.to_ascii_lowercase().contains("refund") {
            let recorded = num(&self.amount)
                * if self.amount.starts_with(['-', '−']) {
                    -1.
                } else {
                    1.
                };
            let net = ((recorded - credits) * 100.).round() / 100.;
            let gross = original
                .map(num)
                .or_else(|| (credits > 0.).then_some(recorded));
            if let Some(gross) = gross {
                self.totals
                    .push(("Total paid".into(), format!("${gross:.2}")));
                self.totals
                    .push(("Refunded".into(), format!("−${:.2}", gross - net)));
            }
            self.amount_label = "Net".into();
            self.amount = if net < 0. {
                format!("−${:.2}", -net)
            } else {
                format!("${net:.2}")
            };
        }
    }
}

impl Console {
    fn billing_document(&self, kind: DocumentKind) -> Document {
        let draft = self.location.page == "orders/drafts";
        let ix = self.location.detail.unwrap_or(self.active);
        let r = &self.rows[self.location.page][ix];
        let (reference, customer, status, date, source, quantity, amount) = match kind {
            DocumentKind::Payment => (
                "",
                &r[1],
                &r[2],
                &r[4],
                Some(("Method".into(), Self::payment_method(&r[3]))),
                None,
                &r[5],
            ),
            _ if draft => (r[0].as_str(), &r[1], &r[3], &r[4], None, Some(&r[2]), &r[5]),
            _ => (
                r[1].as_str(),
                &r[3],
                &r[6],
                &r[2],
                Some(("Channel".into(), r[4].clone())),
                Some(&r[5]),
                &r[8],
            ),
        };
        let email = customer.lines().nth(1).or_else(|| {
            self.rows["customers"]
                .iter()
                .find(|c| name(&c[0]) == customer)
                .and_then(|c| c[0].lines().nth(1))
        });
        let mut doc = Document {
            kind,
            merchant: self.store_name.clone(),
            reference: reference.into(),
            customer: name(customer).to_owned(),
            email: email.unwrap_or_default().to_owned(),
            status: status.clone(),
            created: date.clone(),
            source,
            items: Vec::new(),
            totals: Vec::new(),
            amount: amount.clone(),
            amount_label: match kind {
                DocumentKind::Payment => "Amount",
                DocumentKind::Invoice => "Invoice total",
                DocumentKind::Receipt => "Total paid",
            }
            .into(),
        };
        if let Some(quantity) = quantity {
            doc.items = self.line_items(reference);
            if doc.items.is_empty() {
                doc.items.push([
                    "Items".into(),
                    String::new(),
                    quantity.clone(),
                    amount.clone(),
                ]);
            }
            if !draft {
                let details = self.details.get(reference).map_or("", |d| d.0.as_str());
                doc.apply_order_totals(details, self.credits(reference));
            }
        }
        doc
    }

    pub(super) fn document_preview(&self, kind: DocumentKind) -> Div {
        let doc = self.billing_document(kind);
        let band = row()
            .h(px(4.))
            .w_full()
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .bg(color(crate::theme::MOONLIT_POOL)),
            )
            .child(
                div()
                    .w(relative(0.22))
                    .h_full()
                    .bg(color(crate::theme::BERRY_FRAPPE)),
            )
            .child(
                div()
                    .w(relative(0.12))
                    .h_full()
                    .bg(color(crate::theme::LIGHT_YOUTH)),
            );
        let mut content = col()
            .p_5()
            .gap_4()
            .child(
                row()
                    .gap_3()
                    .child(
                        col()
                            .flex_1()
                            .gap_1()
                            .child(brand_logo("document-wordmark", self.p.fg))
                            .child(self.note(doc.merchant_caption())),
                    )
                    .child(
                        col()
                            .items_end()
                            .gap_1()
                            .child(strong(kind.title()).text_size(px(15.)))
                            .when(!doc.reference.is_empty(), |c| {
                                c.child(self.note(doc.reference).font_family(crate::theme::MONO))
                            }),
                    ),
            )
            .child(self.line())
            .child(
                row()
                    .items_start()
                    .gap_4()
                    .child(
                        col()
                            .flex_1()
                            .gap_1()
                            .child(self.note(control_label("console.doc.customer")))
                            .child(strong(doc.customer))
                            .when(!doc.email.is_empty(), |c| c.child(self.note(doc.email))),
                    )
                    .child(
                        col()
                            .items_end()
                            .gap_1()
                            .child(self.pill(&doc.status))
                            .child(label(doc.created))
                            .when_some(doc.source, |c, (k, v)| {
                                c.child(self.note(format!("{k} · {v}")))
                            }),
                    ),
            );
        if !doc.items.is_empty() {
            let amount = |s: String| strong(s).font_features(crate::theme::tabular_numbers());
            let mut table = col()
                .border_1()
                .border_color(self.p.line)
                .rounded(crate::theme::RADIUS)
                .overflow_hidden()
                .child(
                    row()
                        .bg(self.p.soft)
                        .h_8()
                        .px_3()
                        .justify_between()
                        .child(self.note(control_label("console.doc.description")))
                        .child(self.note(control_label("console.doc.amount"))),
                );
            for [product, variant, qty, subtotal] in doc.items {
                let details = if variant.is_empty() {
                    qty
                } else {
                    format!("{variant}  ·  {qty}")
                };
                table = table.child(
                    row()
                        .px_3()
                        .py_3()
                        .gap_3()
                        .border_t_1()
                        .border_color(self.p.line)
                        .child(
                            col()
                                .flex_1()
                                .child(strong(product))
                                .child(self.note(details)),
                        )
                        .child(amount(subtotal)),
                );
            }
            content = content.child(table);
        }
        if !doc.totals.is_empty() {
            content = content.child(
                col().gap_2().children(
                    doc.totals
                        .iter()
                        .map(|(label, value)| self.info(label, value)),
                ),
            );
        }
        content = content
            .child(
                row()
                    .gap_2()
                    .justify_between()
                    .rounded(crate::theme::RADIUS)
                    .px_3()
                    .py_3()
                    .bg(self.p.highlight)
                    .child(strong(doc.amount_label))
                    .child(
                        display(doc.amount)
                            .text_size(px(22.))
                            .line_height(px(26.))
                            .font_features(crate::theme::tabular_numbers()),
                    ),
            )
            .child(
                row()
                    .items_start()
                    .gap_3()
                    .child(
                        col()
                            .flex_1()
                            .child(self.note(STREET))
                            .child(self.note(CITY)),
                    )
                    .child(
                        col()
                            .items_end()
                            .child(self.note(EMAIL))
                            .child(self.note(PHONE)),
                    ),
            )
            .child(self.line())
            .child(
                row()
                    .justify_between()
                    .child(
                        self.note(control_label("console.doc.demo"))
                            .text_size(px(11.)),
                    )
                    .child(self.note("kemxtri.com").text_size(px(11.))),
            );
        self.card()
            .bg(self.p.bg)
            .overflow_hidden()
            .child(band)
            .child(content)
    }

    pub(super) fn document_actions(&self, kind: DocumentKind) -> Div {
        row()
            .gap_2()
            .justify_end()
            .when(
                kind == DocumentKind::Invoice && self.location.page == "orders/drafts",
                |r| {
                    r.child(
                        self.btn("invoice-back", "Draft order", "arrow-left", |s, w, cx| {
                            s.popup("Draft order", w, cx)
                        }),
                    )
                    .child(space())
                },
            )
            .child(
                self.btn("receipt-print", "Print", "printer", move |s, _, cx| {
                    s.document_file(kind, true, cx)
                }),
            )
            .child(self.primary(self.btn(
                "receipt-download",
                "Download PDF",
                "download",
                move |s, _, cx| s.document_file(kind, false, cx),
            )))
    }

    fn document_file(&self, kind: DocumentKind, print: bool, cx: &mut Context<Self>) {
        let receipt = self.billing_document(kind);
        let name = format!(
            "{}.pdf",
            format!("{} {}", kind.title(), receipt.reference).trim_end()
        );
        let path = (!print).then(|| cx.prompt_for_new_path(Path::new("."), Some(&name)));
        cx.spawn(async move |weak, cx| {
            let target = if let Some(path) = path {
                let Ok(Ok(Some(path))) = path.await else {
                    return;
                };
                path
            } else {
                std::env::temp_dir().join(format!(
                    "kemxtri-document-{}-{}.pdf",
                    std::process::id(),
                    time::OffsetDateTime::now_utc().unix_timestamp_nanos()
                ))
            };
            let file = target.clone();
            let ok = cx
                .background_executor()
                .spawn(async move {
                    receipt
                        .pdf()
                        .is_ok_and(|bytes| std::fs::write(file, bytes).is_ok())
                })
                .await;
            let _ = weak.update(cx, |s, cx| {
                if !ok {
                    s.announce(control_label("console.doc.error").to_string(), cx)
                } else if print {
                    cx.open_url(&format!(
                        "file:///{}",
                        target
                            .to_string_lossy()
                            .replace('\\', "/")
                            .replace(' ', "%20")
                    ));
                    s.announce("Choose Print in your PDF viewer.", cx);
                } else {
                    s.announce(format!("{} saved", kind.title()), cx)
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kemxtri_engine::inspect::inspect_pdf;

    fn sample(kind: DocumentKind) -> Document {
        Document {
            kind,
            merchant: "KEMXTRI".into(),
            reference: "MS-1403".into(),
            customer: "Ava Hart".into(),
            email: "ava.hart@example.com".into(),
            status: "Paid".into(),
            created: "7 Dec, 8:55 PM".into(),
            source: Some(("Channel".into(), "Wholesale".into())),
            items: vec![[
                "Quilted Liner Jacket".into(),
                "Olive · M · MS-OUT-118".into(),
                "8 × $102.30".into(),
                "$818.40".into(),
            ]],
            totals: vec![],
            amount_label: "Total paid".into(),
            amount: "$818.40".into(),
        }
    }

    #[test]
    fn issuer_remains_visible_when_the_store_is_renamed() {
        let mut doc = sample(DocumentKind::Invoice);
        assert_eq!(doc.merchant_caption(), "PT Muda Jaya Vakansi");
        doc.merchant = "  Toko Bandung  ".into();
        assert_eq!(
            doc.merchant_caption(),
            "PT Muda Jaya Vakansi · Toko Bandung"
        );
    }

    #[test]
    fn documents_are_a4_and_break_only_between_items() {
        for kind in [
            DocumentKind::Receipt,
            DocumentKind::Invoice,
            DocumentKind::Payment,
        ] {
            let mut sample = sample(kind);
            if kind == DocumentKind::Payment {
                sample.items.clear();
            }
            let pdf = sample.pdf().unwrap();
            let facts = inspect_pdf(&pdf).unwrap();
            assert_eq!(facts.page_count, 1);
            assert!(
                (facts.trim_width_mm - 210.).abs() < 0.1
                    && (facts.trim_height_mm - 297.).abs() < 0.1
            );
        }
        let mut long = sample(DocumentKind::Invoice);
        long.items.resize(9, long.items[0].clone());
        assert_eq!(inspect_pdf(&long.pdf().unwrap()).unwrap().page_count, 2);
    }

    #[test]
    fn imported_and_local_credits_are_not_subtracted_twice() {
        let mut doc = sample(DocumentKind::Receipt);
        doc.amount = "$73.00".into();
        doc.status = "Part refunded".into();
        doc.apply_order_totals(
            "Items\nSubtotal\n$98.00\nShipping\n$9.00\nTotal\n$107.00\nTimeline",
            3.,
        );
        assert_eq!(doc.amount, "$70.00");
        assert_eq!(doc.totals.last().unwrap().1, "−$37.00");
        let mut signed = sample(DocumentKind::Receipt);
        signed.amount = "-$7.50".into();
        signed.status = "Refunded".into();
        signed.apply_order_totals("Items\nSubtotal\n$110.00\nTotal\n$102.50\nTimeline", 0.);
        assert_eq!(signed.amount, "−$7.50");
        assert_eq!(signed.totals.last().unwrap().1, "−$110.00");
    }
}
