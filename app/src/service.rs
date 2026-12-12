#![allow(dead_code)] // page workflows are reattached as pages are rebuilt gradually

use std::path::Path;
use std::sync::Arc;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use kemxtri_artwork::{ArtworkDto, ArtworkFileDto, ArtworkFitDto};
use kemxtri_dataset::{
    AppendCheckDto, CodeTotalsDto, ColumnInput, DataDto, EditColumnsInput, RowsPageDto,
    TablePreviewDto,
};
use kemxtri_export::ScopeDto;
use kemxtri_host::error::{CommandError, MessageDto};
use kemxtri_host::state::AppState;
use kemxtri_host::workflows::backup::{BackupFileDto, BackupInfoDto, BackupSummaryDto};
use kemxtri_host::workflows::canvas::{PreflightIssueDto, PresetDto, RecordPreviewDto};
use kemxtri_host::workflows::dashboard::{self, DashboardOverview};
use kemxtri_host::workflows::generate::{
    GeneratePlanDto, GenerateProgressDto, GenerateResultDto, SheetRangeDto,
};
use kemxtri_host::workflows::history::{self, CodeSearchDto, HistoryRunDto};
use kemxtri_host::workflows::project_file::{
    ImportedProjectDto, ProjectFileDto, ProjectFileSummaryDto,
};
use kemxtri_host::workflows::{
    artwork, backup, canvas, cascade, dataset, generate, preview, project_file, wristband,
};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_merge::{ElementDto, GuideDto, LayoutDto};
use kemxtri_projects::{ProjectDto, ProjectInput, Projects, WristbandDto, WristbandInput};

/// What the app reports about itself (Settings → About).
#[derive(Clone)]
pub struct AppInfo {
    pub version: String,
    pub data_dir: String,
    pub schema: Vec<(String, u32)>,
}

/// Domain access for the GPUI shell: the same facades and workflows the
/// Tauri commands call, over the shared host state.
#[derive(Clone)]
pub struct Service {
    state: Arc<AppState>,
}

