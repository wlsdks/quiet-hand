//! Which apps may be touched. Nothing is, unless the person has named it.

use std::sync::OnceLock;

use quiet_hand::{App, installed, running};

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

/// An app the person has named. Once it is known which one that is, no other app of the
/// same name is taken for it.
#[derive(Clone, Debug)]
struct Named {
    name: String,
    bundle_id: OnceLock<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Allowed(Vec<Named>);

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
    NotFound {
        name: String,
    },
}

impl Allowed {
    pub fn new(names: Vec<String>) -> Self {
        let named = |name| Named {
            name,
            bundle_id: OnceLock::new(),
        };
        Self(names.into_iter().map(named).collect())
    }

    /// Finds out which apps on this Mac are meant, before any other can take a name.
    pub fn pinned(self) -> Self {
        for named in &self.0 {
            if let Some(id) = installed(&named.name) {
                let _ = named.bundle_id.set(id);
            }
        }
        self
    }

    pub fn names(&self) -> Vec<String> {
        self.0.iter().map(|n| n.name.clone()).collect()
    }

    /// The app that is meant: the only one that may be touched, if none is named.
    pub fn app(&self, asked: Option<&str>) -> Result<App, Closed> {
        self.among(asked, running())
    }

    /// The bundle identifier to start it by, if it may be touched.
    pub fn to_open(&self, asked: Option<&str>) -> Result<&str, Closed> {
        let named = self.named(asked)?;
        let name = || named.name.clone();
        match named.bundle_id.get() {
            Some(id) if never(id) => Err(Closed::Never { name: name() }),
            Some(id) => Ok(id),
            None => Err(Closed::NotFound { name: name() }),
        }
    }

    fn named(&self, asked: Option<&str>) -> Result<&Named, Closed> {
        let named = || self.names();
        match (asked, &self.0[..]) {
            (None, [only]) => Ok(only),
            (None, []) => Err(Closed::NotNamed { named: named() }),
            (None, _) => Err(Closed::WhichOne { named: named() }),
            (Some(asked), all) => all
                .iter()
                .find(|n| same(&n.name, asked) || n.bundle_id.get().is_some_and(|b| same(b, asked)))
                .ok_or_else(|| Closed::NotNamed { named: named() }),
        }
    }

    fn among(&self, asked: Option<&str>, running: Vec<App>) -> Result<App, Closed> {
        let named = self.named(asked)?;
        let meant = |app: &App| match named.bundle_id.get() {
            Some(id) => same(&app.bundle_id, id),
            None => same(&app.bundle_id, &named.name) || same(&app.name, &named.name),
        };
        let mut found: Vec<App> = running.into_iter().filter(meant).collect();
        if let Some(app) = found.iter().find(|a| never(&a.bundle_id)) {
            let name = app.name.clone();
            return Err(Closed::Never { name });
        }
        match found.len() {
            0 => Err(Closed::NotRunning {
                name: named.name.clone(),
            }),
            1 => {
                let app = found.remove(0);
                let _ = named.bundle_id.set(app.bundle_id.clone());
                Ok(app)
            }
            _ => Err(Closed::Several {
                bundle_ids: found.into_iter().map(|a| a.bundle_id).collect(),
            }),
        }
    }
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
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
            Self::NotRunning { name } => write!(f, "{name} is not running; open it with open_app"),
            Self::NotFound { name } => write!(
                f,
                "no app {name:?} was found on this Mac; the person can open it, or allow it by its bundle identifier"
            ),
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

    #[test]
    fn once_known_no_other_app_takes_the_name() {
        let allowed = allowed(&["Notes"]);
        let real = app("Notes", "com.apple.Notes");
        assert!(allowed.among(None, vec![real]).is_ok());
        let odd = app("Notes", "org.odd.Notes");
        let closed = allowed.among(None, vec![odd]);
        assert!(matches!(closed, Err(Closed::NotRunning { .. })));
    }

    #[test]
    fn a_terminal_is_not_even_started() {
        let allowed = allowed(&["com.apple.Terminal"]).pinned();
        assert!(matches!(allowed.to_open(None), Err(Closed::Never { .. })));
    }
}
