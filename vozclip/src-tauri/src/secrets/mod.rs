//! Deepgram API key in the Secret Service (ADR-0007, Phase 00 S4).
//!
//! Item: service `vozclip`, username `deepgram-api-key`, stored in
//! VozClip's **own collection** (`target` = `vozclip`, fix v1.0.1) so
//! another application breaking the shared default keyring cannot hide it.
//! Keys stored by v1.0.0 (default collection, no `target`) are still read and
//! moved by `set` / `migrate`. Reads never create a collection. The key never
//! reaches the webview, logs or `Debug` output (guardrails 1 and 5).
//!
//! The zbus store blocks on its own runtime: call these functions from a
//! plain thread (or `spawn_blocking`), never directly inside an async task.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::errors::ErrorCode;

pub const SERVICE: &str = "vozclip";
pub const ACCOUNT: &str = "deepgram-api-key";
/// Label of VozClip's own collection (`target` modifier of the store).
pub const TARGET: &str = "vozclip";

/// A non-empty, trimmed API key. `Debug` never shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// Trim and validate a key typed by the user.
    pub fn new(raw: &str) -> Result<Self, SecretError> {
        let k = raw.trim();
        if k.is_empty() || k.chars().any(char::is_whitespace) {
            return Err(SecretError::Invalid);
        }
        Ok(Self(k.to_string()))
    }

    /// The secret itself — only for the Authorization header and the store.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// `••••••••abcd`: eight bullets and the last four characters (all bullets
    /// when the key is shorter than eight characters).
    pub fn masked(&self) -> String {
        let chars: Vec<char> = self.0.chars().collect();
        let bullets = "•".repeat(8);
        if chars.len() < 8 {
            return bullets;
        }
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("{bullets}{tail}")
    }
}

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApiKey(***)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SecretError {
    #[error("the keyring is locked")]
    Locked,
    #[error("could not access the keyring: {0}")]
    Unavailable(String),
    #[error("could not read the system keyring ({})", .0.join(", "))]
    Unreadable(Vec<String>),
    #[error("the API key is empty or contains spaces")]
    Invalid,
}

impl SecretError {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Locked => ErrorCode::KeyringLocked,
            Self::Unavailable(_) => ErrorCode::KeyringUnavailable,
            Self::Unreadable(_) => ErrorCode::KeyringUnreadable,
            Self::Invalid => ErrorCode::InvalidInput,
        }
    }
}

/// Where the key was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    /// VozClip's own collection (v1.0.1+).
    Own,
    /// The shared default collection (stored by v1.0.0).
    Legacy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Migration {
    Moved,
    AlreadyOwn,
    NoKey,
}

/// Primitive operations of a key store; the provided methods hold the
/// lookup, migration and "keyring unreadable" logic shared by every store.
pub trait SecretStore: Send + Sync {
    fn get_own(&self) -> Result<Option<ApiKey>, SecretError>;
    fn get_legacy(&self) -> Result<Option<ApiKey>, SecretError>;
    /// May create VozClip's collection (the Secret Service asks for a password).
    fn set_own(&self, key: &ApiKey) -> Result<(), SecretError>;
    fn delete_own(&self) -> Result<bool, SecretError>;
    fn delete_legacy(&self) -> Result<bool, SecretError>;
    /// Keyring files the Secret Service did not load (`None` = unknown).
    fn unloaded_keyrings(&self) -> Option<Vec<String>> {
        None
    }

    /// The key and where it is: own collection first, then the legacy item.
    fn locate(&self) -> Result<Option<(ApiKey, Location)>, SecretError> {
        if let Some(k) = self.get_own()? {
            return Ok(Some((k, Location::Own)));
        }
        Ok(self.get_legacy()?.map(|k| (k, Location::Legacy)))
    }

    /// The key. When there is none but a keyring file failed to load, the key
    /// may still exist: report `Unreadable` instead of "no key".
    fn get(&self) -> Result<Option<ApiKey>, SecretError> {
        match self.locate()? {
            Some((k, _)) => Ok(Some(k)),
            None => match self.unloaded_keyrings() {
                Some(files) if !files.is_empty() => Err(SecretError::Unreadable(files)),
                _ => Ok(None),
            },
        }
    }

