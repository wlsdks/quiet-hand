# Taking part

The most useful thing is an app it cannot work: [open an issue](https://github.com/wlsdks/quiet-hand/issues/new/choose) with the app, its
version and what you asked. Leave out what is private: a look holds the texts of the app.

## Changing the code

You need a Mac with Apple silicon and [Rust](https://rustup.rs); the version comes from `rust-toolchain.toml`.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --no-default-features --all-targets -- -D warnings
cargo test --locked
```

These run for each pull request too. The tests on real apps cannot, for they need the accessibility permission for your terminal.
Run them by hand when you change how an app is read or pressed. They also need Node and Xcode's command line tools:

```sh
fixtures/build.sh
cargo test --release --test samples -- --ignored --nocapture
cargo test --release --test mcp -- --ignored --nocapture
```

Run them one after the other: both start the same Electron sample, and the server refuses to choose between two.

## What a change has to keep

- The person's pointer, keyboard and front window stay theirs.
- It never tells an act as done, or as not done, when it does not know.
- It stops rather than guess.
- What is opened to an AI is opened by the person alone.
- A repair comes with a test that fails without it.

A change that a user would notice gets a line in `CHANGELOG.md`.
