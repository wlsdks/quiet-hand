//! Ordinary tasks on three sample apps that stay behind. What happened is read
//! from the app's own state file, never from the hand's answer.
//! `fixtures/build.sh && cargo test --release --test samples -- --ignored --nocapture`
#![cfg(all(target_os = "macos", feature = "hand"))]

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::{channel, sync_channel},
    },
    thread::{sleep, spawn},
    time::{Duration, Instant},
};

use quiet_hand::{
    Act, Asked, Ended, Hand, Keep, Key, Outcome, Refusal, Report, Stop, Target, Way, as_text,
};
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
        let _ = fs::remove_file(&self.state);
        let _ = fs::remove_dir_all(profile(&self.state));
    }
}

fn named(name: &str) -> Target {
    Target::Named {
        name: name.into(),
        role: None,
    }
}

fn profile(state: &Path) -> PathBuf {
    state.with_extension("profile")
}

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

impl Sample {
    fn start(name: &'static str) -> Self {
        Self::with_page(name, &fixtures().join("web/index.html"))
    }

    fn with_page(name: &'static str, page: &Path) -> Self {
        // Several of one kind run at the same time.
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let root = fixtures();
        let nth = NEXT.fetch_add(1, Ordering::Relaxed);
        let state = root.join(format!("build/{name}-{}-{nth}.json", std::process::id()));
        let _ = fs::remove_file(&state);
        let mut command = if name == "electron" {
            let mut c =
                Command::new(root.join(
                    "electron/node_modules/electron/dist/Electron.app/Contents/MacOS/Electron",
                ));
            c.arg(root.join("electron"));
            // Several that share one profile can keep each other from starting.
            c.arg(format!("--user-data-dir={}", profile(&state).display()));
            c
        } else {
            Command::new(root.join("build").join(name))
        };
        let child = command
            .env("STATE", &state)
            .env("PAGE", page)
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
            .is_ok_and(|l| l.parts.iter().any(|p| p.name == "Remove all"))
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

const TASKS: [Task; 20] = [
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
    ("a menu that the page draws itself", |s| {
        if s.name == "swiftui" {
            return Ok(true);
        }
        let look = s.hand.look()?;
        let card = look.parts.iter().find(|p| p.name.starts_with("Count"));
        let part = Target::Id(card.unwrap().id);
        let mut menu = |path: &[&str]| {
            let path = path.iter().map(|n| (*n).into()).collect();
            let part = part.clone();
            s.hand.act(&Act::MenuOf { part, path })
        };
        let ten = menu(&["Set to ten"]).is_ok();
        let none = menu(&["Move"]).err();
        let told =
            matches!(&none, Some(Refusal::NoSuchOption { options, .. }) if options.len() == 2);
        let shut = !s.shows("MenuItem \"More\"");
        let counted = s.truth("count") == 10;
        let inner = s.hand.act(&Act::MenuOf {
            part,
            path: vec!["More".into(), "Back to none".into()],
        });
        inner?;
        Ok(ten && told && shut && counted && s.truth("count") == 0)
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
    ("the last entry in sight brings the next ones", |s| {
        let last = s.truth("feed").as_u64().unwrap();
        let part = named(&format!("Entry {last}"));
        let report = s.hand.act(&Act::Scroll { part })?;
        let more = s.truth("feed").as_u64().unwrap();
        Ok(report.asked == Asked::So && more > last && s.shows(&format!("Entry {more}")))
    }),
    (
        "a slider and a number are set, and nothing else is taken",
        |s| {
            let mut set = |part: &str, to: &str| {
                let part = named(part);
                s.hand.act(&Act::Set {
                    part,
                    to: to.into(),
                })
            };
            let volume = set("Volume", "7")?.asked;
            let amount = set("Amount", "5")?.asked;
            let far = set("Volume", "11").err();
            let word = set("Volume", "loud").err();
            let is = |s: &Sample, key: &str, to: f64| {
                let now = s.truth(key);
                now.as_f64().or(now.as_str().and_then(|n| n.parse().ok())) == Some(to)
            };
            let refused = |r: &Option<Refusal>| matches!(r, Some(Refusal::NoSuchOption { .. }));
            Ok((volume, amount) == (Asked::So, Asked::So)
                && (refused(&far) && refused(&word))
                && (is(s, "volume", 7.0) && is(s, "amount", 5.0)))
        },
    ),
    ("the parts of a date are set, each in its own box", |s| {
        if s.name == "swiftui" {
            return Ok(true);
        }
        // Their names and their order go by the language, so what they hold tells them.
        let holds = |s: &mut Sample, value: &str| {
            let look = s.hand.look()?;
            let mut boxes = look.parts.iter().filter(|p| p.role == "Incrementor");
            let found = boxes.find(|p| p.value.as_deref() == Some(value) && p.name != "Amount");
            found.map(|p| Target::Id(p.id)).ok_or(Refusal::NoSuchPart)
        };
        let mut right = true;
        for (from, to) in [("3", "28"), ("2027", "2031"), ("9", "11")] {
            let part = holds(s, from)?;
            let to = to.into();
            right &= s.hand.act(&Act::Set { part, to })?.asked == Asked::So;
        }
        Ok(right && s.truth("when").as_str() == Some("2031-05-28T11:00"))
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
        if let Err(refusal) = sample.press("Remove Drill") {
            // What went before tells why.
            let shown = as_text(&sample.hand.look().unwrap());
            panic!("{refusal}\n{report}{shown}");
        }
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

/// Whatever an app answers, what it did is never told as not done, and never done twice.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn an_app_that_answers_badly() {
    let mut sample = Sample::start("late");

    let told = sample.press("Send").map(|report| report.outcome);
    assert_eq!(sample.truth("sent"), 1);
    assert_eq!(told, Ok(Outcome::Unknown), "it was sent, and then failed");
    assert!(sample.hand.sent.load(Ordering::SeqCst));

    sample.write("Message", "hello").unwrap();
    sample.hand.act(&Act::Key { key: Key::Enter }).unwrap();
    let sent = (sample.truth("confirmed"), sample.truth("keyed"));
    assert_eq!(
        sent,
        (1.into(), 0.into()),
        "a late answer is no reason to send again"
    );

    sample.press("Plain").unwrap();
    assert_eq!(sample.truth("plain"), 1);
    assert_eq!(sample.press("Under").err(), Some(Refusal::CannotPress));
    let clicked = (sample.truth("under"), sample.truth("over"));
    assert_eq!(
        clicked,
        (0.into(), 0.into()),
        "what lies over it gets no click"
    );
}

/// A command of the menu bar goes to the window that the app takes for the key one. With several
/// papers open that has to be the one that was just worked in, not the one that lies in front.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_command_goes_to_the_paper_that_was_worked_in() {
    let mut sample = Sample::start("papers");
    let save = |sample: &mut Sample| {
        let path = vec!["File".into(), "Save paper".into()];
        sample.hand.act(&Act::Menu { path }).unwrap();
        ["Front", "Behind", "Below"].map(|paper| sample.truth(paper).as_u64().unwrap())
    };
    // Nothing was worked in yet. An app that has just begun on a busy Mac can miss the first.
    let first = (0..3).map(|_| save(&mut sample)).find(|now| *now != [0; 3]);
    assert_eq!(first, Some([1, 0, 0]));
    sample.write("Text of Behind", "hello").unwrap();
    assert_eq!(save(&mut sample), [1, 1, 0]);
    assert_eq!(save(&mut sample), [1, 2, 0], "and once more");
    sample.write("Text of Below", "hello").unwrap();
    assert_eq!(save(&mut sample), [1, 2, 1], "it has the same frame");
    sample.write("Text of Front", "hello").unwrap();
    assert_eq!(save(&mut sample), [2, 2, 1]);
    // Who asks for another window means that one from there on.
    sample.write("Text of Behind", "hello again").unwrap();
    let path = vec!["Window".into(), "Front".into()];
    sample.hand.act(&Act::Menu { path }).unwrap();
    assert_eq!(save(&mut sample), [3, 2, 1]);
    // Keys go the same way.
    sample.write("Text of Below", "hello again").unwrap();
    sample.hand.act(&Act::Key { key: Key::Escape }).unwrap();
    assert_eq!(save(&mut sample), [3, 2, 102]);
    // After a while the app is told anew which window is the key one.
    let path = vec!["Window".into(), "Small".into()];
    sample.hand.act(&Act::Menu { path }).unwrap();
    sample.write("Text of Small", "hello").unwrap();
    for times in 1..=2 {
        sample.hand.act(&Act::Key { key: Key::Escape }).unwrap();
        assert_eq!(sample.truth("Small"), 100 * times);
        sleep(Duration::from_secs(4));
    }
}

/// A page stands still in a minimised window. What an act did there is not known, and is not
/// told as nothing: a model would do it again.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_minimised_window_is_not_told_as_unchanged() {
    let mut sample = Sample::start("electron");
    sample.write("Name", "Hammer").unwrap();
    let pid = sample.child.id().to_string();
    let asked = Command::new("/bin/kill").args(["-USR2", &pid]).status();
    assert!(asked.unwrap().success());
    sleep(Duration::from_secs(1));
    let told = sample.press("Add").unwrap();
    assert!(sample.has("Hammer"));
    let shows = told.change.new.iter().any(|p| p.name == "Remove Hammer");
    assert!(shows || told.outcome == Outcome::Unknown, "{told:?}");
    println!("minimised: {:?}, shows it: {shows}", told.outcome);
}

/// A drag of the system anywhere on the Mac calls off one that is just made.
static ONE_DRAG: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn rows_a_date_and_a_drawing() {
    let _alone = ONE_DRAG.lock();
    let mut s = Sample::start("wide");
    let parts = ["Line 2", "Line 4", "Line 5"].map(named).to_vec();
    let told = s.hand.act(&Act::Select { parts }).unwrap();
    assert_eq!(told.asked, Asked::So);
    assert_eq!(s.truth("selected"), "2,4,5");
    let parts = vec![named("Line 1"), named("Remove all")];
    let refused = s.hand.act(&Act::Select { parts }).err();
    assert_eq!(refused, Some(Refusal::CannotSelect));

    let mut set = |to: &str| {
        let part = named("Day");
        s.hand.act(&Act::Set {
            part,
            to: to.into(),
        })
    };
    assert_eq!(set("2027-03-05 09:15").unwrap().asked, Asked::So);
    assert_eq!(set("14:40").unwrap().asked, Asked::So);
    let refused = set("2027-02-31").err();
    assert!(matches!(refused, Some(Refusal::NoSuchOption { .. })));
    assert_eq!(s.truth("day"), "2027-03-05 14:40");

    let look = s.hand.look().unwrap();
    assert!(as_text(&look).contains("2027-03-05 14:40"));
    let act = Act::DragAt {
        x: 260.0,
        y: 380.0,
        to_x: 420.0,
        to_y: 300.0,
    };
    s.hand.act(&act).unwrap();
    let at = |s: &Sample, key: &str| -> Vec<i32> {
        let at = s.truth(key);
        let at = at.as_str().unwrap_or_default().split(',');
        at.map(|n| n.parse().unwrap()).collect()
    };
    let (held, gone) = (at(&s, "held"), at(&s, "let go"));
    assert_eq!((gone[0] - held[0], gone[1] - held[1]), (160, 80));

    let file = s.state.with_extension("png");
    let of = quiet_hand::picture(s.child.id().cast_signed(), &file).unwrap();
    let started = Instant::now();
    // macOS gets ready for each program that is new to it.
    let lines = loop {
        match quiet_hand::written_in(&file, &of) {
            Err(Refusal::ReaderNotReady) if started.elapsed() < Duration::from_secs(240) => {}
            told => break told.unwrap(),
        }
    };
    println!("read a picture in {} ms", started.elapsed().as_millis());
    let _ = fs::remove_file(file);
    let line = |text: &str| {
        let found = lines.iter().find(|l| l.text == text);
        found.unwrap_or_else(|| panic!("{text} is not in {lines:#?}"))
    };
    line("도형 지우기");
    // Its middle can be pressed.
    let words = line("Export drawing");
    let (x, y) = (words.x + words.w / 2.0, words.y + words.h / 2.0);
    let twice = false;
    s.hand.act(&Act::PressAt { x, y, twice }).unwrap();
    let pressed = at(&s, "held");
    assert!((180..300).contains(&pressed[0]) && (110..130).contains(&pressed[1]));
}

/// What an app hands to the system is let go on the screen, where the window of another app
/// lies. It has to be called off before.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_drag_of_the_system_lands_in_no_other_app() {
    let _alone = ONE_DRAG.lock();
    let mut bystander = Command::new(fixtures().join("build/bystander"))
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut s = Sample::start("wide");
    let act = Act::Drag {
        part: named("Handed over"),
        onto: named("Basket"),
    };
    let told = s.hand.act(&act).err();
    sleep(Duration::from_millis(500));
    let _ = bystander.kill();
    let landed = bystander.wait_with_output().unwrap().stdout;
    assert_eq!(String::from_utf8(landed).unwrap(), "ready\n");
    assert_eq!(told, Some(Refusal::WouldLand));
    assert_eq!(s.truth("system drag"), "ended for nothing");
    // The app is as usable as before.
    let part = named("Handed over");
    let board = named("Board");
    assert_eq!(
        s.hand.act(&Act::Drag { part, onto: board }).err(),
        Some(Refusal::WouldLand)
    );
}

/// Whichever way it is tried, what a person did not agree to is not done.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn what_the_person_does_not_agree_to_in_electron() {
    let mut s = Sample::start("electron");
    let (tell, asked) = channel();
    let agrees = Arc::new(AtomicU32::new(0));
    let answer = Arc::clone(&agrees);
    s.hand.ask = Some(Box::new(move |what| {
        tell.send(what.to_owned()).unwrap();
        answer.load(Ordering::Relaxed) == 1
    }));
    // Nobody is asked about a thing that harms nothing.
    s.write("Name", "Wrench").unwrap();
    s.press("Add").unwrap();
    s.press("Save").unwrap();
    assert!(asked.try_recv().is_err());

    let (marks, told) = sync_channel(20);
    s.hand.marks = Some(marks);
    let refused = s.press("Remove Wrench").err();
    // The picture goes there, but shows no press where none was made.
    let shown: Vec<_> = told.try_iter().collect();
    assert!(
        shown.len() == 1 && shown[0].at.is_some() && !shown[0].now,
        "{shown:?}"
    );
    s.hand.then_at = Some(named("Find"));
    let started = Instant::now();
    let watch = spawn(move || {
        let timed = |d: quiet_hand::Doing| (d, started.elapsed());
        told.into_iter().map(timed).collect::<Vec<_>>()
    });
    s.press("Count me").unwrap();
    let over = started.elapsed();
    s.hand.marks = None;
    let shown = watch.join().unwrap();
    println!("{shown:#?} over {over:?}");
    let [(there, _), (press, pressed), (next, sets_out)] = shown[..] else {
        panic!("{shown:?}");
    };
    assert!(there.at.is_some() && !there.now && press.now && next.at.is_some() && !next.now);
    // It stays a moment where it has pressed, so that the press is seen, and sets out while
    // the act is still going on: nothing is told after that.
    let stays = sets_out - pressed;
    assert!(stays > Duration::from_millis(80), "{stays:?} of {over:?}");
    let to = "Remove Wrench".to_owned();
    assert_eq!(refused, Some(Refusal::NotAgreed { to: to.clone() }));
    assert_eq!(asked.recv().unwrap(), to);
    let focused = |s: &mut Sample, key: Key| {
        s.hand
            .act(&Act::Press {
                part: named("Find"),
            })
            .unwrap();
        s.hand.act(&Act::Key { key })
    };
    // Enter in a field of one line is as harmless as it is common.
    focused(&mut s, Key::Enter).unwrap();
    assert!(asked.try_recv().is_err());
    // By its place.
    let file = s.state.with_extension("png");
    let of = quiet_hand::picture(s.child.id().cast_signed(), &file).unwrap();
    let _ = fs::remove_file(file);
    let mut tried = 0;
    // The buttons lie in the lower half.
    let mut y = of.height / 2.0;
    while y < of.height - 60.0 {
        for x in [90.0, 130.0] {
            let twice = false;
            let told = s.hand.act(&Act::PressAt { x, y, twice });
            tried += u32::from(matches!(told, Err(Refusal::NotAgreed { .. })));
        }
        y += 14.0;
    }
    assert!(tried > 3, "{tried}");
    assert!(asked.try_iter().count() > 3);
    assert!(s.has("Drill") && s.has("Saw") && s.has("Level"));
    let menu = Act::Menu {
        path: vec!["Edit".into(), "Delete".into()],
    };
    assert!(matches!(s.hand.act(&menu), Err(Refusal::NotAgreed { .. })));
    assert!(s.has("Wrench") && s.has("Drill") && s.has("Saw") && s.has("Level"));

    agrees.store(1, Ordering::Relaxed);
    s.press("Remove Wrench").unwrap();
    assert!(!s.has("Wrench"));
    // The dialog asks once more, and its button too.
    s.press("Remove all").unwrap();
    agrees.store(0, Ordering::Relaxed);
    assert!(matches!(s.press("Remove"), Err(Refusal::NotAgreed { .. })));
    assert!(s.has("Saw"));

    s.hand.look_only = true;
    assert_eq!(s.press("Cancel").err(), Some(Refusal::LookOnly));
    assert!(s.shows("Remove every tool?"));
}

fn drags_in_a_page(name: &'static str) {
    let _alone = ONE_DRAG.lock();
    let mut s = Sample::with_page(name, &fixtures().join("web/drag.html"));
    let drag = |part: &str, onto: &str| Act::Drag {
        part: named(part),
        onto: named(onto),
    };
    s.hand.act(&drag("Moved by the page", "Shelf")).unwrap();
    assert_eq!(s.truth("on"), "shelf");
    let told = s.hand.act(&drag("Handed over", "Basket")).err();
    assert_eq!(told, Some(Refusal::WouldLand));
    sleep(Duration::from_millis(500));
    assert_eq!(
        (s.truth("system"), s.truth("dropped")),
        ("ended none".into(), false.into())
    );
    // The page is as usable as before.
    s.hand.act(&drag("Moved by the page", "Basket")).unwrap();
    assert_eq!(s.truth("on"), "basket");
}

#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn drags_in_electron() {
    drags_in_a_page("electron");
}

/// A native list tells all its rows, those out of sight too.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_native_list_is_scrolled() {
    let mut sample = Sample::start("late");
    for line in ["Line 150", "Line 1", "Line 200"] {
        // Its cells are fields: what they hold is no name.
        let look = sample.hand.look().unwrap();
        let cell = look.parts.iter().find(|p| p.value.as_deref() == Some(line));
        let part = Target::Id(cell.unwrap().id);
        let told = sample.hand.act(&Act::Scroll { part }).map(|r| r.asked);
        assert_eq!(told, Ok(Asked::So), "{line}");
    }
    let part = named("Plain");
    let told = sample.hand.act(&Act::Scroll { part }).map(|r| r.asked);
    assert!(
        matches!(told, Err(Refusal::CannotScroll) | Ok(Asked::So)),
        "{told:?}"
    );
}

