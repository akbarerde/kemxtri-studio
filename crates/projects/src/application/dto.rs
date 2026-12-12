//! Data shapes shared between the host and shells.
//!
//! Timestamps are Unix milliseconds as `f64`, counts are `u32`, ids are
//! lowercase hyphenated UUID strings.

use serde::{Deserialize, Serialize};
/// Editable fields of a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInput {
    pub name: String,
    pub description: String,
    pub organizer: String,
}

/// A project with its wristband count.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub organizer: String,
    #[serde(default)]
    pub archived: bool,
    pub wristband_count: u32,
    pub created_at_ms: f64,
    pub updated_at_ms: f64,
}

/// Which end of the artwork carries the security-cut closure tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SecurityCutDto {
    Left,
    Right,
}

/// Where a wristband is in the production flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WristbandStatusDto {
    InProgress,
    ReadyToExport,
    Exported,
}

/// Editable settings of a wristband.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WristbandInput {
    pub name: String,
    pub description: String,
    pub category: String,
    pub material: String,
    pub quantity: u32,
    pub security_cut: SecurityCutDto,
}

/// A wristband with the name of its project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WristbandDto {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub name: String,
    pub description: String,
    pub category: String,
    /// Empty for wristbands added before materials existed.
    pub material: String,
    pub quantity: u32,
    pub security_cut: SecurityCutDto,
    #[serde(default)]
    pub archived: bool,
    pub status: WristbandStatusDto,
    pub created_at_ms: f64,
    pub updated_at_ms: f64,
}

/// Project counts for the dashboard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectsOverview {
    /// Unarchived projects with at least one wristband not yet exported.
    pub active_projects: u32,
    /// Wristbands in progress in unarchived projects.
    pub wristbands_in_progress: u32,
}
