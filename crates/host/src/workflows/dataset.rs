//! Data use cases that need the wristband (its project and quantity) from
//! the projects module, and imports that also set the wristband's
//! quantity, in one transaction.

use std::path::Path;

use kemxtri_dataset::{
    AppendCheckDto, ColumnInput, DataDto, Datasets, EditColumnsInput, RowsPageDto, table_data,
};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_kernel::message::Message;
use kemxtri_projects::{Projects, WristbandDto, WristbandInput};
use rusqlite::Connection;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::{codes, status, stock};

fn wristband(conn: &Connection, id: &str) -> Result<WristbandDto, CommandError> {
    Ok(Projects::new(conn, &SystemClock).get_wristband(id)?)
}

pub fn data(state: &AppState, id: &str) -> Result<DataDto, CommandError> {
    let conn = state.lock_db()?;
    wristband(&conn, id)?;
    Ok(Datasets::new(&conn, &SystemClock).data(id)?)
}

/// Checks columns for Create Data against the wristband's quantity.
pub fn check_columns(
    state: &AppState,
    id: &str,
    columns: &[ColumnInput],
) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let wristband = wristband(&conn, id)?;
    Ok(Datasets::new(&conn, &SystemClock).check_columns(columns, wristband.quantity)?)
}

/// Creates a dataset or applies changes to an existing created dataset,
/// together with the wristband's status, all or nothing.
pub fn create(
    state: &AppState,
    id: &str,
    columns: &[ColumnInput],
    edit: Option<&EditColumnsInput>,
) -> Result<DataDto, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let wristband = wristband(&conn, id)?;
    let datasets = Datasets::new(&conn, &SystemClock);
    if let Some(edit) = edit {
        datasets.edit_created(id, columns, edit)?;
    } else {
        if datasets.source(id)?.is_some() {
            return Err(kemxtri_dataset::DatasetsError::Invalid {
                field: "columns",
                message: Message::new("error.data.alreadyHasData"),
            }
            .into());
        }
        datasets.create(id, &wristband.project_id, columns, wristband.quantity)?;
    }
    codes::note_new_rows(&conn, id, 1)?;
    status::sync(&conn, &state.assets_dir, id)?;
    let data = datasets.data(id)?;
    tx.commit()?;
    Ok(data)
}

/// Replaces the data with the file at `path` and sets the wristband's
/// quantity to its row count, all or nothing. The file is read before the
/// database is locked.
pub fn import_file(
    state: &AppState,
    id: &str,
    path: &str,
    has_header: bool,
) -> Result<DataDto, CommandError> {
    let path = Path::new(path);
    let (digest, len) = AppState::hash_file(path)?;
    state.verify_inspected(path, &digest, len)?;
    let (header, rows) = table_data(path, has_header)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let projects = Projects::new(&conn, &SystemClock);
    let datasets = Datasets::new(&conn, &SystemClock);
    let current = projects.get_wristband(id)?;
    let count = rows.len() as u32;
    datasets.import(id, &current.project_id, &file_name, &header, rows)?;
    if count != current.quantity {
        let updated = projects.update_wristband(
            id,
            WristbandInput {
                name: current.name.clone(),
                description: current.description.clone(),
                category: current.category.clone(),
                material: current.material.clone(),
                quantity: count,
                security_cut: current.security_cut,
            },
        )?;
        stock::sync_reservation(&tx, &updated.id)?;
    }
    codes::note_new_rows(&conn, id, 1)?;
    status::sync(&conn, &state.assets_dir, id)?;
    let data = datasets.data(id)?;
    tx.commit()?;
    Ok(data)
}

/// A file's header (when it has one) and its rows.
type FileRows = (Option<Vec<String>>, Vec<Vec<String>>);

/// Reads a file's header and rows, before the database is locked.
fn file_rows(path: &str, has_header: bool) -> Result<FileRows, CommandError> {
    let (header, rows) = table_data(Path::new(path), has_header)?;
    Ok((has_header.then_some(header), rows))
}

/// What adding the file's rows to the imported data would do.
pub fn check_append(
    state: &AppState,
    id: &str,
    path: &str,
    has_header: bool,
) -> Result<AppendCheckDto, CommandError> {
    let (digest, len) = AppState::hash_file(Path::new(path))?;
    state.verify_inspected(Path::new(path), &digest, len)?;
    let (header, rows) = file_rows(path, has_header)?;
    let conn = state.lock_db()?;
    wristband(&conn, id)?;
    Ok(Datasets::new(&conn, &SystemClock).check_append(id, header.as_deref(), &rows)?)
}

