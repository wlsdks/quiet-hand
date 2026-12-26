//! A picture of the app's own window, for what no part tells: a drawn map, a
//! box in a text. macOS needs the permission to record the screen for it.

use std::{path::Path, process::Command};

use super::peek;
use crate::Refusal;

/// The window a picture shows, with its size in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pictured {
    pub window: i32,
    pub width: f64,
    pub height: f64,
}

/// The window that a picture would show now, and that `Act::PressAt` would press.
pub fn pictured(pid: i32) -> Option<Pictured> {
    foremost_window(pid).map(|w| Pictured {
        window: w.number,
        width: w.frame.w,
        height: w.frame.h,
    })
}

/// Writes the app's foremost window to a PNG file, also while other windows
/// cover it. Nothing else on the screen gets into it. Hands over which
/// one it is and its size in points, which `Act::PressAt` counts in.
pub fn picture(pid: i32, file: &Path) -> Result<Pictured, Refusal> {
    let window = pictured(pid).ok_or(Refusal::NoSuchPart)?;
    let done = Command::new("/usr/sbin/screencapture")
        .args(["-x", "-o", "-l", &window.window.to_string()])
        .arg(file)
        .status();
    match done {
        Ok(status) if status.success() && file.exists() => Ok(window),
        _ => Err(Refusal::NotAllowed),
    }
}

pub(super) fn foremost_window(pid: i32) -> Option<peek::Window> {
    let mut ours = peek::windows();
    ours.retain(|w| w.owner == pid);
    let at = ours.iter().position(|w| w.seen).unwrap_or(0);
    (at < ours.len()).then(|| ours.swap_remove(at))
}
