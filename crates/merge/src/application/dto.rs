//! Data shapes that cross the IPC boundary and are stored as JSON.

use crate::domain::{Align, Color, Element, Font, Kind, Panel, QrCaption, SecurityCut, TextFit};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FontDto {
    Geist,
    GeistBold,
    GeistItalic,
    GeistBoldItalic,
    GeistMono,
    GeistMonoBold,
    GeistMonoItalic,
    GeistMonoBoldItalic,
}

impl FontDto {
    /// Whether the face is the monospace family.
    pub fn is_mono(self) -> bool {
        matches!(
            self,
            Self::GeistMono
                | Self::GeistMonoBold
                | Self::GeistMonoItalic
                | Self::GeistMonoBoldItalic
        )
    }

    pub fn is_bold(self) -> bool {
        matches!(
            self,
            Self::GeistBold
                | Self::GeistBoldItalic
                | Self::GeistMonoBold
                | Self::GeistMonoBoldItalic
        )
    }

    pub fn is_italic(self) -> bool {
        matches!(
            self,
            Self::GeistItalic
                | Self::GeistBoldItalic
                | Self::GeistMonoItalic
                | Self::GeistMonoBoldItalic
        )
    }

    /// The face for a family and style combination.
    pub fn styled(mono: bool, bold: bool, italic: bool) -> Self {
        match (mono, bold, italic) {
            (false, false, false) => Self::Geist,
            (false, true, false) => Self::GeistBold,
            (false, false, true) => Self::GeistItalic,
            (false, true, true) => Self::GeistBoldItalic,
            (true, false, false) => Self::GeistMono,
            (true, true, false) => Self::GeistMonoBold,
            (true, false, true) => Self::GeistMonoItalic,
            (true, true, true) => Self::GeistMonoBoldItalic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AlignDto {
    Left,
    Center,
    Right,
}

impl From<FontDto> for Font {
    fn from(font: FontDto) -> Self {
        Self::styled(font.is_mono(), font.is_bold(), font.is_italic())
    }
}

impl From<Font> for FontDto {
    fn from(font: Font) -> Self {
        Self::styled(font.is_mono(), font.is_bold(), font.is_italic())
    }
}

impl From<AlignDto> for Align {
    fn from(align: AlignDto) -> Self {
        match align {
            AlignDto::Left => Self::Left,
            AlignDto::Center => Self::Center,
            AlignDto::Right => Self::Right,
        }
    }
}

impl From<Align> for AlignDto {
    fn from(align: Align) -> Self {
        match align {
            Align::Left => Self::Left,
            Align::Center => Self::Center,
            Align::Right => Self::Right,
        }
    }
}

/// What an element shows. QR codes are square.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ElementKindDto {
    #[serde(rename_all = "camelCase")]
    Text {
        font: FontDto,
        size_pt: f64,
        align: AlignDto,
        #[serde(default)]
        fit: Option<TextFitDto>,
        #[serde(default)]
        underline: bool,
    },
    Qr {
        #[serde(default)]
        caption: Option<QrCaptionDto>,
    },
}

/// How text and its background are fitted. Older layouts omit this mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextFitDto {
    Content,
    Panel,
}

/// Caption positions, dimensions and point size per millimetre of QR symbol width.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrCaptionDto {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub size_pt: f64,
    pub font: FontDto,
    pub align: AlignDto,
    #[serde(default)]
    pub underline: bool,
}

/// CMYK percentages, 0 to 100.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorDto {
    pub c: f64,
    pub m: f64,
    pub y: f64,
    pub k: f64,
}

/// A background behind an element, relative to its box's top-left in
/// the element's own (rotated) frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelDto {
    /// Hidden panels keep their dimensions for when they are shown again.
    #[serde(default)]
    pub hidden: bool,
    /// Layouts saved before backgrounds could be colored use CMYK white.
    #[serde(default)]
    pub color: ColorDto,
    pub offset_x_mm: f64,
    pub offset_y_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
}

