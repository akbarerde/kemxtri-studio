use kemxtri_merge::{ElementDto, ElementKindDto, TextFitDto, canvas_limits};

/// Clockwise from the top left. An edge handle fixes the opposite edge's midpoint.
pub(super) const DIRECTIONS: [(f64, f64); 8] = [
    (-1., -1.),
    (0., -1.),
    (1., -1.),
    (1., 0.),
    (1., 1.),
    (0., 1.),
    (-1., 1.),
    (-1., 0.),
];

pub(super) fn handle_mm(measured: &ElementDto, handle: usize) -> (f64, f64) {
    let (sx, sy) = DIRECTIONS[handle];
    let [x, y, w, h] = measured.selection_local_mm();
    measured.local_to_world_mm(x + (1. + sx) * w / 2., y + (1. + sy) * h / 2.)
}

pub(super) fn snap_resize(
    original: &ElementDto,
    value: &str,
    handle: usize,
    (dx, dy): (f64, f64),
    targets: (&[f64], &[f64]),
    threshold: f64,
) -> (ElementDto, Option<f64>, Option<f64>) {
    let measured = original.selection_for_value(value);
    let opposite = (handle + 4) % 8;
    let (x, y) = handle_mm(&measured, opposite);
    let (sx, sy) = DIRECTIONS[handle];
    let [_, _, w, h] = measured.selection_local_mm();
    let limits = canvas_limits();
    // The print engine pads fitted text by a fixed amount at every font size.
    let padding = if matches!(
        original.kind,
        ElementKindDto::Text {
            fit: Some(TextFitDto::Content),
            ..
        }
    ) && original.panel.as_ref().is_some_and(|panel| !panel.hidden)
        && !value.is_empty()
    {
        2. * limits.panel_inset_mm
    } else {
        0.
    };
    let (vx, vy) = (sx * (w - padding).max(0.), sy * (h - padding).max(0.));
    let length_squared = vx * vx + vy * vy;
    if length_squared < f64::EPSILON {
        return (original.clone(), None, None);
    }
    // A proportional resize can only move the handle along this line in page space.
    let (sin, cos) = original.rotation_deg.to_radians().sin_cos();
    let (vx, vy) = (vx * cos + vy * sin, vy * cos - vx * sin);
    let change = (dx * vx + dy * vy) / length_squared;
    let resize = |change: f64| {
        let mut next = scaled(original, 1. + change);
        let (left, top) = handle_mm(&next.selection_for_value(value), opposite);
        next.x_mm = (original.x_mm + (x - left)).clamp(limits.x[0], limits.x[1]);
        next.y_mm = (original.y_mm + (y - top)).clamp(limits.y[0], limits.y[1]);
        next
    };
    let (start_x, start_y) = handle_mm(&measured, handle);
    let mut best = None;
    let mut distance = threshold / length_squared.sqrt();
    for (lines, start, speed) in [(targets.0, start_x, vx), (targets.1, start_y, vy)] {
        if speed.abs() < 1e-9 {
            continue;
        }
        for &line in lines {
            let candidate = (line - start) / speed;
            let diff = (candidate - change).abs();
            if diff <= distance {
                distance = diff;
                best = Some(candidate);
            }
        }
    }
    if let Some(candidate) = best {
        let snapped = resize(candidate);
        let (hx, hy) = handle_mm(&snapped.selection_for_value(value), handle);
        // Size and page limits may have stopped the handle short of a guide.
        let hit = |lines: &[f64], pos: f64, speed: f64| {
            lines
                .iter()
                .copied()
                .find(|&line| speed.abs() >= 1e-9 && (line - pos).abs() < 1e-7)
        };
        let (line_x, line_y) = (hit(targets.0, hx, vx), hit(targets.1, hy, vy));
        if line_x.is_some() || line_y.is_some() {
            return (snapped, line_x, line_y);
        }
    }
    (resize(change), None, None)
}

pub(super) fn with_qr_width(original: &ElementDto, width_mm: f64) -> ElementDto {
    scaled(original, width_mm / original.width_mm)
}