    /// Store in the own collection, then remove a v1.0.0 item (best effort).
    fn set(&self, key: &ApiKey) -> Result<(), SecretError> {
        self.set_own(key)?;
        let _ = self.delete_legacy();
        Ok(())
    }

    /// Remove the key from both places. `true` when something was removed.
    fn delete(&self) -> Result<bool, SecretError> {
        let own = self.delete_own()?;
        let legacy = self.delete_legacy()?;
        Ok(own || legacy)
    }

    /// Move a v1.0.0 key into the own collection without retyping it.
    fn migrate(&self) -> Result<Migration, SecretError> {
        match self.locate()? {
            Some((_, Location::Own)) => Ok(Migration::AlreadyOwn),
            Some((k, Location::Legacy)) => {
                self.set(&k)?;
                Ok(Migration::Moved)
            }
            None => Ok(Migration::NoKey),
        }
    }
}

/// The Secret Service (gnome-keyring on Omarchy).
pub struct KeyringStore {
    service: String,
    account: String,
    target: String,
}

impl Default for KeyringStore {
    fn default() -> Self {
        Self::with_entry(SERVICE, ACCOUNT, TARGET)
    }
}

static STORE_INIT: OnceLock<Result<(), SecretError>> = OnceLock::new();

fn map(e: keyring_core::Error) -> SecretError {
    match e {
        keyring_core::Error::NoStorageAccess(_) => SecretError::Locked,
        keyring_core::Error::PlatformFailure(p) => SecretError::Unavailable(p.to_string()),
        other => SecretError::Unavailable(other.to_string()),
    }
}

fn read(entry: keyring_core::Entry) -> Result<Option<ApiKey>, SecretError> {
    match entry.get_password() {
        Ok(p) => Ok(ApiKey::new(&p).ok()),
        Err(keyring_core::Error::NoEntry) => Ok(None),
        Err(e) => Err(map(e)),
    }
}

impl KeyringStore {
    /// Another item (tests use their own service so they never touch the key).
    pub fn with_entry(service: &str, account: &str, target: &str) -> Self {
        Self {
            service: service.to_string(),
            account: account.to_string(),
            target: target.to_string(),
        }
    }

    fn init() -> Result<(), SecretError> {
        STORE_INIT
            .get_or_init(|| {
                zbus_secret_service_keyring_store::Store::new()
                    .map(|store| keyring_core::set_default_store(store))
                    .map_err(map)
            })
            .clone()
    }

    fn own(&self) -> Result<keyring_core::Entry, SecretError> {
        Self::init()?;
        let modifiers = HashMap::from([("target", self.target.as_str())]);
        keyring_core::Entry::new_with_modifiers(&self.service, &self.account, &modifiers)
            .map_err(map)
    }

    /// v1.0.0 items: service + username **without** a `target` attribute. A
    /// search without `target` also matches the own item, so every match is
    /// checked and own items are never returned (or deleted) from here.
    fn legacy_items(&self) -> Result<Vec<keyring_core::Entry>, SecretError> {
        Self::init()?;
        let entry = keyring_core::Entry::new(&self.service, &self.account).map_err(map)?;
        let candidates = match entry.get_attributes() {
            Ok(_) => vec![entry],
            Err(keyring_core::Error::NoEntry) => return Ok(Vec::new()),
            Err(keyring_core::Error::Ambiguous(entries)) => entries,
            Err(e) => return Err(map(e)),
        };
        Ok(candidates
            .into_iter()
            .filter(|e| e.get_attributes().is_ok_and(|a| !a.contains_key("target")))
            .collect())
    }
}

impl SecretStore for KeyringStore {
    fn get_own(&self) -> Result<Option<ApiKey>, SecretError> {
        read(self.own()?)
    }

    fn get_legacy(&self) -> Result<Option<ApiKey>, SecretError> {
        Ok(self
            .legacy_items()?
            .into_iter()
            .find_map(|e| e.get_password().ok())
            .and_then(|p| ApiKey::new(&p).ok()))
    }

