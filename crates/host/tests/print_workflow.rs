use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use kemxtri_engine::inspect::inspect_pdf;
use kemxtri_engine::raster::{HayroRasterizer, Rasterizer};
use kemxtri_engine::wristband::{WristbandScene, render_wristband_pdf};
use kemxtri_export::ScopeDto;
use kemxtri_host::db::{all_migrations, applied_migrations, migrate, open_database};
use kemxtri_host::error::{CommandError, ParamDto};
use kemxtri_host::state::AppState;
use kemxtri_host::workflows::{
    artwork, backup, canvas, dashboard, dataset, generate, history, project_file,
};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::{ProjectInput, Projects, SecurityCutDto, WristbandInput};

fn new_studio(root: &Path) -> AppState {
    let assets_dir = root.join("assets");
    fs::create_dir_all(&assets_dir).unwrap();
    let mut conn = open_database(&root.join("kemxtri.db")).unwrap();
    migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
    AppState {
        db: Mutex::new(conn),
        data_dir: root.to_owned(),
        assets_dir,
        generation: Default::default(),
        pending_files: Default::default(),
    }
}

fn project_and_band(state: &AppState) -> (String, String) {
    let conn = state.lock_db().unwrap();
    let projects = Projects::new(&conn, &SystemClock);
    let project = projects
        .create_project(ProjectInput {
            name: "Friday".into(),
            description: String::new(),
            organizer: String::new(),
        })
        .unwrap();
    let band = projects
        .add_wristband(
            &project.id,
            WristbandInput {
                name: "Admission".into(),
                description: String::new(),
                category: "Day".into(),
                material: "Tyvek".into(),
                quantity: 1,
                security_cut: SecurityCutDto::Left,
            },
        )
        .unwrap();
    (project.id, band.id)
}

fn import_csv(
    state: &AppState,
    band: &str,
    rows: &str,
) -> Result<kemxtri_dataset::DataDto, CommandError> {
    let path = state.data_dir.join("admissions.csv");
    let csv = format!("Code,Note\n{rows}");
    fs::write(&path, &csv).unwrap();
    kemxtri_dataset::read_table(&path).unwrap();
    state.remember_inspected(
        &path,
        AppState::hash_bytes(csv.as_bytes()),
        csv.len() as u64,
    );
    dataset::import_file(state, band, path.to_str().unwrap(), true)
}

fn prepare_batch(state: &AppState, count: u32) -> (String, String) {
    let (project, band) = project_and_band(state);
    assert_eq!(
        generate::plan(state, &band).unwrap().missing_input,
        Some("print.needArtwork")
    );
    let artwork_path = state.data_dir.join("template.pdf");
    fs::write(
        &artwork_path,
        render_wristband_pdf(&WristbandScene::default(), false).unwrap(),
    )
    .unwrap();
    let path = artwork_path.to_str().unwrap();
    artwork::inspect(state, path).unwrap();
    artwork::import(state, &band, path, None).unwrap();
    assert_eq!(
        generate::plan(state, &band).unwrap().missing_input,
        Some("print.needData")
    );
    let mut rows = String::new();
    for n in 1..=count {
        writeln!(rows, "{:06},!Admission", 122 + n).unwrap();
    }
    import_csv(state, &band, &rows).unwrap();
    assert_eq!(
        generate::plan(state, &band).unwrap().missing_input,
        Some("print.needLayout")
    );
    let elements =
        canvas::presets(state, &band, canvas::PresetDto::QrPanel, "Code", false).unwrap();
    canvas::save(state, &band, elements).unwrap();
    assert_eq!(generate::plan(state, &band).unwrap().missing_input, None);
    (project, band)
}

