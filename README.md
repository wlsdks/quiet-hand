<h1 align="center">quiet-hand</h1>

<p align="center"><b>Let an AI use your Mac apps while you keep using your Mac.</b><br>
It works them from behind. Your mouse, your keyboard and your front window stay yours.</p>

<p align="center">
<a href="https://github.com/wlsdks/quiet-hand/releases"><img alt="Release" src="https://img.shields.io/github/v/release/wlsdks/quiet-hand?color=7c5cff"></a>
<a href="LICENSE"><img alt="MIT licence" src="https://img.shields.io/badge/licence-MIT-7c5cff"></a>
<img alt="macOS on Apple silicon" src="https://img.shields.io/badge/macOS-Apple%20silicon-7c5cff">
</p>

<p align="center"><img width="840" src="docs/groceries.webp" alt="A shopping list app with a ring of violet light around it. A violet pointer adds milk and eggs, ticks off the bread and presses Save."></p>

<p align="center"><sub>A recording of a sample app. The words at the left were added.</sub></p>

## Why this one

- **It stays out of your way.** Your pointer does not move, and an app that brings itself to the front is put back at once. A violet ring
  with the words "AI at work" and a pointer of its own show you where it works.
- **What it did once, it does again without the AI.** A task that worked is kept. The next time no model has to find
  the way: about two seconds in the app. When the app has changed, it stops at that step, and the AI learns the rest anew.
- **It checks instead of claiming.** It looks again after every press and tells what the app shows now. If it cannot tell, it says so.
- **Closed until you open it.** It reaches only the apps you name, and never terminals, password stores or System Settings.

| Four real apps, 16 tasks, always from behind | With the AI, the first time | Again, without it |
|---|---|---|
| Reached the goal | 16 of 16 | 39 of 42, the others stopped and said why |
| Said "done" and was not | 0 | 0 |
| Time, median | 23 s | **2.0 s** |
| Cost of the model, mean | $0.09 | **none** |

<sub>macOS 27.3, Claude Sonnet 5.6, 2026-12-27. The tasks were known by then; [how it was measured](trials/2026-12-27-first-release.md).
Asked through Claude Code, a kept task took one call and
7 s with its start. On tasks nobody had seen it did [45 of 48](docs/measured.md).</sub>

## Start in three steps

You need a Mac with Apple silicon and an AI app that takes MCP servers, such as Claude Code or Codex.

**1. Install.** This puts the newest release into `~/.local/bin` and checks its checksum. [Read it first](install.sh), if you like:

```sh
curl -fsSL https://raw.githubusercontent.com/wlsdks/quiet-hand/main/install.sh | sh
```

