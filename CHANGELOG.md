# What changed

Versions are 0.0.x for now: any of them may change the interface.

## 0.0.1 (not released yet)

The first release.

- An AI app can use it over MCP: `quiet-hand mcp --app <name>`. Only the apps named there can be reached; terminals, code
  editors, settings, password stores and AI apps stay shut.
- Looks at an app and presses it from behind, without the mouse, the keyboard or the front window of the person.
- A ring of light around the app that is worked, and a pointer of its own that glides to where it presses.
- A task that worked is kept as a way and goes again without a model, with each step checked and a proof at the end.
- A way that stops because the app has changed is finished by the model and kept anew. The one before is put aside.
- Several acts go in one call and stop where something comes up.
- Each act is noted in a file for the person, with the length of what was typed instead of the text.
