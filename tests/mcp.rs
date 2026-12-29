//! The whole road as an AI app goes it: the program itself, asked over MCP. A task is
//! done once and kept, the app changes, the way stops, the rest is done by hand, and
//! the way kept anew goes through. The app's own state tells what happened.
//! `fixtures/build.sh && cargo test --release --test mcp -- --ignored --nocapture`
#![cfg(all(target_os = "macos", feature = "hand"))]

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, Mutex, MutexGuard, PoisonError, atomic::Ordering},
    thread::sleep,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

struct Room(PathBuf);

impl Drop for Room {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Each test opens the same sample app, and two of them could not be told apart.
static ONE_APP: Mutex<()> = Mutex::new(());

struct App(
    Child,
    #[allow(dead_code, reason = "held")] MutexGuard<'static, ()>,
);

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Room {
    fn new(name: &str) -> Self {
        let room = std::env::temp_dir().join(format!("quiet-hand-{name}-{}", std::process::id()));
        fs::create_dir_all(&room).unwrap();
        Self(room)
    }

    fn app(&self, changes: &[(&str, &str)]) -> App {
        let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures");
        let mut page = fs::read_to_string(fixtures.join("web/index.html")).unwrap();
        for (from, to) in changes {
            assert!(page.contains(from), "{from}");
            page = page.replacen(from, to, 1);
        }
        fs::write(self.0.join("page.html"), page).unwrap();
        let _ = fs::remove_file(self.0.join("state.json"));
        let electron = "electron/node_modules/electron/dist/Electron.app/Contents/MacOS/Electron";
        let alone = ONE_APP.lock().unwrap_or_else(PoisonError::into_inner);
        let app = Command::new(fixtures.join(electron))
            .arg(fixtures.join("electron"))
            .arg(format!(
                "--user-data-dir={}",
                self.0.join("profile").display()
            ))
            .env("STATE", self.0.join("state.json"))
            .env("PAGE", self.0.join("page.html"))
            .stderr(Stdio::null())
            .spawn()
            .expect("run fixtures/build.sh first");
        App(app, alone)
    }

    fn saved(&self) -> Vec<String> {
        sleep(Duration::from_millis(60));
        let state = fs::read_to_string(self.0.join("state.json")).unwrap();
        let state: Value = serde_json::from_str(&state).unwrap();
        let saved = state["saved"].as_array().cloned().unwrap_or_default();
        saved.iter().map(|t| t.as_str().unwrap().into()).collect()
    }
}

struct Server {
    child: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
    id: u64,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    fn start(room: &Room, apps: &[&str]) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_quiet-hand"));
        command.arg("mcp").env("QUIET_HAND_HOME", &room.0);
        // Nobody sits there to answer.
        if !apps.contains(&"--asks") {
            command.arg("--do-not-ask");
        }
        let apps = apps.iter().filter(|app| **app != "--asks");
        for app in apps {
            match app.starts_with("--") {
                true => command.arg(app),
                false => command.args(["--app", app]),
            };
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let to = child.stdin.take().unwrap();
        let from = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            to,
            from,
            id: 0,
        }
    }

    fn ask(&mut self, method: &str, params: &Value) -> Value {
        self.id += 1;
        let request = json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params});
        writeln!(self.to, "{request}").unwrap();
        let mut line = String::new();
        self.from.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], self.id);
        answer
    }

    /// The text, or as an error what the tool refused.
    fn call(&mut self, name: &str, arguments: Value) -> Result<String, String> {
        let answer = self.ask("tools/call", &json!({"name": name, "arguments": arguments}));
        let result = &answer["result"];
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        match result["isError"].as_bool() {
            Some(false) => Ok(text.into()),
            _ => Err(text.into()),
        }
    }

    fn wait_for(&mut self, text: &str) {
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            let look = self.call("look", json!({}));
            if look.as_ref().is_ok_and(|l| l.contains(text)) {
                return;
            }
            assert!(Instant::now() < until, "{look:?}");
            sleep(Duration::from_millis(100));
        }
    }
}

