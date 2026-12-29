use serde::{Deserialize, Serialize};

use crate::Change;

/// What a text holds in the place of a picture or a drawn box.
pub const NO_LETTER: char = '\u{fffc}';

/// One part of the app's windows. `id` stays the same for as long as the part
/// lives, also over several looks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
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
    /// A row of a list: pressing it selects it.
    pub selectable: bool,
    /// What the app itself offers for this part beside a press, such as
    /// "Delete" on a row.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub offers: Vec<String>,
    /// A password field. Its value is never asked for.
    pub secret: bool,
    /// The app does not tell reliably whether this is on. There is no value then.
    pub doubtful: bool,
    /// The words drawn on the same line as a switch that has no name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beside: Option<String>,
}

/// What the app showed at one moment.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Look {
    pub parts: Vec<Part>,
    /// The walk stopped at its limit of parts or of time, so parts are missing.
    pub cut_short: bool,
    /// Other windows cover the app whole and it draws its page with Chromium,
    /// which then stops: what it shows may be old.
    pub covered: bool,
    pub took_ms: u64,
}

/// Which part an act means.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, from = "Said")]
pub enum Target {
    /// The number a look gave.
    Id(u32),
    /// The one part with this name, or the one text that reads so. Of several,
    /// the only one that can do what is asked; otherwise it is refused.
    Named { name: String, role: Option<String> },
}

/// The ways a request may say it: `12`, `"Save"` or `{"name":"Save"}`.
#[derive(Deserialize)]
#[serde(untagged)]
enum Said {
    Id(u32),
    Text(String),
    Named {
        name: String,
        #[serde(default)]
        role: Option<String>,
    },
}

impl From<Said> for Target {
    fn from(said: Said) -> Self {
        match said {
            Said::Id(id) => Self::Id(id),
            Said::Text(name) => Self::Named { name, role: None },
            Said::Named { name, role } => Self::Named { name, role },
        }
    }
}

