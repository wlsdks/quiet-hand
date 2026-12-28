//! The kept ways and what was done, in files of this person alone.

use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use quiet_hand::{Act, Way, Went};
use serde_json::{Value, json};

use super::map::Map;

const LONGEST_NAME: usize = 60;
const LONGEST_LOG: u64 = 1_000_000;

pub struct Store(PathBuf);

impl Store {
    /// `QUIET_HAND_HOME`, or the folder macOS has for an app's own files.
    pub fn open() -> io::Result<Self> {
        let own = std::env::var_os("QUIET_HAND_HOME").map(PathBuf::from);
        let home = || {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            home.map(|h| h.join("Library/Application Support/quiet-hand"))
        };
        let root = own.or_else(home).ok_or(io::ErrorKind::NotFound)?;
        Self::at(root)
    }

    pub fn at(root: PathBuf) -> io::Result<Self> {
        for folder in ["ways", "ways/before", "maps"].map(|f| root.join(f)) {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(folder)?;
        }
        let store = Self(root);
        store.clear_moments();
        Ok(store)
    }

    /// A program that was killed could not take its picture away.
    fn clear_moments(&self) {
        let files = fs::read_dir(&self.0).into_iter().flatten().flatten();
        for file in files.map(|f| f.path()) {
            let name = file
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            let pid = name.strip_prefix("moment-").and_then(|p| p.parse().ok());
            // Asks only whether the process is there; no signal is sent.
            if pid.is_some_and(|pid: i32| unsafe { libc::kill(pid, 0) } != 0) {
                let _ = fs::remove_file(file);
            }
        }
    }