fn issued(state: &AppState, band: &str) -> Vec<String> {
    let conn = state.lock_db().unwrap();
    let mut stmt = conn.prepare("SELECT code FROM dataset_issued_codes WHERE wristband_id = ?1 AND status = 'active' ORDER BY code").unwrap();
    stmt.query_map([band], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn check_third_sheet(
    state: &AppState,
    band: &str,
    folder: &Path,
    original: &[u8],
    codes: &[String],
) {
    fs::create_dir(folder).unwrap();
    let result = generate::generate(
        state,
        band,
        folder.to_str().unwrap(),
        ScopeDto::Reprint,
        Some(generate::SheetRangeDto { first: 3, last: 3 }),
        false,
        &|_| {},
    )
    .unwrap();
    assert_eq!(
        (
            result.first_sheet,
            result.last_sheet,
            result.first_row,
            result.last_row
        ),
        (3, 3, 61, 65)
    );
    assert!(result.data_path.is_none());
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
    let replacement = fs::read(result.pdf_path).unwrap();
    assert_eq!(inspect_pdf(&replacement).unwrap().page_count, 1);
    // Both images include the printed page number, artwork, QR glyphs and slot geometry.
    let sheet = HayroRasterizer.render_png(&replacement, 0, 1200).unwrap();
    assert!(
        sheet.png == original,
        "reprinted page differs from the original third page"
    );
    assert_eq!(issued(state, band), codes);
}

#[test]
fn legacy_projects_open_unarchived_and_can_be_archived_and_restored() {
    use kemxtri_project_file::{APP_NAME, DB_ENTRY, MANIFEST, Manifest, ManifestProject};
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source_path = root.join("legacy");
    let source = new_studio(&source_path);
    let (project, band) = project_and_band(&source);
    import_csv(&source, &band, "000123,!Admission").unwrap();
    let elements =
        canvas::presets(&source, &band, canvas::PresetDto::QrPanel, "Code", false).unwrap();
    canvas::save(&source, &band, elements).unwrap();
    // The backup is taken from the current schema (a running app migrates
    // its database at startup, before any backup); the portable file below
    // is the one built from the stripped legacy database.
    let backup = root.join("legacy.zip");
    backup::backup_now(&source, &backup).unwrap();
    let mut modules = all_migrations();
    modules
        .iter_mut()
        .find(|m| m.module == "projects")
        .unwrap()
        .steps = &kemxtri_projects::migrations()[..3];
    let schema = {
        let mut conn = source.lock_db().unwrap();
        conn.execute_batch(
            "ALTER TABLE projects_projects DROP COLUMN archived;
             ALTER TABLE projects_wristbands DROP COLUMN archived;
             DELETE FROM schema_migrations WHERE module = 'projects' AND version IN (4, 5);",
        )
        .unwrap();
        assert!(
            migrate(&mut conn, &modules, &SystemClock)
                .unwrap()
                .is_empty()
        );
        applied_migrations(&conn)
            .unwrap()
            .into_iter()
            .map(|m| (m.module, m.version))
            .collect()
    };
    drop(source);

    let portable = root.join("legacy.kemxtri");
    let mut zip = ZipWriter::new(fs::File::create(&portable).unwrap());
    zip.start_file(MANIFEST, SimpleFileOptions::default())
        .unwrap();
    serde_json::to_writer(
        &mut zip,
        &Manifest {
            app: APP_NAME.into(),
            version: "legacy".into(),
            created_at_ms: 0,
            schema,
            project: ManifestProject {
                id: project.clone(),
                name: "Friday".into(),
            },
            wristbands: 1,
        },
    )
    .unwrap();
    zip.start_file(DB_ENTRY, SimpleFileOptions::default())
        .unwrap();
    std::io::copy(
        &mut fs::File::open(source_path.join("kemxtri.db")).unwrap(),
        &mut zip,
    )
    .unwrap();
    drop(zip.finish().unwrap());

    let imported = new_studio(&root.join("imported"));
    project_file::inspect(&imported, &portable).unwrap();
    project_file::import(&imported, &portable, false).unwrap();
    let restored = new_studio(&root.join("restored"));
    backup::inspect(&restored, &backup).unwrap();
    backup::restore(&restored, &backup).unwrap();
    let migrated = new_studio(&source_path);
    for state in [&migrated, &imported, &restored] {
        let before = dashboard::overview(state, 0).unwrap();
        assert_eq!(
            (
                before.total_projects,
                before.active_projects,
                before.wristbands_in_progress
            ),
            (1, 1, 1)
        );
        let conn = state.lock_db().unwrap();
        let projects = Projects::new(&conn, &SystemClock);
        let project = projects.get_project(&project).unwrap();
        assert!(!project.archived);
        assert_eq!(project.wristband_count, 1);
        assert_eq!(
            projects.get_wristband(&band).unwrap().project_id,
            project.id
        );
        assert!(!projects.get_wristband(&band).unwrap().archived);
        drop(conn);
        assert_eq!(issued(state, &band), ["000123"]);
    }

    {
        let conn = migrated.lock_db().unwrap();
        let projects = Projects::new(&conn, &SystemClock);
        projects.set_project_archived(&project, true).unwrap();
        projects.set_project_archived(&project, true).unwrap();
        let edited = projects
            .update_project(
                &project,
                ProjectInput {
                    name: "Saturday".into(),
                    description: "Main event".into(),
                    organizer: "Staff".into(),
                },
            )
            .unwrap();
        assert!(edited.archived);
    }
    drop(migrated);
    let migrated = new_studio(&source_path);
    let archived = dashboard::overview(&migrated, 0).unwrap();
    assert_eq!(
        (
            archived.total_projects,
            archived.active_projects,
            archived.wristbands_in_progress,
            archived.codes_issued
        ),
        (1, 0, 0, 1)
    );
    {
        let conn = migrated.lock_db().unwrap();
        let projects = Projects::new(&conn, &SystemClock);
        let listed = projects.list_projects().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(
            (
                listed[0].name.as_str(),
                listed[0].description.as_str(),
                listed[0].organizer.as_str()
            ),
            ("Saturday", "Main event", "Staff")
        );
        assert!(listed[0].archived);
        projects.set_project_archived(&project, false).unwrap();
        assert!(!projects.get_project(&project).unwrap().archived);
    }
    let active = dashboard::overview(&migrated, 0).unwrap();
    assert_eq!(
        (active.active_projects, active.wristbands_in_progress),
        (1, 1)
    );
    assert_eq!(issued(&migrated, &band), ["000123"]);
}

#[test]
fn wristband_archive_mirrors_project_archive() {
    let temp = tempfile::tempdir().unwrap();
    let state = new_studio(temp.path());
    let (project_id, band) = project_and_band(&state);
    {
        let mut conn = state.lock_db().unwrap();
        conn.execute_batch(
            "ALTER TABLE projects_wristbands DROP COLUMN archived;
             DELETE FROM schema_migrations WHERE module = 'projects' AND version = 5;",
        )
        .unwrap();
        let applied = migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].module, "projects");
        assert_eq!(applied[0].version, 5);
    }
    {
        let conn = state.lock_db().unwrap();
        let projects = Projects::new(&conn, &SystemClock);
        assert!(!projects.get_wristband(&band).unwrap().archived);
        projects.set_wristband_archived(&band, true).unwrap();
        projects.set_wristband_archived(&band, true).unwrap();
        assert!(projects.get_wristband(&band).unwrap().archived);
        assert_eq!(
            projects.get_project(&project_id).unwrap().wristband_count,
            0
        );
        let edited = projects
            .update_wristband(
                &band,
                WristbandInput {
                    name: "Admission updated".into(),
                    description: "Gate A".into(),
                    category: "Day".into(),
                    material: "Tyvek".into(),
                    quantity: 2,
                    security_cut: SecurityCutDto::Left,
                },
            )
            .unwrap();
        assert!(edited.archived);
        assert_eq!(edited.name, "Admission updated");
    }
    let archived = dashboard::overview(&state, 0).unwrap();
    assert_eq!(
        (archived.active_projects, archived.wristbands_in_progress),
        (0, 0)
    );
    assert!(archived.material_days.is_empty());
    {
        let conn = state.lock_db().unwrap();
        let projects = Projects::new(&conn, &SystemClock);
        assert_eq!(
            projects.list_wristbands(Some(&project_id)).unwrap().len(),
            1
        );
        projects.set_wristband_archived(&band, false).unwrap();
        assert!(!projects.get_wristband(&band).unwrap().archived);
        assert_eq!(
            projects.get_project(&project_id).unwrap().wristband_count,
            1
        );
    }
    let active = dashboard::overview(&state, 0).unwrap();
    assert_eq!(
        (active.active_projects, active.wristbands_in_progress),
        (1, 1)
    );
    assert_eq!(active.material_days.len(), 1);
}