impl Target {
    /// `"12"` can be the name of a key or a day, and a number that was put in quotes.
    /// The name goes first; if both are there, nobody chooses.
    pub(crate) fn settled(&self, look: &Look) -> Result<Self, Refusal> {
        let Self::Named { name, role: None } = self else {
            return Ok(self.clone());
        };
        let Ok(id) = name.parse::<u32>() else {
            return Ok(self.clone());
        };
        let reads = |p: &&Part| p.name == *name || p.value.as_deref() == Some(name);
        let mut ids: Vec<u32> = look.parts.iter().filter(reads).map(|p| p.id).collect();
        if !look.parts.iter().any(|p| p.id == id) || ids == [id] {
            Ok(self.clone())
        } else if ids.is_empty() {
            Ok(Self::Id(id))
        } else {
            ids.push(id);
            Err(Refusal::Ambiguous { ids })
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "act", rename_all = "snake_case")]
pub enum Act {
    Press {
        part: Target,
    },
    /// Presses a point of the foremost window, counted from its upper left corner
    /// in points as macOS counts them. For what is drawn and no part: a map, a
    /// canvas. The pointer does not move.
    PressAt {
        x: f64,
        y: f64,
        /// A double click, which opens a cell of a table for writing.
        #[serde(default)]
        twice: bool,
    },
    /// Takes a part with the pointer and lets it go on another one, both in one window.
    /// The person's pointer does not move.
    Drag {
        part: Target,
        onto: Target,
    },
    /// The same from point to point, counted as `PressAt` does: to draw, to move what is
    /// drawn, to mark an area.
    DragAt {
        x: f64,
        y: f64,
        to_x: f64,
        to_y: f64,
    },
    /// Selects these rows of one list and no others.
    Select {
        parts: Vec<Target>,
    },
    /// Replaces the whole text of a field.
    Write {
        part: Target,
        text: String,
    },
    /// Says how a part shall be, not how to get there: a checkbox `on` or
    /// `off`, a pop-up menu on an entry, a field with a text, a slider on a number,
    /// a date as `2026-12-28`, `17:30` or both. A part that is
    /// so already is left alone. The name of a label means the control after it.
    Set {
        part: Target,
        #[serde(alias = "text")]
        to: String,
    },
    /// Marks a passage in a text, for a command that works on what is marked.
    Mark {
        part: Target,
        text: String,
    },
    /// Puts text behind what a field already holds.
    Append {
        part: Target,
        text: String,
    },
    /// The menu a right click opens. Without a path it tells the entries.
    MenuOf {
        part: Target,
        #[serde(default)]
        path: Vec<String>,
    },
    /// Something the part offers by name, see [`Part::offers`].
    Offer {
        part: Target,
        name: String,
    },
    /// One key, for this app only. The person's keyboard is not touched.
    Key {
        key: Key,
    },
    /// Picks an entry of a pop-up menu.
    Choose {
        part: Target,
        option: String,
    },
    /// Scrolls until the part is in sight. The last entry of a list brings the next ones,
    /// where an app loads them only then.
    Scroll {
        part: Target,
    },
    /// Runs a command of the menu bar without opening the menu.
    Menu {
        path: Vec<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    Enter,
    Escape,
    Tab,
    Space,
    Delete,
    Up,
    Down,
    Left,
    Right,
}

/// What is known after an act. It never says that the app works.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The app shows something else than before.
    Changed,
    /// The act was sent and nothing visible followed.
    NothingChanged,
    /// After the act was sent the app stopped answering, or answered with an error and shows
    /// nothing new. It may have happened: look before doing it again.
    Unknown,
}

/// Whether the app shows what the act asked for, read anew at the end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Asked {
    /// The act named no end, as a press does not. Only the change tells.
    NoEnd,
    /// The part is as asked. That is what the app shows; whether it has saved
    /// it is another question.
    So,
    /// The part is something else, also if it was right for a moment.
    NotSo { now: String },
    /// The app does not tell. Nobody may call this done without another look.
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub outcome: Outcome,
    pub asked: Asked,
    pub change: Change,
    /// The part that has the focus now, if another one had it before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<Part>,
    /// The app was still changing when the wait ended.
    pub still_changing: bool,
    /// The app brought itself to the front. The person's app was put back in
    /// front at once, where the system let us.
    pub came_forward: bool,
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
    /// Since the act before something has come up that may want an answer.
    CameUp {
        new: Vec<String>,
    },
    /// The person is using the app now.
    InFront,
    /// The program was told to stop before the act was sent.
    CalledOff,
    /// The entry starts another app, which the person may not have allowed.
    LeadsElsewhere,
    NoSuchPart,
    /// The number was given by a look, and what it meant is not there as it was.
    Gone {
        was: String,
        /// What reads the same now, and may be another one.
        now: Vec<u32>,
    },
    Ambiguous {
        ids: Vec<u32>,
    },
    Secret,
    SwitchedOff,
    /// Off, and the app is behind. Some apps keep a command off until they are
    /// in front; from behind nothing more can be tried.
    OffBehind,
    /// The command would go to another window than the one that was worked in.
    OtherWindow,
    /// The app does not tell whether this is on, so it cannot be set.
    Doubtful,
    CannotPress,
    CannotWrite,
    /// This hand may look at the app and do nothing in it.
    LookOnly,
    /// The person was asked and did not agree, or did not answer.
    NotAgreed {
        to: String,
    },
    /// The app hands this over as a file or a text that any app could take, and from behind it
    /// could land in one of the person's. It was called off before it was let go.
    WouldLand,
    /// These are no rows of one list that takes a selection.
    CannotSelect,
    /// macOS is still getting its reader of pictures ready, which can take minutes.
    ReaderNotReady,
    /// macOS could not read the picture.
    CannotRead {
        why: String,
    },
    /// Neither the part nor what holds it can be scrolled.
    CannotScroll,
    /// The text holds pictures or boxes that read as no letter. Writing it anew
    /// would lose them.
    WouldLose,
    /// The part has no menu of its own.
    NoMenu,
    /// The field holds something else than what was written.
    NotTaken {
        now: String,
    },
    NoSuchOption {
        options: Vec<String>,
        /// The entries that are there but cannot be picked now.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        switched_off: Vec<String>,
    },
}

