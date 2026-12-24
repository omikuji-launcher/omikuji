use std::ffi::CStr;
use std::fmt;

use serde::{Deserialize, Serialize};

pub const CONTEXT: &CStr = c"Phrase";

macro_rules! QT_TRANSLATE_NOOP {
    ($context:literal, $text:literal) => {
        $text
    };
}

macro_rules! phrases {
    ($($variant:ident => $template:expr,)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum Phrase {
            $($variant),+
        }

        impl Phrase {
            pub fn template(self) -> &'static str {
                match self {
                    $(Self::$variant => $template),+
                }
            }
        }
    };
}

phrases! {
    LaunchFailed => QT_TRANSLATE_NOOP!("Phrase", "Couldn't launch"),
    AlreadyRunning => QT_TRANSLATE_NOOP!("Phrase", "Already running"),
    GameBusy => QT_TRANSLATE_NOOP!("Phrase", "This game is already running or still starting up."),
    GameMissing => QT_TRANSLATE_NOOP!("Phrase", "This game is no longer in the library."),
    ExeUnset => QT_TRANSLATE_NOOP!("Phrase", "No executable set"),
    NativeExeUnset => QT_TRANSLATE_NOOP!("Phrase", "Native runner requires an executable"),
    ExeMissing => QT_TRANSLATE_NOOP!("Phrase", "Game executable not found at `%1`"),
    ExeNotExecutable => QT_TRANSLATE_NOOP!("Phrase", "`%1` is not executable. Mark it executable (chmod +x) and try again."),
    SteamIdUnset => QT_TRANSLATE_NOOP!("Phrase", "Steam runner requires an Application ID"),
    FlatpakIdUnset => QT_TRANSLATE_NOOP!("Phrase", "Flatpak runner requires an Application ID (e.g. org.foo.App)"),
    FlatpakIdInvalid => QT_TRANSLATE_NOOP!("Phrase", "Flatpak Application ID must look like tld.domain.app, got: %1"),
    RunnerMissing => QT_TRANSLATE_NOOP!("Phrase", "Runner `%1` not found."),
    RunnerUpdating => QT_TRANSLATE_NOOP!("Phrase", "%1 is being updated right now, try again once it finishes"),
    ComponentMissing => QT_TRANSLATE_NOOP!("Phrase", "`%1` not found"),
    StoreSignedOut => QT_TRANSLATE_NOOP!("Phrase", "You are signed out of %1, so it cannot start the game."),
    LibraryLoadFailed => QT_TRANSLATE_NOOP!("Phrase", "Failed to load the library: %1"),
    SeveralMatches => QT_TRANSLATE_NOOP!("Phrase", "Several games match `%1`. Launch it by its id."),
    NoMatch => QT_TRANSLATE_NOOP!("Phrase", "No game matches `%1`"),
    RuntimeFailed => QT_TRANSLATE_NOOP!("Phrase", "Failed to start the tokio runtime: %1"),
    SteamLaunch => QT_TRANSLATE_NOOP!("Phrase", "Launching through Steam... any errors will show in Steam itself"),
    ToolFailed => QT_TRANSLATE_NOOP!("Phrase", "%1 failed"),
    ToolStarting => QT_TRANSLATE_NOOP!("Phrase", "%1 is already starting"),
    ToolOpened => QT_TRANSLATE_NOOP!("Phrase", "Opened %1"),
    PrefixStopped => QT_TRANSLATE_NOOP!("Phrase", "Stopped everything running in this prefix"),
    ExeRunning => QT_TRANSLATE_NOOP!("Phrase", "Running %1"),
    ExeRunFailed => QT_TRANSLATE_NOOP!("Phrase", "Couldn't run executable"),
    ExeFailed => QT_TRANSLATE_NOOP!("Phrase", "`%1` failed: %2"),
    DownloadFailed => QT_TRANSLATE_NOOP!("Phrase", "Download failed"),
    GameLoadFailed => QT_TRANSLATE_NOOP!("Phrase", "Couldn't load game"),
    RemoveFailed => QT_TRANSLATE_NOOP!("Phrase", "Remove failed"),
    LibraryFileDeleteFailed => QT_TRANSLATE_NOOP!("Phrase", "Couldn't delete the game's library file: %1"),
    Uninstalling => QT_TRANSLATE_NOOP!("Phrase", "Uninstalling..."),
    Uninstalled => QT_TRANSLATE_NOOP!("Phrase", "Uninstalled"),
    UninstallFailed => QT_TRANSLATE_NOOP!("Phrase", "Uninstall failed"),
    DlcRemoveFailed => QT_TRANSLATE_NOOP!("Phrase", "Could not remove the DLC: %1"),
    ComponentRemoveFailed => QT_TRANSLATE_NOOP!("Phrase", "Couldn't remove %1"),
    UpdateChecking => QT_TRANSLATE_NOOP!("Phrase", "Checking for updates..."),
    UpToDate => QT_TRANSLATE_NOOP!("Phrase", "You're on the latest version"),
    OverlayEnabling => QT_TRANSLATE_NOOP!("Phrase", "Enabling for %1…"),
    OverlayDisabling => QT_TRANSLATE_NOOP!("Phrase", "Disabling for %1…"),
    OverlayEnabled => QT_TRANSLATE_NOOP!("Phrase", "Enabled for %1"),
    OverlayDisabled => QT_TRANSLATE_NOOP!("Phrase", "Disabled for %1"),
    OverlayEnableFailed => QT_TRANSLATE_NOOP!("Phrase", "Enabling failed: %1"),
    OverlayDisableFailed => QT_TRANSLATE_NOOP!("Phrase", "Disabling failed: %1"),
    CloudSaves => QT_TRANSLATE_NOOP!("Phrase", "Cloud Saves"),
    SavePathDiscovering => QT_TRANSLATE_NOOP!("Phrase", "Discovering save path for %1…"),
    SavePathResolved => QT_TRANSLATE_NOOP!("Phrase", "Save path resolved: %1"),
    SavePathMissing => QT_TRANSLATE_NOOP!("Phrase", "No cloud save path found. Enter one manually below if the game supports Epic cloud saves."),
    SavePathFailed => QT_TRANSLATE_NOOP!("Phrase", "Discovery failed: %1"),
    Gachas => QT_TRANSLATE_NOOP!("Phrase", "Gachas"),
    ManifestFetchFailed => QT_TRANSLATE_NOOP!("Phrase", "Couldn't fetch manifests. Existing cached games still work."),
}

impl Phrase {
    pub fn with<const N: usize>(self, args: [impl ToString; N]) -> Text {
        Text::Phrase {
            phrase: self,
            args: args.iter().map(ToString::to_string).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Text {
    Plain(String),
    Phrase { phrase: Phrase, args: Vec<String> },
}

impl Text {
    pub fn render(&self, translate: impl FnOnce(&'static str) -> String) -> String {
        match self {
            Self::Plain(text) => text.clone(),
            Self::Phrase { phrase, args } => fill(&translate(phrase.template()), args),
        }
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.render(str::to_string))
    }
}

impl From<String> for Text {
    fn from(text: String) -> Self {
        Self::Plain(text)
    }
}

impl From<Phrase> for Text {
    fn from(phrase: Phrase) -> Self {
        Self::Phrase {
            phrase,
            args: Vec::new(),
        }
    }
}

fn fill(template: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        let arg = after[..digits]
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| args.get(n));
        match arg {
            Some(arg) => out.push_str(arg),
            None => out.push_str(&rest[i..=i + digits]),
        }
        rest = &after[digits..];
    }
    out.push_str(rest);
    out
}
