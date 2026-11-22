//! IPC messages (`docs/api/ipc.md` §1): one JSON object per line.

use serde::{Deserialize, Serialize};

use crate::errors::ErrorCode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "kebab-case")]
pub enum Request {
    Start,
    Stop,
    Toggle,
    Cancel,
    Status,
    ReloadSettings,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DaemonState {
    Idle,
    Recording,
    Transcribing,
    Delivering,
}

impl DaemonState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Recording => "listening",
            Self::Transcribing => "transcribing",
            Self::Delivering => "typing",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<DaemonState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uptime_s: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_key: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<ErrorCode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl Response {
    pub fn ok() -> Self {
        Self {
            ok: true,
            ..Self::default()
        }
    }

    pub fn error(code: ErrorCode) -> Self {
        Self {
            ok: false,
            code: Some(code),
            message: Some(code.message(None)),
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_format_matches_the_contract() {
        assert_eq!(
            serde_json::to_string(&Request::ReloadSettings).unwrap(),
            r#"{"cmd":"reload-settings"}"#
        );
        let r: Request = serde_json::from_str(r#"{"cmd":"start"}"#).unwrap();
        assert_eq!(r, Request::Start);
        let ok = serde_json::to_string(&Response::ok()).unwrap();
        assert_eq!(ok, r#"{"ok":true}"#);
        let err = serde_json::to_value(Response::error(ErrorCode::Busy)).unwrap();
        assert_eq!(err["code"], "E_BUSY");
        assert!(err["message"].as_str().unwrap().len() > 5);
    }
}