    fn file(&self, folder: &str, name: &str) -> io::Result<PathBuf> {
        let plain = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ');
        if name.trim().is_empty() || name.chars().count() > LONGEST_NAME || !name.chars().all(plain)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a name has letters, digits, spaces and dashes, 60 at the most",
            ));
        }
        Ok(self.0.join(folder).join(format!("{name}.json")))
    }

    fn map_file(&self, bundle_id: &str) -> PathBuf {
        self.0.join(format!("maps/{}.json", plain_id(bundle_id)))
    }

    /// An empty one if there is none, or none that can be read: it is learned anew.
    pub fn map(&self, bundle_id: &str) -> Map {
        let text = fs::read_to_string(self.map_file(bundle_id));
        text.ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Nothing depends on it, so a full disk stops no work.
    pub fn keep_map(&self, bundle_id: &str, map: &Map) {
        let file = self.map_file(bundle_id);
        let new = file.with_extension("new");
        let text = serde_json::to_string_pretty(map).unwrap_or_default();
        if own_file(&new)
            .and_then(|mut out| out.write_all(text.as_bytes()))
            .is_ok()
        {
            let _ = fs::rename(new, file);
        }
    }

    /// Keeps a way. One of the same name moves aside, for the case that the new one is
    /// worse. True if there was one.
    pub fn keep(&self, name: &str, way: &Way) -> io::Result<bool> {
        let file = self.file("ways", name)?;
        let new = file.with_extension("new");
        let mut out = own_file(&new)?;
        out.write_all(serde_json::to_string_pretty(way)?.as_bytes())?;
        out.sync_all()?;
        let had_one = file.exists();
        if had_one {
            fs::rename(&file, self.file("ways/before", name)?)?;
        }
        fs::rename(new, file)?;
        Ok(had_one)
    }

    pub fn way(&self, name: &str) -> io::Result<Way> {
        read(&self.file("ways", name)?)
    }

    pub fn ways(&self) -> io::Result<BTreeMap<String, Way>> {
        let mut ways = BTreeMap::new();
        for entry in fs::read_dir(self.0.join("ways"))? {
            let file = entry?.path();
            let name = file.file_stem().and_then(|n| n.to_str());
            if let (Some("json"), Some(name)) = (file.extension().and_then(|e| e.to_str()), name)
                && let Ok(way) = read(&file)
            {
                ways.insert(name.to_owned(), way);
            }
        }
        Ok(ways)
    }

    /// What was pressed, never what was written: the texts are the person's. `typed` are
    /// those written before, for a button can bear them in its name.
    pub fn note_act(
        &self,
        app: &str,
        act: &Act,
        outcome: &str,
        part: Option<String>,
        typed: &[String],
    ) {
        let mut act = json!(act);
        if let Some(part) = part {
            act["was"] = part.into();
        }
        for secret in ["text", "to"] {
            if let Some(text) = act.get_mut(secret) {
                *text = json!(format!(
                    "({} letters)",
                    text.as_str().unwrap_or_default().chars().count()
                ));
            }
        }
        hide(&mut act, typed);
        self.note("acts", json!({"app": app, "act": act, "outcome": outcome}));
    }

    /// The last acts for the person to read, the newest at the end.
    pub fn told(&self, most: usize) -> String {
        let old = fs::read_to_string(self.0.join("acts.old.jsonl")).unwrap_or_default();
        let log = old + &fs::read_to_string(self.0.join("acts.jsonl")).unwrap_or_default();
        let lines: Vec<&str> = log.lines().collect();
        let last = &lines[lines.len().saturating_sub(most)..];
        let told: Vec<String> = last
            .iter()
            .filter_map(|line| Some(in_a_line(&serde_json::from_str(line).ok()?)))
            .collect();
        told.join("\n")
    }

    /// How a way went, without the texts it met.
    pub fn note_way(&self, name: &str, went: &Went) {
        let ended = json!(went.ended);
        self.note(
            "runs",
            json!({"way": name, "ended": ended["ended"], "steps_done": went.steps_done,
                "of": went.of, "took_ms": went.took_ms}),
        );
    }

    /// A file for a moment, in the folder that only this person can open.
    pub fn scratch(&self, kind: &str) -> PathBuf {
        self.0.join(format!("moment-{}.{kind}", std::process::id()))
    }

    /// The turn on one app, for as long as the file is held; it ends with the program too.
    /// `None` if another AI session has it: two hands would undo what the other sees.
    pub fn turn(&self, bundle_id: &str) -> io::Result<Option<fs::File>> {
        let id = plain_id(bundle_id);
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(self.0.join(format!("turn-{id}.lock")))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(fs::TryLockError::WouldBlock) => Ok(None),
            Err(fs::TryLockError::Error(error)) => Err(error),
        }
    }

    /// A log that cannot be written stops no work.
    fn note(&self, log: &str, mut what: Value) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        what["at"] = now.map(|n| n.as_secs()).unwrap_or_default().into();
        let file = self.0.join(format!("{log}.jsonl"));
        if fs::metadata(&file).is_ok_and(|m| m.len() > LONGEST_LOG) {
            let _ = fs::rename(&file, file.with_extension("old.jsonl"));
        }
        let out = OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(file);
        if let Ok(mut out) = out {
            let _ = writeln!(out, "{what}");
        }
    }
}

/// `2026-12-28 17:30  com.apple.Notes  press Button "Save"  changed`
fn in_a_line(entry: &Value) -> String {
    let word = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut act = entry["act"].as_object().cloned().unwrap_or_default();
    let what = act.remove("act").map(|v| word(&v)).unwrap_or_default();
    let was = act.remove("was").map(|v| format!(" {}", word(&v)));
    if was.is_some() {
        act.remove("part");
    }
    let rest: String = act.iter().map(|(k, v)| format!(" {k} {v}")).collect();
    format!(
        "{}  {}  {what}{}{rest}  {}",
        quiet_hand::time_told(entry["at"].as_i64().unwrap_or_default()),
        word(&entry["app"]),
        was.unwrap_or_default(),
        word(&entry["outcome"]).replace('_', " ")
    )
}

