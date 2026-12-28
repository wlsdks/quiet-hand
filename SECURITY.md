# Security

Please report a hole [in private](https://github.com/wlsdks/quiet-hand/security/advisories/new), not in an issue. Repairs go into the newest
version only.

A hole is, for example:

- an app that was not named can be read or pressed
- an app that runs commands, holds secrets or gives permissions is missing in [the list](src/never.rs)
- a password, or a text that was typed, gets into a file or an answer
- an act that went out is told as not done

Known, and [told in the docs](docs/how-it-works.md#limits): an AI can be talked into something by a text inside an app that you opened to it, and
macOS gives the permission to the app that starts quiet-hand, so to everything that app starts.
