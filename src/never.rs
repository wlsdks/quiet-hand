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
    "org.blenderfoundation.",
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

/// Whether this app stays shut, whatever the person or a model asks for. A program that
/// builds on this crate asks first; [`Hand`](crate::Hand) itself presses what it is given.
pub fn never(bundle_id: &str) -> bool {
    let id = bundle_id.to_ascii_lowercase();
    NEVER.iter().any(|n| id.starts_with(n))
}

#[cfg(test)]
mod tests {
    use super::never;

    #[test]
    fn terminals_editors_and_secrets_stay_shut() {
        for id in [
            "com.apple.Terminal",
            "com.1password.1password",
            "com.microsoft.VSCode",
            "com.apple.systempreferences",
            "org.python.IDLE",
            "com.apple.ActivityMonitor",
        ] {
            assert!(never(id), "{id}");
        }
        assert!(!never("com.apple.Notes"));
    }
}
