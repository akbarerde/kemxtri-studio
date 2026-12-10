//! Host layer shared by every shell: startup, SQLite storage, app state,
//! and the workflows over the domain crates. Shells (Tauri, GPUI) own only
//! presentation and composition; all behavior lives here or below.

pub mod db;
pub mod error;
pub mod startup;
pub mod state;
pub mod workflows;
