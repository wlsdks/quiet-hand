//! Which apps run.

use std::process::{Command, Stdio};

use objc2_app_kit::NSRunningApplication;
use serde::Serialize;

use super::peek;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct App {
    pub pid: i32,
    pub name: String,
    /// What macOS knows it by. A name can be taken by any app, this one is signed.
    pub bundle_id: String,
}

/// The apps that have a window, read from the windows: the system's own list of
/// running apps goes stale in a program without an event loop.
pub fn running() -> Vec<App> {
    let mut pids: Vec<i32> = peek::windows().into_iter().map(|w| w.owner).collect();
    pids.sort_unstable();
    pids.dedup();
    pids.into_iter()
        .filter_map(|pid| {
            let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
            Some(App {
                pid,
                name: app.localizedName()?.to_string(),
                bundle_id: app.bundleIdentifier()?.to_string(),
            })
        })
        .collect()
}

/// Starts an app behind the others, by its name or its bundle identifier.
pub fn open(app: &str) -> bool {
    let open = |by: &str| {
        Command::new("/usr/bin/open")
            .args(["-g", by, app])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    open("-b") || open("-a")
}