#[test]
fn sheet_three_is_identical_after_print_transfer_and_full_restore() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = new_studio(&root.join("operator"));
    let (project, band) = prepare_batch(&source, 65);
    let run = generate::generate(
        &source,
        &band,
        root.to_str().unwrap(),
        ScopeDto::All,
        None,
        false,
        &|_| {},
    )
    .unwrap();
    let codes = issued(&source, &band);
    assert_eq!(codes.len(), 65);
    assert_eq!(codes[0], "000123");
    let csv = fs::read_to_string(run.data_path.unwrap()).unwrap();
    let csv_codes: Vec<_> = csv
        .lines()
        .skip(1)
        .map(|line| line.split_once(',').unwrap().0)
        .collect();
    assert_eq!(csv_codes, codes);
    let batch = fs::read(run.pdf_path).unwrap();
    assert_eq!(inspect_pdf(&batch).unwrap().page_count, 3);
    let original = HayroRasterizer.render_png(&batch, 2, 1200).unwrap().png;
    assert!(original != HayroRasterizer.render_png(&batch, 1, 1200).unwrap().png);
    let runs = history::export_history(&source).unwrap();
    let registry = history::search_codes(&source, "000123").unwrap();
    Projects::new(&source.lock_db().unwrap(), &SystemClock)
        .set_project_archived(&project, true)
        .unwrap();
    assert_eq!(history::export_history(&source).unwrap(), runs);
    assert_eq!(history::search_codes(&source, "000123").unwrap(), registry);
    check_third_sheet(&source, &band, &root.join("reprint"), &original, &codes);

    let portable = root.join("Friday.kemxtri");
    project_file::export(&source, &project, &portable).unwrap();
    let moved = new_studio(&root.join("other-pc"));
    assert!(!project_file::inspect(&moved, &portable).unwrap().exists);
    assert_eq!(
        project_file::import(&moved, &portable, false)
            .unwrap()
            .project_id,
        project
    );
    assert!(project_file::inspect(&moved, &portable).unwrap().exists);
    assert!(matches!(
        project_file::import(&moved, &portable, false),
        Err(CommandError::Conflict { .. })
    ));
    project_file::import(&moved, &portable, true).unwrap();
    check_third_sheet(
        &moved,
        &band,
        &root.join("moved-reprint"),
        &original,
        &codes,
    );

    let archive = root.join("operator-backup.zip");
    backup::backup_now(&source, &archive).unwrap();
    let restored = new_studio(&root.join("restored"));
    backup::inspect(&restored, &archive).unwrap();
    backup::restore(&restored, &archive).unwrap();
    check_third_sheet(
        &restored,
        &band,
        &root.join("restored-reprint"),
        &original,
        &codes,
    );
    for state in [&moved, &restored] {
        assert!(
            Projects::new(&state.lock_db().unwrap(), &SystemClock)
                .get_project(&project)
                .unwrap()
                .archived
        );
    }
}