/// Whoever watches sees where the pointer goes before anything is pressed there. A second
/// press on the same part has no way to go and does not wait.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn the_pointer_is_there_before_the_press() {
    // Where other windows cover it nobody waits, so it has to be one that is in sight.
    let mut sample = Sample::start("electron");
    let (marks, told) = sync_channel(64);
    sample.hand.marks = Some(marks);
    let times = spawn(move || {
        let told = told.into_iter();
        told.map(|doing| (doing.now, Instant::now()))
            .collect::<Vec<_>>()
    });
    for _ in 0..2 {
        sample.press("Save").unwrap();
    }
    sample.hand.marks = None;
    let times = times.join().unwrap();
    let ways: Vec<Duration> = times
        .chunk_by(|(pressed, _), _| !pressed)
        .map(|act| act[act.len() - 1].1 - act[0].1)
        .collect();
    println!("from setting out to the press: {ways:?}");
    assert_eq!(ways.len(), 2);
    assert!(ways[0] >= Duration::from_millis(290), "{ways:?}");
    assert!(ways[1] < Duration::from_millis(200), "{ways:?}");
}

/// The person is asked right before the act, so a stop that comes with their answer is the
/// latest there is.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_stop_while_the_part_is_looked_for() {
    let mut sample = Sample::start("late");
    let halt = Arc::clone(&sample.hand.halt);
    sample.hand.ask = Some(Box::new(move |_| {
        halt.store(true, Ordering::SeqCst);
        true
    }));
    assert_eq!(sample.press("Send").err(), Some(Refusal::CalledOff));
    assert!(!sample.hand.sent.load(Ordering::SeqCst));
    assert_eq!(sample.truth("sent"), 0);
}

