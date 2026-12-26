//! A picture of the app's own window, for what no part tells: a drawn map, a
//! box in a text. macOS needs the permission to record the screen for it.

use std::{path::Path, process::Command};

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::{CGWindowListCopyWindowInfo, CGWindowListOption};

use crate::Refusal;

/// Writes the app's foremost window to a PNG file, also while other windows
/// cover it. Nothing else on the screen gets into it.
pub fn picture(pid: i32, file: &Path) -> Result<(), Refusal> {
    let window = foremost_window(pid).ok_or(Refusal::NoSuchPart)?;
    let done = Command::new("/usr/sbin/screencapture")
        .args(["-x", "-o", "-l", &window.to_string()])
        .arg(file)
        .status();
    match done {
        Ok(status) if status.success() && file.exists() => Ok(()),
        _ => Err(Refusal::NotAllowed),
    }
}

pub(super) fn foremost_window(pid: i32) -> Option<i32> {
    let windows = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0)?;
    let windows: CFRetained<CFArray<CFDictionary<CFString, CFType>>> =
        unsafe { CFRetained::cast_unchecked(windows) };
    windows.iter().find_map(|window| {
        let number = |key: &'static str| {
            let value = window.get(&CFString::from_static_str(key))?;
            value.downcast_ref::<CFNumber>()?.as_i32()
        };
        let ours = number("kCGWindowOwnerPID")? == pid && number("kCGWindowLayer")? == 0;
        ours.then(|| number("kCGWindowNumber")).flatten()
    })
}