    fn set_own(&self, key: &ApiKey) -> Result<(), SecretError> {
        self.own()?.set_password(key.expose()).map_err(map)
    }

    fn delete_own(&self) -> Result<bool, SecretError> {
        match self.own()?.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring_core::Error::NoEntry) => Ok(false),
            Err(e) => Err(map(e)),
        }
    }

    fn delete_legacy(&self) -> Result<bool, SecretError> {
        let items = self.legacy_items()?;
        let removed = !items.is_empty();
        for e in items {
            e.delete_credential().map_err(map)?;
        }
        Ok(removed)
    }

    fn unloaded_keyrings(&self) -> Option<Vec<String>> {
        let dir = crate::platform::keyring_health::keyrings_dir()?;
        crate::platform::keyring_health::unloaded(&crate::platform::SystemRunner, &dir)
    }
}

/// In-memory store for tests: own item, legacy item, and simulated unloaded
/// keyring files.
#[derive(Default)]
pub struct MemoryStore {
    own: Mutex<Option<String>>,
    legacy: Mutex<Option<String>>,
    unloaded: Mutex<Vec<String>>,
}

fn slot(
    m: &Mutex<Option<String>>,
) -> Result<std::sync::MutexGuard<'_, Option<String>>, SecretError> {
    m.lock()
        .map_err(|_| SecretError::Unavailable("lock".into()))
}

impl MemoryStore {
    pub fn with_legacy(key: &str) -> Self {
        let s = Self::default();
        if let Ok(mut l) = s.legacy.lock() {
            *l = Some(key.to_string());
        }
        s
    }

    pub fn with_unloaded(files: &[&str]) -> Self {
        let s = Self::default();
        if let Ok(mut u) = s.unloaded.lock() {
            *u = files.iter().map(|f| f.to_string()).collect();
        }
        s
    }
}