fn scaled(original: &ElementDto, mut factor: f64) -> ElementDto {
    let limits = canvas_limits();
    let mut next = original.clone();
    match &mut next.kind {
        ElementKindDto::Qr { .. } => {
            // Caption geometry and type size are already relative to symbol width.
            next.width_mm = (original.width_mm * factor).clamp(limits.qr[0], limits.qr[1]);
            next.height_mm = next.width_mm;
            factor = next.width_mm / original.width_mm;
        }
        ElementKindDto::Text { size_pt, .. } => {
            for (value, [min, max]) in [
                (original.width_mm, limits.width),
                (original.height_mm, limits.height),
                (*size_pt, limits.size_pt),
            ] {
                factor = factor.clamp(min / value, max / value);
            }
            next.width_mm = (original.width_mm * factor).clamp(limits.width[0], limits.width[1]);
            next.height_mm =
                (original.height_mm * factor).clamp(limits.height[0], limits.height[1]);
            *size_pt = (*size_pt * factor).clamp(limits.size_pt[0], limits.size_pt[1]);
        }
    }
    if let Some(panel) = &mut next.panel {
        let scale = |value: f64, [min, max]: [f64; 2]| (value * factor).clamp(min, max);
        panel.offset_x_mm = scale(panel.offset_x_mm, limits.panel_offset);
        panel.offset_y_mm = scale(panel.offset_y_mm, limits.panel_offset);
        panel.width_mm = scale(panel.width_mm, limits.panel_width);
        panel.height_mm = scale(panel.height_mm, limits.panel_height);
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use kemxtri_merge::{AlignDto, FontDto, PanelDto, QrCaptionDto};

    fn resized(original: &ElementDto, value: &str, handle: usize, dx: f64, dy: f64) -> ElementDto {
        snap_resize(original, value, handle, (dx, dy), (&[], &[]), 0.).0
    }

    fn qr() -> ElementDto {
        ElementDto {
            id: "qr".into(),
            column: "Code".into(),
            x_mm: 26.,
            y_mm: 1.,
            width_mm: 16.,
            height_mm: 16.,
            rotation_deg: 30.,
            color: Default::default(),
            panel: Some(PanelDto {
                hidden: false,
                color: Default::default(),
                offset_x_mm: -1.,
                offset_y_mm: -1.,
                width_mm: 18.,
                height_mm: 20.,
            }),
            kind: ElementKindDto::Qr {
                caption: Some(QrCaptionDto {
                    x: 0.,
                    y: 1.,
                    width: 1.,
                    height: 0.125,
                    size_pt: 5. / 16.,
                    font: FontDto::GeistMonoBold,
                    align: AlignDto::Center,
                    underline: false,
                }),
            },
            group: None,
        }
    }

    #[test]
    fn corner_snap_preserves_opposite_corner_and_reports_both_axes_only_when_reached() {
        let mut original = qr();
        original.rotation_deg = 0.;
        let (next, x, y) = snap_resize(&original, "ABC", 4, (-1.7, -1.9), (&[41.2], &[18.]), 0.3);
        assert_eq!((x, y), (Some(41.2), Some(18.)));
        let (left, top) = handle_mm(&next, 0);
        assert!((left - 25.).abs() < 1e-9 && top.abs() < 1e-9);
        assert!((next.width_mm - 14.4).abs() < 1e-9);
        assert_eq!(next.width_mm, next.height_mm);
        let (_, x, y) = snap_resize(&original, "ABC", 4, (-1.7, -1.9), (&[41.2], &[18.05]), 0.3);
        assert_eq!((x, y), (None, Some(18.05)));
    }

    #[test]
    fn rotated_edge_ignores_stationary_axis_and_unreachable_guides() {
        let mut original = qr();
        original.rotation_deg = 90.;
        let (x, y) = handle_mm(&original, 3);
        let (next, gx, gy) = snap_resize(&original, "ABC", 3, (1., -1.9), (&[x], &[y - 2.]), 0.25);
        assert_eq!((gx, gy), (None, Some(y - 2.)));
        assert!((handle_mm(&next, 3).1 - y + 2.).abs() < 1e-9);
        let (next, gx, gy) = snap_resize(&original, "ABC", 3, (0., -4.4), (&[x], &[y - 4.6]), 0.25);
        assert_eq!((gx, gy), (None, None));
        assert!((handle_mm(&next, 3).1 - y + 4.4).abs() < 1e-9);
    }

    #[test]
    fn each_handle_scales_the_whole_rotated_panel_around_its_opposite() {
        let original = qr();
        for ix in 0..8 {
            let (x, y) = handle_mm(&original, ix);
            let opposite = (ix + 4) % 8;
            let (ax, ay) = handle_mm(&original, opposite);
            let next = resized(&original, "ABC", ix, (ax - x) / 4., (ay - y) / 4.);
            let (bx, by) = handle_mm(&next, opposite);
            assert!((bx - ax).abs() < 1e-9 && (by - ay).abs() < 1e-9);
            assert!((next.width_mm - 12.).abs() < 1e-9);
            assert_eq!(next.width_mm, next.height_mm);
            assert_eq!(next.kind, original.kind);
        }
    }

    #[test]
    fn fitted_text_keeps_its_padding_and_opposite_handle_when_dragged_up() {
        let mut text = qr();
        text.rotation_deg = 90.;
        text.kind = ElementKindDto::Text {
            font: FontDto::Geist,
            align: AlignDto::Right,
            size_pt: 8.,
            fit: Some(TextFitDto::Content),
            underline: false,
        };
        let value = "Guest";
        let before = text.selection_for_value(value);
        let (x, y) = handle_mm(&before, 3);
        let fixed = handle_mm(&before, 7);
        let next = resized(&text, value, 3, 0., -2.);
        let after = next.selection_for_value(value);
        let (nx, ny) = handle_mm(&after, 3);
        let anchor = handle_mm(&after, 7);
        assert!((nx - x).abs() < 1e-6 && (ny - y + 2.).abs() < 1e-6);
        assert!((anchor.0 - fixed.0).abs() < 1e-6 && (anchor.1 - fixed.1).abs() < 1e-6);
        assert!((next.panel.unwrap().offset_x_mm + next.width_mm / 16.).abs() < 1e-9);
    }

    #[test]
    fn resize_respects_symbol_and_type_limits() {
        let mut element = qr();
        assert_eq!(with_qr_width(&element, 100.).height_mm, 20.);
        assert_eq!(resized(&element, "ABC", 3, -100., 0.).width_mm, 8.);
        element.kind = ElementKindDto::Text {
            font: FontDto::Geist,
            align: AlignDto::Center,
            size_pt: 6.,
            fit: None,
            underline: false,
        };
        let next = resized(&element, "ABC", 3, -100., 0.);
        assert_eq!(next.height_mm, 8.);
        assert!(matches!(
            next.kind,
            ElementKindDto::Text { size_pt: 3., .. }
        ));
    }
}
