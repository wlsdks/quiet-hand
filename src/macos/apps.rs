//! Which apps run, and which are there to be started.

use std::{
    path::PathBuf,
    process::{Command, Stdio},
};

use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSBundle, NSString};
use serde::Serialize;

use super::{ax, peek};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct App {
    pub pid: i32,
    pub name: String,
    /// What macOS knows it by. A name can be taken by any app.
    pub bundle_id: String,
    /// Where it lies. Two copies of one app have the same identifier.
    pub path: PathBuf,
}

/// The apps that have a window somewhere, read from the windows: the system's own list
/// of running apps goes stale in a program without an event loop.
pub fn running() -> Vec<App> {
    apps(peek::owners())
}

/// What macOS knows the app of this process by. `None` for a program that is no app.
pub fn bundle_id_of(pid: i32) -> Option<String> {
    ax::bundle_id(pid)
}

/// The apps that have a window on the screen, for a person to choose from.
pub fn running_in_sight() -> Vec<App> {
    apps(peek::windows().into_iter().map(|w| w.owner).collect())
}

fn apps(mut pids: Vec<i32>) -> Vec<App> {
    pids.sort_unstable();
    pids.dedup();
    pids.into_iter()
        .filter_map(|pid| {
            let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
            Some(App {
                pid,
                name: app.localizedName()?.to_string(),
                bundle_id: app.bundleIdentifier()?.to_string(),
                path: app.bundleURL()?.path()?.to_string().into(),
            })
        })
        .collect()
}

/// The bundle identifier of the app on this Mac that goes by this name or identifier.
/// By name, Apple's own app goes before another one of the same name.
pub fn installed(app: &str) -> Option<String> {
    let known = NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(app))
        .and_then(|url| NSBundle::bundleWithURL(&url));
    let by_name = || {
        let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Applications"));
        let folders = [
            "/System/Applications",
            "/System/Applications/Utilities",
            "/Applications",
            "/Applications/Utilities",
        ];
        let folders = folders.into_iter().map(PathBuf::from).chain(home);
        let mut paths = folders.map(|f| f.join(format!("{app}.app")));
        let path = paths.find(|p| p.is_dir() && !app.contains('/'))?;
        NSBundle::bundleWithPath(&NSString::from_str(path.to_str()?))
    };
    let bundle = known.or_else(by_name)?;
    Some(bundle.bundleIdentifier()?.to_string())
}

/// Starts an app behind the others.
pub fn open(bundle_id: &str) -> bool {
    Command::new("/usr/bin/open")
        .args(["-g", "-b", bundle_id])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
