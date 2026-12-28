//! Look at a desktop app and press it from behind.
//!
//! The person keeps the mouse, the keyboard and the front window. This crate asks
//! the app itself, through the system's accessibility calls; the few keys it can
//! press go to that app alone. Then it looks again, because an app that answers
//! "done" has often done nothing.

#![cfg_attr(
    not(all(target_os = "macos", feature = "hand")),
    allow(dead_code, reason = "the hand is what uses the rest")
)]

mod difference;
mod model;
mod never;
mod text;
mod way;

#[cfg(all(target_os = "macos", feature = "hand"))]
mod macos;

pub use difference::{Change, difference};
pub use model::{Act, Asked, Key, Look, Outcome, Part, Refusal, Report, Target};
pub use never::{never, runs_code};
pub use text::{all_of, as_text, change_as_text, report_as_text};
pub use way::{Keep, Mark, Proof, Step, Stop, Way};

#[cfg(all(target_os = "macos", feature = "hand"))]
pub use macos::{
    App, Doing, Ended, Hand, Marks, Permission, Pictured, Went, Written, bundle_id_of, draw_marks,
    installed, open, permission, permission_at_all, picture, pictured, running, running_in_sight,
    wake, written_in,
};
