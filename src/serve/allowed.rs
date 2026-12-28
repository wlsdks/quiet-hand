//! Which apps may be touched. Nothing is, unless the person has named it.

use std::sync::OnceLock;

use quiet_hand::{App, bundle_id_of, installed, never, running, runs_code};

/// An app the person has named. Once it is known which one that is, no other app of the
/// same name is taken for it.
#[derive(Clone, Debug)]
struct Named {
    name: String,
    bundle_id: OnceLock<String>,
    /// The person has said that it may be touched although it runs code.
    may_run_code: bool,
    /// Only to be looked at.
    look_only: bool,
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
    /// It runs code, and the person has not said that they know.
    RunsCode {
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

impl Named {
    fn is_open(&self, bundle_id: &str, name: impl FnOnce() -> String) -> Result<(), Closed> {
        if never(bundle_id) {
            Err(Closed::Never { name: name() })
        } else if runs_code(bundle_id) && !self.may_run_code {
            Err(Closed::RunsCode { name: name() })
        } else {
            Ok(())
        }
    }
}

impl Allowed {
    pub fn new(names: Vec<String>) -> Self {
        Self::default().and(names, false, false)
    }

    /// With these too, of which the person knows that they run code.
    pub fn and_what_runs_code(self, names: Vec<String>) -> Self {
        self.and(names, true, false)
    }

    /// With these too, which are looked at and never pressed.
    pub fn and_to_look_at(self, names: Vec<String>) -> Self {
        self.and(names, false, true)
    }

    /// If an app is named both ways, the narrower one counts.
    pub fn look_only(&self, app: &App) -> bool {
        let is_it = |n: &&Named| {
            let id = n.bundle_id.get().is_some_and(|b| same(b, &app.bundle_id));
            id || same(&n.name, &app.name) || same(&n.name, &app.bundle_id)
        };
        self.0.iter().filter(is_it).any(|n| n.look_only)
    }

    fn and(mut self, names: Vec<String>, may_run_code: bool, look_only: bool) -> Self {
        self.0.extend(names.into_iter().map(|name| Named {
            name,
            bundle_id: OnceLock::new(),
            may_run_code,
            look_only,
        }));
        self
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
            Some(id) => named.is_open(id, name).map(|()| id.as_str()),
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
        for app in &found {
            named.is_open(&app.bundle_id, || app.name.clone())?;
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

/// Whether a script may have this process. By its number too, what stays shut stays shut.
pub fn by_number(pid: i32, may_run_code: bool) -> Result<(), Closed> {
    // A program that is no app has no identifier to know it by.
    let Some(id) = bundle_id_of(pid) else {
        return Ok(());
    };
    let named = Named {
        name: id.clone(),
        bundle_id: OnceLock::new(),
        may_run_code,
        look_only: false,
    };
    named.is_open(&id, || id.clone())
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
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
            Self::RunsCode { name } => write!(
                f,
                "{name} can run any code, so whoever presses it can do anything on this Mac. It stays shut until the person, knowing that, starts this server with --app-that-runs-code \"{name}\""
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

    #[test]
    fn an_app_named_both_ways_is_only_looked_at() {
        let names = || vec!["Notes".to_owned()];
        let notes = app("Notes", "com.apple.Notes");
        assert!(!Allowed::new(names()).look_only(&notes));
        let both = Allowed::new(names()).and_to_look_at(names());
        assert!(both.look_only(&notes));
        let by_id = Allowed::new(names()).and_to_look_at(vec!["com.apple.notes".into()]);
        assert!(by_id.look_only(&notes));
    }

    fn app(name: &str, bundle_id: &str) -> App {
        App {
            pid: 1,
            name: name.into(),
            bundle_id: bundle_id.into(),
            path: format!("/Applications/{name}.app").into(),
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
    }

    #[test]
    fn an_app_that_runs_code_opens_only_to_who_said_they_know() {
        let blender = || vec![app("Blender", "org.blenderfoundation.blender")];
        let closed = allowed(&["Blender"]).among(None, blender());
        assert!(matches!(closed, Err(Closed::RunsCode { .. })));
        let knows = |name: &str| Allowed::default().and_what_runs_code(vec![name.into()]);
        assert!(knows("Blender").among(None, blender()).is_ok());
        let closed = knows("Terminal").among(None, vec![app("Terminal", "com.apple.Terminal")]);
        assert!(matches!(closed, Err(Closed::Never { .. })));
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