fn hide(told: &mut Value, typed: &[String]) {
    match told {
        Value::String(text) => {
            for typed in typed.iter().filter(|t| !t.trim().is_empty()) {
                *text = text.replace(typed.as_str(), "…");
            }
        }
        Value::Array(all) => all.iter_mut().for_each(|v| hide(v, typed)),
        Value::Object(map) => map
            .iter_mut()
            .filter(|(key, _)| *key != "act")
            .for_each(|(_, v)| hide(v, typed)),
        _ => {}
    }
}

fn plain_id(bundle_id: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '.');
    bundle_id.replace(|c| !plain(c), "_").to_lowercase()
}

fn own_file(file: &Path) -> io::Result<fs::File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(file)
}

fn read(file: &Path) -> io::Result<Way> {
    Ok(serde_json::from_slice(&fs::read(file)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn store(test: &str) -> Store {
        let root = std::env::temp_dir().join(format!("quiet-hand-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        Store::at(root).unwrap()
    }
    fn way(goal: &str) -> Way {
        Way {
            version: 1,
            app: "app".into(),
            goal: goal.into(),
            blanks: vec![],
            steps: vec![],
            proof: vec![],
        }
    }

    #[test]
    fn a_way_learned_anew_leaves_the_one_before() {
        let store = store("anew");
        assert!(!store.keep("새 보드", &way("one")).unwrap());
        assert!(store.keep("새 보드", &way("two")).unwrap());
        assert_eq!(store.way("새 보드").unwrap().goal, "two");
        let before = read(&store.0.join("ways/before/새 보드.json")).unwrap();
        assert_eq!(before.goal, "one");
        assert_eq!(store.ways().unwrap().len(), 1);
        let file = fs::metadata(store.0.join("ways/새 보드.json")).unwrap();
        assert_eq!(file.permissions().mode() & 0o777, 0o600);
        fs::remove_dir_all(&store.0).unwrap();
    }

    #[test]
    fn one_session_at_a_time_works_an_app() {
        let store = store("turn");
        let mine = store.turn("com.apple.Notes").unwrap();
        assert!(mine.is_some());
        assert!(store.turn("com.apple.notes").unwrap().is_none());
        assert!(store.turn("com.apple.reminders").unwrap().is_some());
        drop(mine);
        assert!(store.turn("com.apple.Notes").unwrap().is_some());
        fs::remove_dir_all(&store.0).unwrap();
    }

    #[test]
    fn a_name_cannot_lead_out_of_the_folder() {
        let store = store("out");
        for name in ["../x", "a/b", "", " ", ".hidden", "a\0b"] {
            assert!(store.keep(name, &way("x")).is_err(), "{name:?}");
        }
        fs::remove_dir_all(&store.0).unwrap();
    }

    #[test]
    fn what_was_written_is_not_in_the_log() {
        let store = store("log");
        let act = serde_json::from_value(json!({"act":"set","part":"Name","to":"my secret"}));
        store.note_act("app", &act.unwrap(), "changed", None, &[]);
        let act = serde_json::from_value(json!({"act":"press","part":"Remove my secret"}));
        let was = Some("Button \"Remove my secret\"".to_owned());
        store.note_act("app", &act.unwrap(), "changed", was, &["my secret".into()]);
        let told = store.told(1);
        assert!(
            told.contains("Button \"Remove …\"") && told.ends_with("changed"),
            "{told}"
        );
        assert_eq!(store.told(9).lines().count(), 2);
        let log = fs::read_to_string(store.0.join("acts.jsonl")).unwrap();
        assert!(log.contains("Remove …") && log.contains("\"press\""));
        assert!(log.contains("(9 letters)") && !log.contains("my secret"));
        fs::remove_dir_all(&store.0).unwrap();
    }

    #[test]
    fn a_picture_of_a_program_that_is_gone_is_taken_away() {
        let store = store("moment");
        let gone = store.0.join("moment-99999999.png");
        let mine = store.scratch("png");
        fs::write(&gone, "x").unwrap();
        fs::write(&mine, "x").unwrap();
        let store = Store::at(store.0).unwrap();
        assert!(!gone.exists() && mine.exists());
        fs::remove_dir_all(&store.0).unwrap();
    }
}
