//! Schema steps for the `projects_` tables.
//!
//! `UNIQUE (project_id, name_key)` also serves lookups by `project_id`, so
//! no separate index is needed for it.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[
    (
        1,
        "CREATE TABLE projects_projects (
        id TEXT PRIMARY KEY NOT NULL,
        name TEXT NOT NULL,
        description TEXT NOT NULL,
        created_at_ms INTEGER NOT NULL,
        updated_at_ms INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE projects_wristbands (
        id TEXT PRIMARY KEY NOT NULL,
        project_id TEXT NOT NULL REFERENCES projects_projects(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        name_key TEXT NOT NULL,
        category TEXT NOT NULL,
        quantity INTEGER NOT NULL CHECK (quantity BETWEEN 1 AND 100000),
        security_cut TEXT NOT NULL CHECK (security_cut IN ('left', 'right')),
        qr_code INTEGER NOT NULL CHECK (qr_code IN (0, 1)),
        sequential_number INTEGER NOT NULL CHECK (sequential_number IN (0, 1)),
        status TEXT NOT NULL CHECK (status IN ('in_progress', 'ready_to_export', 'exported')),
        created_at_ms INTEGER NOT NULL,
        updated_at_ms INTEGER NOT NULL,
        UNIQUE (project_id, name_key)
    ) STRICT;",
    ),
    (
        2,
        "ALTER TABLE projects_wristbands ADD COLUMN description TEXT NOT NULL DEFAULT '';
    ALTER TABLE projects_wristbands ADD COLUMN material TEXT NOT NULL DEFAULT '';
    ALTER TABLE projects_wristbands DROP COLUMN qr_code;
    ALTER TABLE projects_wristbands DROP COLUMN sequential_number;",
    ),
    (
        3,
        // Organizer used to be overloaded into description; move it into its
        // own column so description can hold a real project description.
        "ALTER TABLE projects_projects ADD COLUMN organizer TEXT NOT NULL DEFAULT '';
    UPDATE projects_projects SET organizer = description, description = '';",
    ),
    (
        4,
        "ALTER TABLE projects_projects ADD COLUMN archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1));",
    ),
    (
        5,
        "ALTER TABLE projects_wristbands ADD COLUMN archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1));",
    ),
];
