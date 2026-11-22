//! Contract error codes (`docs/api/errors.md`) and their Spanish user messages.
//!
//! Messages adapted from VozClip src/shared/i18n/locales/es.ts (`errors`) and
//! src/transcription/messages.ts @ v1.4.0. Every message says what to do.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ErrorCode {
    #[serde(rename = "E_STORAGE")]
    Storage,
    #[serde(rename = "E_INVALID_INPUT")]
    InvalidInput,
    #[serde(rename = "E_KEYRING_UNAVAILABLE")]
    KeyringUnavailable,
    #[serde(rename = "E_KEYRING_LOCKED")]
    KeyringLocked,
    #[serde(rename = "E_KEYRING_UNREADABLE")]
    KeyringUnreadable,
    #[serde(rename = "E_MISSING_KEY")]
    MissingKey,
    #[serde(rename = "E_INVALID_KEY")]
    InvalidKey,
    #[serde(rename = "E_NO_DEVICE")]
    NoDevice,
    #[serde(rename = "E_MIC_BUSY")]
    MicBusy,
    #[serde(rename = "E_UNSUPPORTED_DEVICE")]
    UnsupportedDevice,
    #[serde(rename = "E_DEVICE_LOST")]
    DeviceLost,
    #[serde(rename = "E_MAX_DURATION")]
    MaxDuration,
    #[serde(rename = "E_NO_NETWORK")]
    NoNetwork,
    #[serde(rename = "E_TIMEOUT")]
    Timeout,
    #[serde(rename = "E_RATE_LIMITED")]
    RateLimited,
    #[serde(rename = "E_TOO_LARGE")]
    TooLarge,
    #[serde(rename = "E_SERVER")]
    Server,
    #[serde(rename = "E_NO_SPEECH")]
    NoSpeech,
    #[serde(rename = "E_DAEMON_UNAVAILABLE")]
    DaemonUnavailable,
    #[serde(rename = "E_BUSY")]
    Busy,
    #[serde(rename = "E_CLIPBOARD_UNAVAILABLE")]
    ClipboardUnavailable,
    #[serde(rename = "E_UNKNOWN")]
    Unknown,
}

pub const ALL: &[ErrorCode] = &[
    ErrorCode::Storage,
    ErrorCode::InvalidInput,
    ErrorCode::KeyringUnavailable,
    ErrorCode::KeyringLocked,
    ErrorCode::KeyringUnreadable,
    ErrorCode::MissingKey,
    ErrorCode::InvalidKey,
    ErrorCode::NoDevice,
    ErrorCode::MicBusy,
    ErrorCode::UnsupportedDevice,
    ErrorCode::DeviceLost,
    ErrorCode::MaxDuration,
    ErrorCode::NoNetwork,
    ErrorCode::Timeout,
    ErrorCode::RateLimited,
    ErrorCode::TooLarge,
    ErrorCode::Server,
    ErrorCode::NoSpeech,
    ErrorCode::DaemonUnavailable,
    ErrorCode::Busy,
    ErrorCode::ClipboardUnavailable,
    ErrorCode::Unknown,
];

