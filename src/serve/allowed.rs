//! Which apps may be touched. Nothing is, unless the person has named it.

use quiet_hand::{App, running};

/// Never, whatever is asked for. Who can press here can run any command, read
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

#[derive(Clone, Debug, Default)]
pub struct Allowed(Vec<String>);

#[derive(Debug, PartialEq, Eq)]
pub enum Closed {
    /// The person has not named it.
    NotNamed {
        named: Vec<String>,
    },
    Never {
        name: String,
    },
    NotRunning {
        name: String,
    },
    /// Several apps go by this name.
    Several {
        bundle_ids: Vec<String>,
    },
    WhichOne {
        named: Vec<String>,
    },
}

impl Allowed {
    pub fn new(names: Vec<String>) -> Self {
        Self(names)
    }

    pub fn names(&self) -> &[String] {
        &self.0
    }

    /// The app that is meant: the only one that may be touched, if none is named.
    pub fn app(&self, asked: Option<&str>) -> Result<App, Closed> {
        self.among(asked, running())
    }

    /// The name to start it by, if it may be touched.
    pub fn name(&self, asked: Option<&str>) -> Result<&str, Closed> {
        let named = || self.0.clone();
        match (asked, &self.0[..]) {
            (None, [only]) => Ok(only),
            (None, []) => Err(Closed::NotNamed { named: named() }),
            (None, _) => Err(Closed::WhichOne { named: named() }),
            (Some(asked), all) => all
                .iter()
                .find(|n| n.eq_ignore_ascii_case(asked) || n.to_lowercase() == asked.to_lowercase())
                .map(String::as_str)
                .ok_or_else(|| Closed::NotNamed { named: named() }),
        }
    }

    fn among(&self, asked: Option<&str>, running: Vec<App>) -> Result<App, Closed> {
        let name = self.name(asked)?;
        let mut found: Vec<App> = running.into_iter().filter(|a| goes_by(a, name)).collect();
        if let Some(app) = found.iter().find(|a| never(&a.bundle_id)) {
            return Err(Closed::Never {
                name: app.name.clone(),
            });
        }
        match found.len() {
            0 => Err(Closed::NotRunning { name: name.into() }),
            1 => Ok(found.remove(0)),
            _ => Err(Closed::Several {
                bundle_ids: found.into_iter().map(|a| a.bundle_id).collect(),
            }),
        }
    }
}

fn goes_by(app: &App, name: &str) -> bool {
    app.bundle_id.eq_ignore_ascii_case(name) || app.name.to_lowercase() == name.to_lowercase()
}

pub fn never(bundle_id: &str) -> bool {
    let id = bundle_id.to_ascii_lowercase();
    NEVER.iter().any(|n| id.starts_with(n))
}

impl std::fmt::Display for Closed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotNamed { named } if named.is_empty() => f.write_str(
                "no app may be touched yet; the person allows one by starting this server with --app \"<name>\"",
            ),
            Self::NotNamed { named } => write!(f, "the person has allowed only {named:?}"),
            Self::Never { name } => write!(
                f,
                "{name} is never touched: it runs commands, holds secrets or gives permissions"
            ),
            Self::NotRunning { name } => write!(f, "{name} has no window; open it with open_app"),
            Self::Several { bundle_ids } => write!(
                f,
                "several apps go by this name; the person has to allow one of {bundle_ids:?}"
            ),
            Self::WhichOne { named } => write!(f, "say which app: {named:?}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, bundle_id: &str) -> App {
        App {
            pid: 1,
            name: name.into(),
            bundle_id: bundle_id.into(),
        }
    }
    fn allowed(names: &[&str]) -> Allowed {
        Allowed::new(names.iter().map(|n| (*n).into()).collect())
    }

    #[test]
    fn nothing_is_open_by_itself() {
        let closed = allowed(&[]).among(Some("Notes"), vec![app("Notes", "com.apple.Notes")]);
        assert!(matches!(closed, Err(Closed::NotNamed { .. })));
        let closed =
            allowed(&["Kanri"]).among(Some("Notes"), vec![app("Notes", "com.apple.Notes")]);
        assert!(matches!(closed, Err(Closed::NotNamed { .. })));
    }

    #[test]
    fn a_terminal_stays_shut_even_if_named() {
        let closed =
            allowed(&["Terminal"]).among(None, vec![app("Terminal", "com.apple.Terminal")]);
        assert!(matches!(closed, Err(Closed::Never { .. })));
        assert!(never("com.1password.1password"));
        assert!(never("com.microsoft.VSCode"));
        assert!(!never("com.apple.Notes"));
    }

    #[test]
    fn an_app_that_took_the_name_of_another_is_not_chosen() {
        let both = vec![
            app("Notes", "com.apple.Notes"),
            app("Notes", "org.odd.Notes"),
        ];
        let closed = allowed(&["Notes"]).among(None, both.clone());
        assert!(matches!(closed, Err(Closed::Several { .. })));
        let one = allowed(&["com.apple.notes"]).among(None, both).unwrap();
        assert_eq!(one.bundle_id, "com.apple.Notes");
    }
}
