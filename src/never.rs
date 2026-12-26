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
    // Editors have a terminal of their own.
    "com.microsoft.vscode",
    "com.vscodium",
    "com.apple.dt.xcode",
    "com.jetbrains.",
    "com.google.android.studio",
    "dev.zed.",
    "com.stablyai.orca",
    // Settings and secrets.
    "com.apple.systempreferences",
    "com.apple.keychainaccess",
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
    // The apps that ask the person whether an AI may do something.
    "com.anthropic.",
    "com.openai.",
    "com.todesktop.230313mzl4w4u92",
    "com.exafunction.windsurf",
    "com.google.antigravity",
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
        ] {
            assert!(never(id), "{id}");
        }
        assert!(!never("com.apple.Notes"));
    }
}