#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_way_that_stops_is_learned_anew() {
    let room = Room::new("anew");
    let mut hand = Server::start(&room, &["com.github.Electron"]);
    let hello = hand.ask("initialize", &json!({"protocolVersion": "2025-11-25"}));
    assert_eq!(hello["result"]["serverInfo"]["name"], "quiet-hand");

    let app = room.app(&[]);
    hand.wait_for("Remove all");
    let acts = json!({"acts": [
        {"act": "set", "part": "Name", "to": "렌치"},
        {"act": "press", "part": "Add"},
        {"act": "press", "part": "Save"}]});
    let done = hand.call("acts", acts).unwrap();
    assert!(
        done.contains("step 1:") && done.contains("step 3:"),
        "{done}"
    );
    let keep = |tool: &str, steps: [usize; 3]| {
        json!({"name": "공구 더하기", "goal": "add a tool and save", "steps": steps,
            "shows": [format!("Remove {tool}"), "Saved 4"], "blanks": {"tool": tool}})
    };
    println!(
        "{}",
        hand.call("keep_way", keep("렌치", [1, 2, 3])).unwrap()
    );
    drop(app);

    // The next version of the app calls the button something else.
    let app = room.app(&[(">Add</button>", ">Append</button>")]);
    hand.wait_for("Remove all");
    let go = |tool: &str| json!({"name": "공구 더하기", "with": {"tool": tool}});
    let stopped = hand.call("go_way", go("톱")).unwrap_err();
    println!("{stopped}");
    assert!(stopped.contains("stopped after 1 of 3 steps"));
    assert!(room.saved().is_empty());
    // The answer holds the look, so that nobody has to ask for it.
    assert!(stopped.contains("\"Append\""));
    // A window that comes up ends a row of acts before the next one.
    let acts = json!({"acts": [{"act": "press", "part": "Remove all"}, {"act": "press", "part": "Remove"}]});
    let asks = hand.call("acts", acts).unwrap();
    assert!(asks.contains("1 acts not done"), "{asks}");
    hand.call("press", json!({"part": "Cancel"})).unwrap();

    hand.call("press", json!({"part": "Append"})).unwrap();
    hand.call("press", json!({"part": "Save"})).unwrap();
    println!("{}", hand.call("steps", json!({})).unwrap());
    let kept = hand.call("keep_way", keep("톱", [1, 4, 5])).unwrap();
    assert!(kept.contains("put aside"), "{kept}");
    drop(app);

    let _app = room.app(&[(">Add</button>", ">Append</button>")]);
    hand.wait_for("Remove all");
    let started = Instant::now();
    println!("{}", hand.call("go_way", go("줄자")).unwrap());
    println!("the way learned anew: {} ms", started.elapsed().as_millis());
    assert!(room.saved().contains(&"줄자".into()));
    // A button bears what the way typed.
    hand.call("press", json!({"part": "Remove 줄자"})).unwrap();

    let picture = hand.ask("tools/call", &json!({"name": "picture", "arguments": {}}));
    println!("picture: {}", picture["result"]["content"][0]["type"]);
    let left: Vec<_> = fs::read_dir(&room.0)
        .unwrap()
        .filter_map(|f| f.ok()?.file_name().into_string().ok())
        .filter(|f| f.starts_with("moment"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    let log = fs::read_to_string(room.0.join("acts.jsonl")).unwrap();
    assert!(!log.contains("렌치") && !log.contains("줄자"), "{log}");
}

/// A page that draws its list anew again and again gives its parts new numbers. The ones
/// told before still mean the same, until the list is another one.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_number_outlives_the_part_drawn_anew() {
    let room = Room::new("anew");
    let mut hand = Server::start(&room, &["com.github.Electron"]);
    let mut app = room.app(&[
        (
            "b.textContent = \"Remove \" + t",
            "b.textContent = \"Remove\"",
        ),
        ("more(); draw();", "more(); draw(); setInterval(draw, 250);"),
    ]);
    hand.wait_for("Remove all");
    // The number of the button in the row of a tool.
    let button_of = |look: &str, tool: &str| -> u64 {
        let mut lines = look.lines().skip_while(|l| !l.contains(tool));
        let line = lines.find(|l| l.contains("Button \"Remove\"")).unwrap();
        line.split_whitespace().next().unwrap().parse().unwrap()
    };
    let look = hand.call("look", json!({})).unwrap();
    println!("{look}");
    let (drill, saw) = (button_of(&look, "Drill"), button_of(&look, "Saw"));
    sleep(Duration::from_millis(1_500));
    let now = hand.call("look", json!({})).unwrap();
    assert_ne!(button_of(&now, "Saw"), saw, "the page has not drawn anew");
    // The button can go in the very moment of the press. The hand must not call that done;
    // whoever asked looks first, and the number still holds.
    let mut told = hand.call("press", json!({"part": saw})).unwrap();
    for _ in 0..4 {
        println!("{told}");
        let now = hand.call("look", json!({}));
        let now = now.unwrap_or_else(|e| panic!("{e}; the app itself: {:?}", app.0.try_wait()));
        if !now.contains("Saw") {
            break;
        }
        assert!(!told.contains("the app shows a change"), "{told}");
        told = hand.call("press", json!({"part": saw})).unwrap();
    }
    sleep(Duration::from_millis(800));
    // The list is another one now, so nobody guesses which button this was.
    let refused = hand.call("press", json!({"part": drill})).unwrap_err();
    println!("{refused}");
    assert!(refused.contains("Button \"Remove\""), "{refused}");
    hand.call("press", json!({"part": "Save"})).unwrap();
    assert_eq!(room.saved(), ["Drill", "Level"]);
    drop(app);
}