impl ErrorCode {
    /// The `E_…` string of the contract.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Storage => "E_STORAGE",
            Self::InvalidInput => "E_INVALID_INPUT",
            Self::KeyringUnavailable => "E_KEYRING_UNAVAILABLE",
            Self::KeyringLocked => "E_KEYRING_LOCKED",
            Self::KeyringUnreadable => "E_KEYRING_UNREADABLE",
            Self::MissingKey => "E_MISSING_KEY",
            Self::InvalidKey => "E_INVALID_KEY",
            Self::NoDevice => "E_NO_DEVICE",
            Self::MicBusy => "E_MIC_BUSY",
            Self::UnsupportedDevice => "E_UNSUPPORTED_DEVICE",
            Self::DeviceLost => "E_DEVICE_LOST",
            Self::MaxDuration => "E_MAX_DURATION",
            Self::NoNetwork => "E_NO_NETWORK",
            Self::Timeout => "E_TIMEOUT",
            Self::RateLimited => "E_RATE_LIMITED",
            Self::TooLarge => "E_TOO_LARGE",
            Self::Server => "E_SERVER",
            Self::NoSpeech => "E_NO_SPEECH",
            Self::DaemonUnavailable => "E_DAEMON_UNAVAILABLE",
            Self::Busy => "E_BUSY",
            Self::ClipboardUnavailable => "E_CLIPBOARD_UNAVAILABLE",
            Self::Unknown => "E_UNKNOWN",
        }
    }

    /// Spanish message for the user. `retry_after_s` only matters for
    /// `RateLimited`.
    pub fn message(self, retry_after_s: Option<u32>) -> String {
        let s = match self {
            Self::Storage => {
                "Could not save VozClip data. Check free disk space and the permissions of ~/.config and ~/.local."
            }
            Self::InvalidInput => "Invalid value. Check the command with --help.",
            Self::KeyringUnavailable => {
                "Could not access the keyring (Secret Service). Check that gnome-keyring is running."
            }
            Self::KeyringLocked => "The keyring is locked. Unlock it and try again.",
            Self::KeyringUnreadable => {
                "Could not read the system keyring. Your API key may still be stored; run: vozclip doctor"
            }
            Self::MissingKey => "Set up your Deepgram API key: vozclip key set",
            Self::InvalidKey => "Deepgram rejected your API key. Change it with: vozclip key set",
            Self::NoDevice => "No microphone available. Connect one and try again.",
            Self::MicBusy => "Another app is using the microphone. Close it and try again.",
            Self::UnsupportedDevice => {
                "The microphone does not support 16 kHz mono. Pick another one with: vozclip devices"
            }
            Self::DeviceLost => {
                "The microphone was lost while recording. Reconnect it and try again."
            }
            Self::MaxDuration => "The maximum recording length was reached.",
            Self::NoNetwork => "No internet connection. Check the network and try again.",
            Self::Timeout => "Deepgram took too long to answer. Try again.",
            Self::RateLimited => {
                return match retry_after_s {
                    Some(s) => format!("Deepgram is rate limiting requests. Try again in {s} s."),
                    None => {
                        "Deepgram is rate limiting requests. Try again in a few seconds.".into()
                    }
                };
            }
            Self::TooLarge => "The recording is too large. Try a shorter dictation.",
            Self::Server => "Deepgram had a problem transcribing. Try again.",
            Self::NoSpeech => "No speech detected. Speak a little closer to the microphone.",
            Self::DaemonUnavailable => {
                "VozClip is not running and could not be started. Try: vozclip doctor"
            }
            Self::Busy => "VozClip is finishing the previous dictation. Wait a moment.",
            Self::ClipboardUnavailable => "Could not use the clipboard. Install wl-clipboard.",
            Self::Unknown => "Something went wrong. Try: vozclip doctor",
        };
        s.to_string()
    }
}

impl std::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_has_a_message_and_round_trips() {
        for c in ALL {
            assert!(!c.message(None).is_empty());
            let json = serde_json::to_string(c).unwrap();
            assert_eq!(json, format!("\"{}\"", c.as_str()));
            let back: ErrorCode = serde_json::from_str(&json).unwrap();
            assert_eq!(back, *c);
        }
    }

    #[test]
    fn rate_limited_mentions_the_wait() {
        assert!(ErrorCode::RateLimited.message(Some(7)).contains("7 s"));
        assert!(
            ErrorCode::RateLimited
                .message(None)
                .contains("a few seconds")
        );
    }

    #[test]
    fn key_messages_point_to_the_command() {
        assert!(ErrorCode::MissingKey.message(None).contains("key set"));
        assert!(ErrorCode::InvalidKey.message(None).contains("key set"));
    }
}
