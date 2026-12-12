//! Draw the same element outlines as the PDF, at the current canvas zoom.
use super::*;
use kemxtri_engine::element::{ElementShape, PathOp, element_shape};
use kemxtri_merge::engine_element;

pub(super) fn overlay(
    elements: &[ElementDto],
    values: &HashMap<String, String>,
) -> impl IntoElement + use<> {
    let items: Vec<_> = elements
        .iter()
        .map(|element| (element.clone(), source_value(values, element).to_owned()))
        .collect();
    gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                for (element, value) in items {
                    let id = SharedString::from(format!("canvas-vector-{}", element.id));
                    window.with_global_id(id.into(), |id, window| {
                        window.with_element_state(id, |previous, window| {
                            let drawing = Drawing::prepare(previous, element, value, bounds);
                            for (path, color) in &drawing.paths {
                                window.paint_path(path.clone(), *color);
                            }
                            ((), drawing)
                        });
                    });
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

// GPUI retains this state only while the element is on the canvas. Moving or
// rotating a symbol reprojects the outline without encoding the QR again.
struct Drawing {
    element: ElementDto,
    value: String,
    bounds: Bounds<Pixels>,
    shape: Option<ElementShape>,
    paths: Vec<(gpui::Path, Hsla)>,
}

impl Drawing {
    fn prepare(
        previous: Option<Self>,
        element: ElementDto,
        value: String,
        bounds: Bounds<Pixels>,
    ) -> Self {
        let shape = match previous {
            Some(old) if old.value == value && old.element == element && old.bounds == bounds => {
                return old;
            }
            Some(old)
                if old.value == value
                    && old.element.kind == element.kind
                    && old.element.width_mm == element.width_mm
                    && old.element.height_mm == element.height_mm =>
            {
                old.shape
            }
            _ => element_shape(&engine_element(&element, &value)).ok(),
        };
        let mut paths = Vec::new();
        if let Some(shape) = &shape {
            let project = |x, y| {
                let (x, y) = element.local_to_world_mm(x, y);
                bounds.origin
                    + gpui::point(
                        bounds.size.width * (x / 225.) as f32,
                        bounds.size.height * (y / 20.) as f32,
                    )
            };
            if let Some(panel) = element.panel.as_ref().filter(|p| !p.hidden) {
                let [x, y, w, h] = shape.content_panel_mm.unwrap_or([
                    panel.offset_x_mm,
                    panel.offset_y_mm,
                    panel.width_mm,
                    panel.height_mm,
                ]);
                if let Some(path) = outline(&[PathOp::Rect(x, y, w, h)], project) {
                    paths.push((path, tools::swatch(panel.color)));
                }
            }
            let ink = tools::swatch(element.color);
            // A QR is one compound path, so adjacent modules are antialiased
            // together. Separate glyph fills retain their individual holes.
            for fill in &shape.fills {
                if let Some(path) = outline(fill, project) {
                    paths.push((path, ink));
                }
            }
        }
        Self {
            element,
            value,
            bounds,
            shape,
            paths,
        }
    }
}

fn outline(ops: &[PathOp], project: impl Fn(f64, f64) -> Point<Pixels>) -> Option<gpui::Path> {
    let mut path = gpui::PathBuilder::fill();
    for &op in ops {
        match op {
            PathOp::Move(x, y) => path.move_to(project(x, y)),
            PathOp::Line(x, y) => path.line_to(project(x, y)),
            PathOp::Cubic(a, b, c, d, x, y) => {
                path.cubic_bezier_to(project(x, y), project(a, b), project(c, d));
            }
            PathOp::Rect(x, y, w, h) => {
                path.move_to(project(x, y));
                path.line_to(project(x + w, y));
                path.line_to(project(x + w, y + h));
                path.line_to(project(x, y + h));
                path.close();
            }
            PathOp::Close => path.close(),
        }
    }
    path.build().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kemxtri_merge::PanelDto;

    #[test]
    fn qr_uses_one_compound_fill_and_reuses_modules_when_rotated() {
        let mut qr = ElementDto {
            id: "qr".into(),
            column: "Code".into(),
            x_mm: 26.,
            y_mm: 1.,
            width_mm: 16.,
            height_mm: 16.,
            rotation_deg: 0.,
            kind: ElementKindDto::Qr { caption: None },
            color: ColorDto {
                k: 100.,
                ..Default::default()
            },
            panel: Some(PanelDto {
                hidden: false,
                color: ColorDto::default(),
                offset_x_mm: -1.,
                offset_y_mm: -1.,
                width_mm: 18.,
                height_mm: 20.,
            }),
            group: None,
        };
        let bounds = Bounds::new(gpui::point(px(0.), px(0.)), gpui::size(px(2250.), px(200.)));
        let first = Drawing::prepare(None, qr.clone(), "VIP".into(), bounds);
        assert_eq!(first.paths.len(), 2);
        let modules = first.shape.as_ref().unwrap().fills[0].as_ptr();
        qr.rotation_deg = 45.;
        qr.panel.as_mut().unwrap().hidden = true;
        let rotated = Drawing::prepare(Some(first), qr.clone(), "VIP".into(), bounds);
        assert_eq!(rotated.paths.len(), 1);
        assert_eq!(rotated.shape.as_ref().unwrap().fills[0].as_ptr(), modules);
        let missing = Drawing::prepare(Some(rotated), qr, String::new(), bounds);
        assert!(missing.paths.is_empty());
    }
}