/// The tool itself compares what the task was to bring, and tells the menu bar whole.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_goal_is_compared_and_the_menu_bar_told_whole() {
    let room = Room::new("goal");
    let mut hand = Server::start(&room, &["com.github.Electron"]);
    let app = room.app(&[]);
    hand.wait_for("Remove all");
    let acts = |goal: Value| {
        json!({"goal": goal, "acts": [
            {"act": "press", "part": "Remove Saw"}, {"act": "press", "part": "Save"}]})
    };
    let told = hand
        .call(
            "acts",
            acts(json!({"shows": ["Saved 2"], "gone": ["Remove Saw"]})),
        )
        .unwrap();
    println!("{told}");
    assert!(
        told.contains("goal reached: the app shows it as you said"),
        "{told}"
    );
    assert_eq!(room.saved().len(), 2);

    // Not reached is told as that, though each act went well.
    let more = json!({"goal": {"shows": ["Saved 9"], "gone": ["Remove Drill"]},
        "acts": [{"act": "press", "part": "Save"}]});
    let told = hand.call("acts", more).unwrap();
    println!("{told}");
    assert!(told.contains("GOAL NOT REACHED"), "{told}");
    assert!(
        told.contains("Saved 9") && told.contains("Remove Drill"),
        "{told}"
    );

    let started = Instant::now();
    let bar = hand.call("menu", json!({"path": []})).unwrap();
    println!("{bar}\nthe menu bar: {} ms", started.elapsed().as_millis());
    assert!(bar.lines().count() > 3, "{bar}");
    let guess = hand.call("menu", json!({"path": ["File", "No such command"]}));
    let guess = guess.unwrap_err();
    let first = bar.lines().find(|l| l.starts_with('"')).unwrap();
    assert!(guess.contains(first), "{guess}");
    drop(app);
}

