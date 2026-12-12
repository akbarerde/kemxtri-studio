//! A4 artwork uses the same vector text engine as Studio. All dimensions are millimetres.
use super::{CITY, Document, EMAIL, PHONE, STREET};
use kemxtri_engine::{
    EngineError,
    element::{
        Element, ElementContent, PanelRect,
        TextAlign::{self, Left, Right},
        TextFit,
    },
    pdf::{Canvas, DocumentWriter, SlotTransform},
    text::FontFace::{self, Geist, GeistBold, GeistMono},
    wristband::WristbandScene,
};

type Ink = [f32; 4];
const POOL: Ink = [0.67, 0.07, 0., 0.62];
const BERRY: Ink = [0.096, 0.187, 0., 0.224];
const YOUTH: Ink = [0., 0.081, 0.09, 0.082];
const TEXT: Ink = [0., 0., 0., 0.92];
const MUTED: Ink = [0., 0., 0., 0.62];
const LINE: Ink = [0., 0., 0., 0.18];
const PAPER: Ink = [0.; 4];

fn cell(
    value: &str,
    [x, y, width, height]: [f64; 4],
    font: FontFace,
    size_pt: f64,
    align: TextAlign,
    cmyk: Ink,
) -> Element<'_> {
    Element {
        content: ElementContent::Text {
            // Blank metadata and background panels need a valid, inkless glyph.
            value: if value.is_empty() { " " } else { value },
            font,
            size_pt,
            align,
            fit: TextFit::Panel,
            underline: false,
        },
        x_mm: x,
        y_mm: y,
        width_mm: width,
        height_mm: height,
        rotation_deg: 0.,
        cmyk,
        panel: None,
    }
}

fn block(x: f64, y: f64, width: f64, height: f64, ink: Ink) -> Element<'static> {
    let mut shape = cell("", [x, y, width, height], Geist, 9., Left, ink);
    shape.panel = Some(PanelRect {
        cmyk: ink,
        offset_x_mm: 0.,
        offset_y_mm: 0.,
        width_mm: width,
        height_mm: height,
    });
    shape
}

// Each draw uses one local strip up to 20 mm high. Keep the two lines of an item together.
fn strip(page: &mut Canvas<'_>, top: f64, elements: &[Element<'_>]) -> Result<(), EngineError> {
    page.draw_wristband(
        &WristbandScene {
            artwork: None,
            elements,
        },
        SlotTransform {
            x_mm: 0.,
            y_mm: top,
            rotate_180: false,
        },
    )
}

// The app and the printable documents share a single SVG wordmark. usvg
// expands the source paths and rectangles, including the counter in the R.
fn wordmark() -> Result<Vec<Vec<kemxtri_engine::element::PathOp>>, EngineError> {
    use kemxtri_engine::element::PathOp;
    use usvg::tiny_skia_path::{PathSegment, Point};

    fn outlines(group: &usvg::Group, scale: f64, paths: &mut Vec<Vec<PathOp>>) {
        for node in group.children() {
            match node {
                usvg::Node::Group(g) => outlines(g, scale, paths),
                usvg::Node::Path(path) => {
                    let position = |mut p: Point| {
                        path.abs_transform().map_point(&mut p);
                        (18. + f64::from(p.x) * scale, 21. + f64::from(p.y) * scale)
                    };
                    let mut ops = Vec::new();
                    let mut last = (0., 0.);
                    for segment in path.data().segments() {
                        let op = match segment {
                            PathSegment::MoveTo(p) => {
                                last = position(p);
                                PathOp::Move(last.0, last.1)
                            }
                            PathSegment::LineTo(p) => {
                                last = position(p);
                                PathOp::Line(last.0, last.1)
                            }
                            PathSegment::CubicTo(a, b, p) => {
                                let (x1, y1) = position(a);
                                let (x2, y2) = position(b);
                                last = position(p);
                                PathOp::Cubic(x1, y1, x2, y2, last.0, last.1)
                            }
                            PathSegment::QuadTo(a, p) => {
                                let (ax, ay) = position(a);
                                let (x, y) = position(p);
                                let (ox, oy) = last;
                                last = (x, y);
                                PathOp::Cubic(
                                    (ox + 2. * ax) / 3.,
                                    (oy + 2. * ay) / 3.,
                                    (x + 2. * ax) / 3.,
                                    (y + 2. * ay) / 3.,
                                    x,
                                    y,
                                )
                            }
                            PathSegment::Close => PathOp::Close,
                        };
                        ops.push(op);
                    }
                    paths.push(ops);
                }
                _ => {}
            }
        }
    }

    let tree = usvg::Tree::from_data(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/brand/logo.svg"
        )),
        &usvg::Options::default(),
    )
    .map_err(|e| EngineError::UnreadableImage(e.to_string()))?;
    let mut paths = Vec::new();
    outlines(
        tree.root(),
        8. / f64::from(tree.size().height()),
        &mut paths,
    );
    Ok(paths)
}