/// Adds the file's rows after the imported data and sets the wristband's
/// quantity to the new row count, all or nothing. Allowed while locked.
pub fn append_file(
    state: &AppState,
    id: &str,
    path: &str,
    has_header: bool,
) -> Result<DataDto, CommandError> {
    let (digest, len) = AppState::hash_file(Path::new(path))?;
    state.verify_inspected(Path::new(path), &digest, len)?;
    let (header, rows) = file_rows(path, has_header)?;
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let projects = Projects::new(&conn, &SystemClock);
    let datasets = Datasets::new(&conn, &SystemClock);
    let current = projects.get_wristband(id)?;
    let first_new_row = datasets.data(id)?.row_count + 1;
    datasets.append(id, header.as_deref(), rows)?;
    codes::note_new_rows(&conn, id, first_new_row)?;
    let data = datasets.data(id)?;
    let updated = projects.update_wristband(
        id,
        WristbandInput {
            name: current.name.clone(),
            description: current.description.clone(),
            category: current.category.clone(),
            material: current.material.clone(),
            quantity: data.row_count,
            security_cut: current.security_cut,
        },
    )?;
    stock::sync_reservation(&tx, &updated.id)?;
    status::sync(&conn, &state.assets_dir, id)?;
    tx.commit()?;
    Ok(data)
}

pub fn rows(
    state: &AppState,
    id: &str,
    offset: u32,
    limit: u32,
) -> Result<RowsPageDto, CommandError> {
    let conn = state.lock_db()?;
    wristband(&conn, id)?;
    Ok(Datasets::new(&conn, &SystemClock).rows(id, offset, limit)?)
}

pub fn update_cell(
    state: &AppState,
    id: &str,
    row: u32,
    column: &str,
    previous: &str,
    value: &str,
) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    wristband(&conn, id)?;
    Datasets::new(&conn, &SystemClock).update_cell(id, row, column, previous, value)?;
    // A replacement can conflict with an earlier or later row, or a QR
    // binding in another column. Reconcile reservations in the same commit.
    codes::note_new_rows(&conn, id, 1)?;
    status::sync(&conn, &state.assets_dir, id)?;
    tx.commit()?;
    Ok(())
}

pub fn csv(state: &AppState, id: &str) -> Result<String, CommandError> {
    let conn = state.lock_db()?;
    wristband(&conn, id)?;
    codes::validate_issuance(&conn, id, 1)?;
    Ok(Datasets::new(&conn, &SystemClock).csv(id)?)
}

/// Writes the data as CSV to `path` (chosen in a save dialog), through an
/// unpredictably named sibling created exclusively, then renamed over the
/// target: a planted link at the leaf name is replaced itself, never
/// written through.
pub fn export_csv_to_path(state: &AppState, id: &str, path: &str) -> Result<(), CommandError> {
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    let csv = csv(state, id)?;
    let target = Path::new(path);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut partial_name = target.file_name().unwrap_or_default().to_os_string();
    partial_name.push(format!(".{}-{}.partial", std::process::id(), nanos));
    let partial = target.with_file_name(partial_name);
    let save_error = |e: &std::io::Error| {
        let _ = std::fs::remove_file(&partial);
        CommandError::validation(
            "file",
            Message::new("error.fileNotSaved").with("detail", e.to_string()),
        )
    };
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&partial)
        .map_err(|e| save_error(&e))?;
    file.write_all(csv.as_bytes()).map_err(|e| save_error(&e))?;
    file.sync_all().map_err(|e| save_error(&e))?;
    drop(file);
    std::fs::rename(&partial, target).map_err(|e| save_error(&e))
}

pub fn set_locked(state: &AppState, id: &str, locked: bool) -> Result<DataDto, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let _wristband = wristband(&conn, id)?;
    let datasets = Datasets::new(&conn, &SystemClock);
    if locked {
        datasets.lock_manually(id)?;
    } else {
        datasets.unlock(id)?;
    }
    // Unlocked, the next Generate prints every row again.
    stock::sync_reservation(&tx, id)?;
    status::sync(&conn, &state.assets_dir, id)?;
    let data = datasets.data(id)?;
    tx.commit()?;
    Ok(data)
}
