//! The read-only dashboard overview, aggregated from module APIs.

use kemxtri_dataset::Datasets;
use kemxtri_export::Exports;
use kemxtri_kernel::clock::{Clock, SystemClock};
use serde::Serialize;

use super::with_projects;
use crate::error::CommandError;
use crate::state::AppState;

/// The numbers behind the dashboard cards and chart.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardOverview {
    /// Every project on this PC.
    pub total_projects: u32,
    /// Unarchived projects with at least one wristband not yet exported.
    pub active_projects: u32,
    /// Wristbands in progress in unarchived projects.
    pub wristbands_in_progress: u32,
    /// UIDs in use across all projects.
    pub codes_issued: u32,
    /// Sheets generated across every run.
    pub total_sheets: u32,
    /// Sheets generated in the last 30 days.
    pub sheets_exported_last_30_days: u32,
    /// Generation totals per local day over the last 90 days (days without
    /// runs left out).
    pub exports_per_day: Vec<DailyExports>,
    /// Wristband units per material and local day over the last 90 days.
    /// Materials are trimmed and never empty.
    pub material_days: Vec<MaterialDaily>,
}

/// Wristband units for one material on one local day.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialDaily {
    pub material: String,
    /// `YYYY-MM-DD`, local time.
    pub date: String,
    pub wristbands: u32,
}

/// Export totals for one calendar day.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyExports {
    /// `YYYY-MM-DD`, local time.
    pub date: String,
    pub sheets: u32,
    /// Wristbands (rows) generated.
    pub wristbands: u32,
}

const DAY_MS: i64 = 86_400_000;

/// Builds the overview; days are local to `utc_offset_minutes` (east of
/// UTC, as the window reports it).
pub fn overview(
    state: &AppState,
    utc_offset_minutes: i32,
) -> Result<DashboardOverview, CommandError> {
    let projects = with_projects(state, |p| p.overview())?;
    let now = SystemClock.now_unix_ms();
    let (codes_issued, total_sheets, sheets, days, total_projects, material_days) = {
        let conn = state.lock_db()?;
        let exports = Exports::new(&conn, &SystemClock);
        let total_projects =
            conn.query_row("SELECT COUNT(*) FROM projects_projects", [], |row| {
                row.get(0)
            })?;
        let mut stmt = conn.prepare(
            "SELECT material, quantity, created_at_ms
             FROM projects_wristbands
             WHERE created_at_ms >= ?1 AND archived = 0 AND TRIM(material) <> ''
             ORDER BY created_at_ms",
        )?;
        let rows = stmt.query_map([now - 90 * DAY_MS], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, u32>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        let mut by_material_day: std::collections::BTreeMap<(String, String), u32> =
            std::collections::BTreeMap::new();
        for row in rows {
            let (material, quantity, created_at_ms) = row?;
            let date = local_date(created_at_ms, utc_offset_minutes);
            *by_material_day.entry((material, date)).or_default() += quantity;
        }
        let material_days = by_material_day
            .into_iter()
            .map(|((material, date), wristbands)| MaterialDaily {
                material,
                date,
                wristbands,
            })
            .collect();
        (
            Datasets::new(&conn, &SystemClock).issued_count()?,
            exports.sheets_since(0)?,
            exports.sheets_since(now - 30 * DAY_MS)?,
            exports.per_day(now - 90 * DAY_MS, utc_offset_minutes)?,
            total_projects,
            material_days,
        )
    };
    Ok(DashboardOverview {
        total_projects,
        active_projects: projects.active_projects,
        wristbands_in_progress: projects.wristbands_in_progress,
        codes_issued,
        total_sheets,
        sheets_exported_last_30_days: sheets,
        exports_per_day: days
            .into_iter()
            .map(|d| DailyExports {
                date: d.date,
                sheets: d.sheets,
                wristbands: d.rows,
            })
            .collect(),
        material_days,
    })
}

fn local_date(ms: i64, utc_offset_minutes: i32) -> String {
    let offset = time::UtcOffset::from_whole_seconds(utc_offset_minutes * 60)
        .unwrap_or(time::UtcOffset::UTC);
    match time::OffsetDateTime::from_unix_timestamp_nanos(ms as i128 * 1_000_000) {
        Ok(t) => {
            let t = t.to_offset(offset);
            format!("{:04}-{:02}-{:02}", t.year(), u8::from(t.month()), t.day())
        }
        Err(_) => String::new(),
    }
}