Or build it yourself with [Rust](https://rustup.rs):

```sh
cargo install --locked --git https://github.com/wlsdks/quiet-hand --tag v0.0.12
```

**2. Connect it, and name the apps it may use.** `quiet-hand apps` tells what yours are called.

```sh
claude mcp add quiet-hand -- quiet-hand mcp --app "Notes" --app "Reminders"     # Claude Code
codex mcp add quiet-hand -- quiet-hand mcp --app "Notes" --app "Reminders"      # Codex
```

Any other AI app takes the same command in its settings for MCP servers, with the full path that `which quiet-hand` gives.

**3. Allow it once** in System Settings › Privacy & Security › Accessibility. macOS lists there the app that *starts* it, your
terminal or the AI app, and gives that app the same right. [What that means](docs/how-it-works.md#the-permission) is worth a minute.

`quiet-hand check` tells what is still missing.

Now ask, in your own words:

> Add milk to my shopping list in Reminders.

> Make a note called "Trip" with these five things to pack.

> Do that again, but for Saturday.

## Safe by default

- **Nothing is open at the start.** An app you did not name is not even read, and the AI cannot add one.
- **Some apps stay shut even if you name them**: the Finder, terminals, code editors, System Settings, password stores, remote computers and AI apps.
  [The list](src/never.rs) cannot know every such app.
- **An app like Blender asks for a second word.** It is made for something else and can run any code, so you name it with
  `--app-that-runs-code "Blender"`: whoever presses it can do anything on your Mac.
- **It asks you before it sends, deletes, pays or publishes**, with an alert of macOS that the AI cannot press. Enter means no, and so
  does no answer. It knows such a button by its words, in nine languages; one that only shows a picture, or words it does not know, goes
  through unasked. `--do-not-ask` switches this off.
- **An app can be for reading only**: name it with `--look-only "Mail"`.
- **Passwords are neither read nor written.**
- **It stops rather than guess**: when two buttons share a name, a dialog comes up that was not there before, or you go to the app yourself.
- **You can read what it did** with `quiet-hand log`, from `~/Library/Application Support/quiet-hand/acts.jsonl`. Of what it typed only the length is kept.
  The names of the parts it pressed are in it, and such a name can hold what an earlier session typed.
- **One AI session at a time works an app.** A second one is told to wait until the first has ended or has rested for a minute.
- **It sends nothing anywhere.** What the AI reads in an app does go to the maker of your AI.

What it cannot do is keep an AI from being talked into something by a text inside an app you opened to it. Name few apps.

## Next to other tools

The same tasks and the same three rounds for each, on apps none was made for, always from behind. Written and scored by somebody who had
seen none of the tools.

| FSNotes, Yaak, Actual (2026-12-26) | quiet-hand, an earlier version | Cua Driver 0.86.0 | agent-desktop 1.4.1 |
|---|---|---|---|
| Tasks done | 39 of 45 | 37 of 45 | 32 of 45 |
| Time, median | 20 s | 32 s | 37 s |
| Cost of the model, one run | $0.11 | $0.19 | $0.43 |

**That shows no lead over Cua Driver in tasks done**, only in time and cost. If the app may come to the front, all three do nearly
everything. A new comparison by [rules fixed beforehand](trials/PROTOCOL.md) is under way. [All figures, and what was missed](docs/measured.md).

## Not yet

- **macOS only**, tried on macOS 27.3 with Apple silicon alone. [Trials on Windows and Linux](trials/2026-12-28-other-systems.md) tell what is possible there.
- **Dragging works only where the app does it itself**, as many boards and drawings do. Where an app begins a drag of the system, it
  could land in your own app, so it is called off. A window on another desktop was not tried, and of one that is minimised it often cannot tell what an act did. It says so then.
- **A covered window of some apps moves a little**, so that a corner shows, because they stop drawing while covered. It goes back afterwards.
- **Not measured yet**: how it feels while somebody types all the time.
- **It is version 0.0.x.** It works, and its interface will still change.

[The other limits](docs/how-it-works.md#limits)

## Read on

- [How it works from behind](docs/how-it-works.md): what it asks of macOS, the permission, every limit
- [Ways](docs/ways.md): how a task is kept, checked, stopped and learned anew
- [Use it in Rust](docs/rust.md): the crate, the same in JSON lines, and the checks
- [Measured](docs/measured.md): every figure with its trial
- [What changed](CHANGELOG.md): version by version
- [Taking part](CONTRIBUTING.md), and how to [report a security hole](SECURITY.md)

Found an app it cannot work? [Open an issue](https://github.com/wlsdks/quiet-hand/issues/new/choose) with the app, its version and what you asked. That is how it gets better.

## Licence

MIT, see [LICENSE](LICENSE). The crates it is built on are under MIT, Apache-2.0, Zlib or Unicode-3.0. The Tauri sample
app also builds five crates under MPL-2.0; it is only for the tests and no part of the crate. No code, names or pictures were
taken from the tools it was compared with.

`trials/` holds no app and no code of one. The start states are made-up notes, feeds and accounts in the files the tried apps
write (FSNotes, Yaak, Actual, NetNewsWire and Super Productivity: MIT; Kanri: GPL-3.0; DB Browser for SQLite: MPL-2.0 and
GPL-3.0-or-later). Their names belong to their owners, who have no part in this.
