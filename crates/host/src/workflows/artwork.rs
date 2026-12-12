//! Wristband artwork: inspect, import, fit, remove. Moved from the Tauri
//! commands so every shell shares one implementation.

use std::path::Path;

use kemxtri_artwork::{ArtworkDto, ArtworkFileDto, ArtworkFitDto, ArtworkKindDto, Artworks};
use kemxtri_dataset::{Datasets, DatasetsError, Locked};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_kernel::message::Message;
use kemxtri_projects::Projects;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::{preview, status};

/// Reads the file at `path` after checking it exists and is at most 5 MB.
/// Returns its base name and bytes.
fn read_file(path: &str) -> Result<(String, Vec<u8>), CommandError> {
    let path = Path::new(path);
    let not_found = || CommandError::not_found(Message::new("error.fileNotFound"));
    let metadata = std::fs::metadata(path).map_err(|_| not_found())?;
    if !metadata.is_file() {
        return Err(not_found());
    }
    Artworks::check_size(metadata.len())?;
    let bytes = std::fs::read(path).map_err(|e| {
        CommandError::not_found(
            Message::new("error.fileNotFoundDetail").with("detail", e.to_string()),
        )
    })?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok((file_name, bytes))
}

/// An exported (locked) wristband keeps its artwork.
fn ensure_unlocked(conn: &rusqlite::Connection, wristband_id: &str) -> Result<(), CommandError> {
    if Datasets::new(conn, &SystemClock).is_locked(wristband_id)? {
        return Err(DatasetsError::Locked {
            what: Locked::Artwork,
        }
        .into());
    }
    Ok(())
}

/// Checks the PDF, PNG or JPG at `path` without importing it.
pub fn inspect(state: &AppState, path: &str) -> Result<ArtworkFileDto, CommandError> {
    let (file_name, bytes) = read_file(path)?;
    let info = {
        let conn = state.lock_db()?;
        Artworks::new(&conn, &SystemClock, &state.assets_dir).inspect(&file_name, &bytes)?
    };
    state.remember_inspected(
        Path::new(path),
        AppState::hash_bytes(&bytes),
        bytes.len() as u64,
    );
    Ok(info)
}

fn read_inspected(state: &AppState, path: &str) -> Result<(String, Vec<u8>), CommandError> {
    let (file_name, bytes) = read_file(path)?;
    state.verify_inspected(
        Path::new(path),
        &AppState::hash_bytes(&bytes),
        bytes.len() as u64,
    )?;
    Ok((file_name, bytes))
}

/// Renders the inspected file using the same placement as the saved artwork.
pub fn preview_file(
    state: &AppState,
    path: &str,
    kind: ArtworkKindDto,
    fit: ArtworkFitDto,
    width_px: u32,
) -> Result<preview::PreviewImage, CommandError> {
    let (_, bytes) = read_inspected(state, path)?;
    preview::render_artwork(Some((kind, fit, bytes)), width_px)
}

/// Imports the file at `path` as the artwork of `wristband_id`, replacing
/// any earlier one. Artwork that is not 225 × 20 mm needs `fit`.
pub fn import(
    state: &AppState,
    wristband_id: &str,
    path: &str,
    fit: Option<ArtworkFitDto>,
) -> Result<ArtworkDto, CommandError> {
    let (file_name, bytes) = read_inspected(state, path)?;
    let conn = state.lock_db()?;
    Projects::new(&conn, &SystemClock).get_wristband(wristband_id)?;
    ensure_unlocked(&conn, wristband_id)?;
    let artwork = Artworks::new(&conn, &SystemClock, &state.assets_dir).import(
        wristband_id,
        &file_name,
        &bytes,
        fit,
    )?;
    status::sync(&conn, &state.assets_dir, wristband_id)?;
    Ok(artwork)
}

/// Switches the stored artwork placement.
pub fn set_fit(
    state: &AppState,
    wristband_id: &str,
    fit: ArtworkFitDto,
) -> Result<ArtworkDto, CommandError> {
    let conn = state.lock_db()?;
    ensure_unlocked(&conn, wristband_id)?;
    Artworks::new(&conn, &SystemClock, &state.assets_dir)
        .set_fit(wristband_id, fit)
        .map_err(CommandError::from)
}

pub fn get(state: &AppState, wristband_id: &str) -> Result<Option<ArtworkDto>, CommandError> {
    let conn = state.lock_db()?;
    Ok(Artworks::new(&conn, &SystemClock, &state.assets_dir).get(wristband_id)?)
}

pub fn remove(state: &AppState, wristband_id: &str) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    ensure_unlocked(&conn, wristband_id)?;
    Artworks::new(&conn, &SystemClock, &state.assets_dir).remove(wristband_id)?;
    status::sync(&conn, &state.assets_dir, wristband_id)
}
