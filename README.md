# quiet-hand

Lets a program look at a Mac app and press it **from behind**. The person keeps the mouse, the keyboard and the
front window.

- **No pointer.** It sends no mouse event and never moves the pointer. It asks the app itself, through the public
  accessibility calls of macOS. The few keys it can press (Enter, Escape, Tab, arrows and the like) go to that app
  alone, not to what the person has in front.
- **The front stays with the person.** If an app brings itself forward, for a dialog say, the person's app is put
  back at once, and the answer says so (`came_forward`). Some apps take a menu command only while they are in front;
  with `may_borrow_the_front` the app may be there for about half a second, and only while nobody has touched the
  mouse or the keyboard for a second. Without it such a command is refused or changes nothing, and the answer says
  that.
- **It looks again after every act.** An app often answers "done" and has done nothing. The answer is what the app
  shows differently afterwards: `changed`, `nothing_changed` or `unknown`. It never says that something works.
- **It refuses with a reason.** A part that is switched off, a name that two parts share, an entry a menu does not
  have (with the ones it has), an app the person is using right now.
- **It does not write over what it cannot read.** A note with drawn boxes or pictures is not replaced as a whole.
- **Passwords stay unread.** The value of a password field is never asked for, and nothing is written into one.
- **Text of the app is data.** It is quoted and cut (a label at 160 characters, a text
  field at 2,000), so a label cannot pose as a line of its own.

macOS only so far. Early: the interface will change.

## Use

```toml
[dependencies]
quiet-hand = { git = "https://github.com/wlsdks/quiet-hand", rev = "<commit>" }
```

```rust
use quiet_hand::{Act, Hand, Target, as_text, change_as_text};

let mut hand = Hand::on(pid)?;
println!("{}", as_text(&hand.look()?));

let save = Target::Named { name: "Save".into(), role: None };
let report = hand.act(&Act::Press { part: save })?;
println!("{:?}\n{}", report.outcome, change_as_text(&report.change));
```

`quiet-hand <pid>` does the same line by line in JSON: `{"look":true}`, `{"act":"press","part":12}`,
`{"act":"write","part":{"name":"Name"},"text":"Saw"}`, `{"act":"choose","part":7,"option":"Machine"}`,
`{"act":"menu","path":["File","Save"]}`. The other acts are `set` (say how a control shall be, such as `"to":"on"`),
`append`, `mark`, `menu_of` (the menu of a right click), `offer` and `key`; `{"picture":"/path/file.png"}` writes a
picture of the app's own window, for which macOS needs the permission to record the screen.
`--may-borrow-the-front` allows what is said above.

## Permission

macOS charges the permission to the app that started the program. Give it to a small signed helper app of your own,
not to a terminal or an editor, or every command started there has it too. From macOS 27.3 on it can be limited to
chosen apps; `permission(bundle_id, false)` tells which of the two is given.

## Check

```sh
cargo test                                                       # no permission needed
fixtures/build.sh                                                # three sample apps: SwiftUI, Tauri, Electron
cargo test --release --test samples -- --ignored --nocapture     # the same tasks on each, side by side
```

The tasks read what happened from the sample's own state, not from this crate's answer, and a watcher counts how
often the sample came to the front.

## Measured

2026-12-26, macOS 27.3, Apple M5 Pro, the three samples side by side, three rounds.

| | Result |
|---|---|
| Tasks that reached their end, or were rightly refused | 102 of 102: SwiftUI 12, Tauri 11, Electron 11 in each round |
| Sample in front, front app changed, pointer moved | 0, 0, 0 (the Tauri sample is built so that it can never be in front) |
| One look | 45 parts: 4 ms; 3,617 parts: 184 ms (median of 20) |
| One act with the look after it | mostly 0.2 to 0.4 s; a pop-up menu 0.3 to 0.7 s, once 2.2 s |

The crate was built against these same tasks, so they show that they work, not how it does elsewhere. On three real apps
it was not made for, with tasks and scoring fixed beforehand by somebody who had not seen it
([trial](trials/2026-12-26-unseen-apps.md)):

| New tasks done | quiet-hand | agent-desktop 1.4.1 | Cua Driver 0.86.0 |
|---|---|---|---|
| From behind only | 39 of 45 (27 before the repairs) | 32 of 45 | 37 of 45 |
| Front allowed | 29 of 30 | 30 of 30 | 30 of 30 |
| Median time from behind, model cost of one run | 20 s, $0.11 | 37 s, $0.43 | 32 s, $0.19 |

39 against 37 is no shown lead. On a copy of Ontology Atlas 18 of 20 tasks reached their end
([trial](trials/2026-12-26-atlas.md)). Not tried yet: the permission limited to chosen apps, a person typing meanwhile.

## What it cannot do

Drag, draw on a canvas, or press a part for which the app offers no action. It says so instead of trying a pointer.

MIT