/// One canvas element. `x_mm`, `y_mm` is the unrotated box's top-left on
/// the wristband (mm, y down); `rotation_deg` is counter-clockwise about
/// the box centre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementDto {
    pub id: String,
    /// The data column, matched by name ignoring case.
    pub column: String,
    pub x_mm: f64,
    pub y_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
    pub rotation_deg: f64,
    pub color: ColorDto,
    pub panel: Option<PanelDto>,
    pub kind: ElementKindDto,
    /// Elements sharing this id move as one in the editor; absent in
    /// layouts saved before groups.
    #[serde(default)]
    pub group: Option<String>,
}

impl ElementDto {
    /// Selection rectangle [left, top, width, height] in unrotated element-local mm.
    /// A caption scales with its QR symbol, whereas the panel stores absolute mm.
    pub fn selection_local_mm(&self) -> [f64; 4] {
        if let ElementKindDto::Text {
            fit: Some(TextFitDto::Content),
            ..
        } = self.kind
            && let Some(panel) = self.panel.as_ref().filter(|p| !p.hidden)
        {
            // Content-fit text can be smaller than its stored alignment box.
            return [
                panel.offset_x_mm,
                panel.offset_y_mm,
                panel.width_mm,
                panel.height_mm,
            ];
        }
        let (mut left, mut top) = (0.0_f64, 0.0_f64);
        let (mut right, mut bottom) = (self.width_mm, self.height_mm);
        let mut include = |x: f64, y: f64, w: f64, h: f64| {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x + w);
            bottom = bottom.max(y + h);
        };
        if let ElementKindDto::Qr { caption: Some(c) } = &self.kind {
            let side = self.width_mm;
            include(c.x * side, c.y * side, c.width * side, c.height * side);
        }
        if let Some(p) = self.panel.as_ref().filter(|p| !p.hidden) {
            include(p.offset_x_mm, p.offset_y_mm, p.width_mm, p.height_mm);
        }
        [left, top, right - left, bottom - top]
    }

    /// Convert an element-local point to wristband mm using the print engine's
    /// counter-clockwise rotation about the original box centre (y down).
    pub fn local_to_world_mm(&self, x: f64, y: f64) -> (f64, f64) {
        let (px, py) = (self.width_mm / 2.0, self.height_mm / 2.0);
        let (dx, dy) = (x - px, y - py);
        let (sin, cos) = self.rotation_deg.to_radians().sin_cos();
        (
            self.x_mm + px + dx * cos + dy * sin,
            self.y_mm + py - dx * sin + dy * cos,
        )
    }

    /// Axis-aligned selection [left, top, width, height] in wristband mm.
    pub fn selection_bounds_mm(&self) -> [f64; 4] {
        let [x, y, w, h] = self.selection_local_mm();
        let (cx, cy) = self.local_to_world_mm(x + w / 2.0, y + h / 2.0);
        let (sin, cos) = self.rotation_deg.to_radians().sin_cos();
        let width = w * cos.abs() + h * sin.abs();
        let height = w * sin.abs() + h * cos.abs();
        [cx - width / 2.0, cy - height / 2.0, width, height]
    }
}

/// One editor guideline across the wristband: a vertical line at
/// `position_mm` (x, 0 to 225) or a horizontal line (y, 0 to 20).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideDto {
    pub vertical: bool,
    pub position_mm: f64,
}

/// A wristband's canvas layout.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutDto {
    pub wristband_id: String,
    /// Drawn in this order, after the artwork.
    pub elements: Vec<ElementDto>,
    /// `None` until the layout is first saved.
    pub saved_at_ms: Option<f64>,
    /// Editor guidelines; layouts saved before guides existed have none.
    #[serde(default)]
    pub guides: Vec<GuideDto>,
}

/// The wristband's security cut, for the presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CutDto {
    Left,
    Right,
}

