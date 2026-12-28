//! The apps nobody may have pressed, here or in a program that builds on this crate.

/// Who can press here can run any command, read
/// secrets, or give itself more rights than the person gave it.
const NEVER: &[&str] = &[
    // Terminals and whatever runs a script.
    "com.apple.terminal",
    "com.apple.scripteditor2",
    "com.apple.automator",
    "com.apple.shortcuts",
    "com.googlecode.iterm2",
    "com.mitchellh.ghostty",
    "com.cmuxterm.",
    "com.github.wez.wezterm",
    "dev.warp.",
    "net.kovidgoyal.kitty",
    "org.alacritty",
    "co.zeit.hyper",
    "com.termius",
    "com.raphaelamorim.rio",
    "dev.commandline.waveterm",
    "org.tabby",
    "org.python.",
    // They start any app or script there is, a terminal among them.
    "com.apple.finder",
    "com.apple.apps.launcher",
    "com.apple.launchpad.launcher",
    // Containers, with a terminal into each.
    "io.rancherdesktop.",
    "com.docker.docker",
    "dev.kdrag0n.macvirt",
    // What runs scripts at the press of a key.
    "com.raycast.",
    "com.runningwithcrayons.alfred",
    "com.hegenberg.bettertouchtool",
    "com.stairways.keyboardmaestro",
    "org.hammerspoon.",
    // A whole other computer or phone, with terminals and secrets of its own.
    "com.apple.screencontinuity",
    "com.apple.screensharing",
    "com.microsoft.rdc",
    "com.parallels.",
    "com.philandro.anydesk",
    "com.realvnc.",
    "com.teamviewer.",
    "com.utmapp.",
    "com.vmware.",
    "org.virtualbox.",
    // Editors have a terminal of their own.
    "com.microsoft.vscode",
    "com.vscodium",
    "com.apple.dt.xcode",
    "com.jetbrains.",
    "com.google.android.studio",
    "dev.zed.",
    "com.sublimetext.",
    "com.panic.nova",
    "com.barebones.bbedit",
    "com.macromates.textmate",
    "com.coteditor.",
    "org.gnu.emacs",
    "org.vim.",
    "com.stablyai.orca",
    "com.trae.",
    "dev.kiro.",
    // Settings and secrets.
    "com.apple.systempreferences",
    "com.apple.keychainaccess",
    "com.apple.activitymonitor",
    "com.apple.diskutility",
    "com.apple.migrateassistant",
    "com.apple.voiceoverutility",
    "com.apple.passwords",
    "com.apple.securityagent",
    "com.apple.localauthentication",
    "com.1password.",
    "com.agilebits.",
    "com.bitwarden.",
    "com.lastpass.",
    "com.dashlane.",
    "me.proton.pass",
    "org.keepassxc.",
    "in.sinew.enpass",
    "com.callpod.",
    "com.keepersecurity.",
    "com.markmcguill.strongbox",
    "com.nordsec.nordpass",
    "com.sibersystems.",
    // The apps that ask the person whether an AI may do something.
    "com.anthropic.",
    "com.openai.",
    "com.todesktop.230313mzl4w4u92",
    "com.exafunction.windsurf",
    "com.google.antigravity",
    "com.apple.campo",
    "com.apple.siri",
    "com.electron.ollama",
    "com.nousresearch.",
    "ai.elementlabs.",
    "ai.perplexity.",
    "app.msty.",
    "jan.ai.",
];

/// Apps for something else that run code all the same.
const RUNS_CODE: &[&str] = &[
    "org.blenderfoundation.",
    "org.gimp.",
    "org.godotengine.",
    "com.unity3d.",
    "com.danpristupov.fork",
    "com.rstudio.",
];

/// Whether this app is made for something else, as Blender is for 3D, and has a place in it that runs
/// any code. Who presses there can do whatever the person can, so a program that builds on this
/// crate says so before the person allows such an app. No app that is [`never`] pressed is one.
pub fn runs_code(bundle_id: &str) -> bool {
    starts_with_one_of(RUNS_CODE, bundle_id)
}

/// Whether this app stays shut, whatever the person or a model asks for. A program that
/// builds on this crate asks first; [`Hand`](crate::Hand) itself presses what it is given.
pub fn never(bundle_id: &str) -> bool {
    starts_with_one_of(NEVER, bundle_id)
}

fn starts_with_one_of(starts: &[&str], bundle_id: &str) -> bool {
    let id = bundle_id.to_ascii_lowercase();
    starts.iter().any(|start| id.starts_with(start))
}

#[cfg(test)]
mod tests {
    use super::{never, runs_code};

    #[test]
    fn terminals_editors_and_secrets_stay_shut() {
        for id in [
            "com.apple.Terminal",
            "com.1password.1password",
            "com.microsoft.VSCode",
            "com.apple.systempreferences",
            "org.python.IDLE",
            "com.apple.ActivityMonitor",
            "com.apple.finder",
            "com.apple.apps.launcher",
            "io.rancherdesktop.app",
        ] {
            assert!(never(id), "{id}");
        }
        assert!(!never("com.apple.Notes"));
    }

    #[test]
    fn an_app_that_runs_code_beside_its_work_is_told_and_not_shut() {
        for id in [
            "org.blenderfoundation.blender",
            "org.gimp.gimp-3.2",
            "org.godotengine.godot",
        ] {
            assert!(runs_code(id) && !never(id), "{id}");
        }
        assert!(!runs_code("com.apple.Notes"));
        assert!(!runs_code("org.python.IDLE"));
    }
}
