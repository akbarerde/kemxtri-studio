//! Hands a layout element and its row value to the print engine.

use kemxtri_engine::element::{
    Element, ElementContent, PanelRect, QrCaption, TextAlign, TextFit, element_shape,
};
use kemxtri_engine::text::FontFace;

use crate::application::dto::{
    AlignDto, ColorDto, ElementDto, ElementKindDto, FontDto, PanelDto, TextFitDto,
};
use crate::domain::PANEL_INSET_MM;

impl ElementDto {
    /// A measurement-only copy for the displayed row. Its panel holds the
    /// selection rectangle even when only the ink is visible. Keep the original
    /// for editing, rendering and saving so its alignment and pivot stay intact.
    pub fn selection_for_value(&self, value: &str) -> Self {
        let mut measured = self.clone();
        if !matches!(
            self.kind,
            ElementKindDto::Text {
                fit: Some(TextFitDto::Content),
                ..
            }
        ) {
            return measured;
        }
        let element = engine_element(self, value);
        let Some([x, y, w, h]) = element_shape(&element)
            .ok()
            .and_then(|s| s.content_panel_mm)
        else {
            return measured;
        };
        let inset = if element.panel.is_some() {
            0.0
        } else {
            PANEL_INSET_MM
        };
        let width_mm = w - 2.0 * inset;
        let height_mm = h - 2.0 * inset;
        if width_mm > 0.0 && height_mm > 0.0 {
            measured.panel = Some(PanelDto {
                hidden: false,
                color: self
                    .panel
                    .as_ref()
                    .map_or_else(ColorDto::default, |p| p.color),
                offset_x_mm: x + inset,
                offset_y_mm: y + inset,
                width_mm,
                height_mm,
            });
        }
        measured
    }
}

fn cmyk(c: ColorDto) -> [f32; 4] {
    [c.c, c.m, c.y, c.k].map(|v| (v / 100.0) as f32)
}

fn font_face(font: FontDto) -> FontFace {
    match font {
        FontDto::Geist => FontFace::Geist,
        FontDto::GeistBold => FontFace::GeistBold,
        FontDto::GeistItalic => FontFace::GeistItalic,
        FontDto::GeistBoldItalic => FontFace::GeistBoldItalic,
        FontDto::GeistMono => FontFace::GeistMono,
        FontDto::GeistMonoBold => FontFace::GeistMonoBold,
        FontDto::GeistMonoItalic => FontFace::GeistMonoItalic,
        FontDto::GeistMonoBoldItalic => FontFace::GeistMonoBoldItalic,
    }
}

fn text_align(align: AlignDto) -> TextAlign {
    match align {
        AlignDto::Left => TextAlign::Left,
        AlignDto::Center => TextAlign::Center,
        AlignDto::Right => TextAlign::Right,
    }
}

/// The engine element for `element` showing `value`. Colors become 0–1.
pub fn engine_element<'a>(element: &ElementDto, value: &'a str) -> Element<'a> {
    let content = match &element.kind {
        ElementKindDto::Text {
            font,
            size_pt,
            align,
            fit,
            underline,
        } => ElementContent::Text {
            value,
            font: font_face(*font),
            size_pt: *size_pt,
            align: text_align(*align),
            fit: match fit {
                None => TextFit::Advance,
                Some(TextFitDto::Content) => TextFit::Content {
                    inset_mm: PANEL_INSET_MM,
                },
                Some(TextFitDto::Panel) => TextFit::Panel,
            },
            underline: *underline,
        },
        ElementKindDto::Qr { caption } => ElementContent::Qr {
            value,
            caption: caption.map(|c| QrCaption {
                x_mm: c.x * element.width_mm,
                y_mm: c.y * element.width_mm,
                width_mm: c.width * element.width_mm,
                height_mm: c.height * element.width_mm,
                size_pt: c.size_pt * element.width_mm,
                font: font_face(c.font),
                align: text_align(c.align),
                underline: c.underline,
            }),
        },
    };
    Element {
        content,
        x_mm: element.x_mm,
        y_mm: element.y_mm,
        width_mm: element.width_mm,
        height_mm: element.height_mm,
        rotation_deg: element.rotation_deg,
        cmyk: cmyk(element.color),
        panel: element
            .panel
            .as_ref()
            .filter(|p| !p.hidden)
            .map(|p| PanelRect {
                cmyk: cmyk(p.color),
                offset_x_mm: p.offset_x_mm,
                offset_y_mm: p.offset_y_mm,
                width_mm: p.width_mm,
                height_mm: p.height_mm,
            }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shorter_right_aligned_text_keeps_the_original_rotation_pivot() {
        let mut text = ElementDto::from(crate::domain::text_panel(
            "Name",
            "t".into(),
            [30., 6.],
            60.,
            90.,
        ));
        if let ElementKindDto::Text { align, .. } = &mut text.kind {
            *align = AlignDto::Right;
        }
        let measured = text.selection_for_value("VIP");
        let [x, y, w, h] = element_shape(&engine_element(&text, "VIP"))
            .unwrap()
            .content_panel_mm
            .unwrap();
        assert!(x > 0. && w < text.width_mm);
        assert_eq!(measured.selection_local_mm(), [x, y, w, h]);
        assert_eq!(measured.local_to_world_mm(15., 3.), (60., 10.));
        for (actual, expected) in
            measured
                .selection_bounds_mm()
                .into_iter()
                .zip([60. + y - 3., 10. + 15. - x - w, h, w])
        {
            assert!((actual - expected).abs() < 1e-9);
        }
    }

    #[test]
    fn hidden_and_absent_backgrounds_select_just_the_printed_text() {
        let mut text = ElementDto::from(crate::domain::text_panel(
            "Name",
            "t".into(),
            [1., 1.],
            60.,
            0.,
        ));
        let [x, y, w, h] = text.selection_for_value("Festival").selection_local_mm();
        assert!(w > text.width_mm + 2. * PANEL_INSET_MM);
        text.panel.as_mut().unwrap().hidden = true;
        let ink = text.selection_for_value("Festival").selection_local_mm();
        assert_eq!(ink, [x + 1., y + 1., w - 2., h - 2.]);
        text.panel = None;
        assert_eq!(
            text.selection_for_value("Festival").selection_local_mm(),
            ink
        );
        assert_eq!(text.selection_for_value(""), text);
        let qr = ElementDto::from(crate::domain::qr_panel(
            crate::domain::SecurityCut::Left,
            "Code",
            1.3,
            "qr".into(),
        ));
        assert_eq!(qr.selection_for_value("Code"), qr);
    }
}