impl Document {
    pub(super) fn pdf(&self) -> Result<Vec<u8>, EngineError> {
        let mut doc = DocumentWriter::new();
        let logo = wordmark()?;
        let caption = self.merchant_caption();
        // Reserve space above the address for the final page's summary rows.
        let capacity = if self.totals.len() > 4 { 7 } else { 8 };
        let pages = self.items.len().div_ceil(capacity).max(1);
        for index in 0..pages {
            let start = index * capacity;
            let items = &self.items[start..(start + capacity).min(self.items.len())];
            doc.add_page(210., 297., |page| {
                page.fill_paths_mm(&logo, POOL);
                strip(
                    page,
                    14.,
                    &[
                        block(18., 0., 115., 1.4, POOL),
                        block(133., 0., 38., 1.4, BERRY),
                        block(171., 0., 21., 1.4, YOUTH),
                        cell(
                            &self.kind.title(),
                            [112., 6., 80., 10.],
                            GeistBold,
                            25.,
                            Right,
                            TEXT,
                        ),
                    ],
                )?;
                strip(
                    page,
                    31.,
                    &[
                        cell(&caption, [18., 0., 94., 5.], Geist, 10., Left, MUTED),
                        cell(
                            &self.reference,
                            [118., 0., 74., 5.],
                            GeistMono,
                            11.,
                            Right,
                            POOL,
                        ),
                        block(18., 11., 174., 0.25, LINE),
                    ],
                )?;
                strip(
                    page,
                    49.,
                    &[
                        cell("CUSTOMER", [18., 0., 84., 4.], GeistBold, 8., Left, MUTED),
                        cell(
                            &self.customer,
                            [18., 6., 84., 6.],
                            GeistBold,
                            13.,
                            Left,
                            TEXT,
                        ),
                        cell(&self.email, [18., 14., 84., 5.], Geist, 9.5, Left, MUTED),
                        cell("Status", [112., 0., 25., 4.], Geist, 9., Left, MUTED),
                        cell(
                            &self.status,
                            [137., 0., 55., 4.],
                            GeistBold,
                            10.,
                            Right,
                            POOL,
                        ),
                        cell("Date", [112., 7., 25., 5.], Geist, 9., Left, MUTED),
                        cell(&self.created, [137., 7., 55., 5.], Geist, 10., Right, TEXT),
                    ],
                )?;
                if let Some((title, value)) = &self.source {
                    strip(
                        page,
                        63.,
                        &[
                            cell(title, [112., 0., 25., 5.], Geist, 9., Left, MUTED),
                            cell(value, [137., 0., 55., 5.], Geist, 10., Right, TEXT),
                        ],
                    )?;
                }
                let mut top = 78.;
                if !items.is_empty() {
                    strip(
                        page,
                        top,
                        &[
                            block(18., 0., 174., 10., [0., 0.01, 0.03, 0.045]),
                            cell(
                                "DESCRIPTION",
                                [22., 2., 74., 6.],
                                GeistBold,
                                8.,
                                Left,
                                MUTED,
                            ),
                            cell(
                                "QUANTITY / RATE",
                                [101., 2., 44., 6.],
                                GeistBold,
                                8.,
                                Right,
                                MUTED,
                            ),
                            cell("AMOUNT", [148., 2., 40., 6.], GeistBold, 8., Right, MUTED),
                        ],
                    )?;
                    top += 10.;
                }
                for [product, variant, quantity, amount] in items {
                    strip(
                        page,
                        top,
                        &[
                            cell(
                                product,
                                [22., if variant.is_empty() { 4. } else { 1.5 }, 76., 6.],
                                GeistBold,
                                10.5,
                                Left,
                                TEXT,
                            ),
                            cell(variant, [22., 7.5, 76., 5.], Geist, 9., Left, MUTED),
                            cell(quantity, [99., 4., 46., 6.], GeistMono, 9.5, Right, TEXT),
                            cell(amount, [147., 4., 41., 6.], GeistMono, 10.5, Right, TEXT),
                            block(18., 13.7, 174., 0.22, LINE),
                        ],
                    )?;
                    top += 14.;
                }
                if index + 1 == pages {
                    top += 5.;
                    for (k, v) in &self.totals {
                        strip(
                            page,
                            top,
                            &[
                                cell(k, [101., 0., 43., 6.], Geist, 10., Left, MUTED),
                                cell(v, [145., 0., 43., 6.], GeistMono, 10., Right, TEXT),
                            ],
                        )?;
                        top += 8.;
                    }
                    strip(
                        page,
                        top + 3.,
                        &[
                            block(18., 0., 174., 16., POOL),
                            cell(
                                &self.amount_label,
                                [23., 3., 82., 10.],
                                GeistBold,
                                12.,
                                Left,
                                PAPER,
                            ),
                            cell(
                                &self.amount,
                                [108., 3., 79., 10.],
                                GeistBold,
                                18.,
                                Right,
                                PAPER,
                            ),
                        ],
                    )?;
                }
                strip(
                    page,
                    263.,
                    &[
                        block(18., 0., 174., 0.25, LINE),
                        cell(STREET, [18., 3., 105., 5.], Geist, 9., Left, TEXT),
                        cell(CITY, [18., 8., 105., 5.], Geist, 9., Left, TEXT),
                        cell(EMAIL, [125., 3., 67., 5.], Geist, 9., Right, TEXT),
                        cell(PHONE, [125., 8., 67., 5.], Geist, 9., Right, TEXT),
                    ],
                )?;
                strip(
                    page,
                    275.,
                    &[
                        cell(
                            "Demo document   /   kemxtri.com",
                            [18., 4., 115., 5.],
                            Geist,
                            9.,
                            Left,
                            MUTED,
                        ),
                        cell(
                            &format!("{} / {}", index + 1, pages),
                            [143., 4., 49., 5.],
                            GeistMono,
                            9.,
                            Right,
                            MUTED,
                        ),
                    ],
                )?;
                Ok(())
            })?;
        }
        Ok(doc.finish())
    }
}
