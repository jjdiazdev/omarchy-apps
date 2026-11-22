//! XDG paths, settings and history stores. Single writer: only this module
//! writes these files (guardrail 4).

pub mod atomic;
pub mod history;
pub mod paths;
pub mod settings;

pub use paths::Paths;
pub use settings::Settings;
