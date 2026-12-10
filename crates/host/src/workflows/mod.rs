//! Read models and use cases that span modules. Modules never depend on
//! each other; they meet only here, through their public APIs.

use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::{Projects, ProjectsError};

use crate::error::CommandError;
use crate::state::AppState;

/// Runs `f` against the projects facade over the locked database.
pub(crate) fn with_projects<T>(
    state: &AppState,
    f: impl FnOnce(&Projects) -> Result<T, ProjectsError>,
) -> Result<T, CommandError> {
    let conn = state.lock_db()?;
    let projects = Projects::new(&conn, &SystemClock);
    f(&projects).map_err(CommandError::from)
}

pub mod artwork;
pub mod backup;
pub mod canvas;
pub mod cascade;
pub mod codes;
pub mod dashboard;
pub mod dataset;
pub mod generate;
pub mod history;
pub mod preview;
pub mod project_file;
pub mod status;
pub mod stock;
pub mod wristband;
