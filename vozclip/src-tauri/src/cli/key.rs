//! `vozclip key …`: manage the Deepgram API key from the terminal.
//!
//! The pure functions below take a store and a validator so they are tested
//! with fakes; `run` only reads input and prints.

use std::io::{self, BufRead};
use std::process::ExitCode;

use super::args::KeyCommand;
use super::{Outcome, confirm};
use crate::secrets::{ApiKey, KeyringStore, Location, Migration, SecretError, SecretStore};
use crate::transcription::deepgram::{DeepgramClient, KeyCheck};

/// Checks a key against Deepgram.
pub trait KeyValidator {
    fn validate(&self, key: &ApiKey) -> KeyCheck;
}

/// Real validator: a small current-thread runtime around the async client.
pub struct DeepgramValidator;

impl KeyValidator for DeepgramValidator {
    fn validate(&self, key: &ApiKey) -> KeyCheck {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return KeyCheck::NoNetwork;
        };
        let Ok(client) = DeepgramClient::new() else {
            return KeyCheck::NoNetwork;
        };
        rt.block_on(client.validate_key(key.expose()))
    }
}

fn store_error(e: SecretError) -> Outcome {
    Outcome::fail(e.code().message(None))
}

pub fn set(raw: &str, verify: bool, store: &dyn SecretStore, v: &dyn KeyValidator) -> Outcome {
    let key = match ApiKey::new(raw) {
        Ok(k) => k,
        Err(_) => {
            return Outcome::fail("The API key is empty or contains spaces. It was not saved.");
        }
    };
    if verify {
        match v.validate(&key) {
            KeyCheck::Valid => {}
            KeyCheck::Invalid => {
                return Outcome::fail("Deepgram rejected this API key. It was not saved.");
            }
            KeyCheck::NoNetwork => {
                return Outcome::fail(
                    "Could not check the key (offline). It was not saved. \
                     Use --no-verify to save it anyway.",
                );
            }
            KeyCheck::Server(s) => {
                return Outcome::fail(format!(
                    "Deepgram answered HTTP {s} while checking the key. It was not saved. \
                     Use --no-verify to save it anyway."
                ));
            }
        }
    }
    match store.set(&key) {
        Ok(()) => Outcome::ok(format!("API key stored: {}", key.masked())),
        Err(e) => store_error(e),
    }
}

/// Shown before an operation that may create VozClip's own collection.
pub const NEW_COLLECTION_NOTICE: &str = "VozClip keeps the key in its own keyring ('vozclip'). \
The first time, the system asks for a password for that keyring: \
leave it empty so it unlocks by itself when you log in.";

/// True when storing will create the own collection (no own item yet).
pub fn needs_new_collection(store: &dyn SecretStore) -> bool {
    matches!(store.get_own(), Ok(None))
}

pub fn status(store: &dyn SecretStore) -> Outcome {
    match store.locate() {
        Ok(Some((k, Location::Own))) => Outcome::ok(format!("API key stored: {}", k.masked())),
        Ok(Some((k, Location::Legacy))) => Outcome::ok(format!(
            "API key stored: {} (in the shared keyring; move it to its own keyring with: vozclip key migrate)",
            k.masked()
        )),
        Ok(None) => match store.get() {
            Err(e) => store_error(e),
            _ => Outcome::fail("No API key. Set it up with: vozclip key set"),
        },
        Err(e) => store_error(e),
    }
}

pub fn migrate(store: &dyn SecretStore) -> Outcome {
    match store.migrate() {
        Ok(Migration::Moved) => Outcome::ok("API key moved to VozClip's own keyring."),
        Ok(Migration::AlreadyOwn) => {
            Outcome::ok("The API key is already in VozClip's own keyring.")
        }
        Ok(Migration::NoKey) => match store.get() {
            Err(e) => store_error(e),
            _ => Outcome::fail("No API key. Set it up with: vozclip key set"),
        },
        Err(e) => store_error(e),
    }
}

pub fn test(store: &dyn SecretStore, v: &dyn KeyValidator) -> Outcome {
    let key = match store.get() {
        Ok(Some(k)) => k,
        Ok(None) => return Outcome::fail("No API key. Set it up with: vozclip key set"),
        Err(e) => return store_error(e),
    };
    match v.validate(&key) {
        KeyCheck::Valid => Outcome::ok("The API key is valid."),
        KeyCheck::Invalid => {
            Outcome::fail("The API key is not valid. Change it with: vozclip key set")
        }
        KeyCheck::NoNetwork => Outcome::fail("Offline: could not check the API key."),
        KeyCheck::Server(s) => Outcome::fail(format!("Deepgram answered HTTP {s}. Try again.")),
    }
}