/// A whole plan goes in one call, through a dialog that comes late. It stops, with nothing
/// pressed after it, as soon as the app does something else than was thought.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_plan_goes_through_a_dialog_it_foresaw_and_no_other() {
    let room = Room::new("plan");
    let plan = |then: &str| {
        json!({"acts": [
            {"act": "set", "part": "Name", "to": "Wrench"},
            {"act": "press", "part": "Add", "then": "Remove Wrench"},
            {"act": "press", "part": "Cancel", "if": "Remove every tool?"},
            {"act": "press", "part": "Remove all", "then": then},
            {"act": "press", "part": "Remove", "then": "Remove all"},
            {"act": "press", "part": "Save", "then": "Saved 0"}]})
    };
    let ask = "$(\"ask\").onclick = () => $(\"sure\").showModal();";
    let late = "$(\"ask\").onclick = () => { $(\"note\").textContent = \"Working\"; \
         setTimeout(() => $(\"sure\").showModal(), 900); };";
    let mut hand = Server::start(&room, &["com.github.Electron"]);

    let app = room.app(&[(ask, late)]);
    hand.wait_for("Remove all");
    let started = Instant::now();
    let told = hand.call("acts", plan("Remove every tool?")).unwrap();
    println!("{told}\nsix acts: {} ms", started.elapsed().as_millis());
    assert!(told.contains("press left out"), "{told}");
    assert!(told.contains("as thought, it shows \"Saved 0\""), "{told}");
    assert_eq!(room.saved().len(), 0);
    drop(app);

    // The same plan, but the dialog asks something else.
    let app = room.app(&[(ask, late), ("Remove every tool?", "Erase the disk?")]);
    hand.wait_for("Remove all");
    let told = hand.call("acts", plan("Remove every tool?")).unwrap();
    println!("{told}");
    assert!(told.contains("something else came up"), "{told}");
    assert!(
        told.contains("Erase the disk?") && told.contains("2 acts not done"),
        "{told}"
    );
    // Nothing went on: the dialog still stands there and the tools are still in the list.
    let look = hand.call("look", json!({})).unwrap();
    assert!(look.contains("Erase the disk?"), "{look}");
    hand.call("press", json!({"part": "Cancel"})).unwrap();
    assert!(
        hand.call("look", json!({}))
            .unwrap()
            .contains("Remove Wrench")
    );

    // What was there before proves nothing, and a text that never comes ends it.
    for text in ["Tools", "Never shown"] {
        let row = json!({"acts": [
            {"act": "press", "part": "Count me", "then": text}, {"act": "press", "part": "Save"}]});
        // The button bears its count from the second time on.
        let row: Value = match text {
            "Tools" => row,
            _ => serde_json::from_str(&row.to_string().replace("Count me", "Counted 1")).unwrap(),
        };
        let told = hand.call("acts", row).unwrap();
        println!("{told}");
        assert!(told.contains("1 acts not done"), "{told}");
    }
    drop(app);
}

/// The page takes the press, and says a second later and for a moment only that it failed.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_message_that_was_gone_before_anybody_looked() {
    let room = Room::new("passing");
    let _app = room.app(&[(
        "$(\"note\").textContent = \"Saved \" + state.tools.length;",
        "$(\"note\").textContent = \"Sent\"; setTimeout(() => { $(\"note\").textContent = \"The disk is full\"; \
         setTimeout(() => $(\"note\").textContent = \"\", 300); }, 1200);",
    )]);
    let mut hand = Server::start(&room, &["com.github.Electron"]);
    hand.wait_for("Remove all");
    let told = hand.call("press", json!({"part": "Save"})).unwrap();
    assert!(
        told.contains("Sent") && !told.contains("in passing"),
        "{told}"
    );
    sleep(Duration::from_secs(3));
    let look = hand.call("look", json!({})).unwrap();
    let (shown, said) = look.split_once("said in passing").expect(&look);
    println!("{said}");
    assert!(
        !shown.contains("The disk is full") && said.contains("\"The disk is full\" in "),
        "{look}"
    );
    // Once is enough.
    assert!(!hand.call("look", json!({})).unwrap().contains("in passing"));
}