#[test]
fn first_print_rejects_edits_during_render_and_can_be_retried() {
    let temp = tempfile::tempdir().unwrap();
    let state = new_studio(&temp.path().join("operator"));
    let (_, band) = prepare_batch(&state, 2);
    let target = temp.path().join("print");
    fs::create_dir(&target).unwrap();
    let folder = target.to_str().unwrap();
    let failed = generate::generate(&state, &band, folder, ScopeDto::All, None, false, &|_| {
        let mut elements =
            canvas::presets(&state, &band, canvas::PresetDto::QrPanel, "Code", false).unwrap();
        elements[0].x_mm += 1.0;
        canvas::save(&state, &band, elements).unwrap();
    });
    assert!(
        matches!(failed, Err(CommandError::Conflict { text, .. }) if text.key == "print.inputsChanged")
    );
    assert!(generate::plan(&state, &band).unwrap().latest.is_none());
    assert!(!dataset::data(&state, &band).unwrap().locked);
    assert_eq!(fs::read_dir(target.as_path()).unwrap().count(), 0);
    assert!(
        PathBuf::from(
            generate::generate(&state, &band, folder, ScopeDto::All, None, false, &|_| {})
                .unwrap()
                .pdf_path
        )
        .is_file()
    );
}

fn check_cell_error(error: CommandError, key: &str, row: u32) {
    let CommandError::Validation { text, .. } = error else {
        panic!("expected cell validation, got {error:?}")
    };
    assert_eq!(text.key, key);
    assert_eq!(text.params["column"], ParamDto::Text("Code".into()));
    assert_eq!(text.params["row"], ParamDto::Number(row.into()));
}

