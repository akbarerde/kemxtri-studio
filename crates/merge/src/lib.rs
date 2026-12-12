//! Merge module: a wristband's canvas layout, the text and QR elements
//! printed on its artwork, each bound to a data column, and the standard
//! presets measured from the reference samples.
//!
//! `domain` is pure; [`Layouts`] (the application facade), its DTOs and
//! errors are the public surface, plus [`engine_element`], the adapter that
//! hands an element and its value to the print engine. The composition root
//! registers [`migrations`] under [`MODULE`].

mod application;
pub mod design;
mod domain;
mod infrastructure;

pub use application::dto::{
    AlignDto, ColorDto, CutDto, ElementDto, ElementKindDto, FontDto, GuideDto, LayoutDto, PanelDto,
    QrCaptionDto, TextFitDto,
};
pub use application::{error::LayoutsError, facade::Layouts};
pub use infrastructure::engine::engine_element;

/// Wristbands per sheet.
pub const SLOTS_PER_SHEET: u32 = domain::SLOTS_PER_SHEET;

/// A slot's top-left on the sheet (mm, y down) and whether its wristband is
/// turned 180°.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotDto {
    pub x_mm: f64,
    pub y_mm: f64,
    pub rotate_180: bool,
}

/// The slot of the record at `position` (0 to 29) on its sheet, for the
/// wristband's security cut.
pub fn slot(position: u32, cut: CutDto) -> SlotDto {
    let s: domain::Slot = domain::slot(position, cut.into());
    SlotDto {
        x_mm: s.x,
        y_mm: s.y,
        rotate_180: s.rotate_180,
    }
}

/// Sheets needed for `rows` records.
pub fn sheet_count(rows: u32) -> u32 {
    domain::sheet_count(rows)
}

use kemxtri_kernel::portable::PortableTable;

/// Module name, also the prefix of every table this module owns.
pub const MODULE: &str = "merge";

/// A QR module smaller than this (mm) is a preflight problem.
pub const MIN_QR_MODULE_MM: f64 = domain::MIN_QR_MODULE_MM;

/// The layout limits [`Layouts`] checks, for the canvas editor (exported to
/// TypeScript as `CANVAS_LIMITS`): ranges are `[min, max]` in mm or pt.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasLimitsDto {
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub width: [f64; 2],
    pub height: [f64; 2],
    pub qr: [f64; 2],
    pub size_pt: [f64; 2],
    pub panel_width: [f64; 2],
    pub panel_height: [f64; 2],
    pub panel_offset: [f64; 2],
    pub panel_inset_mm: f64,
    pub max_elements: u32,
}

pub fn canvas_limits() -> CanvasLimitsDto {
    let l = &domain::LIMITS;
    let r = |(min, max): (f64, f64)| [min, max];
    CanvasLimitsDto {
        x: r(l.x),
        y: r(l.y),
        width: r(l.width),
        height: r(l.height),
        qr: r(l.qr),
        size_pt: r(l.size_pt),
        panel_width: r(l.panel_width),
        panel_height: r(l.panel_height),
        panel_offset: r(l.panel_offset),
        panel_inset_mm: domain::PANEL_INSET_MM,
        max_elements: domain::MAX_ELEMENTS as u32,
    }
}

/// This module's ordered `(version, sql)` schema steps.
pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}

/// Tables holding one project's rows, in insert order (for project files).
pub fn portable_tables() -> &'static [PortableTable] {
    const TABLES: &[PortableTable] = &[PortableTable::by_wristband("merge_layouts")];
    TABLES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn representative_row_lands_on_the_sheet_the_plan_counts() {
        // sheet_preview renders the sheet whose first row is
        // (sheet - 1) * SLOTS_PER_SHEET + 1; the plan's sheet count and
        // the slot rule share SLOTS_PER_SHEET, so that row is on the sheet.
        for rows in 0..=200u32 {
            let sheets = sheet_count(rows);
            for sheet in 1..=sheets {
                let first_row = (sheet - 1) * SLOTS_PER_SHEET + 1;
                assert!(first_row <= rows, "rows {rows} sheet {sheet}");
                assert_eq!((first_row - 1) / SLOTS_PER_SHEET, sheet - 1);
                assert_eq!(
                    slot(first_row - 1, CutDto::Left).x_mm,
                    slot(0, CutDto::Left).x_mm
                );
            }
        }
    }

    #[test]
    fn guides_must_sit_inside_the_wristband() {
        assert!(
            Layouts::validate_guides(&[
                GuideDto {
                    vertical: true,
                    position_mm: 225.0,
                },
                GuideDto {
                    vertical: false,
                    position_mm: 20.0,
                },
            ])
            .is_ok()
        );
        assert!(
            Layouts::validate_guides(&[GuideDto {
                vertical: true,
                position_mm: 225.1,
            }])
            .is_err()
        );
        assert!(
            Layouts::validate_guides(&[GuideDto {
                vertical: false,
                position_mm: -0.1,
            }])
            .is_err()
        );
        assert!(Layouts::validate_guides(&[]).is_ok());
    }
}
