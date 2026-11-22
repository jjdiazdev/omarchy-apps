//! Local transcript history (contracts §11). File `history.json`, mode `0600`,
//! newest first, trimmed to `historyLimit`; `historyLimit = 0` stores nothing.
//! Validation follows Android `isHistoryEntry` (`src/data/schemas.ts` @ v1.4.0).

use std::fs;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::atomic::{quarantine, write_private};
use super::paths::Paths;
use super::settings::SettingsError;

pub const MODEL: &str = "deepgram/nova-3";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Typed,
    Clipboard,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub created_at: String,
    pub text: String,
    pub language: String,
    pub model: String,
    pub duration_ms: u64,
    pub outcome: Outcome,
}

impl Entry {
    /// New entry stamped now, with a random UUID v4.
    pub fn new(text: &str, language: &str, duration_ms: u64, outcome: Outcome) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            created_at: now_iso(),
            text: text.to_string(),
            language: language.to_string(),
            model: MODEL.to_string(),
            duration_ms,
            outcome,
        }
    }
}

/// Read all valid entries, newest first. Invalid entries are dropped; an
/// unreadable file is moved aside and an empty history is returned.
pub fn load(paths: &Paths) -> Vec<Entry> {
    let file = paths.history_file();
    let Ok(text) = fs::read_to_string(&file) else {
        return Vec::new();
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Array(items)) => items
            .into_iter()
            .filter_map(|v| serde_json::from_value::<Entry>(v).ok())
            .filter(|e| !e.id.is_empty())
            .collect(),
        _ => {
            let _ = quarantine(&file);
            Vec::new()
        }
    }
}

fn store(paths: &Paths, entries: &[Entry]) -> Result<(), SettingsError> {
    let file = paths.history_file();
    let mut text = serde_json::to_string_pretty(entries).unwrap_or_else(|_| "[]".into());
    text.push('\n');
    write_private(&file, text.as_bytes()).map_err(|source| SettingsError::Io {
        path: file.display().to_string(),
        source,
    })
}

/// Add an entry at the top and trim to `limit`. With `limit = 0` nothing is
/// stored (and any existing history is left untouched).
pub fn add(paths: &Paths, entry: Entry, limit: u32) -> Result<(), SettingsError> {
    if limit == 0 {
        return Ok(());
    }
    let mut all = load(paths);
    all.insert(0, entry);
    all.truncate(limit as usize);
    store(paths, &all)
}

/// Entry number `n` (1 = newest).
pub fn get(paths: &Paths, n: usize) -> Option<Entry> {
    n.checked_sub(1)
        .and_then(|i| load(paths).into_iter().nth(i))
}

/// Delete entry number `n` (1 = newest). Returns the removed entry.
pub fn delete(paths: &Paths, n: usize) -> Result<Option<Entry>, SettingsError> {
    let mut all = load(paths);
    let Some(i) = n.checked_sub(1).filter(|i| *i < all.len()) else {
        return Ok(None);
    };
    let removed = all.remove(i);
    store(paths, &all)?;
    Ok(Some(removed))
}

/// Remove every entry. Returns how many were removed.
pub fn clear(paths: &Paths) -> Result<usize, SettingsError> {
    let n = load(paths).len();
    store(paths, &[])?;
    Ok(n)
}

/// Current UTC time as ISO-8601 (`2026-11-21T12:34:56Z`).
pub fn now_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    iso_from_unix(secs)
}

/// Unix seconds → ISO-8601 UTC (Howard Hinnant's civil-from-days algorithm).
pub fn iso_from_unix(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str) -> Entry {
        Entry::new(text, "es", 1200, Outcome::Typed)
    }

    fn paths() -> (tempfile::TempDir, Paths) {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::under(t.path());
        (t, p)
    }

    #[test]
    fn iso_dates() {
        assert_eq!(iso_from_unix(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_from_unix(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso_from_unix(1_795_219_200), "2026-11-21T00:00:00Z");
    }

    #[test]
    fn newest_first_and_trimmed() {
        let (_t, p) = paths();
        for i in 0..5 {
            add(&p, entry(&format!("t{i}")), 3).unwrap();
        }
        let all = load(&p);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].text, "t4");
        assert_eq!(all[2].text, "t2");
    }

    #[test]
    fn zero_limit_stores_nothing() {
        let (_t, p) = paths();
        add(&p, entry("x"), 0).unwrap();
        assert!(load(&p).is_empty());
        assert!(!p.history_file().exists());
    }

    #[test]
    fn get_and_delete_by_number() {
        let (_t, p) = paths();
        add(&p, entry("old"), 10).unwrap();
        add(&p, entry("new"), 10).unwrap();
        assert_eq!(get(&p, 1).unwrap().text, "new");
        assert!(get(&p, 0).is_none() && get(&p, 3).is_none());
        assert_eq!(delete(&p, 2).unwrap().unwrap().text, "old");
        assert!(delete(&p, 5).unwrap().is_none());
        assert_eq!(load(&p).len(), 1);
    }

    #[test]
    fn clear_counts() {
        let (_t, p) = paths();
        add(&p, entry("a"), 10).unwrap();
        add(&p, entry("b"), 10).unwrap();
        assert_eq!(clear(&p).unwrap(), 2);
        assert!(load(&p).is_empty());
    }

    #[test]
    fn invalid_entries_dropped_and_corrupt_file_quarantined() {
        let (_t, p) = paths();
        fs::create_dir_all(&p.data).unwrap();
        let good = serde_json::to_value(entry("ok")).unwrap();
        fs::write(
            p.history_file(),
            serde_json::to_string(&serde_json::json!([good, {"id": "x"}, 3])).unwrap(),
        )
        .unwrap();
        assert_eq!(load(&p).len(), 1);
        fs::write(p.history_file(), "not json").unwrap();
        assert!(load(&p).is_empty());
        assert!(!p.history_file().exists());
    }
}
