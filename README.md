# quiet-hand

Lets an AI use your Mac apps **from behind**. You keep the mouse, the keyboard and the front window.

**What it does once, it can do again without the AI.** A task that worked is kept as a *way*. The next time it goes in a few
seconds at no model cost, and checks every step. When the app has changed, the way stops where it no longer fits
and says why; the AI does the rest from there, and the way is learned anew. A way counts as done only when the app shows the
proof.

| Four real apps, 16 tasks, always from behind | By an AI, the first time | Again, as a way |
|---|---|---|
| Reached the goal | 16 of 16 | 39 of 42; the others stopped and said why |
| Said done and was not | 0 | 0 |
| Time, median | 23 s | 2.0 s |
| Model cost | $0.09 | none |

[How that was measured](trials/2026-12-27-first-release.md), and [against other tools](#measured) on tasks nobody had seen.

macOS only. Version 0.0.x: it works, and its interface will still change. [What changed](CHANGELOG.md).

## Start

You need a Mac with Apple silicon and an AI app that takes MCP servers.

1. Install, with [Rust](https://rustup.rs):

   ```sh
   cargo install --locked --git https://github.com/wlsdks/quiet-hand --tag v0.0.1
   ```

   Or take the program from [Releases](https://github.com/wlsdks/quiet-hand/releases). It is not notarized by Apple yet, so
   macOS warns about a copy that a browser has downloaded.

2. See what your apps are called, then connect. Name only the apps it may touch:

   ```sh
   quiet-hand apps
   claude mcp add quiet-hand -- quiet-hand mcp --app "Notes" --app "Reminders"     # Claude Code
   codex mcp add quiet-hand -- quiet-hand mcp --app "Notes"                        # Codex
   ```

   Other AI apps take the same command, `quiet-hand mcp --app "…"`, in their settings for MCP servers. Give the full path of
   the program there (`which quiet-hand`).

3. Switch it on in System Settings, Privacy & Security, Accessibility. macOS lists there **the app that starts it**: your
   terminal or the AI app, and that app then has the right too. Please read [Permission](#permission) first.

Then ask in plain words: "Add milk to my shopping list in Reminders."

While it works, the app gets a ring of violet light, and a violet pointer glides to where it presses. Both are only pictures:
your own pointer stays yours, clicks go through them, and they lie behind whatever covers the app. They go 12 seconds after
the last act. `--no-marks` leaves them out.

## Safety

- **Closed unless you open it.** Without `--app` nothing is reached, not even read. The AI cannot add an app.
- **Some apps stay shut even if named**: terminals, code editors, Shortcuts and Automator, System Settings, password stores and the AI
  apps themselves. Whoever can press there could run anything or give itself more rights. The list is in
  [`allowed.rs`](src/serve/allowed.rs); it cannot know every such app.
- **Passwords stay unread**, and nothing is written into such a field.
- **It stops rather than guess**: a name two parts share, a dialog that was not there before, a field that holds something
  else than what was written.
- **You can see what it did.** `~/Library/Application Support/quiet-hand/acts.jsonl` holds each act and how it ended; of
  what was typed only the length, though a part you press can bear a text of yours in its name. The ways lie beside it as plain JSON. Only your user can read them, nothing is sent
  anywhere by this program. What the AI looks at does go to the maker of your AI.
- **No code from a stranger runs.** A way holds only the acts below, but it presses what it says: go only ways you trust.
- What it cannot do: keep an AI from being talked into something by a text in an app you have opened to it. Name few apps.

## How it works from behind

- **The pointer stays.** It asks the app itself, through the public accessibility calls of macOS. Where a part offers
  no action, or a thing is only drawn (`press_at`, for a map or a canvas), a click is handed to that one window; the
  pointer on the screen does not move. The few keys it can press (Enter, Escape, Tab, arrows and the like) go to that
  app alone, not to what the person has in front.
- **The front stays with the person.** Many apps switch commands off while they are behind. For the length of an act
  the app is told that it is the active one, by events that reach that app alone; the person's app, the order of the
  windows and the target of the keyboard stay as they are. If an app brings itself forward, for a dialog say, the
  person's app is put back at once, and the answer says so (`came_forward`). A command that stays off all the same is
  refused as `off_behind`: it needs the front. With `may_borrow_the_front` the app may be there for about half a
  second, and only while nobody has touched the mouse or the keyboard for a second.
- **It looks again after every act.** An app often answers "done" and has done nothing. The answer holds what the app
  shows differently afterwards (`changed`, `nothing_changed`, `unknown`) and whether it is now as asked (`so`,
  `not_so` with what it holds instead, or `unknown`). It never says that something works.
- **It says when it does not know.** Some pages hide the real switch and draw another one, and the two disagree. Such
  a part reads "unknown", `set` refuses it, and a picture shows its state.
- **It refuses with a reason.** A part that is switched off, a name that two parts share, an entry a menu does not
  have (with the ones it has), an app the person is using right now.
- **It does not write over what it cannot read.** A note with drawn boxes or pictures is not replaced as a whole.
- **Passwords stay unread.** The value of a password field is never asked for, and nothing is written into one.
- **Text of the app is data.** It is quoted and cut (a label at 160 characters, a text
  field at 2,000), so a label cannot pose as a line of its own.

## Use it in Rust

```toml
[dependencies]
quiet-hand = { git = "https://github.com/wlsdks/quiet-hand", tag = "v0.0.1" }
```

```rust
use quiet_hand::{Act, Hand, Target, as_text, change_as_text};

let mut hand = Hand::on(pid)?;
println!("{}", as_text(&hand.look()?));

let save = Target::Named { name: "Save".into(), role: None };
let report = hand.act(&Act::Press { part: save })?;
println!("{:?}\n{}", report.outcome, change_as_text(&report.change));
```

A program that lets a model choose the app asks `never(bundle_id)` first: it tells which apps stay shut, as `quiet-hand mcp`
does by itself. With `default-features = false` only the types and rules are left, for the part that decides and never presses.

`quiet-hand <pid>` does the same line by line in JSON: `{"look":true}`, `{"act":"press","part":12}`,
`{"act":"write","part":{"name":"Name"},"text":"Saw"}`, `{"act":"choose","part":7,"option":"Machine"}`,
`{"act":"menu","path":["File","Save"]}`. The other acts are `set` (say how a control shall be, such as `"to":"on"`),
`append`, `mark`, `menu_of` (the menu of a right click), `offer`, `key` and `press_at` (a point of the window, counted
from its upper left corner); `{"picture":"/path/file.png"}` writes a picture of the app's own window and tells its width
and height in the same points. For pictures macOS needs the permission to record the screen.
`--may-borrow-the-front` allows what is said above.

## Ways that worked

Finding out how to do something in an app takes a model. Doing it again does not. What was done can be kept as a *way* and
gone again without one:

```rust
use std::collections::BTreeMap;
use quiet_hand::Keep;

// after hand.act(…) a few times, with the goal reached:
println!("{:#?}", hand.steps());                                  // (1, "set …"), (2, "press …"), …
let way = hand.keep_way(&Keep {
    goal: "add a tool".into(),
    steps: vec![1, 3],                                            // step 2 was a detour
    shows: vec![Target::Named { name: "Remove Hammer".into(), role: None }],
    blanks: BTreeMap::from([("tool".into(), "Hammer".into())]),   // will be another value next time
    ..Keep::default()
})?;
std::fs::write("add-a-tool.json", serde_json::to_string(&way)?)?;

let went = hand.go(&way, &BTreeMap::from([("tool".into(), "Chisel".into())]));
println!("{went}");                                               // "all 2 steps done, and the app shows the proof"
```

- **A part is known by what a person reads**: its name, the texts beside it, all of its row. Never by a number or by a
  point on the screen. It has to be there exactly once; nobody chooses among several.
- **Each step has to do what it did the first time**: change something, show the part as asked, ask the same question with
  the same buttons in the same order, work on the same selected rows.
- **Where something is different it stops** and says at which step and why (`Stopped`). It never tries anything else. The
  steps before that are done. This is the moment to call a model again.
- **Then it learns.** The steps that went well are the first steps of the next way: do the rest, keep it under the same name.
  The new one is kept only with a proof, like the first; the one before moves to `ways/before`.
- **`Reached` needs a proof**: something the app shows at the end and did not show before the first step. Without it the
  answer is `NotProven`. If the proof is there already, nothing is done (`AlreadySo`).
- **What cannot be checked is not kept**: a point of a picture (`press_at`), one of several parts that read alike, a step
  whose end the app did not tell, a step that needs one that was left out.
- A way is a small JSON file with the texts of the app and the values you gave; keep it as private as they are. It holds no
  password, because none is read or written. Go only ways you trust: a way presses what it says.

In JSON lines: `{"steps":true}`, `{"forget_steps":true}`, `{"keep_way":{"goal":"…","steps":[1,3],"shows":[{"name":"Remove
Hammer"}],"blanks":{"tool":"Hammer"}}}`, `{"go":<way>,"with":{"tool":"Chisel"}}`.

## Permission

macOS charges the permission to the app that started the program. If that is a terminal, every command started there has it
too; an AI app that can also run commands could then reach any app without this program and its rules. An app of its own that
holds the permission alone is the next step. Until then, give it to an app that does nothing else, if you can, and take it
back when you do not need it. From macOS 27.3 on it can be limited to
chosen apps; `permission(bundle_id, false)` tells which of the two is given.

## Check

```sh
cargo test                                                       # no permission needed
fixtures/build.sh                                                # three sample apps: SwiftUI, Tauri, Electron
cargo test --release --test samples -- --ignored --nocapture     # the same tasks on each, side by side
cargo test --release --test mcp -- --ignored --nocapture         # a way kept, stopped and learned anew, over MCP
```

The tasks read what happened from the sample's own state, not from this crate's answer, and a watcher counts how
often the sample came to the front.

## Measured

2026-12-26, macOS 27.3, Apple M5 Pro, the three samples side by side.

| | Result |
|---|---|
| Tasks that reached their end, or were rightly refused | all, in every one of the last 6 rounds: 16 on each sample (17 since), and 3 menu commands on SwiftUI |
| Sample in front, front app changed, pointer moved | 0, 0, 0 (the Tauri sample is built so that it can never be in front) |
| One look | 45 parts: 4 ms; 3,617 parts: 184 ms (median of 20) |
| One act with the look after it | mostly 0.2 to 0.4 s; a pop-up menu 0.3 to 0.7 s, once 2.2 s |

The crate was built against these same tasks, so they show that they work, not how it does elsewhere. That was tried on real apps
it was not made for, with tasks and scoring fixed beforehand by somebody who had not seen it, always from behind:

| New tasks done from behind | quiet-hand | Cua Driver 0.86.0 | agent-desktop 1.4.1 |
|---|---|---|---|
| NetNewsWire, Super Productivity, Kanri, DB Browser ([trial](trials/2026-12-26-second-unseen-apps.md)) | 45 of 48 | 14 of 16 | 9 of 16 |
| FSNotes, Yaak, Actual, an earlier version ([trial](trials/2026-12-26-unseen-apps.md)) | 39 of 45 | 37 of 45 | 32 of 45 |
| Median time, model cost of one run, first row | 19 s, $0.10 | 32 s, $0.19 | 59 s, $0.61 |
| Said done and was not, first row | 0 | 0 | 0 |

**The same again without a model**: see the table at the top. An earlier version did 39 of 39 on 13 ways, median 2.5 s
([trial](trials/2026-12-27-ways.md)). These tasks were known by then.

**Kept, stopped and learned anew by an AI** (2026-12-27, Claude Sonnet 5.6 in Claude Code, "add 렌치 to the tools and save" on
the Electron sample, one run each, the start of Claude Code in it):

| | Time | Calls | In the app itself |
|---|---|---|---|
| The first time, found and kept | 11 s | 3 | |
| Again with another tool | 7 s | 1 | about 0.7 s once the app is awake, up to 3 s right after a start |
| The app has renamed the button: stopped, finished, kept anew | 15 s | 3 | |
| Again in the changed app | 7 s | 1 | the same |

Against Cua Driver neither row shows a lead in tasks done; the lead is in time and cost. With the front allowed all three did 29
or 30 of 30. On a copy of Ontology Atlas 20 of 20 tasks reached their end in each of three rounds
([trial](trials/2026-12-26-atlas.md)). Not tried yet: the permission limited to chosen apps, a person typing meanwhile.

## Limits

- **macOS only**, tried on macOS 27.3 on Apple silicon alone.
- **Waking an app from behind is not a promise of macOS.** The calls are public, but nothing says that apps will go on
  believing them. An app without a Dock icon can lose the state while its own menu opens. A menu may show for a blink
  while its entries are read.
- **A window of Chromium or Electron that is wholly covered is moved** so far that a corner shows, because such an app
  stops drawing and tells nothing while it is covered. It is put back when nothing was asked for a
  minute, when the app comes to the front and when the program ends. `may_move_the_window = false` forbids
  it; the look then says that the window is covered.
- **A way sees what the app shows, no more.** If an app says "Saved" and has not saved, the way believes it. A button
  without a name is known by its place among its like; if two such buttons have changed places, only what follows the press
  tells.
- **No dragging**, no drawing, no scrolling by a wheel.
- A window that is minimised or on another desktop was not tried, nor were several displays.
- It sees and changes what the person could. Text of an app is quoted as data, but a model that reads it can still be
  talked into something. Give it one app, not all of them.

## Licence

MIT, see [LICENSE](LICENSE). The crates it is built on are under MIT, Apache-2.0, Zlib or Unicode-3.0. The Tauri sample
app also builds five crates under MPL-2.0; it is only for the tests and no part of the crate. No code, names or pictures were
taken from the tools it was compared with.

`trials/` holds no app and no code of one. The start states are made-up notes, feeds and accounts in the files the tried apps
write (FSNotes, Yaak, Actual, NetNewsWire and Super Productivity: MIT; Kanri: GPL-3.0; DB Browser for SQLite: MPL-2.0 and
GPL-3.0-or-later). Their names belong to their owners, who have no part in this.