impl Service {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }

    pub fn list_projects(&self) -> Result<Vec<ProjectDto>, CommandError> {
        let conn = self.state.lock_db()?;
        Ok(Projects::new(&conn, &SystemClock).list_projects()?)
    }

    pub fn create_project(
        &self,
        name: String,
        description: String,
        organizer: String,
    ) -> Result<ProjectDto, CommandError> {
        let conn = self.state.lock_db()?;
        let tx = conn.unchecked_transaction()?;
        let project = Projects::new(&conn, &SystemClock).create_project(ProjectInput {
            name,
            description,
            organizer,
        })?;
        tx.commit()?;
        Ok(project)
    }

    pub fn update_project(
        &self,
        id: &str,
        input: ProjectInput,
    ) -> Result<ProjectDto, CommandError> {
        let conn = self.state.lock_db()?;
        Ok(Projects::new(&conn, &SystemClock).update_project(id, input)?)
    }

    pub fn set_project_archived(&self, id: &str, archived: bool) -> Result<(), CommandError> {
        let conn = self.state.lock_db()?;
        Ok(Projects::new(&conn, &SystemClock).set_project_archived(id, archived)?)
    }

    pub fn create_wristband(
        &self,
        project_id: &str,
        input: WristbandInput,
    ) -> Result<WristbandDto, CommandError> {
        let conn = self.state.lock_db()?;
        let tx = conn.unchecked_transaction()?;
        let wristband = Projects::new(&conn, &SystemClock).add_wristband(project_id, input)?;
        tx.commit()?;
        Ok(wristband)
    }

    pub fn delete_project(&self, id: &str) -> Result<(), CommandError> {
        cascade::delete_project(&self.state, id)
    }

    pub fn list_wristbands(&self, project_id: &str) -> Result<Vec<WristbandDto>, CommandError> {
        let conn = self.state.lock_db()?;
        Ok(Projects::new(&conn, &SystemClock).list_wristbands(Some(project_id))?)
    }

    pub fn all_wristbands(&self) -> Result<Vec<WristbandDto>, CommandError> {
        let conn = self.state.lock_db()?;
        Ok(Projects::new(&conn, &SystemClock).list_wristbands(None)?)
    }

    pub fn inspect_project(&self, path: &str) -> Result<ProjectFileSummaryDto, CommandError> {
        project_file::inspect(&self.state, Path::new(path))
    }

    pub fn import_project(
        &self,
        path: &str,
        replace: bool,
    ) -> Result<ImportedProjectDto, CommandError> {
        project_file::import(&self.state, Path::new(path), replace)
    }

    pub fn export_project(
        &self,
        project_id: &str,
        path: &str,
    ) -> Result<ProjectFileDto, CommandError> {
        project_file::export(&self.state, project_id, Path::new(path))
    }

    pub fn get_wristband(&self, id: &str) -> Result<WristbandDto, CommandError> {
        let conn = self.state.lock_db()?;
        Ok(Projects::new(&conn, &SystemClock).get_wristband(id)?)
    }

    pub fn update_wristband(
        &self,
        id: &str,
        input: WristbandInput,
    ) -> Result<WristbandDto, CommandError> {
        wristband::update(&self.state, id, input)
    }

    pub fn set_wristband_archived(&self, id: &str, archived: bool) -> Result<(), CommandError> {
        let conn = self.state.lock_db()?;
        Ok(Projects::new(&conn, &SystemClock).set_wristband_archived(id, archived)?)
    }

    pub fn delete_wristband(&self, id: &str) -> Result<(), CommandError> {
        cascade::delete_wristband(&self.state, id)
    }

    pub fn get_artwork(&self, id: &str) -> Result<Option<ArtworkDto>, CommandError> {
        artwork::get(&self.state, id)
    }

    pub fn inspect_artwork(&self, path: &str) -> Result<ArtworkFileDto, CommandError> {
        artwork::inspect(&self.state, path)
    }

    pub fn import_artwork(
        &self,
        id: &str,
        path: &str,
        fit: Option<ArtworkFitDto>,
    ) -> Result<ArtworkDto, CommandError> {
        artwork::import(&self.state, id, path, fit)
    }

    pub fn set_artwork_fit(
        &self,
        id: &str,
        fit: ArtworkFitDto,
    ) -> Result<ArtworkDto, CommandError> {
        artwork::set_fit(&self.state, id, fit)
    }

    pub fn remove_artwork(&self, id: &str) -> Result<(), CommandError> {
        artwork::remove(&self.state, id)
    }

    /// The wristband preview as PNG bytes.
    pub fn preview_png(&self, id: &str, width_px: u32) -> Result<Vec<u8>, CommandError> {
        let image = preview::wristband_preview(&self.state, id, width_px)?;
        Self::decode_preview(image)
    }

    pub fn artwork_draft_png(
        &self,
        path: &str,
        kind: kemxtri_artwork::ArtworkKindDto,
        fit: ArtworkFitDto,
        width_px: u32,
    ) -> Result<Vec<u8>, CommandError> {
        Self::decode_preview(artwork::preview_file(
            &self.state,
            path,
            kind,
            fit,
            width_px,
        )?)
    }

    fn decode_preview(image: preview::PreviewImage) -> Result<Vec<u8>, CommandError> {
        STANDARD
            .decode(&image.png_base64)
            .map_err(|e| CommandError::failed("error.canvas.previewFailed", e))
    }

    pub fn data(&self, id: &str) -> Result<DataDto, CommandError> {
        dataset::data(&self.state, id)
    }

    pub fn data_rows(
        &self,
        id: &str,
        offset: u32,
        limit: u32,
    ) -> Result<RowsPageDto, CommandError> {
        dataset::rows(&self.state, id, offset, limit)
    }

    pub fn update_data_cell(
        &self,
        id: &str,
        row: u32,
        column: &str,
        previous: &str,
        value: &str,
    ) -> Result<(), CommandError> {
        dataset::update_cell(&self.state, id, row, column, previous, value)
    }

    pub fn preview_data_file(&self, path: &str) -> Result<TablePreviewDto, CommandError> {
        let (digest, len) = AppState::hash_file(Path::new(path))?;
        self.state.remember_inspected(Path::new(path), digest, len);
        Ok(kemxtri_dataset::read_table(Path::new(path))?)
    }

    pub fn import_data_file(
        &self,
        id: &str,
        path: &str,
        has_header: bool,
    ) -> Result<DataDto, CommandError> {
        dataset::import_file(&self.state, id, path, has_header)
    }

    pub fn create_data(
        &self,
        id: &str,
        columns: Vec<ColumnInput>,
        edit: Option<EditColumnsInput>,
    ) -> Result<DataDto, CommandError> {
        dataset::create(&self.state, id, &columns, edit.as_ref())
    }

    pub fn set_data_locked(&self, id: &str, locked: bool) -> Result<DataDto, CommandError> {
        dataset::set_locked(&self.state, id, locked)
    }

    pub fn export_csv(&self, id: &str, path: &str) -> Result<(), CommandError> {
        dataset::export_csv_to_path(&self.state, id, path)
    }

    pub fn canvas_layout(&self, id: &str) -> Result<LayoutDto, CommandError> {
        canvas::layout(&self.state, id)
    }

    pub fn save_layout(
        &self,
        id: &str,
        elements: Vec<ElementDto>,
    ) -> Result<LayoutDto, CommandError> {
        canvas::save(&self.state, id, elements)
    }

    pub fn save_layout_with_guides(
        &self,
        id: &str,
        elements: Vec<ElementDto>,
        guides: Vec<GuideDto>,
    ) -> Result<LayoutDto, CommandError> {
        canvas::save_with_guides(&self.state, id, elements, guides)
    }

    /// One imposed sheet rendered as PNG bytes, as it prints.
    pub fn sheet_preview(
        &self,
        id: &str,
        sheet_no: u32,
        width_px: u32,
        elements: Vec<ElementDto>,
    ) -> Result<(Vec<u8>, Vec<MessageDto>), CommandError> {
        let dto: RecordPreviewDto =
            generate::sheet_preview(&self.state, id, sheet_no, width_px, elements)?;
        let png = STANDARD
            .decode(&dto.image.png_base64)
            .map_err(|e| CommandError::failed("error.canvas.previewFailed", e))?;
        Ok((png, dto.problems))
    }

    pub fn presets(
        &self,
        id: &str,
        preset: PresetDto,
        column: &str,
        with_qr: bool,
        draft: &[ElementDto],
    ) -> Result<Vec<ElementDto>, CommandError> {
        canvas::presets_for_draft(&self.state, id, preset, column, with_qr, draft)
    }

    /// Row 1 rendered as PNG bytes, with its problems as display text.
    pub fn record_preview(
        &self,
        id: &str,
        row_no: u32,
        width_px: u32,
        elements: Vec<ElementDto>,
    ) -> Result<(Vec<u8>, Vec<MessageDto>), CommandError> {
        let dto: RecordPreviewDto =
            canvas::record_preview(&self.state, id, row_no, width_px, elements)?;
        let png = STANDARD
            .decode(&dto.image.png_base64)
            .map_err(|e| CommandError::failed("error.canvas.previewFailed", e))?;
        Ok((png, dto.problems))
    }

    pub fn check_layout(
        &self,
        id: &str,
        elements: Vec<ElementDto>,
    ) -> Result<Vec<PreflightIssueDto>, CommandError> {
        canvas::check(&self.state, id, elements)
    }

    pub fn generate_plan(&self, id: &str) -> Result<GeneratePlanDto, CommandError> {
        generate::plan(&self.state, id)
    }

    pub fn generate(
        &self,
        id: &str,
        folder: &str,
        scope: ScopeDto,
        sheets: Option<SheetRangeDto>,
        overwrite: bool,
        on_progress: &(dyn Fn(GenerateProgressDto) + Send + Sync),
    ) -> Result<GenerateResultDto, CommandError> {
        generate::generate(
            &self.state,
            id,
            folder,
            scope,
            sheets,
            overwrite,
            on_progress,
        )
    }

    pub fn cancel_generate(&self) {
        generate::cancel(&self.state);
    }

    pub fn dashboard(&self) -> Result<DashboardOverview, CommandError> {
        dashboard::overview(&self.state, utc_offset_minutes())
    }

    pub fn export_history(&self) -> Result<Vec<HistoryRunDto>, CommandError> {
        history::export_history(&self.state)
    }

    pub fn code_totals(&self) -> Result<CodeTotalsDto, CommandError> {
        history::code_totals(&self.state)
    }

    pub fn search_codes(&self, query: &str) -> Result<CodeSearchDto, CommandError> {
        history::search_codes(&self.state, query)
    }

    pub fn check_append(
        &self,
        id: &str,
        path: &str,
        has_header: bool,
    ) -> Result<AppendCheckDto, CommandError> {
        dataset::check_append(&self.state, id, path, has_header)
    }

    pub fn append_data_file(
        &self,
        id: &str,
        path: &str,
        has_header: bool,
    ) -> Result<DataDto, CommandError> {
        dataset::append_file(&self.state, id, path, has_header)
    }

    pub fn backup_info(&self) -> Result<BackupInfoDto, CommandError> {
        backup::info(&self.state)
    }

    pub fn backup_now(&self, path: &str) -> Result<BackupFileDto, CommandError> {
        backup::backup_now(&self.state, Path::new(path))
    }

    pub fn inspect_backup(&self, path: &str) -> Result<BackupSummaryDto, CommandError> {
        backup::inspect(&self.state, Path::new(path))
    }

    pub fn restore_backup(&self, path: &str) -> Result<(), CommandError> {
        backup::restore(&self.state, Path::new(path))
    }

    pub fn app_info(&self) -> Result<AppInfo, CommandError> {
        let conn = self.state.lock_db()?;
        let schema = kemxtri_host::db::applied_migrations(&conn)?
            .into_iter()
            .map(|m| (m.module, m.version))
            .collect();
        Ok(AppInfo {
            version: env!("CARGO_PKG_VERSION").into(),
            data_dir: self.state.data_dir.display().to_string(),
            schema,
        })
    }
}

fn utc_offset_minutes() -> i32 {
    let offset = kemxtri_host::startup::local_now().offset();
    let magnitude = offset.whole_hours().abs() as i32 * 60 + offset.minutes_past_hour() as i32;
    if offset.is_negative() {
        -magnitude
    } else {
        magnitude
    }
}
