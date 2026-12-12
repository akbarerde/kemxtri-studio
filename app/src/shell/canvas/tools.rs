use super::*;
use kemxtri_merge::{PanelDto, canvas_limits};

pub(super) const PRESETS: [(&str, [u8; 3]); 8] = [
    ("canvas.black", [0, 0, 0]),
    ("canvas.white", [255, 255, 255]),
    ("canvas.red", [255, 0, 0]),
    ("canvas.green", [0, 128, 0]),
    ("canvas.blue", [0, 0, 255]),
    ("canvas.yellow", [255, 255, 0]),
    ("canvas.cyan", [0, 255, 255]),
    ("canvas.magenta", [255, 0, 255]),
];

pub(super) fn swatch(color: ColorDto) -> Hsla {
    match kemxtri_merge::design::preview_rgb(color) {
        Ok([r, g, b]) => gpui_kit::Rgba { r, g, b, a: 1. }.into(),
        Err(_) => canvas_cmyk_to_hsla(color),
    }
}

pub(super) fn palette(
    id: &'static str,
    selected: Option<ColorDto>,
    enabled: bool,
    cx: &App,
    shell: &Entity<Shell>,
) -> gpui_kit::Div {
    div()
        .flex()
        .gap_0p5()
        .flex_wrap()
        .children(PRESETS.into_iter().enumerate().map(|(ix, (key, rgb))| {
            let owner = shell.clone();
            let color = canvas_rgb_to_cmyk(rgb);
            let checked = selected == Some(color);
            Button::new((id, ix))
                .ghost()
                .p_0()
                .size_6()
                .toggled(checked)
                .accessibility_label(control_label(key))
                .tooltip(control_label(key))
                .disabled(!enabled)
                .when(enabled, |b| b.cursor_pointer())
                .child(
                    div()
                        .size_5()
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(swatch(color))
                        .when(checked, |s| {
                            s.border_2().border_color(cx.theme().foreground)
                        }),
                )
                .on_click(move |_, window, cx| {
                    owner.update(cx, |s, cx| {
                        if id == "canvas-background-preset" {
                            s.set_canvas_background(true, Some(color), cx);
                        } else {
                            if !s.canvas_color_open {
                                s.canvas_color_undo_done = false;
                            }
                            s.apply_canvas_preset_color(rgb, window, cx);
                        }
                    })
                })
        }))
}

#[derive(Clone, Copy)]
enum Action {
    Align(usize, f64),
    Distribute(usize),
}

struct Unit {
    indices: Vec<usize>,
    start: [f64; 2],
    end: [f64; 2],
}

fn units(elements: &[ElementDto], selection: &[usize]) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    for &ix in selection {
        let element = &elements[ix];
        let [x, y, w, h] = element.selection_bounds_mm();
        if let Some(group) = &element.group
            && let Some(unit) = units
                .iter_mut()
                .find(|u| elements[u.indices[0]].group.as_ref() == Some(group))
        {
            unit.indices.push(ix);
            unit.start = [unit.start[0].min(x), unit.start[1].min(y)];
            unit.end = [unit.end[0].max(x + w), unit.end[1].max(y + h)];
        } else {
            units.push(Unit {
                indices: vec![ix],
                start: [x, y],
                end: [x + w, y + h],
            });
        }
    }
    units
}

fn arrange(elements: &mut [ElementDto], selection: &[usize], action: Action) {
    let mut units = units(elements, selection);
    let axis = match action {
        Action::Align(axis, _) | Action::Distribute(axis) => axis,
    };
    let size = |unit: &Unit| unit.end[axis] - unit.start[axis];
    let [min, max] = if axis == 0 {
        canvas_limits().x
    } else {
        canvas_limits().y
    };
    let mut shift = |unit: &Unit, delta: f64| {
        if delta.abs() < 1e-9 {
            return;
        }
        for &ix in &unit.indices {
            let el = &mut elements[ix];
            let value = if axis == 0 {
                &mut el.x_mm
            } else {
                &mut el.y_mm
            };
            *value = (*value + delta).clamp(min, max);
        }
    };
    match action {
        Action::Align(_, fraction) => {
            let (lo, hi) = if units.len() == 1 {
                (0., [225., 20.][axis])
            } else {
                (
                    units
                        .iter()
                        .map(|u| u.start[axis])
                        .fold(f64::INFINITY, f64::min),
                    units
                        .iter()
                        .map(|u| u.end[axis])
                        .fold(f64::NEG_INFINITY, f64::max),
                )
            };
            for unit in &units {
                shift(
                    unit,
                    lo + (hi - lo - size(unit)) * fraction - unit.start[axis],
                );
            }
        }
        Action::Distribute(_) => {
            if units.len() < 3 {
                return;
            }
            units.sort_by(|a, b| a.start[axis].total_cmp(&b.start[axis]));
            let last = units.len() - 1;
            let span = units[last].end[axis] - units[0].start[axis];
            let gap = (span - units.iter().map(size).sum::<f64>()) / last as f64;
            let mut next = units[0].end[axis] + gap;
            for unit in &units[1..last] {
                shift(unit, next - unit.start[axis]);
                next += size(unit) + gap;
            }
        }
    }
}