/// A dialog can be late: the page says "Working" at once and asks a moment later. A row of
/// acts must not press into it. Then an act takes the app's only window away, and that
/// is told as done.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_late_dialog_and_a_window_that_goes() {
    let room = Room::new("late");
    let _app = room.app(&[(
        "$(\"ask\").onclick = () => $(\"sure\").showModal();",
        "let nth = 0; $(\"ask\").onclick = () => { $(\"note\").textContent = \"Working \" + nth; \
         setTimeout(() => $(\"sure\").showModal(), [90, 120, 140, 160, 200, 350][nth++]); };",
    )]);
    let mut hand = Server::start(&room, &["com.github.Electron"]);
    hand.wait_for("Remove all");
    for _ in 0..6 {
        let row = json!({"acts": [
            {"act": "press", "part": "Remove all"}, {"act": "press", "part": "Remove"}]});
        let told = hand.call("acts", row);
        let told = told.unwrap_or_else(|refused| refused);
        println!("{}", told.lines().last().unwrap());
        hand.wait_for("Remove every tool?");
        hand.call("press", json!({"part": "Cancel"})).unwrap();
    }
    hand.call("press", json!({"part": "Save"})).unwrap();
    assert_eq!(room.saved().len(), 3);

    let closed = hand.call("menu", json!({"path": ["File", "Close Window"]}));
    println!("{closed:?}");
    assert!(closed.is_ok());
}

/// The ring and the pointer lie directly above the app, so what covers the app covers them.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn the_person_sees_where_the_hand_works() {
    let room = Room::new("marks");
    let app = room.app(&[]);
    let marks = || {
        let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/build/marks");
        let told = Command::new(program).arg(app.0.id().to_string()).output();
        String::from_utf8(told.unwrap().stdout).unwrap()
    };
    let mut hand = Server::start(&room, &["com.github.Electron"]);
    hand.wait_for("Remove all");
    assert_eq!(marks(), "", "a look shows nothing");
    hand.call("press", json!({"part": "Save"})).unwrap();
    sleep(Duration::from_millis(700));
    assert_eq!(marks(), "around\n");
    // The marks end with the server, also when it is killed.
    drop(hand);
    sleep(Duration::from_millis(500));
    assert_eq!(marks(), "");

    let mut hand = Server::start(&room, &["com.github.Electron", "--no-marks"]);
    hand.wait_for("Remove all");
    hand.call("press", json!({"part": "Add"})).unwrap();
    assert_eq!(marks(), "");
}

/// Closed doors of an app that is allowed: the services of other apps, a part of an app that
/// was opened anew since, and any act after the person has called it off.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn what_an_allowed_app_does_not_open() {
    let room = Room::new("doors");
    let app = room.app(&[]);
    let mut hand = Server::start(&room, &["com.github.Electron"]);
    hand.wait_for("Remove all");
    let refused = hand.call("menu", json!({"path": ["Electron", "Services", "x"]}));
    assert!(refused.unwrap_err().contains("other apps"));

    let shown = hand.call("look", json!({})).unwrap();
    let line = shown.lines().find(|l| l.contains("\"Save\"")).unwrap();
    let number: u32 = line.split_whitespace().next().unwrap().parse().unwrap();
    drop(app);
    sleep(Duration::from_secs(1));
    let app = room.app(&[]);
    hand.wait_for("Remove all");
    let refused = hand.call("press", json!({"part": number}));
    assert!(refused.unwrap_err().contains("no such part"));

    let mut hand = quiet_hand::Hand::on(app.0.id().cast_signed()).unwrap();
    let halt = Arc::clone(&hand.halt);
    // While it still looks for the first time.
    std::thread::spawn(move || {
        sleep(Duration::from_millis(2));
        halt.store(true, Ordering::Relaxed);
    });
    let save = quiet_hand::Target::Named {
        name: "Save".into(),
        role: None,
    };
    let act = quiet_hand::Act::Press { part: save };
    assert_eq!(hand.act(&act).err(), Some(quiet_hand::Refusal::CalledOff));
    assert!(!room.0.join("state.json").exists() || room.saved().is_empty());
}