impl Refusal {
    pub(crate) fn only(options: Vec<String>) -> Self {
        Self::NoSuchOption {
            options,
            switched_off: Vec::new(),
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAllowed => f.write_str("macOS does not allow this program to reach the app"),
            Self::AppGone => f.write_str("the app is not running"),
            Self::Stuck => f.write_str("the app does not answer"),
            Self::CameUp { new } => write!(f, "something has come up since the act before: {new:?}"),
            Self::InFront => f.write_str("the person is using the app now"),
            Self::CalledOff => f.write_str("called off before anything was sent"),
            Self::LeadsElsewhere => {
                f.write_str("this menu hands things to other apps, so it is not used")
            }
            Self::NoSuchPart => f.write_str("no such part; look again"),
            Self::Gone { was, now } => {
                write!(f, "this part is gone, or what is around it is another now. It was: {was}. ")?;
                match now[..] {
                    [] => f.write_str("Nothing reads so any more; look again"),
                    _ => write!(f, "What reads so now: {now:?}; look again if you do not know which"),
                }
            }
            Self::Ambiguous { ids } => write!(f, "several parts have this name: {ids:?}"),
            Self::Secret => f.write_str("a password field is neither read nor written"),
            Self::SwitchedOff => f.write_str("the app has switched this off"),
            Self::OffBehind => f.write_str(
                "the app has switched this off, and it is behind; some commands work only with the app in front, which this program may not do now",
            ),
            Self::OtherWindow => f.write_str(
                "the app would do this in another of its windows than the one that was worked in, so it was not sent; bring that window forward with the Window menu first",
            ),
            Self::Doubtful => f.write_str(
                "the app does not tell whether this is on; see it in a picture, press it once only if it is wrong there, and see it in a picture again",
            ),
            Self::CannotPress => f.write_str("this part offers no way to press it"),
            Self::CannotWrite => f.write_str("this part takes no text and is no label of a control"),
            Self::LookOnly => f.write_str("the person lets this app be looked at only"),
            Self::NotAgreed { to } => write!(
                f,
                "the person was asked about {to:?} and did not agree, or did not answer in time. Nothing was done. Do not try it another way; tell them in the conversation what is left to do"
            ),
            Self::WouldLand => f.write_str(
                "the app hands this over by a drag of the system, which could land in another app of the person; called off before it was let go. Look for a command of the menu instead",
            ),
            Self::CannotSelect => f.write_str("these are no rows of one list that lets itself be selected"),
            Self::ReaderNotReady => f.write_str(
                "macOS is getting its reader of pictures ready, which can take some minutes; ask again in a minute, or take a picture",
            ),
            Self::CannotRead { why } => write!(f, "macOS could not read the picture: {why}"),
            Self::CannotScroll => f.write_str("nothing here can be scrolled to this part"),
            Self::WouldLose => f.write_str(
                "the text holds boxes or pictures that cannot be read and would be lost; append instead",
            ),
            Self::NoMenu => f.write_str("this part has no menu of its own"),
            Self::NotTaken { now } => {
                write!(f, "it did not take this; it holds {now:?}")
            }
            Self::NoSuchOption {
                options,
                switched_off,
            } => {
                write!(f, "no such entry; there are {options:?}")?;
                if !switched_off.is_empty() {
                    write!(f, " and, switched off now, {switched_off:?}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for Refusal {}

/// What holds a number: a slider, or a field with arrows.
pub(crate) fn is_a_number(role: &str) -> bool {
    matches!(role, "Slider" | "Incrementor")
}

/// `7`, `7.0` and `07` are one number.
pub(crate) fn same_number(a: &str, b: &str) -> bool {
    match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
        (Ok(a), Ok(b)) => (a - b).abs() <= 1e-6 * a.abs().max(1.0),
        _ => false,
    }
}

pub(crate) fn is_a_switch(role: &str) -> bool {
    matches!(role, "CheckBox" | "RadioButton" | "Switch" | "Toggle")
}