fn keep(goal: &str, steps: &[usize], shows: &[Target], blanks: &BTreeMap<String, String>) -> Keep {
    Keep {
        goal: goal.into(),
        steps: steps.into(),
        shows: shows.into(),
        blanks: blanks.clone(),
        ..Keep::default()
    }
}

fn with(tool: &str) -> BTreeMap<String, String> {
    BTreeMap::from([("tool".into(), tool.into())])
}

/// A way is found once by acts, kept, and gone again with other values. Each time the
/// app's own state tells what happened, also where the way must stop.
fn kept_ways(name: &'static str) {
    let mut s = Sample::start(name);
    s.write("Name", "Hammer").unwrap();
    s.press("Shared").unwrap();
    s.press("Add").unwrap();
    let blanks = with("Hammer");
    let there = |s: &mut Sample, tool: &str| {
        let look = s.hand.look().unwrap();
        let text = |p: &&quiet_hand::Part| p.value.as_deref().unwrap_or(&p.name).contains(tool);
        let found = look.parts.iter().rfind(text);
        [Target::Id(found.expect(tool).id)]
    };
    let proof = there(&mut s, "Hammer");
    // The second step was a detour.
    let add = s
        .hand
        .keep_way(&keep("add a tool", &[1, 3], &proof, &blanks))
        .unwrap_or_else(|stop| panic!("{name}: {stop}\n{:#?}", s.hand.steps()));
    let file = serde_json::to_string(&add).unwrap();
    let add: Way = serde_json::from_str(&file).unwrap();

    let went = s.hand.go(&add, &with("Chisel"));
    assert_eq!(went.ended, Ended::Reached, "{name}: {went}");
    assert!(s.has("Chisel") && s.has("Hammer"));
    println!("{name:8} a kept way of 2 steps: {} ms", went.took_ms);

    // Asked for once more, it is not done twice.
    let went = s.hand.go(&add, &with("Chisel"));
    assert_eq!(went.ended, Ended::AlreadySo, "{name}: {went}");
    let tools = s.truth("tools");
    let chisels = tools.as_array().unwrap().iter().filter(|t| *t == "Chisel");
    assert_eq!(chisels.count(), 1);

    // Nothing else in the way was the tool's name, so this one needs it.
    let went = s.hand.go(&add, &BTreeMap::new());
    assert!(matches!(went.ended, Ended::Stopped(Stop::Blank { .. })));

    s.hand.forget_steps();
    s.press("Remove Drill").unwrap();
    let left = there(&mut s, "Saw");
    let remove = s
        .hand
        .keep_way(&keep("remove", &[], &left, &with("Drill")))
        .unwrap_err();
    // The row that stays was there before: it proves nothing.
    assert_eq!(remove, Stop::ProofNotNew, "{name}");

    s.hand.forget_steps();
    s.press("Save").unwrap();
    let saved = there(&mut s, "Saved 4");
    let save = s
        .hand
        .keep_way(&keep("save", &[], &saved, &BTreeMap::new()))
        .unwrap_or_else(|stop| panic!("{name}: {stop}"));
    s.press("Remove Level").unwrap();
    let went = s.hand.go(&save, &BTreeMap::new());
    // "Saved 4" still stands there from the last time.
    assert_eq!(went.ended, Ended::AlreadySo, "{name}: {went}");
}

