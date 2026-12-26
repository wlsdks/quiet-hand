use serde::{Deserialize, Serialize};

use crate::Change;

/// One part of the app's windows. `id` stays the same for as long as the part
/// lives, also over several looks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Part {
    pub id: u32,
    pub depth: u16,
    /// The system's role without its prefix: `Button`, `TextField`.
    pub role: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    pub enabled: bool,
    pub focused: bool,
    pub selected: bool,
    pub pressable: bool,
    /// A password field. Its value is never asked for.
    pub secret: bool,
}

/// What the app showed at one moment.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Look {
    pub parts: Vec<Part>,
    /// The walk stopped at its limit of parts or of time, so parts are missing.
    pub cut_short: bool,
    pub took_ms: u64,
}

/// Which part an act means.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Target {
    /// The number a look gave.
    Id(u32),
    /// The one part with this name; two of the same name are refused.
    Named {
        name: String,
        #[serde(default)]
        role: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "act", rename_all = "snake_case")]
pub enum Act {
    Press {
        part: Target,
    },
    /// Replaces the whole text of a field.
    Write {
        part: Target,
        text: String,
    },
    /// Picks an entry of a pop-up menu.
    Choose {
        part: Target,
        option: String,
    },
    /// Runs a command of the menu bar without opening the menu.
    Menu {
        path: Vec<String>,
    },
}

/// What is known after an act. It never says that the app works.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The app shows something else than before.
    Changed,
    /// The act was sent and nothing visible followed.
    NothingChanged,
    /// The app stopped answering after the act was sent. It may have happened.
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub outcome: Outcome,
    pub change: Change,
    /// The app was still changing when the wait ended.
    pub still_changing: bool,
    pub took_ms: u64,
}

/// Why nothing was done. Except for `NotTaken`, the app was left as it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum Refusal {
    /// The system does not let this program reach the app.
    NotAllowed,
    AppGone,
    /// The app does not answer.
    Stuck,
    /// The person is using the app now.
    InFront,
    NoSuchPart,
    Ambiguous {
        ids: Vec<u32>,
    },
    Secret,
    SwitchedOff,
    CannotPress,
    CannotWrite,
    /// The field holds something else than what was written.
    NotTaken {
        now: String,
    },
    NoSuchOption {
        options: Vec<String>,
    },
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAllowed => f.write_str("macOS does not allow this program to reach the app"),
            Self::AppGone => f.write_str("the app is not running"),
            Self::Stuck => f.write_str("the app does not answer"),
            Self::InFront => f.write_str("the person is using the app now"),
            Self::NoSuchPart => f.write_str("no such part; look again"),
            Self::Ambiguous { ids } => write!(f, "several parts have this name: {ids:?}"),
            Self::Secret => f.write_str("a password field is neither read nor written"),
            Self::SwitchedOff => f.write_str("the app has switched this off"),
            Self::CannotPress => f.write_str("this part offers no way to press it"),
            Self::CannotWrite => f.write_str("this part takes no text"),
            Self::NotTaken { now } => {
                write!(f, "the field did not take the text; it holds {now:?}")
            }
            Self::NoSuchOption { options } => write!(f, "no such entry; there are {options:?}"),
        }
    }
}

impl std::error::Error for Refusal {}