fn background(element: &mut ElementDto, visible: bool, color: Option<ColorDto>) {
    if element.panel.is_none() && !visible {
        return;
    }
    let [x, y, w, h] = element.selection_local_mm();
    let limits = canvas_limits();
    let inset = limits.panel_inset_mm;
    let panel = element.panel.get_or_insert(PanelDto {
        hidden: false,
        color: ColorDto::default(),
        offset_x_mm: x - inset,
        offset_y_mm: y - inset,
        width_mm: (w + 2. * inset).min(limits.panel_width[1]),
        height_mm: (h + 2. * inset).min(limits.panel_height[1]),
    });
    panel.hidden = !visible;
    if let Some(color) = color {
        panel.color = color;
    }
}

impl Shell {
    fn arrange_canvas(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if self.canvas_locked() {
            return;
        }
        let indices = self.canvas_selection_indices();
        let mut geometry: Vec<_> = self
            .canvas_elements
            .iter()
            .map(|e| measured(&self.canvas_values, e))
            .collect();
        arrange(&mut geometry, &indices, action);
        let mut next = self.canvas_elements.clone();
        for (element, bounds) in next.iter_mut().zip(geometry) {
            element.x_mm = bounds.x_mm;
            element.y_mm = bounds.y_mm;
        }
        if next == self.canvas_elements {
            return;
        }
        self.canvas_checkpoint();
        self.canvas_elements = next;
        self.refresh_canvas_preview();
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    fn set_canvas_background(
        &mut self,
        visible: bool,
        color: Option<ColorDto>,
        cx: &mut Context<Self>,
    ) {
        if self.canvas_locked() {
            return;
        }
        let mut next = self.canvas_elements.clone();
        for ix in self.canvas_selection_indices() {
            background(&mut next[ix], visible, color);
        }
        if next == self.canvas_elements {
            return;
        }
        self.canvas_checkpoint();
        self.canvas_elements = next;
        self.refresh_canvas_preview();
        cx.notify();
    }

    pub(super) fn canvas_tools(&self, cx: &App, shell: &Entity<Shell>) -> gpui_kit::Div {
        let indices = self.canvas_selection_indices();
        let can_distribute = units(&self.canvas_elements, &indices).len() >= 3;
        let enabled = !self.canvas_locked();
        let button = |key: &'static str, icon: CatalogIcon, action: Action| {
            let owner = shell.clone();
            let ready = !matches!(action, Action::Distribute(_)) || can_distribute;
            Button::new(key)
                .outline()
                .icon(icon)
                .accessibility_label(control_label(key))
                .tooltip(control_label(if ready {
                    key
                } else {
                    "canvas.distributeHint"
                }))
                .disabled(!enabled || !ready)
                .when(enabled && ready, |b| b.cursor_pointer())
                .on_click(move |_, window, cx| {
                    owner.update(cx, |s, cx| s.arrange_canvas(action, window, cx))
                })
        };
        let title = |key| {
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .child(control_label(key))
        };
        let mut selected = indices.iter().map(|&ix| &self.canvas_elements[ix]);
        let ink = selected
            .clone()
            .next()
            .map(|e| e.color)
            .filter(|&c| selected.clone().all(|e| e.color == c));
        let visible = selected
            .clone()
            .all(|e| e.panel.as_ref().is_some_and(|p| !p.hidden));
        let fill = selected
            .clone()
            .next()
            .and_then(|e| e.panel.as_ref())
            .map(|p| p.color)
            .filter(|&c| selected.all(|e| e.panel.as_ref().is_some_and(|p| p.color == c)));
        let toggle = shell.clone();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(title("canvas.align"))
                    .child(div().flex().gap_1().flex_wrap().children([
                        button(
                            "canvas.align.left",
                            CatalogIcon::AlignStartVertical,
                            Action::Align(0, 0.),
                        ),
                        button(
                            "canvas.align.centerX",
                            CatalogIcon::AlignCenterVertical,
                            Action::Align(0, 0.5),
                        ),
                        button(
                            "canvas.align.right",
                            CatalogIcon::AlignEndVertical,
                            Action::Align(0, 1.),
                        ),
                        button(
                            "canvas.align.top",
                            CatalogIcon::AlignStartHorizontal,
                            Action::Align(1, 0.),
                        ),
                        button(
                            "canvas.align.centerY",
                            CatalogIcon::AlignCenterHorizontal,
                            Action::Align(1, 0.5),
                        ),
                        button(
                            "canvas.align.bottom",
                            CatalogIcon::AlignEndHorizontal,
                            Action::Align(1, 1.),
                        ),
                    ])),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(title("canvas.distribute").flex_1())
                    .child(button(
                        "canvas.distributeX",
                        CatalogIcon::AlignHorizontalSpaceBetween,
                        Action::Distribute(0),
                    ))
                    .child(button(
                        "canvas.distributeY",
                        CatalogIcon::AlignVerticalSpaceBetween,
                        Action::Distribute(1),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(title("canvas.colors"))
                    .child(palette("canvas-ink-preset", ink, enabled, cx, shell)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        Checkbox::new("canvas-background")
                            .label(control_label("canvas.background"))
                            .checked(visible)
                            .disabled(!enabled)
                            .when(enabled, |b| b.cursor_pointer())
                            .on_change(move |checked, _, cx| {
                                toggle
                                    .update(cx, |s, cx| s.set_canvas_background(*checked, None, cx))
                            }),
                    )
                    .when(visible, |d| {
                        d.child(palette(
                            "canvas-background-preset",
                            fill,
                            enabled,
                            cx,
                            shell,
                        ))
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kemxtri_engine::{
        artwork::sample_png_rgb,
        raster::{HayroRasterizer, Rasterizer},
        wristband::{WristbandScene, render_wristband_pdf},
    };
    use kemxtri_merge::engine_element;

    fn qr(x_mm: f64, side: f64) -> ElementDto {
        ElementDto {
            id: format!("qr-{x_mm}"),
            column: "Code".into(),
            x_mm,
            y_mm: 2.,
            width_mm: side,
            height_mm: side,
            rotation_deg: 0.,
            color: canvas_rgb_to_cmyk([0; 3]),
            panel: None,
            kind: ElementKindDto::Qr { caption: None },
            group: None,
        }
    }

    #[test]
    fn align_to_wristband_then_selection_preserves_group_offsets() {
        let mut elements = [qr(10., 10.), qr(26., 8.), qr(105., 12.)];
        elements[0].group = Some("pair".into());
        elements[1].group = Some("pair".into());
        arrange(&mut elements, &[0, 1], Action::Align(0, 1.));
        assert_eq!(elements[0].x_mm, 201.);
        assert_eq!(elements[1].x_mm, 217.);
        arrange(&mut elements, &[0, 1, 2], Action::Align(0, 0.));
        assert_eq!(elements[0].x_mm, 105.);
        assert_eq!(elements[1].x_mm, 121.);
    }

    #[test]
    fn distribute_leaves_endpoints_in_place_and_equalizes_visible_gaps() {
        let mut elements = [qr(80., 10.), qr(0., 8.), qr(23., 12.)];
        arrange(&mut elements, &[0, 1, 2], Action::Distribute(0));
        assert_eq!(elements.map(|e| e.x_mm), [80., 0., 38.]);
    }

    #[test]
    fn panel_toggle_retains_fill_and_geometry() {
        let mut element = qr(12., 16.);
        background(&mut element, true, Some(canvas_rgb_to_cmyk([255, 0, 0])));
        let panel = element.panel.clone();
        assert_eq!(element.selection_bounds_mm(), [11., 1., 18., 18.]);
        background(&mut element, false, None);
        assert_eq!(element.selection_bounds_mm(), [12., 2., 16., 16.]);
        background(&mut element, true, None);
        assert_eq!(element.panel, panel);
    }

    #[test]
    fn palette_matches_rasterized_print_inks() {
        let objects = PRESETS
            .iter()
            .enumerate()
            .map(|(ix, (_, rgb))| {
                let mut element = qr(ix as f64 * 25. + 2., 16.);
                element.color = canvas_rgb_to_cmyk(*rgb);
                element
            })
            .collect::<Vec<_>>();
        let elements = objects
            .iter()
            .map(|el| engine_element(el, "1"))
            .collect::<Vec<_>>();
        let pdf = render_wristband_pdf(
            &WristbandScene {
                artwork: None,
                elements: &elements,
            },
            false,
        )
        .unwrap();
        let image = HayroRasterizer.render_png(&pdf, 0, 900).unwrap();
        for (ix, el) in objects.iter().enumerate() {
            let pixel = sample_png_rgb(&image.png, ix as u32 * 100 + 18, 18).unwrap();
            let color = gpui_kit::Rgba::from(swatch(el.color));
            let expected = [color.r, color.g, color.b].map(|v| (v * 255.).round() as u8);
            assert!(
                pixel
                    .into_iter()
                    .zip(expected)
                    .all(|(a, b)| a.abs_diff(b) <= 1),
                "swatch {ix}: {expected:?}, PDF: {pixel:?}"
            );
        }
    }
}
