//! Command-line tree (contracts §3). Help and messages in Spanish.

use clap::{Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "vozclip",
    version,
    about = "Voice dictation for Omarchy: hold SUPER + D, speak and release.",
    long_about = "Voice dictation for Omarchy (Hyprland). Hold SUPER + D, speak and \
                  release: the text is typed into the window you were in.\n\n\
                  First steps:\n  vozclip key set\n  vozclip setup\n  \
                  vozclip doctor"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run the background process (overlay, microphone, Deepgram).
    Daemon,
    /// Start listening (on shortcut press).
    Start,
    /// Stop, transcribe and type the text (on shortcut release).
    Stop,
    /// Start or stop, depending on the state.
    Toggle,
    /// Cancel the current dictation without sending anything.
    Cancel,
    /// Show the background process status.
    Status(JsonFlag),
    /// Stop the background process.
    Quit,
    /// Manage the Deepgram API key.
    #[command(subcommand)]
    Key(KeyCommand),
    /// Show and change settings.
    #[command(subcommand)]
    Config(ConfigCommand),
    /// Show the dictation history.
    #[command(subcommand)]
    History(HistoryCommand),
    /// List the available microphones.
    Devices(JsonFlag),
    /// Check the environment and explain how to fix each problem.
    Doctor(JsonFlag),
    /// Choose the dictation language and install the shortcut, window rule and autostart in Hyprland.
    Setup(SetupArgs),
    /// Show or set the dictation language (en or es).
    Language {
        /// en (English) or es (Spanish). Without a value, show the current one.
        value: Option<String>,
    },
    /// Developer tools (only in `dev` builds).
    #[cfg(feature = "dev")]
    #[command(subcommand)]
    Debug(DebugCommand),
}

#[derive(Debug, Args, Default)]
pub struct JsonFlag {
    /// JSON output.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args, Default)]
pub struct YesFlag {
    /// Do not ask for confirmation.
    #[arg(long, short = 'y')]
    pub yes: bool,
}

#[derive(Debug, Subcommand)]
pub enum KeyCommand {
    /// Store the API key (asks for it with hidden input and validates it).
    Set {
        /// Read the key from standard input instead of asking.
        #[arg(long)]
        stdin: bool,
        /// Do not validate the key with Deepgram before storing it.
        #[arg(long)]
        no_verify: bool,
    },
    /// Show whether a key is stored (masked).
    Status,
    /// Check the key with Deepgram.
    Test,
    /// Delete the stored key.
    Delete(YesFlag),
    /// Move a key stored by version 1.0.0 into VozClip's own keyring.
    Migrate,
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// List every setting with its value, default and range.
    List(JsonFlag),
    /// Show one setting.
    Get { key: String },
    /// Change one setting.
    Set { key: String, value: String },
    /// Restore one setting (or all) to its default.
    Reset { key: Option<String> },
    /// Show the settings file path.
    Path,
}

#[derive(Debug, Subcommand)]
pub enum HistoryCommand {
    /// List dictations (1 is the newest).
    List {
        /// Maximum number of entries.
        #[arg(short = 'n', long, default_value_t = 20)]
        limit: usize,
        /// JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Show a whole dictation.
    Show { n: usize },
    /// Copy a dictation to the clipboard.
    Copy { n: usize },
    /// Delete a dictation.
    Delete { n: usize },
    /// Delete the whole history.
    Clear(YesFlag),
}

#[derive(Debug, Args, Default)]
pub struct SetupArgs {
    /// Apply without asking for confirmation.
    #[arg(long, short = 'y')]
    pub yes: bool,
    /// Remove what `setup` installed (with backups).
    #[arg(long)]
    pub remove: bool,
    /// Only show the lines, without writing anything.
    #[arg(long)]
    pub print: bool,
    /// Dictation language to save (en or es) without asking.
    #[arg(long, value_name = "en|es")]
    pub language: Option<String>,
}

#[cfg(feature = "dev")]
#[derive(Debug, Subcommand)]
pub enum DebugCommand {
    /// Transcribe a WAV file with the stored key (or DEEPGRAM_API_KEY).
    Transcribe { wav: std::path::PathBuf },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn command_tree_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_nested_commands() {
        let c = Cli::try_parse_from(["vozclip", "config", "set", "language", "es"]);
        assert!(matches!(
            c.map(|c| c.command),
            Ok(Command::Config(ConfigCommand::Set { .. }))
        ));
        let h = Cli::try_parse_from(["vozclip", "history", "list", "-n", "5"]);
        assert!(matches!(
            h.map(|c| c.command),
            Ok(Command::History(HistoryCommand::List { limit: 5, .. }))
        ));
    }
}