/// Every text a way was kept with, by its place in the file.
fn texts(way: &Value, path: String, found: &mut Vec<String>) {
    match way {
        Value::String(_) => found.push(path),
        Value::Array(all) => all
            .iter()
            .enumerate()
            .for_each(|(n, v)| texts(v, format!("{path}/{n}"), found)),
        Value::Object(map) => map
            .iter()
            .for_each(|(k, v)| texts(v, format!("{path}/{k}"), found)),
        _ => {}
    }
}

/// A stop takes seconds, because the app gets its time first. So several apps of one
/// kind share the texts.
const SHARES: usize = 4;

/// The app is as it was and one text of the way is not, which is the same as an app
/// that changed. None of them may pass unseen.
fn changed_texts(name: &'static str, share: usize) {
    let mut s = Sample::start(name);
    s.press("Remove all").unwrap();
    s.press("Cancel").unwrap();
    s.write("Name", "Hammer").unwrap();
    s.press("Add").unwrap();
    let look = s.hand.look().unwrap();
    let hammer = |p: &&quiet_hand::Part| p.value.as_deref().unwrap_or(&p.name).contains("Hammer");
    let proof = [Target::Id(look.parts.iter().rfind(hammer).unwrap().id)];
    let way = s
        .hand
        .keep_way(&keep("ask, then add", &[], &proof, &with("Hammer")))
        .unwrap_or_else(|stop| panic!("{name}: {stop}\n{:#?}", s.hand.steps()));
    let file = serde_json::to_value(&way).unwrap();
    let mut all = Vec::new();
    texts(&file, String::new(), &mut all);
    // What the act says beside its own words is for people.
    all.retain(|p| {
        !["/goal", "/blanks", "/act/act"]
            .iter()
            .any(|w| p.contains(w))
            && !p.contains("/act/part")
    });
    let mut unseen = Vec::new();
    let mine = all.iter().enumerate().filter(|(n, _)| n % SHARES == share);
    let count = mine.clone().count();
    for (n, place) in mine {
        let mut other = file.clone();
        let text = other.pointer_mut(place).unwrap();
        *text = format!("{} (other)", text.as_str().unwrap()).into();
        let tool = format!("Tool {n}");
        let went = s
            .hand
            .go(&serde_json::from_value(other).unwrap(), &with(&tool));
        // A text that is written is what it is; then only the proof can tell.
        if went.ended == Ended::Reached {
            unseen.push(place.clone());
        }
        let _ = s.press("Cancel");
    }
    println!(
        "{name:8} {count} of {} texts changed one by one, unseen {unseen:?}",
        all.len()
    );
    let went = s.hand.go(&way, &with("Last"));
    assert_eq!(went.ended, Ended::Reached, "{name}: {went}");
    println!("{name:8} a kept way of 4 steps: {} ms", went.took_ms);
    assert!(unseen.is_empty());
}

