//! An interactive name badge suspended over the Console sidebar.
use super::*;
use gpui_kit::{MouseUpEvent, linear_color_stop, linear_gradient};
use std::time::Instant;

const WIDTH: f32 = 212.;
const HEIGHT: f32 = 292.;
const CORNER: Pixels = px(16.);
const PULL: f32 = 80.;
const RECOIL: f32 = 0.28;
const CENTER: f32 = SIDEBAR_WIDTH / 2.;

pub(super) struct Lanyard {
    parent: WeakEntity<Console>,
    grab: Option<(Point<Pixels>, Point<f32>)>,
    offset: Point<f32>,
    opened: Instant,
    released: Instant,
    retracting: bool,
    reverse: bool,
    turned: Option<Instant>,
}

impl Lanyard {
    pub(super) fn new(parent: WeakEntity<Console>) -> Self {
        Self {
            parent,
            grab: None,
            offset: point(-46., -146.),
            opened: Instant::now(),
            released: Instant::now(),
            retracting: false,
            reverse: false,
            turned: None,
        }
    }

    fn flip(&mut self, cx: &mut Context<Self>) {
        if self.retracting {
            return;
        }
        self.reverse = !self.reverse;
        self.turned = Some(Instant::now());
        cx.notify();
    }

    fn release(&mut self, event: &MouseUpEvent, w: &mut Window, cx: &mut Context<Self>) {
        let Some((start, origin)) = self.grab.take() else {
            return;
        };
        let delta = event.position - start;
        self.offset = dragged(origin, delta);
        self.released = Instant::now();
        if delta.y >= px(PULL) {
            if cx.reduce_motion() {
                self.dismiss(w, cx);
                return;
            }
            self.retracting = true;
        } else if delta.x.abs().max(delta.y.abs()) < px(5.) {
            self.flip(cx);
        }
        cx.notify();
    }

    fn dismiss(&self, w: &mut Window, cx: &mut Context<Self>) {
        let id = cx.entity_id();
        let _ = self.parent.update(cx, |parent, cx| {
            if parent.overlay.as_deref() == Some("Lanyard")
                && parent
                    .badge
                    .as_ref()
                    .is_some_and(|badge| badge.entity_id() == id)
            {
                parent.overlay = None;
                parent.badge = None;
                w.focus(&parent.root_focus, cx);
                cx.notify();
            }
        });
    }
}

// Wind the strap back in, then carry the entire card past the top clip.
fn recoil(offset: Point<f32>, rest: f32, elapsed: f32) -> Point<f32> {
    let t = (elapsed / RECOIL).clamp(0., 1.);
    let progress = t * t * (2. - t);
    point(
        offset.x * (1. - progress),
        offset.y - (offset.y + rest + HEIGHT + 32.) * progress,
    )
}

fn dragged(origin: Point<f32>, delta: Point<Pixels>) -> Point<f32> {
    point(
        (origin.x + f32::from(delta.x)).clamp(-68., 80.),
        (origin.y + f32::from(delta.y)).clamp(-70., 146.),
    )
}

