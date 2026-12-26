//! Look at a desktop app and press it from behind.
//!
//! The person keeps the mouse, the keyboard and the front window. This crate asks
//! the app itself, through the system's accessibility calls; the few keys it can
//! press go to that app alone. Then it looks again, because an app that answers
//! "done" has often done nothing.

mod difference;
mod model;
mod text;
mod way;

#[cfg(target_os = "macos")]
mod macos;

pub use difference::{Change, difference};
pub use model::{Act, Asked, Key, Look, Outcome, Part, Refusal, Report, Target};
pub use text::{as_text, change_as_text, report_as_text};
pub use way::{Keep, Mark, Proof, Step, Stop, Way};

#[cfg(target_os = "macos")]
pub use macos::{
    App, Doing, Ended, Hand, Marks, Permission, Pictured, Went, draw_marks, installed, open,
    permission, picture, pictured, running, running_in_sight, wake,
};
