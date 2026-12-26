# What changed

Versions are 0.0.x for now: any of them may change the interface.

## 0.0.2 (not released)

- Other programs can build on it: `never` tells which apps stay shut, `permission_at_all` puts the program into macOS's list,
  and without the default feature `hand` only the types and rules are left, on any system. `App` tells where the app lies.
- Stop also holds for an act that is still looking: whether it was called off, and whether the person has come to the app, is
  asked again right before anything is sent.
- A person who clicks on the app that is worked keeps it in front.
- After the app was opened anew, a number of before means no part instead of another one.
- A text with line breaks is never typed as keys: Return would send what is written so far in a chat.
- A way kept in an app that was only just started knows which app it belongs to.
- The menu of services is not used, since it starts other apps. More apps stay shut: remote computers, launchers, more AI apps.

## 0.0.1 (2026-12-27)

The first release.

- An AI app can use it over MCP: `quiet-hand mcp --app <name>`. Only the apps named there can be reached; terminals, code
  editors, settings, password stores and AI apps stay shut.
- Looks at an app and presses it from behind, without the mouse, the keyboard or the front window of the person.
- A ring of light around the app that is worked, and a pointer of its own that glides to where it presses.
- A task that worked is kept as a way and goes again without a model, with each step checked and a proof at the end.
- A way that stops because the app has changed is finished by the model and kept anew. The one before is put aside.
- Several acts go in one call and stop where something comes up.
- Each act is noted in a file for the person, with the length of what was typed instead of the text.