pub fn delete(store: &dyn SecretStore, confirmed: bool) -> Outcome {
    if !confirmed {
        return Outcome::ok("Nothing was deleted.");
    }
    match store.delete() {
        Ok(true) => Outcome::ok("API key deleted."),
        Ok(false) => Outcome::ok("There was no API key stored."),
        Err(e) => store_error(e),
    }
}

fn read_key(from_stdin: bool) -> io::Result<String> {
    if from_stdin {
        let mut line = String::new();
        io::stdin().lock().read_line(&mut line)?;
        Ok(line)
    } else {
        rpassword::prompt_password("Deepgram API key (input is hidden): ")
    }
}

pub fn run(cmd: KeyCommand) -> ExitCode {
    let store = KeyringStore::default();
    let outcome = match cmd {
        KeyCommand::Set { stdin, no_verify } => match read_key(stdin) {
            Ok(raw) => {
                if needs_new_collection(&store) {
                    println!("{NEW_COLLECTION_NOTICE}");
                }
                set(&raw, !no_verify, &store, &DeepgramValidator)
            }
            Err(e) => Outcome::fail(format!("Could not read the key: {e}")),
        },
        KeyCommand::Status => status(&store),
        KeyCommand::Migrate => {
            if matches!(store.locate(), Ok(Some((_, Location::Legacy)))) {
                println!("{NEW_COLLECTION_NOTICE}");
            }
            migrate(&store)
        }
        KeyCommand::Test => test(&store, &DeepgramValidator),
        KeyCommand::Delete(y) => {
            let ok = y.yes || confirm("Delete the stored API key?");
            delete(&store, ok)
        }
    };
    outcome.print()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::MemoryStore;

    struct Fake(KeyCheck);
    impl KeyValidator for Fake {
        fn validate(&self, _: &ApiKey) -> KeyCheck {
            self.0
        }
    }

    #[test]
    fn set_validates_before_storing() {
        let s = MemoryStore::default();
        let o = set("  dg-0123456789  \n", true, &s, &Fake(KeyCheck::Valid));
        assert!(o.ok && o.message.ends_with("••••••••6789"));
        assert_eq!(s.get().unwrap().unwrap().expose(), "dg-0123456789");
    }

    #[test]
    fn set_refuses_invalid_or_unverifiable_keys() {
        for check in [
            KeyCheck::Invalid,
            KeyCheck::NoNetwork,
            KeyCheck::Server(500),
        ] {
            let s = MemoryStore::default();
            let o = set("dg-0123456789", true, &s, &Fake(check));
            assert!(!o.ok, "{check:?}");
            assert_eq!(s.get().unwrap(), None);
        }
        let s = MemoryStore::default();
        assert!(!set("   ", true, &s, &Fake(KeyCheck::Valid)).ok);
    }

    #[test]
    fn no_verify_stores_without_network() {
        let s = MemoryStore::default();
        assert!(set("dg-0123456789", false, &s, &Fake(KeyCheck::NoNetwork)).ok);
        assert!(s.get().unwrap().is_some());
    }

    #[test]
    fn status_and_test() {
        let s = MemoryStore::default();
        assert!(!status(&s).ok);
        assert!(!test(&s, &Fake(KeyCheck::Valid)).ok);
        s.set(&ApiKey::new("dg-0123456789").unwrap()).unwrap();
        let st = status(&s);
        assert!(st.ok && !st.message.contains("dg-0123"));
        assert!(test(&s, &Fake(KeyCheck::Valid)).ok);
        assert!(!test(&s, &Fake(KeyCheck::Invalid)).ok);
    }

    #[test]
    fn status_and_migrate_report_the_location() {
        let s = MemoryStore::with_legacy("dg-legacy-1234");
        assert!(status(&s).message.contains("key migrate"));
        assert!(needs_new_collection(&s));
        assert_eq!(
            migrate(&s).message,
            "API key moved to VozClip's own keyring."
        );
        assert!(!status(&s).message.contains("shared keyring"));
        assert!(!needs_new_collection(&s));
        assert!(migrate(&s).message.contains("already"));
        assert!(!migrate(&MemoryStore::default()).ok);
    }

    #[test]
    fn unreadable_keyring_is_not_reported_as_missing_key() {
        let s = MemoryStore::with_unloaded(&["Default_keyring.keyring"]);
        let o = status(&s);
        assert!(!o.ok && o.message.contains("Could not read the system keyring"));
        assert!(
            test(&s, &Fake(KeyCheck::Valid))
                .message
                .contains("Could not read")
        );
    }

    #[test]
    fn delete_needs_confirmation() {
        let s = MemoryStore::default();
        s.set(&ApiKey::new("dg-0123456789").unwrap()).unwrap();
        delete(&s, false);
        assert!(s.get().unwrap().is_some());
        assert_eq!(delete(&s, true).message, "API key deleted.");
        assert_eq!(delete(&s, true).message, "There was no API key stored.");
    }
}
