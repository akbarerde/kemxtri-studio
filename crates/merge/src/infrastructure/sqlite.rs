//! [`LayoutRepository`] over a borrowed SQLite connection.

use rusqlite::{Connection, OptionalExtension, params};

use crate::application::dto::{ElementDto, GuideDto};
use crate::application::ports::{LayoutRecord, LayoutRepository};

/// The stored JSON shape. Rows saved before guides existed hold a bare
/// element array; those still read as a layout without guides.
#[derive(serde::Serialize, serde::Deserialize)]
struct StoredLayout {
    elements: Vec<ElementDto>,
    #[serde(default)]
    guides: Vec<GuideDto>,
}

pub(crate) struct SqliteLayoutRepository<'a>(&'a Connection);

impl<'a> SqliteLayoutRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self(conn)
    }
}

impl LayoutRepository for SqliteLayoutRepository<'_> {
    fn get(&self, wristband_id: &str) -> Result<Option<LayoutRecord>, String> {
        let row = self
            .0
            .query_row(
                "SELECT elements, saved_at_ms FROM merge_layouts WHERE wristband_id = ?1",
                [wristband_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        row.map(|(json, saved_at_ms)| {
            let stored: Result<StoredLayout, _> = serde_json::from_str(&json).or_else(|_| {
                serde_json::from_str::<Vec<ElementDto>>(&json).map(|elements| StoredLayout {
                    elements,
                    guides: Vec::new(),
                })
            });
            stored
                .map(|stored| LayoutRecord {
                    elements: stored.elements,
                    guides: stored.guides,
                    saved_at_ms,
                })
                .map_err(|e| format!("layout elements: {e}"))
        })
        .transpose()
    }

    fn put(&self, wristband_id: &str, record: &LayoutRecord) -> Result<(), String> {
        let json = serde_json::to_string(&StoredLayout {
            elements: record.elements.clone(),
            guides: record.guides.clone(),
        })
        .map_err(|e| e.to_string())?;
        self.0
            .execute(
                "INSERT INTO merge_layouts (wristband_id, elements, saved_at_ms)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT (wristband_id) DO UPDATE SET
                    elements = excluded.elements, saved_at_ms = excluded.saved_at_ms",
                params![wristband_id, json, record.saved_at_ms],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn remove(&self, wristband_id: &str) -> Result<(), String> {
        self.0
            .execute(
                "DELETE FROM merge_layouts WHERE wristband_id = ?1",
                [wristband_id],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}