impl Render for Lanyard {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reduced = cx.reduce_motion();
        let t = self.released.elapsed().as_secs_f32();
        let turn = self
            .turned
            .map_or(1., |at| (at.elapsed().as_secs_f32() / 0.38).min(1.));
        let mut ready = false;
        let space = f32::from(w.viewport_size().height - TITLE_BAR_H - NAV_HEIGHT - STATUS_HEIGHT);
        let rest = (space * 0.24).clamp(108., 180.);
        let shift = if self.retracting {
            recoil(self.offset, rest, t)
        } else if let Some((start, origin)) = self.grab {
            let delta = w.mouse_position() - start;
            ready = delta.y >= px(PULL);
            dragged(origin, delta)
        } else if reduced || t >= 1.6 {
            point(0., 0.)
        } else {
            // Damped oscillators. The taut strap settles before the sideways swing.
            point(
                self.offset.x * (-3.5 * t).exp() * (10. * t).cos(),
                self.offset.y * (-6. * t).exp() * (12. * t).cos(),
            )
        };
        if self.retracting && (reduced || t >= RECOIL) {
            let badge = cx.weak_entity();
            w.on_next_frame(move |w, cx| {
                let _ = badge.update(cx, |s, cx| s.dismiss(w, cx));
            });
        } else if self.grab.is_some() || (!reduced && (t < 1.6 || turn < 1.)) {
            w.request_animation_frame();
        }
        let flip = if reduced {
            1.
        } else {
            turn * turn * (3. - 2. * turn)
        };
        let rear = self.reverse ^ (flip < 0.5);
        let width = (WIDTH * (std::f32::consts::PI * flip).cos().abs()).max(4.);
        let x = CENTER + shift.x;
        let y = rest + shift.y;
        let shine = (self.opened.elapsed().as_secs_f32() - 0.16) / 0.72;
        let face = self
            .parent
            .read_with(cx, |console, _| badge_face(console, rear))
            .ok();
        div()
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w(SIDE_PANE_WIDTH)
            .when(y > 24., |d| d.child(strap(x, y)))
            .when(y > 78., |d| {
                d.child(
                    div()
                        .absolute()
                        .left(px((x + CENTER) / 2. - 11.))
                        .top(px((y - 24.) / 2. - 11.))
                        .text_color(color(CARBON[1]))
                        .child(icon("atom", 22.)),
                )
            })
            .child(
                col()
                    .id("profile-badge")
                    .occlude()
                    .test_support()
                    .role(gpui_kit::Role::Button)
                    .aria_label(control_label("console.badge.flip"))
                    .tab_stop(true)
                    .absolute()
                    .left(px(x - width / 2.))
                    .top(px(y))
                    .w(px(width))
                    .h(px(HEIGHT))
                    .items_center()
                    .rounded(CORNER)
                    .overflow_hidden()
                    .shadow_xl()
                    .bg(color(CARBON[9]))
                    .cursor(if self.grab.is_some() {
                        CursorStyle::ClosedHand
                    } else {
                        CursorStyle::OpenHand
                    })
                    .focus_visible(|d| d.border_2().border_color(color(BERRY_FRAPPE)))
                    .on_key_down(cx.listener(|s, e: &gpui_kit::KeyDownEvent, _, cx| {
                        if matches!(e.keystroke.key.as_str(), "space" | "enter") {
                            cx.stop_propagation();
                            s.flip(cx);
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, e: &gpui_kit::MouseDownEvent, _, cx| {
                            if s.retracting {
                                return;
                            }
                            s.grab = Some((e.position, shift));
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release))
                    .children(face)
                    .child(
                        div()
                            .absolute()
                            .top_3()
                            .w(px(46.))
                            .h(px(10.))
                            .rounded_full()
                            .bg(color(CARBON[9]))
                            .border_1()
                            .border_color(color(CARBON[7])),
                    )
                    .when(
                        !reduced && !self.retracting && (0.0..1.0).contains(&shine),
                        |d| d.child(glint(shine)),
                    )
                    .when(!rear && !self.retracting, |d| {
                        d.child(
                            row()
                                .absolute()
                                .bottom_2()
                                .w_full()
                                .justify_center()
                                .gap_1()
                                .text_size(px(11.))
                                .text_color(color(CARBON[1]))
                                .child(icon("arrow-down", 12.))
                                .child(control_label(if ready {
                                    "console.badge.release"
                                } else {
                                    "console.badge.pull"
                                })),
                        )
                    })
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(CORNER)
                            .border_1()
                            .border_color(color(CARBON[0]).opacity(0.28))
                            .bg(linear_gradient(
                                125.,
                                linear_color_stop(
                                    color(CARBON[0]).opacity(0.08 + 0.38 * (1. - width / WIDTH)),
                                    0.,
                                ),
                                linear_color_stop(color(CARBON[0]).opacity(0.), 0.58),
                            )),
                    ),
            )
            .child(hardware(x, y))
    }
}

fn glint(t: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let x = bounds.left() + px((WIDTH + 220.) * t - 110.);
            // The outer strokes soften the edges of a single diagonal reflection.
            for i in 1..=20 {
                let width = 5. * i as f32;
                let alpha = 0.045 * (1. - i as f32 / 21.);
                let mut sweep = PathBuilder::stroke(px(width));
                sweep.move_to(point(x + px(60.), bounds.top() - px(12.)));
                sweep.line_to(point(x - px(60.), bounds.bottom() + px(12.)));
                if let Ok(path) = sweep.build() {
                    w.paint_path(path, color(CARBON[0]).opacity(alpha));
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

fn strap(x: f32, y: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let h = (y - 24.).max(0.);
            let at = |dx: f32, dy: f32| point(bounds.left() + px(dx), bounds.top() + px(dy));
            for (thickness, ink) in [
                (30., CARBON[9]),
                (28., CARBON[7]),
                (27., CARBON[9]),
                (24., CARBON[8]),
            ] {
                let mut band = PathBuilder::stroke(px(thickness));
                band.move_to(at(CENTER, 0.));
                band.cubic_bezier_to(at(x, h), at(CENTER, h * 0.42), at(x, h * 0.62));
                if let Ok(path) = band.build() {
                    w.paint_path(path, color(ink));
                }
            }
            let mut stitches = PathBuilder::stroke(px(0.85));
            for j in 0..(h / 2.) as usize {
                let t = (j as f32 + 0.5) * 2. / h;
                let u = 1. - t;
                let mid = CENTER + (x - CENTER) * t * t * (3. - 2. * t);
                let height = h * (3. * u * u * t * 0.42 + 3. * u * t * t * 0.62 + t * t * t);
                stitches.move_to(at(mid - 12., height));
                stitches.line_to(at(mid + 12., height));
            }
            if let Ok(path) = stitches.build() {
                w.paint_path(path, color(0).opacity(0.36));
            }
        },
    )
    .size_full()
}

fn hardware(x: f32, y: f32) -> Div {
    let metal = |a, b| {
        linear_gradient(
            105.,
            linear_color_stop(color(CARBON[a]), 0.),
            linear_color_stop(color(CARBON[b]), 1.),
        )
    };
    col()
        .absolute()
        .top(px(y - 30.))
        .left(px(x - 18.))
        .w(px(36.))
        .items_center()
        .child(
            div()
                .w_full()
                .h(px(20.))
                .p(px(2.))
                .rounded(px(4.))
                .bg(metal(2, 6))
                .border_1()
                .border_color(color(CARBON[7]))
                .child(div().size_full().rounded(px(2.)).bg(metal(5, 6))),
        )
        .child(
            div()
                .size(px(10.))
                .rounded_full()
                .mt(px(-1.))
                .border_2()
                .border_color(color(CARBON[3]))
                .bg(color(CARBON[8])),
        )
        .child(
            div()
                .w(px(18.))
                .h(px(29.))
                .mt(px(-7.))
                .rounded_full()
                .border_1()
                .border_color(color(CARBON[6]))
                .child(
                    div()
                        .size_full()
                        .rounded_full()
                        .border_2()
                        .border_color(color(CARBON[2]))
                        .child(
                            div()
                                .size_full()
                                .rounded_full()
                                .border_1()
                                .border_color(color(CARBON[5])),
                        ),
                ),
        )
}

fn badge_face(s: &Console, rear: bool) -> Div {
    let owner = &s.rows["team"][0];
    let identity = &owner[0];
    let ink = color(CARBON[0]);
    let youth = color(LIGHT_YOUTH);
    let face = col()
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .flex_shrink_0()
        .items_center()
        .relative()
        .overflow_hidden()
        .rounded(CORNER)
        .text_color(ink)
        .bg(color(CARBON[9]))
        .child(
            img("brand/eclipse.jpg")
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Cover)
                .rounded(CORNER),
        );
    if rear {
        return face.justify_center().child(
            svg()
                .path("brand/mark.svg")
                .id("profile-badge-back")
                .test_support()
                .w(px(74.36))
                .h(px(120.))
                .text_color(youth),
        );
    }
    face.pt(px(56.))
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(CORNER)
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(color(CARBON[9]).opacity(0.), 0.32),
                    linear_color_stop(color(CARBON[9]).opacity(0.86), 0.66),
                )),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .w_full()
                .h(px(90.))
                .rounded_tl(CORNER)
                .rounded_tr(CORNER)
                .bg(color(CARBON[0]))
                .child(
                    div()
                        .absolute()
                        .left_4()
                        .top_3()
                        .text_color(color(CARBON[2]).opacity(0.32))
                        .child(icon("atom", 44.)),
                )
                .child(
                    label(control_label("console.profile.handle"))
                        .absolute()
                        .top(px(10.))
                        .right(px(14.))
                        .text_size(px(10.))
                        .text_color(color(CARBON[6])),
                ),
        )
        .child(
            div()
                .p(px(2.))
                .rounded_full()
                .bg(youth)
                .child(s.person_avatar(identity, 84.)),
        )
        .child(
            display(text(name(identity)))
                .mt_2()
                .text_size(px(19.))
                .line_height(px(24.)),
        )
        .child(
            label(text(&owner[1]))
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(youth),
        )
        .child(
            label(text(identity.lines().nth(1).unwrap_or_default()))
                .mt_1()
                .text_size(px(12.)),
        )
        .child(div().mt_3().child(brand_logo("badge-logo", ink)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recoil_starts_at_release_and_clears_the_sidebar() {
        for rest in [108., 180.] {
            let start = point(-44., 146.);
            assert_eq!(recoil(start, rest, 0.), start);
            let middle = recoil(start, rest, RECOIL / 2.);
            assert!(middle.x > start.x && middle.x < 0.);
            assert!(middle.y < start.y && middle.y > -rest - HEIGHT);
            let end = recoil(start, rest, RECOIL);
            assert_eq!(end.x, 0.);
            assert!(rest + end.y + HEIGHT < 0.);
            assert_eq!(recoil(start, rest, 1.), end);
        }
    }
}