impl From<CutDto> for SecurityCut {
    fn from(cut: CutDto) -> Self {
        match cut {
            CutDto::Left => SecurityCut::Left,
            CutDto::Right => SecurityCut::Right,
        }
    }
}

impl From<ColorDto> for Color {
    fn from(c: ColorDto) -> Self {
        Self {
            c: c.c,
            m: c.m,
            y: c.y,
            k: c.k,
        }
    }
}

impl From<Color> for ColorDto {
    fn from(c: Color) -> Self {
        Self {
            c: c.c,
            m: c.m,
            y: c.y,
            k: c.k,
        }
    }
}

impl From<&ElementDto> for Element {
    fn from(e: &ElementDto) -> Self {
        Element {
            id: e.id.clone(),
            column: e.column.clone(),
            x: e.x_mm,
            y: e.y_mm,
            width: e.width_mm,
            height: e.height_mm,
            rotation: e.rotation_deg,
            color: e.color.into(),
            panel: e.panel.as_ref().map(|p| Panel {
                hidden: p.hidden,
                color: p.color.into(),
                offset_x: p.offset_x_mm,
                offset_y: p.offset_y_mm,
                width: p.width_mm,
                height: p.height_mm,
            }),
            kind: match &e.kind {
                ElementKindDto::Text {
                    font,
                    size_pt,
                    align,
                    fit,
                    underline,
                } => Kind::Text {
                    font: (*font).into(),
                    size_pt: *size_pt,
                    align: (*align).into(),
                    fit: fit.map(|mode| match mode {
                        TextFitDto::Content => TextFit::Content,
                        TextFitDto::Panel => TextFit::Panel,
                    }),
                    underline: *underline,
                },
                ElementKindDto::Qr { caption } => Kind::Qr {
                    caption: caption.map(|c| QrCaption {
                        x: c.x,
                        y: c.y,
                        width: c.width,
                        height: c.height,
                        size_pt: c.size_pt,
                        font: c.font.into(),
                        align: c.align.into(),
                        underline: c.underline,
                    }),
                },
            },
            group: e.group.clone(),
        }
    }
}

