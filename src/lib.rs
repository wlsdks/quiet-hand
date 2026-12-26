//! Look at a desktop app and press it from behind.
//!
//! The person keeps the mouse, the keyboard and the front window: this crate
//! posts no pointer or key event. It asks the app itself, through the system's
//! accessibility calls, and then looks again, because an app that answers
//! "done" has often done nothing.

mod difference;
mod model;
mod text;

#[cfg(target_os = "macos")]
mod macos;

pub use difference::{Change, difference};
pub use model::{Act, Look, Outcome, Part, Refusal, Report, Target};
pub use text::{as_text, change_as_text};

#[cfg(target_os = "macos")]
pub use macos::{Hand, Permission, permission};
