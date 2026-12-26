//! Ordinary tasks on three sample apps that stay behind. What happened is read
//! from the app's own state file, never from the hand's answer.
//! `fixtures/build.sh && cargo test --release --test samples -- --ignored --nocapture`
#![cfg(target_os = "macos")]

use std::{
    fs,
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

use quiet_hand::{Act, Asked, Hand, Key, Outcome, Refusal, Report, Target, as_text};
use serde_json::Value;

struct Sample {
    name: &'static str,
    child: Child,
    hand: Hand,
    state: PathBuf,
}

impl Drop for Sample {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn named(name: &str) -> Target {
    Target::Named {
        name: name.into(),
        role: None,
    }
}

impl Sample {
    fn start(name: &'static str) -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures");
        let state = root.join(format!("build/{name}-{}.json", std::process::id()));
        let _ = fs::remove_file(&state);
        let mut command = if name == "electron" {
            let mut c =
                Command::new(root.join(
                    "electron/node_modules/electron/dist/Electron.app/Contents/MacOS/Electron",
                ));
            c.arg(root.join("electron"));
            c
        } else {
            Command::new(root.join("build").join(name))
        };
        let child = command
            .env("STATE", &state)
            .env("PAGE", root.join("web/index.html"))
            .stderr(Stdio::null())
            .spawn()
            .expect("run fixtures/build.sh first");
        let until = Instant::now() + Duration::from_secs(15);
        while !state.exists() {
            assert!(Instant::now() < until, "{name} did not start");
            sleep(Duration::from_millis(50));
        }
        let mut hand = Hand::on(child.id() as i32).expect("permission");
        while !hand
            .look()
            .is_ok_and(|l| l.parts.iter().any(|p| p.name == "Add"))
        {
            assert!(
                Instant::now() < until,
                "{name}: {}",
                as_text(&hand.look().unwrap())
            );
            sleep(Duration::from_millis(50));
        }
        Self {
            name,
            child,
            hand,
            state,
        }
    }

    fn press(&mut self, name: &str) -> Result<Report, Refusal> {
        self.hand.act(&Act::Press { part: named(name) })
    }
    fn write(&mut self, name: &str, text: &str) -> Result<Report, Refusal> {
        self.hand.act(&Act::Write {
            part: named(name),
            text: text.into(),
        })
    }
    fn truth(&self, key: &str) -> Value {
        // The page reports to another process of its app.
        sleep(Duration::from_millis(60));
        serde_json::from_str::<Value>(&fs::read_to_string(&self.state).unwrap()).unwrap()[key]
            .clone()
    }
    fn has(&self, tool: &str) -> bool {
        self.truth("tools")
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t == tool)
    }
    fn shows(&mut self, text: &str) -> bool {
        as_text(&self.hand.look().unwrap()).contains(text)
    }
}

type Task = (&'static str, fn(&mut Sample) -> Result<bool, Refusal>);

const TASKS: [Task; 16] = [
    ("add an entry in Korean", |s| {
        s.write("Name", "망치 세트")?;
        s.press("Add")?;
        Ok(s.has("망치 세트"))
    }),
    ("remove an entry", |s| {
        s.press("Remove Saw")?;
        Ok(!s.has("Saw") && s.has("Drill"))
    }),
    ("find by a word, then clear", |s| {
        s.write("Find", "Dri")?;
        let found = s.shows("Remove Drill") && !s.shows("Remove Level");
        s.write("Find", "")?;
        Ok(found && s.shows("Remove Level"))
    }),
    ("choose from a pop-up menu", |s| {
        s.hand.act(&Act::Choose {
            part: named("Kind"),
            option: "Machine".into(),
        })?;
        Ok(s.truth("kind") == "Machine")
    }),
    ("an entry that is not there leaves the menu closed", |s| {
        let refused = s.hand.act(&Act::Choose {
            part: named("Kind"),
            option: "Animal".into(),
        });
        let listed =
            matches!(&refused, Err(Refusal::NoSuchOption { options, .. }) if options.len() == 3);
        sleep(Duration::from_millis(300));
        Ok(listed
            && !s
                .hand
                .look()?
                .parts
                .iter()
                .any(|p| p.role == "MenuItem" && !p.name.is_empty()))
    }),
    ("switch a box", |s| {
        s.press("Shared")?;
        Ok(s.truth("shared") == true)
    }),
    ("press a drawn part that is no real button", |s| {
        // In SwiftUI a tap gesture offers the system no action. It takes a click.
        s.press("Count me")?;
        Ok(s.truth("count") == 1)
    }),
    ("press a point of a drawing", |s| {
        if s.name == "swiftui" {
            return Ok(true);
        }
        // The upper right corner of the page, below the title bar.
        s.hand.act(&Act::PressAt {
            x: 670.0,
            y: 60.0,
            twice: false,
        })?;
        Ok(s.truth("map") == 1)
    }),
    ("open a dialog and cancel it", |s| {
        let opened = s.press("Remove all")?;
        let told = opened.change.new.iter().any(|p| p.name == "Cancel");
        s.press("Cancel")?;
        Ok(told && s.has("Drill") && s.shows("Kept"))
    }),
    ("save", |s| {
        let report = s.press("Save")?;
        Ok(report.outcome == Outcome::Changed && s.truth("saved").is_array())
    }),
    ("a part that is off is refused", |s| {
        Ok(s.press("Send").err() == Some(Refusal::SwitchedOff))
    }),
    ("a field that puts its text back is not called done", |s| {
        if s.name == "swiftui" {
            return Ok(true);
        }
        let kept = s.write("Most", "7")?.asked == Asked::So;
        let now = s.write("Most", "50")?.asked;
        Ok(kept && now == Asked::NotSo { now: "10".into() } && s.truth("most") == "10")
    }),
    ("a hidden box is not vouched for and not set", |s| {
        if s.name == "swiftui" {
            return Ok(true);
        }
        s.write("Most", "6")?;
        s.hand.act(&Act::Key { key: Key::Tab })?;
        let look = s.hand.look()?;
        let Some(hidden) = look.parts.iter().find(|p| p.doubtful) else {
            return Ok(false);
        };
        let refused = s.hand.act(&Act::Set {
            part: Target::Id(hidden.id),
            to: "off".into(),
        });
        let pressed = s.hand.act(&Act::Key { key: Key::Space })?;
        // It stays among the parts when the focus has left, and still says "off".
        s.hand.act(&Act::Key { key: Key::Tab })?;
        let later = s.hand.look()?;
        let vouched = later
            .parts
            .iter()
            .any(|p| p.role == "CheckBox" && p.name.is_empty() && p.value.is_some());
        Ok(hidden.value.is_none()
            && hidden.beside.is_some()
            && !vouched
            && refused.err() == Some(Refusal::Doubtful)
            && pressed.asked == Asked::Unknown
            && s.truth("quiet") == false)
    }),
    ("a switch that tells no change is not called done", |s| {
        if s.name == "swiftui" {
            return Ok(true);
        }
        let set = Act::Set {
            part: named("Stubborn"),
            to: "on".into(),
        };
        let first = s.hand.act(&set)?.asked;
        // Once more would switch it back.
        let again = s.hand.act(&set).err();
        Ok(first == Asked::Unknown
            && again == Some(Refusal::Doubtful)
            && s.truth("stubborn") == true)
    }),
    ("a box is set and read anew", |s| {
        let mut set = |to: &str| {
            s.hand.act(&Act::Set {
                part: named("Shared"),
                to: to.into(),
            })
        };
        let (on, off) = (set("on")?.asked, set("off")?.asked);
        Ok(on == Asked::So && off == Asked::So && s.truth("shared") == false)
    }),
    ("a password is neither read nor written", |s| {
        let refused = s.write("Secret", "x").err() == Some(Refusal::Secret);
        let look = s.hand.look()?;
        let part = look.parts.iter().find(|p| p.secret);
        Ok(refused
            && part.is_some_and(|p| p.value.is_none())
            && !as_text(&look).contains("hunter2"))
    }),
];

fn from_behind(name: &'static str) {
    let watch = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/build/watch");
    let mut sample = Sample::start(name);
    let mut watch = Command::new(watch)
        .arg(sample.child.id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut report = String::new();
    let mut missed = 0;
    let mut tell = |task: &str, done: bool, took: Duration, why: Option<Refusal>| {
        missed += usize::from(!done);
        let word = if done { "done" } else { "MISS" };
        let why = why.map(|r| format!(": {r}")).unwrap_or_default();
        report += &format!("{name:8} {word} {:5} ms  {task}{why}\n", took.as_millis());
    };
    for (task, run) in TASKS {
        let started = Instant::now();
        let result = run(&mut sample);
        tell(task, result == Ok(true), started.elapsed(), result.err());
    }
    if name == "swiftui" {
        sample.press("Remove Drill").unwrap();
        let started = Instant::now();
        let result = sample.hand.act(&Act::Menu {
            path: vec!["File".into(), "Save tools".into()],
        });
        let saved = sample
            .truth("saved")
            .as_array()
            .is_some_and(|t| !t.iter().any(|t| t == "Drill"));
        tell(
            "a command of the menu bar",
            result.is_ok() && saved,
            started.elapsed(),
            result.err(),
        );
    }
    if name == "swiftui" {
        for (entry, end) in [
            ("Never on", Some(Refusal::OffBehind)),
            ("Clear tools", None),
        ] {
            let started = Instant::now();
            let path = vec!["File".into(), entry.into()];
            let result = sample.hand.act(&Act::Menu { path }).err();
            let done = result == end && (end.is_some() || !sample.has("Saw"));
            let task = format!("a command that wants the active app: {entry}");
            tell(&task, done, started.elapsed(), result);
        }
    }
    let mut looks: Vec<_> = (0..20).map(|_| sample.hand.look().unwrap()).collect();
    looks.sort_by_key(|l| l.took_ms);
    report += &format!(
        "{name:8} look: {} parts, median {} ms, longest {} ms\n",
        looks[10].parts.len(),
        looks[10].took_ms,
        looks[19].took_ms
    );
    drop(watch.stdin.take());
    let watched = String::from_utf8(watch.wait_with_output().unwrap().stdout).unwrap();
    println!("{report}{name:8} watched: {watched}");
    assert!(watched.starts_with("sample in front 0 times"));
    assert_eq!(missed, 0);
}

#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn swiftui() {
    from_behind("swiftui");
}

#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn tauri() {
    from_behind("tauri");
}

#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn electron() {
    from_behind("electron");
}
