//! Windows GPUI only exposes the standard resize cursors. Draw the two
//! missing tool cursors at the pointer hotspot, scoped to the canvas.
use super::*;
use std::cell::Cell;

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Shape {
    #[default]
    Native,
    Move,
    Rotate,
}

#[derive(Default)]
pub(super) struct Pointer(Rc<Cell<Shape>>);

impl Pointer {
    pub(super) fn region(&self, shape: Shape) -> impl IntoElement + use<> {
        let current = self.0.clone();
        gpui::canvas(
            |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
            move |_, hit, window, _| {
                if hit.is_hovered(window) {
                    current.set(shape);
                }
                let was_hovered = hit.is_hovered(window);
                window.on_mouse_event(move |_: &gpui::MouseMoveEvent, phase, window, _| {
                    if phase == gpui::DispatchPhase::Capture
                        && (was_hovered || hit.is_hovered(window))
                    {
                        window.refresh();
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn overlay(self) -> impl IntoElement {
        gpui::canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let shape = self.0.replace(Shape::Native);
                let position = window.mouse_position();
                let show = cfg!(windows)
                    && !cfg!(test)
                    && shape != Shape::Native
                    && bounds.contains(&position)
                    && window.is_window_hovered()
                    && window.is_window_active();
                window.with_global_id("canvas-tool-pointer".into(), |id, window| {
                    window.with_element_state(
                        id,
                        |previous: Option<Option<HiddenPointer>>, window| {
                            if show {
                                let guard = previous.flatten().unwrap_or_else(HiddenPointer::new);
                                paint(shape, position, window);
                                ((), Some(guard))
                            } else {
                                ((), None)
                            }
                        },
                    );
                });
            },
        )
        .absolute()
        .inset_0()
    }
}

struct HiddenPointer;
impl HiddenPointer {
    fn new() -> Self {
        #[cfg(windows)]
        winsafe::ShowCursor(false);
        Self
    }
}
impl Drop for HiddenPointer {
    fn drop(&mut self) {
        #[cfg(windows)]
        winsafe::ShowCursor(true);
    }
}

/// Rotate the same quarter-circle at all four corners. The outer stroke
/// keeps a constant width on light and dark artwork, independent of zoom.
pub(super) fn rotation_handle(
    corner: bool,
    angle: f32,
    paper: Hsla,
    ink: Hsla,
) -> impl IntoElement {
    gpui::canvas(
        |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        move |bounds, hit, window, _| {
            if hit.is_hovered(window) && window.is_window_active() {
                return;
            }
            let (sin, cos) = angle.sin_cos();
            let p = |x: f32, y: f32| {
                bounds.center() + gpui::point(px(x * cos - y * sin), px(x * sin + y * cos))
            };
            for (width, color) in [(3.8, paper), (1.8, ink)] {
                let mut path = gpui::PathBuilder::stroke(px(width));
                if corner {
                    path.move_to(p(-5., 6.));
                    path.cubic_bezier_to(p(6., -5.), p(-5., -0.1), p(-0.1, -5.));
                    path.move_to(p(-8., 2.5));
                    path.line_to(p(-5., 6.));
                    path.line_to(p(-1.5, 3.));
                    path.move_to(p(2.5, -8.));
                    path.line_to(p(6., -5.));
                    path.line_to(p(3., -1.5));
                } else {
                    path.move_to(p(-7., 0.));
                    path.line_to(p(7., 0.));
                    for side in [-1., 1.] {
                        path.move_to(p(3.5 * side, -3.5));
                        path.line_to(p(7. * side, 0.));
                        path.line_to(p(3.5 * side, 3.5));
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

fn paint(shape: Shape, center: Point<Pixels>, window: &mut Window) {
    let p = |x: f32, y: f32| center + gpui::point(px(x), px(y));
    for (width, color) in [(3.8, 0xffffff), (1.8, 0x121212)] {
        let mut path = gpui::PathBuilder::stroke(px(width));
        match shape {
            Shape::Move => {
                for (x, y) in [(0., 1.), (1., 0.), (0., -1.), (-1., 0.)] {
                    let tip = p(x * 9., y * 9.);
                    path.move_to(center);
                    path.line_to(tip);
                    path.move_to(p(x * 5. + y * 3.5, y * 5. - x * 3.5));
                    path.line_to(tip);
                    path.line_to(p(x * 5. - y * 3.5, y * 5. + x * 3.5));
                }
            }
            Shape::Rotate => {
                path.move_to(p(4., -7.));
                path.cubic_bezier_to(p(0., 8.), p(11., -3.), p(9., 8.));
                path.cubic_bezier_to(p(-5., -6.), p(-8., 8.), p(-11., -2.));
                path.move_to(p(-10., -6.));
                path.line_to(p(-5., -6.));
                path.line_to(p(-5., -1.));
            }
            Shape::Native => return,
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, gpui_kit::rgb(color));
        }
    }
}