impl From<Element> for ElementDto {
    fn from(e: Element) -> Self {
        ElementDto {
            id: e.id,
            column: e.column,
            x_mm: e.x,
            y_mm: e.y,
            width_mm: e.width,
            height_mm: e.height,
            rotation_deg: e.rotation,
            color: e.color.into(),
            panel: e.panel.map(|p| PanelDto {
                hidden: p.hidden,
                color: p.color.into(),
                offset_x_mm: p.offset_x,
                offset_y_mm: p.offset_y,
                width_mm: p.width,
                height_mm: p.height,
            }),
            kind: match e.kind {
                Kind::Text {
                    font,
                    size_pt,
                    align,
                    fit,
                    underline,
                } => ElementKindDto::Text {
                    font: font.into(),
                    size_pt,
                    align: align.into(),
                    fit: fit.map(|mode| match mode {
                        TextFit::Content => TextFitDto::Content,
                        TextFit::Panel => TextFitDto::Panel,
                    }),
                    underline,
                },
                Kind::Qr { caption } => ElementKindDto::Qr {
                    caption: caption.map(|c| QrCaptionDto {
                        x: c.x,
                        y: c.y,
                        width: c.width,
                        height: c.height,
                        size_pt: c.size_pt,
                        font: c.font.into(),
                        align: c.align.into(),
                        underline: c.underline,
                    }),
                },
            },
            group: e.group,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_selection_includes_the_panel_and_rotates_around_the_symbol() {
        let mut qr = ElementDto::from(crate::domain::qr_panel(
            SecurityCut::Left,
            "Code",
            1.3,
            "qr".into(),
        ));
        assert_eq!(qr.selection_local_mm(), [-1.0, -1.0, 18.0, 20.0]);
        assert_eq!(qr.selection_bounds_mm(), [25.0, 0.0, 18.0, 20.0]);
        qr.rotation_deg = 90.0;
        for (actual, expected) in qr
            .selection_bounds_mm()
            .into_iter()
            .zip([25.0, 0.0, 20.0, 18.0])
        {
            assert!((actual - expected).abs() < 1e-9);
        }
    }

    #[test]
    fn qr_caption_remains_selectable_without_a_visible_panel() {
        let mut qr = ElementDto::from(crate::domain::qr_panel(
            SecurityCut::Left,
            "Code",
            1.3,
            "qr".into(),
        ));
        qr.panel.as_mut().unwrap().hidden = true;
        let [x, y, w, h] = qr.selection_local_mm();
        assert_eq!([x, y], [0.0, 0.0]);
        assert!((w - 16.0279).abs() < 1e-9);
        assert!((h - 18.3443).abs() < 1e-9);
        qr.panel = None;
        qr.width_mm /= 2.0;
        qr.height_mm /= 2.0;
        assert_eq!(qr.selection_local_mm(), [x, y, w / 2.0, h / 2.0]);
        qr.kind = ElementKindDto::Qr { caption: None };
        assert_eq!(qr.selection_local_mm(), [0.0, 0.0, 8.0, 8.0]);
    }

    const FACES: [FontDto; 8] = [
        FontDto::Geist,
        FontDto::GeistBold,
        FontDto::GeistItalic,
        FontDto::GeistBoldItalic,
        FontDto::GeistMono,
        FontDto::GeistMonoBold,
        FontDto::GeistMonoItalic,
        FontDto::GeistMonoBoldItalic,
    ];

    #[test]
    fn every_face_round_trips_through_the_domain() {
        for face in FACES {
            let domain: Font = face.into();
            assert_eq!(FontDto::from(domain), face);
            assert_eq!(domain.is_mono(), face.is_mono());
            assert_eq!(domain.is_bold(), face.is_bold());
            assert_eq!(domain.is_italic(), face.is_italic());
            assert_eq!(
                Font::styled(face.is_mono(), face.is_bold(), face.is_italic()),
                domain
            );
            assert_eq!(
                FontDto::styled(face.is_mono(), face.is_bold(), face.is_italic()),
                face
            );
        }
    }

    #[test]
    fn legacy_layout_json_reads_as_the_same_face_without_underline() {
        // A layout saved before the new faces and underline existed.
        let json = r#"{"id":"e1","column":"Code","xMm":1.0,"yMm":1.0,"widthMm":20.0,"heightMm":5.0,"rotationDeg":0.0,"color":{"c":0.0,"m":0.0,"y":0.0,"k":100.0},"panel":null,"kind":{"kind":"text","font":"geistBold","sizePt":6.0,"align":"center"}}"#;
        let dto: ElementDto = serde_json::from_str(json).unwrap();
        let ElementKindDto::Text {
            font, underline, ..
        } = dto.kind
        else {
            panic!("expected text");
        };
        assert_eq!(font, FontDto::GeistBold);
        assert!(!underline);
        let mono = json.replace("geistBold", "geistMonoBold");
        let dto: ElementDto = serde_json::from_str(&mono).unwrap();
        let ElementKindDto::Text { font, .. } = dto.kind else {
            panic!("expected text");
        };
        assert_eq!(font, FontDto::GeistMonoBold);
    }

    #[test]
    fn underline_survives_the_domain_round_trip() {
        let dto = ElementDto {
            id: "e1".into(),
            column: "Code".into(),
            x_mm: 1.0,
            y_mm: 1.0,
            width_mm: 20.0,
            height_mm: 5.0,
            rotation_deg: 0.0,
            color: ColorDto::default(),
            panel: None,
            kind: ElementKindDto::Text {
                font: FontDto::GeistItalic,
                size_pt: 6.0,
                align: AlignDto::Left,
                fit: None,
                underline: true,
            },
            group: None,
        };
        let back = ElementDto::from(Element::from(&dto));
        assert_eq!(back, dto);
    }
}