impl SecretStore for MemoryStore {
    fn get_own(&self) -> Result<Option<ApiKey>, SecretError> {
        Ok(slot(&self.own)?
            .as_deref()
            .and_then(|k| ApiKey::new(k).ok()))
    }
    fn get_legacy(&self) -> Result<Option<ApiKey>, SecretError> {
        Ok(slot(&self.legacy)?
            .as_deref()
            .and_then(|k| ApiKey::new(k).ok()))
    }
    fn set_own(&self, key: &ApiKey) -> Result<(), SecretError> {
        *slot(&self.own)? = Some(key.expose().into());
        Ok(())
    }
    fn delete_own(&self) -> Result<bool, SecretError> {
        Ok(slot(&self.own)?.take().is_some())
    }
    fn delete_legacy(&self) -> Result<bool, SecretError> {
        Ok(slot(&self.legacy)?.take().is_some())
    }
    fn unloaded_keyrings(&self) -> Option<Vec<String>> {
        self.unloaded.lock().ok().map(|u| u.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_is_trimmed_and_validated() {
        assert_eq!(ApiKey::new("  abc123  ").unwrap().expose(), "abc123");
        assert_eq!(ApiKey::new("   "), Err(SecretError::Invalid));
        assert_eq!(ApiKey::new("ab cd"), Err(SecretError::Invalid));
    }

    #[test]
    fn mask_shows_last_four_only() {
        assert_eq!(
            ApiKey::new("0123456789abcd").unwrap().masked(),
            "••••••••abcd"
        );
        assert_eq!(ApiKey::new("short").unwrap().masked(), "••••••••");
    }

    #[test]
    fn debug_never_leaks() {
        let k = ApiKey::new("super-secret-value").unwrap();
        assert_eq!(format!("{k:?}"), "ApiKey(***)");
        assert!(!format!("{:?}", Some(k)).contains("secret"));
    }

    #[test]
    fn memory_store_round_trip() {
        let s = MemoryStore::default();
        assert_eq!(s.get().unwrap(), None);
        s.set(&ApiKey::new("k1234567890").unwrap()).unwrap();
        assert_eq!(s.get().unwrap().unwrap().expose(), "k1234567890");
        assert!(s.delete().unwrap());
        assert!(!s.delete().unwrap());
    }

    #[test]
    fn legacy_key_is_read_and_moved_by_set_or_migrate() {
        let s = MemoryStore::with_legacy("dg-legacy-1234");
        let (k, loc) = s.locate().unwrap().unwrap();
        assert_eq!((k.expose(), loc), ("dg-legacy-1234", Location::Legacy));
        assert_eq!(s.migrate().unwrap(), Migration::Moved);
        assert_eq!(s.locate().unwrap().unwrap().1, Location::Own);
        assert_eq!(s.get_legacy().unwrap(), None);
        assert_eq!(s.migrate().unwrap(), Migration::AlreadyOwn);
        assert_eq!(MemoryStore::default().migrate().unwrap(), Migration::NoKey);
        let t = MemoryStore::with_legacy("dg-old-00000");
        t.set(&ApiKey::new("dg-new-11111").unwrap()).unwrap();
        assert_eq!(t.get_legacy().unwrap(), None);
        assert_eq!(t.get().unwrap().unwrap().expose(), "dg-new-11111");
    }

    #[test]
    fn delete_removes_both_places() {
        let s = MemoryStore::with_legacy("dg-legacy-1234");
        s.set_own(&ApiKey::new("dg-own-5678").unwrap()).unwrap();
        assert!(s.delete().unwrap());
        assert_eq!(s.locate().unwrap(), None);
        assert!(!s.delete().unwrap());
    }

    #[test]
    fn missing_key_with_unloaded_keyring_is_unreadable() {
        let s = MemoryStore::with_unloaded(&["Default_keyring.keyring"]);
        let e = s.get().unwrap_err();
        assert_eq!(e.code(), ErrorCode::KeyringUnreadable);
        assert!(e.to_string().contains("Default_keyring.keyring"));
        // A key that is readable wins over the health check.
        s.set_own(&ApiKey::new("dg-own-5678").unwrap()).unwrap();
        assert!(s.get().unwrap().is_some());
        assert_eq!(MemoryStore::default().get().unwrap(), None);
    }

    #[test]
    fn error_codes() {
        assert_eq!(SecretError::Locked.code(), ErrorCode::KeyringLocked);
        assert_eq!(
            SecretError::Unavailable("x".into()).code(),
            ErrorCode::KeyringUnavailable
        );
    }

    /// Real Secret Service, separate item: `cargo test -- --ignored real_keyring`.
    #[test]
    #[ignore]
    fn real_keyring_round_trip() {
        // target "default" keeps the test item in the default collection, so
        // the test never creates a collection (no password prompt).
        let s = KeyringStore::with_entry("vozclip-test", "round-trip", "default");
        let k = ApiKey::new("dummy-test-secret-1234").unwrap();
        s.set(&k).unwrap();
        assert_eq!(s.get().unwrap(), Some(k));
        assert!(s.delete().unwrap());
        assert_eq!(s.get().unwrap(), None);
    }

    /// Real Secret Service: a v1.0.0-style item is found as legacy, migrated,
    /// and only the legacy item is deleted (the search sees two items).
    /// `cargo test -- --ignored real_keyring_migration`.
    #[test]
    #[ignore]
    fn real_keyring_migration() {
        let (svc, acct) = ("vozclip-test", "migration");
        let s = KeyringStore::with_entry(svc, acct, "default");
        let _ = s.delete();
        KeyringStore::init().unwrap();
        keyring_core::Entry::new(svc, acct)
            .unwrap()
            .set_password("dummy-legacy-1234")
            .unwrap();
        assert_eq!(s.locate().unwrap().unwrap().1, Location::Legacy);
        assert_eq!(s.migrate().unwrap(), Migration::Moved);
        assert_eq!(s.get_legacy().unwrap(), None);
        let (k, loc) = s.locate().unwrap().unwrap();
        assert_eq!((k.expose(), loc), ("dummy-legacy-1234", Location::Own));
        // set() with no legacy item must not delete the own item.
        s.set(&ApiKey::new("dummy-own-5678").unwrap()).unwrap();
        assert_eq!(s.get_own().unwrap().unwrap().expose(), "dummy-own-5678");
        assert!(s.delete().unwrap());
        assert_eq!(s.locate().unwrap(), None);
    }
}