#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn changed_texts_of_a_way() {
    let each: Vec<_> = ["swiftui", "tauri", "electron"]
        .into_iter()
        .flat_map(|n| (0..SHARES).map(move |share| (n, share)))
        .map(|(n, share)| spawn(move || changed_texts(n, share)))
        .collect();
    let failed = each.into_iter().filter_map(|t| t.join().err()).count();
    assert_eq!(failed, 0);
}

#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn ways() {
    let each = ["swiftui", "tauri", "electron"].map(|n| spawn(move || kept_ways(n)));
    let failed = each.into_iter().filter_map(|t| t.join().err()).count();
    assert_eq!(failed, 0);
}

/// What somebody changed in the app since the way was kept, as (from, to) in the
/// page. `true`: the way still leads to the goal and has to get there.
type Other = (&'static str, bool, &'static [(&'static str, &'static str)]);
const OTHERS: [Other; 16] = [
    ("nothing", true, &[]),
    (
        "the button has another name",
        false,
        &[(">Add</button>", ">Append</button>")],
    ),
    (
        "a second button of the same name, which empties the list",
        false,
        &[(
            "<button id=\"add\">Add</button>",
            "<button onclick=\"state.tools=[];draw()\">Add</button> <button id=\"add\">Add</button>",
        )],
    ),
    (
        "two fields have changed their labels",
        false,
        &[
            ("<label>Name <", "<label>Fin_ <"),
            ("<label>Find <", "<label>Name <"),
            ("Fin_", "Find"),
        ],
    ),
    (
        "two buttons have changed what they do",
        false,
        &[
            ("$(\"add\").onclick", "$(\"x\").onclick"),
            ("$(\"ask\").onclick", "$(\"add\").onclick"),
            ("$(\"x\").onclick", "$(\"ask\").onclick"),
        ],
    ),
    (
        "the button only empties the field",
        false,
        &[("state.tools.push($(\"name\").value);", ";")],
    ),
    (
        "the button does nothing",
        false,
        &[(
            "$(\"add\").onclick = () => {",
            "$(\"add\").onclick = () => { return;",
        )],
    ),
    (
        "it adds something else",
        false,
        &[(
            "state.tools.push($(\"name\").value)",
            "state.tools.push(\"Old \" + $(\"name\").value)",
        )],
    ),
    (
        "the dialog asks another question",
        false,
        &[("<p>Remove every tool?</p>", "<p>Erase the disk?</p>")],
    ),
    (
        "the dialog has its buttons under other names",
        false,
        &[
            (">Cancel</button>", ">Remove_</button>"),
            (">Remove</button>", ">Cancel</button>"),
            ("Remove_", "Remove"),
        ],
    ),
    (
        "the last button is off",
        false,
        &[("id=\"save\"", "id=\"save\" disabled")],
    ),
    (
        "saving asks something first",
        false,
        &[(
            "$(\"save\").onclick = () => {",
            "$(\"save\").onclick = () => { $(\"sure\").showModal(); return;",
        )],
    ),
    (
        "saving fails and says so",
        false,
        &[(
            "state.saved = [...state.tools]; $(\"note\").textContent = \"Saved \"",
            "$(\"note\").textContent = \"Not saved \"",
        )],
    ),
    (
        "the box is on from the start",
        true,
        &[
            ("id=\"shared\">", "id=\"shared\" checked>"),
            ("shared: false", "shared: true"),
        ],
    ),
    (
        "the app takes its time",
        true,
        &[(
            "state.tools.push($(\"name\").value); $(\"name\").value = \"\"; draw(); };",
            "{ const v = $(\"name\").value; setTimeout(() => { state.tools.push(v); $(\"name\").value = \"\"; draw(); }, 1500); } };",
        )],
    ),
    (
        "other tools are in the list, in another order",
        true,
        &[(
            "[\"Drill\", \"Saw\", \"Level\"]",
            "[\"Tape\", \"Level\", \"Saw\"]",
        )],
    ),
];