#[test]
fn invalid_identity_is_rejected_at_binding_and_import_without_partial_changes() {
    let temp = tempfile::tempdir().unwrap();
    let state = new_studio(temp.path());
    let (_, band) = project_and_band(&state);
    import_csv(&state, &band, "000123,A\n000124,000123").unwrap();
    let draft = canvas::presets(&state, &band, canvas::PresetDto::QrPanel, "Code", false).unwrap();
    let duplicate = canvas::presets_for_draft(
        &state,
        &band,
        canvas::PresetDto::QrPanel,
        "Note",
        false,
        &draft,
    )
    .unwrap_err();
    let CommandError::Validation { text, .. } = duplicate else {
        panic!("expected a duplicate identity")
    };
    assert_eq!(text.key, "print.duplicateCode");
    assert_eq!(text.params["column"], ParamDto::Text("Note".into()));
    assert_eq!(text.params["row"], ParamDto::Number(2.0));
    import_csv(&state, &band, "000123,!Note\n+124,!Note").unwrap();
    check_cell_error(
        canvas::presets(&state, &band, canvas::PresetDto::QrPanel, " code ", false).unwrap_err(),
        "print.codePrefix",
        2,
    );
    import_csv(&state, &band, "000123,!Note\n000124,!Note").unwrap();
    let elements =
        canvas::presets(&state, &band, canvas::PresetDto::QrPanel, "Code", false).unwrap();
    canvas::save(&state, &band, elements).unwrap();
    for (bad, key) in [
        ("000123", "print.duplicateCode"),
        ("!125", "print.codePrefix"),
        ("", "print.codePrefix"),
    ] {
        check_cell_error(
            import_csv(&state, &band, &format!("000123,!Note\n{bad},!Note")).unwrap_err(),
            key,
            2,
        );
        assert_eq!(issued(&state, &band), ["000123", "000124"]);
        assert!(
            dataset::csv(&state, &band)
                .unwrap()
                .contains("000124,!Note")
        );
    }
}

