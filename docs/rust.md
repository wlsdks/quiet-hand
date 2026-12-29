# Use it in Rust, or line by line

```toml
[dependencies]
quiet-hand = { git = "https://github.com/wlsdks/quiet-hand", tag = "v0.0.12" }
```

```rust
use quiet_hand::{Act, Hand, Target, as_text, change_as_text};

let mut hand = Hand::on(pid)?;
println!("{}", as_text(&hand.look()?));

let save = Target::Named { name: "Save".into(), role: None };
let report = hand.act(&Act::Press { part: save })?;
println!("{:?}\n{}", report.outcome, change_as_text(&report.change));
```

A program that lets a model choose the app asks `never(bundle_id)` first: it tells which apps stay shut, as `quiet-hand
mcp` does by itself. `runs_code(bundle_id)` tells of an app such as Blender that it can run any code: say so to the
person before they allow it. With `default-features = false` only the types and rules are left, for the part that
decides and never presses.

`quiet-hand <pid>` refuses what is `never` pressed, and an app that runs code unless `--app-that-runs-code <name>` is there too. A
program that is no app has no identifier, so it is not known as one of these. Otherwise it does the same line by line in JSON: `{"look":true}`, `{"act":"press","part":12}`,
`{"act":"write","part":{"name":"Name"},"text":"Saw"}`, `{"act":"choose","part":7,"option":"Machine"}`,
`{"act":"menu","path":["File","Save"]}`. The other acts are `set` (say how a control shall be, such as `"to":"on"`),
`append`, `scroll` (until a part is in sight), `mark`, `menu_of` (the menu of a right click), `offer`, `key` `press_at` (a point of the window, counted
from its upper left corner), `drag` (a `part` `onto` another), `drag_at` (from `x`, `y` to `to_x`, `to_y`) and `select` (the rows `parts`);
`{"picture":"/path/file.png"}` writes a picture of the app's own window and tells its width
and height in the same points. `{"read_picture":"/path/file.png"}` tells the text in it too. For pictures macOS needs the permission to record the screen.
`--may-borrow-the-front` allows what is said above.

## Check

```sh
cargo test                                                       # no permission needed
fixtures/build.sh                                                # three sample apps: SwiftUI, Tauri, Electron
cargo test --release --test samples -- --ignored --nocapture     # the same tasks on each, side by side
cargo test --release --test mcp -- --ignored --nocapture         # a way kept, stopped and learned anew, over MCP
```

The tasks read what happened from the sample's own state, not from this crate's answer, and a watcher counts how
often the sample came to the front.
