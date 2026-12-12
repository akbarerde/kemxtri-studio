//! Sidebar identity, account shortcuts and the offline demo entry screen.
use super::*;

impl Console {
    pub(super) fn profile_identity(&self) -> Div {
        let identity = &self.rows["team"][0][0];
        row()
            .flex_1()
            .min_w_0()
            .gap_2()
            .line_height(px(16.))
            .child(self.person_tile(identity, 32., crate::theme::RADIUS))
            .child(
                col()
                    .flex_1()
                    .child(strong(text(name(identity))))
                    .child(self.note(text(identity.lines().nth(1).unwrap_or_default()))),
            )
    }

    pub(super) fn profile_card(&self) -> Hit {
        let menu = control_label("console.profile.menu");
        self.hover_row("profile-card")
            .w_full()
            .h_12()
            .flex_shrink_0()
            .rounded(crate::theme::RADIUS)
            .bg(if self.overlay.as_deref() == Some("Profile") {
                self.p.soft
            } else {
                self.p.card
            })
            .child(
                self.action_target(
                    row().id("marlow-profile").test_support(),
                    control_label("console.profile.open"),
                    |s, w, cx| {
                        if s.overlay.as_deref() == Some("Lanyard") {
                            s.overlay = None;
                        } else {
                            s.popup("Lanyard", w, cx);
                        }
                    },
                )
                .flex_1()
                .min_w_0()
                .p_2()
                .rounded(crate::theme::RADIUS)
                .child(self.profile_identity()),
            )
            .child(
                self.action_target(row().id("profile-menu").test_support(), menu, |s, w, cx| {
                    s.popup("Profile", w, cx)
                })
                .w_10()
                .h_full()
                .flex_shrink_0()
                .rounded(crate::theme::RADIUS)
                .justify_center()
                .child(icon("ellipsis-vertical", 16.)),
            )
    }

    fn profile_item(
        &self,
        key: &'static str,
        label: &'static str,
        glyph: &'static str,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Hit {
        let title = control_label(label);
        self.hit(key, title.clone(), action)
            .h_8()
            .w_full()
            .px_2()
            .gap_2()
            .rounded(crate::theme::RADIUS)
            .child(row().text_color(self.p.muted).child(icon(glyph, 16.)))
            .child(title)
    }

    pub(super) fn profile_menu(&self) -> Div {
        let weak = self.this.clone();
        let menu = self
            .card()
            .id("profile-popover")
            .test_support()
            .occlude()
            .absolute()
            .bottom_3()
            .w(px(256.))
            .shadow_lg()
            .child(row().h(px(54.)).px_3().child(self.profile_identity()))
            .child(self.line())
            .child(
                col()
                    .p_1()
                    .child(self.profile_item(
                        "profile-account",
                        "window.account",
                        "circle-user",
                        |s, w, cx| {
                            s.popup("Account", w, cx);
                        },
                    ))
                    .child(self.profile_item(
                        "profile-billing",
                        "orders.billing",
                        "credit-card",
                        |s, _, cx| {
                            s.go("settings", cx);
                            s.active = 4;
                            s.settings_scroll.scroll_to_top_of_item(4);
                        },
                    ))
                    .child(self.profile_item(
                        "profile-notifications",
                        "window.notifications",
                        "bell",
                        |s, w, cx| {
                            s.popup("Notifications", w, cx);
                        },
                    )),
            )
            .child(self.line())
            .child(col().p_1().child(self.profile_item(
                "profile-logout",
                "console.profile.logout",
                "log-out",
                Self::log_out,
            )));
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("profile-outside")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_click(move |_, w, cx| {
                        let _ = weak.update(cx, |s, cx| {
                            s.overlay = None;
                            w.focus(&s.root_focus, cx);
                            cx.notify();
                        });
                    }),
            )
            .child(
                menu.with_animation("profile-open", motion::ease(150), |d, t| {
                    d.left(px(SIDEBAR_WIDTH - 9. - 6. * (1. - t)))
                        .opacity(0.45 + 0.55 * t)
                }),
            )
    }

    fn log_out(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.signed_out = true;
        self.badge = None;
        self.assistant = false;
        self.conversation.clear();
        self.question
            .update(cx, |input, cx| input.set_value("", w, cx));
        self.history.clear();
        self.forward.clear();
        self.show(
            Location {
                page: "overview",
                ..Default::default()
            },
            cx,
        );
        w.focus(&self.root_focus, cx);
    }

    pub(super) fn demo_login(&self, w: &Window, cx: &App) -> Div {
        let shell = self.parent.upgrade().expect("Console belongs to its shell");
        col()
            .size_full()
            .track_focus(&self.root_focus)
            .font_family(crate::theme::BODY)
            .text_size(px(13.))
            .line_height(px(20.))
            .bg(self.p.bg)
            .text_color(self.p.fg)
            .child(
                title_bar_frame(w, cx)
                    .child(
                        space()
                            .h_full()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(appearance_menu(&shell, self.store_theme))
                    .child(window_controls(w, cx, &shell.read(cx).tooltip, true)),
            )
            .child(
                col().flex_1().items_center().justify_center().child(
                    self.card()
                        .id("demo-login")
                        .test_support()
                        .w(px(344.))
                        .overflow_hidden()
                        .child(
                            row()
                                .relative()
                                .h(px(104.))
                                .justify_center()
                                .child(
                                    img("brand/eclipse.jpg")
                                        .absolute()
                                        .inset_0()
                                        .size_full()
                                        .rounded_tl(crate::theme::RADIUS)
                                        .rounded_tr(crate::theme::RADIUS)
                                        .object_fit(ObjectFit::Cover),
                                )
                                .child(brand_logo("login-logo", color(CARBON[0]))),
                        )
                        .child(
                            col()
                                .p_5()
                                .gap_4()
                                .child(
                                    col()
                                        .gap_1()
                                        .child(
                                            display(control_label("console.profile.signin"))
                                                .text_size(px(19.))
                                                .line_height(px(24.)),
                                        )
                                        .child(self.note(control_label("console.profile.local"))),
                                )
                                .child(self.line())
                                .child(row().child(self.profile_identity()))
                                .child(
                                    self.primary(self.btn(
                                        "demo-continue",
                                        control_label("wizard.continue"),
                                        "",
                                        |s, w, cx| {
                                            s.signed_out = false;
                                            w.focus(&s.root_focus, cx);
                                        },
                                    ))
                                    .w_full()
                                    .justify_center(),
                                ),
                        )
                        .with_animation("login-in", motion::ease(160), |d, t| {
                            d.opacity(0.45 + 0.55 * t)
                        }),
                ),
            )
    }
}