#[test]
fn legacy_codes_can_be_reprinted_without_issuing_them_again() {
    use kemxtri_export::{Exports, RunInput};
    use kemxtri_merge::{CutDto, Layouts};
    let temp = tempfile::tempdir().unwrap();
    let state = new_studio(&temp.path().join("old-project"));
    let (project, band) = prepare_batch(&state, 1);
    // Recreate the stored state of a run made before leading punctuation was rejected.
    canvas::save(&state, &band, Vec::new()).unwrap();
    import_csv(&state, &band, "#123,!Admission").unwrap();
    {
        let conn = state.lock_db().unwrap();
        let tx = conn.unchecked_transaction().unwrap();
        let layouts = Layouts::new(&tx, &SystemClock);
        layouts
            .save(&band, layouts.qr_panel_preset(CutDto::Left, "Code"))
            .unwrap();
        kemxtri_host::workflows::codes::note_entered(&tx, &band).unwrap();
        kemxtri_dataset::Datasets::new(&tx, &SystemClock)
            .lock(&band)
            .unwrap();
        Exports::new(&tx, &SystemClock)
            .record(RunInput {
                project_id: project,
                wristband_id: band.clone(),
                scope: ScopeDto::All,
                first_sheet: 1,
                last_sheet: 1,
                first_row: 1,
                last_row: 1,
            })
            .unwrap();
        tx.commit().unwrap();
    }
    let folder = temp.path().to_str().unwrap();
    check_cell_error(
        generate::generate(&state, &band, folder, ScopeDto::All, None, false, &|_| {}).unwrap_err(),
        "print.codePrefix",
        1,
    );
    check_cell_error(
        dataset::csv(&state, &band).unwrap_err(),
        "print.codePrefix",
        1,
    );
    let copy = generate::generate(
        &state,
        &band,
        folder,
        ScopeDto::Reprint,
        Some(generate::SheetRangeDto { first: 1, last: 1 }),
        false,
        &|_| {},
    )
    .unwrap();
    assert!(copy.data_path.is_none());
    assert_eq!(
        inspect_pdf(&fs::read(copy.pdf_path).unwrap())
            .unwrap()
            .page_count,
        1
    );
    assert_eq!(issued(&state, &band), ["#123"]);
}

#[test]
fn retired_module_in_an_operators_backup_remains_restorable() {
    let temp = tempfile::tempdir().unwrap();
    let source = new_studio(&temp.path().join("old-db"));
    source
        .lock_db()
        .unwrap()
        .execute(
            "INSERT INTO schema_migrations VALUES ('inventory', 1, 10)",
            [],
        )
        .unwrap();
    let path = temp.path().join("old-backup.zip");
    backup::backup_now(&source, &path).unwrap();
    let restored = new_studio(&temp.path().join("fresh-db"));
    backup::inspect(&restored, &path).unwrap();
    backup::restore(&restored, &path).unwrap();
    assert_eq!(
        restored
            .lock_db()
            .unwrap()
            .query_row(
                "SELECT version FROM schema_migrations WHERE module='inventory'",
                [],
                |r| r.get::<_, u32>(0)
            )
            .unwrap(),
        1
    );
}

#[test]
fn restoring_an_older_backup_keeps_codes_from_later_wristbands_reserved() {
    let temp = tempfile::tempdir().unwrap();
    let state = new_studio(temp.path());
    let archive = temp.path().join("before-print.zip");
    backup::backup_now(&state, &archive).unwrap();
    let (_, previous_band) = prepare_batch(&state, 1);
    generate::generate(
        &state,
        &previous_band,
        temp.path().to_str().unwrap(),
        ScopeDto::All,
        None,
        false,
        &|_| {},
    )
    .unwrap();
    backup::inspect(&state, &archive).unwrap();
    backup::restore(&state, &archive).unwrap();
    let (_, next_band) = project_and_band(&state);
    import_csv(&state, &next_band, "000123,!Admission").unwrap();
    check_cell_error(
        canvas::presets(
            &state,
            &next_band,
            canvas::PresetDto::QrPanel,
            "Code",
            false,
        )
        .unwrap_err(),
        "print.otherOwner",
        1,
    );
    let conn = state.lock_db().unwrap();
    let status = conn
        .query_row(
            "SELECT status FROM dataset_issued_codes WHERE code = '000123' AND wristband_id = ?1",
            [&previous_band],
            |r| r.get::<_, String>(0),
        )
        .unwrap();
    assert_eq!(status, "retired");
}