/// Words on a canvas are no part. They are read from a picture, and its points can be pressed
/// and drawn between.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_drawing_is_read_and_drawn_on() {
    let room = Room::new("drawing");
    let _app = room.app(&[
        ("width=\"60\" height=\"60\"", "width=\"300\" height=\"200\""),
        (
            "more(); draw();",
            "const pen = $(\"map\").getContext(\"2d\"); pen.font = \"20px system-ui\";
             pen.fillText(\"Export drawing\", 40, 60); pen.fillText(\"도형 지우기\", 40, 150);
             const at = (e) => [e.offsetX, e.offsetY].map(String);
             $(\"map\").onpointerdown = (e) => { state.saved = at(e); };
             $(\"map\").onpointerup = (e) => { state.saved.push(...at(e)); tell(); };
             more(); draw();",
        ),
    ]);
    let mut hand = Server::start(&room, &["com.github.Electron"]);
    hand.wait_for("Remove all");
    let until = Instant::now() + Duration::from_secs(240);
    let read = loop {
        match hand.call("read_picture", json!({})) {
            Err(told) if told.contains("ready") && Instant::now() < until => println!("{told}"),
            told => break told.unwrap(),
        }
    };
    let point = |text: &str| -> (f64, f64) {
        let line = read.lines().find(|l| l.contains(text));
        let line = line.unwrap_or_else(|| panic!("{text} is not in {read}"));
        let (x, y) = line.split_once(' ').unwrap().0.split_once(',').unwrap();
        (x.parse().unwrap(), y.parse().unwrap())
    };
    let ((x, y), (to_x, to_y)) = (point("Export drawing"), point("도형 지우기"));
    hand.call("press_at", json!({"x": x, "y": y})).unwrap();
    let on = |room: &Room| -> Vec<f64> {
        let saved = room.saved();
        saved.iter().map(|n| n.parse().unwrap()).collect()
    };
    let near = |is: &[f64], meant: [f64; 2]| {
        assert!(
            (is[0] - meant[0]).abs() < 25.0 && (is[1] - meant[1]).abs() < 8.0,
            "{is:?} {meant:?}"
        );
    };
    near(&on(&room), [103.0, 53.0]);
    let act = json!({"x": x, "y": y, "to_x": to_x, "to_y": to_y});
    hand.call("drag_at", act).unwrap();
    let drawn = on(&room);
    near(&drawn[..2], [103.0, 53.0]);
    near(&drawn[2..], [90.0, 143.0]);
}

/// Two sessions share the folder of the person, and so the turn on each app.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_second_session_waits_for_its_turn() {
    let room = Room::new("turn");
    let app = room.app(&[]);
    let mut first = Server::start(&room, &["com.github.Electron"]);
    first.wait_for("Remove all");
    let mut second = Server::start(&room, &["com.github.Electron"]);
    for (tool, said) in [("look", json!({})), ("press", json!({"part": "Save"}))] {
        let refused = second.call(tool, said).unwrap_err();
        assert!(refused.contains("another AI session"), "{refused}");
    }
    assert!(room.saved().is_empty());

    let found = first.call("look", json!({"find": "remove drill"})).unwrap();
    assert!(found.contains("\"Remove Drill\""), "{found}");
    assert!(!found.contains("\"Save\""), "{found}");
    let none = first.call("look", json!({"find": "no such text"}));
    assert!(none.unwrap().contains("nothing here reads"));

    // The same session keeps its turn when the app is opened anew.
    drop(app);
    let _app = room.app(&[]);
    first.wait_for("Remove all");
    drop(first);
    second.wait_for("Remove all");
    second.call("press", json!({"part": "Save"})).unwrap();
    assert_eq!(room.saved().len(), 3);
}

/// A letter is longer than a look tells, and an answer can take its time.
#[test]
#[ignore = "needs a Mac's accessibility permission and the built samples"]
fn a_long_letter_is_read_and_a_slow_answer_waited_for() {
    let room = Room::new("read");
    let letter: String = (1..=900).map(|n| format!("Sentence {n}. ")).collect();
    let page = format!("<p id=\"letter\">{letter}</p><ul id=\"list\">");
    let slow = "$(\"save\").onclick = () => { setTimeout(() => { $(\"letter\").textContent = \"Sent now\"; }, 2000); };";
    let _app = room.app(&[
        ("<ul id=\"list\">", &page),
        ("$(\"ask\").onclick", &format!("{slow}\n$(\"ask\").onclick")),
        (
            "$(\"save\").onclick = () => { state",
            "const never = () => { state",
        ),
    ]);
    let mut hand = Server::start(&room, &["com.github.Electron"]);
    hand.wait_for("Remove all");
    let look = hand.call("look", json!({"find": "Sentence 1."})).unwrap();
    assert!(look.contains("letters more") && !look.contains("Sentence 900"));
    let line = look.lines().find(|l| l.contains("Sentence 1.")).unwrap();
    let part: u32 = line.split_whitespace().next().unwrap().parse().unwrap();
    let all = hand.call("read", json!({"part": part})).unwrap();
    assert!(all.contains("Sentence 1.") && all.contains("Sentence 900."));

    hand.call("press", json!({"part": "Save"})).unwrap();
    let not_yet = hand.call("wait", json!({"text": "Nowhere", "seconds": 1}));
    assert!(not_yet.unwrap_err().contains("does not show"));
    let came = hand.call("wait", json!({"text": "sent now"})).unwrap();
    assert!(came.starts_with("there after"), "{came}");
    let again = hand.call("wait", json!({"text": "Sent now"})).unwrap();
    assert!(again.contains("already"), "{again}");
    let gone = json!({"text": "Sentence 900", "gone": true});
    assert!(hand.call("wait", gone).unwrap().contains("not there"));
    let secret = hand.call("read", json!({"part": "Secret"})).unwrap_err();
    assert!(secret.contains("password"), "{secret}");
}

/// By its number the Finder is as shut as by its name, before anything is asked of it.
#[test]
fn a_number_opens_no_closed_door() {
    let finder = Command::new("/usr/bin/pgrep")
        .args(["-x", "Finder"])
        .output();
    let finder = String::from_utf8(finder.unwrap().stdout).unwrap();
    let Some(pid) = finder.lines().next() else {
        return println!("no Finder runs here");
    };
    let done = Command::new(env!("CARGO_BIN_EXE_quiet-hand"))
        .args([pid, "--app-that-runs-code", "Finder"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let told = String::from_utf8(done.stderr).unwrap();
    assert!(
        !done.status.success() && told.contains("never touched"),
        "{told}"
    );
}

/// No permission is needed for this: nothing is reached.
#[test]
fn an_app_that_was_not_allowed_stays_shut() {
    let room = Room::new("shut");
    let mut none = Server::start(&room, &[]);
    let refused = none.call("look", json!({"app": "Finder"})).unwrap_err();
    assert!(refused.contains("no app may be touched yet"), "{refused}");

    let mut one = Server::start(&room, &["org.example.nothing"]);
    for (tool, said) in [
        ("look", json!({"app": "Finder"})),
        ("press", json!({"app": "Finder", "part": 1})),
        ("open_app", json!({"app": "Terminal"})),
    ] {
        let refused = one.call(tool, said).unwrap_err();
        assert!(refused.contains("has allowed only"), "{refused}");
    }
}
