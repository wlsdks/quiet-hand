# Ways: once with an AI, then without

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
- **What cannot be checked is not kept**: a point of a picture (`press_at`, `drag_at`), one of several parts that read alike, a step
  whose end the app did not tell, a step that needs one that was left out.
- A way is a small JSON file with the texts of the app and the values you gave; keep it as private as they are. It holds no
  password, because none is read or written. Go only ways you trust: a way presses what it says.

In JSON lines: `{"steps":true}`, `{"forget_steps":true}`, `{"keep_way":{"goal":"…","steps":[1,3],"shows":[{"name":"Remove
Hammer"}],"blanks":{"tool":"Hammer"}}}`, `{"go":<way>,"with":{"tool":"Chisel"}}`.