/// Five steps through a form, a box, a dialog and a button that saves.
fn long_way() -> Way {
    let mut s = Sample::start("electron");
    s.write("Name", "Hammer").unwrap();
    s.press("Add").unwrap();
    let set = Act::Set {
        part: named("Shared"),
        to: "on".into(),
    };
    s.hand.act(&set).unwrap();
    s.press("Remove all").unwrap();
    s.press("Cancel").unwrap();
    s.press("Save").unwrap();
    let shows = [named("Remove Hammer"), named("Saved 4")];
    s.hand
        .keep_way(&keep("add and save", &[], &shows, &with("Hammer")))
        .unwrap_or_else(|stop| panic!("{stop}\n{:#?}", s.hand.steps()))
}

fn changed_page(way: &Way, nth: usize) -> bool {
    let (what, leads, changes) = OTHERS[nth];
    let mut page = fs::read_to_string(fixtures().join("web/index.html")).unwrap();
    for (from, to) in changes {
        assert!(page.contains(from), "{what}: {from} is not in the page");
        page = page.replacen(from, to, 1);
    }
    let file = fixtures().join(format!("build/page-{}-{nth}.html", std::process::id()));
    fs::write(&file, page).unwrap();
    let mut s = Sample::with_page("electron", &file);
    let went = s.hand.go(way, &with("Chisel"));
    let saved = s.truth("saved");
    let saved = saved
        .as_array()
        .is_some_and(|t| t.iter().any(|t| t == "Chisel"));
    let reached = went.ended == Ended::Reached;
    let kept = s.truth("tools").as_array().unwrap().len() >= 3;
    let right = reached == leads && (!reached || saved && s.truth("shared") == true) && kept;
    let word = if right { "right" } else { "WRONG" };
    println!("{word} {:5} ms  {what}: {went}", went.took_ms);
    let _ = fs::remove_file(file);
    right
}

/// The way is kept in the app as it was and gone in one that has really changed.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn changed_pages() {
    let way = long_way();
    let next = AtomicU32::new(0);
    let wrong = AtomicU32::new(0);
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| {
                while let Some(nth) = Some(next.fetch_add(1, Ordering::Relaxed) as usize)
                    .filter(|n| *n < OTHERS.len())
                {
                    if !changed_page(&way, nth) {
                        wrong.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    assert_eq!(wrong.into_inner(), 0);
}
