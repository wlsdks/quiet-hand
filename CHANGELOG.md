# What changed

Versions are 0.0.x for now: any of them may change the interface.

## 0.0.13 (2026-12-29)

- **A key or a command of the menu bar could go to another window of the app.** They went to the foremost one, also after an act in one
  behind it: "Save" was off or saved another paper, and "Close" would have closed that. They go to the window that was worked in last now,
  also if two lie exactly on each other. If the app would still do it elsewhere, nothing is sent (`Refusal::OtherWindow`).

## 0.0.12 (2026-12-29)

There are no files of this version to download; 0.0.13 holds all of it.

- **A number box of a Qt app could be left with a wrong number.** Asked for 60 instead of 25, Tiled held 429496755 afterwards. The answer
  did say that it had not worked, but the wrong number stayed. A step, as the arrows of a box do it, is a tenth of the whole range there.
  A number is typed now, and a step that leads away from what was asked is taken back at once.
- The year, the month, the hour and the like in a date field of a page can be set, each in its own box. Before, most of them took nothing.
- 0.0.11 was compared with 0.0.9 on 24 tasks in 3 apps new to it, written by an AI that did not know the tool, twice each: both did all
  48, and no difference was shown but in refusals, 47 instead of 71. The two faults above were found there. The three tasks they
  touched took 9 calls in the mean instead of 29 after the repair, which was made for them.

## 0.0.11 (2026-12-29)

For apps made with Qt. Tried on one of them, DB Browser for SQLite.

- An entry of a selection box can be chosen, with `set` or a press, and the answer tells whether the box shows it afterwards. The app told
  two of the four entries; the others are read from the open list, on this Mac alone, which needs the permission to record the screen.
  Without it the answer says that there may be more. Right in 16 of 16 choices; before, it could not be done.
- A cell of a table can be written into: press "Add", or `press_at` with `twice`, then `set` the field that opens and press Enter. The
  field shut at once before, and no look told it. Right in 14 of 14 cells.

## 0.0.10 (2026-12-29)

- A press comes when the drawn pointer is there, at a pace an eye can follow, and the ripple stays where the press was. Before, the press
  could come first. The hand looks once more on arrival, so that what came up meanwhile is seen. Eight acts that took 3.2 to 3.8 s take
  about 4.9 s now; where the pointer cannot be seen, or with `--no-marks`, nobody waits.
- A number told by a look still finds its part after the app has made the part anew, if what held it is there and reads the same
  throughout. If not, it is refused and the answer tells what it was (`Refusal::Gone`). Apps made with Qt give new numbers at each look.
- An entry of a list in a Qt app is picked with the pointer: it answers "done" to a press and does nothing.
- A page that draws itself anew while it is read is read again, so that half a list is not told as the whole.
- `menu` with an empty path tells the whole menu bar, and so does a wrong entry. In a menu that a page draws, a command is found without
  its key: "Estimate" for "Estimate T".
- Compared with 0.0.9 on 20 known tasks in 4 apps, once each: both did all 20, and no difference in time, calls or cost was shown for
  certain. 8 answers were refusals instead of 19. Some of these repairs were made for these very tasks, so this says little about others.

## 0.0.9 (2026-12-28)

- Several `acts` in one call can go on through a dialog: `then` names a text the act is to bring, and the next one waits for it. If
  something else comes up, nothing more is pressed. With `if` an act is done only when the app shows a text. On the sample with a dialog
  a task took 1.4 s less in the mean of 8 runs each; over all three kinds of task no gain was shown for certain.
- A message that an app showed only for a moment, such as "The disk is full", is told with the next answer, if the app tells macOS of it.
  `Hand::heard` gives it to a program.
- The ring says "AI at work", in Korean "AI 사용 중".
- The sign of a press comes when the press is made. It came up to 0.4 s late, and even while the person was still being asked.

## 0.0.8 (2026-12-28)

- The person is asked before something is sent, deleted, paid or published, by an alert of macOS that no hand can press. This is on from
  now on, also for kept ways; `--do-not-ask` switches it off. A program that builds on this sets `Hand::ask`.
- `--look-only <name>` lets an app be read and never pressed.
- `quiet-hand check` tells what is ready and what is missing, `quiet-hand log` what was done of late.
- The server has macOS get ready to read pictures when it starts, so that the first `read_picture` seldom waits for it.

## 0.0.7 (2026-12-28)

- `drag` takes a part to another one in the same window, and `drag_at` does it between two points, to draw or to mark an area. The
  pointer of the person does not move. Where an app begins a drag of the system, which could land in another app, it is called off and
  refused.
- `read_picture` tells the text that is only drawn, with the point to press. macOS reads it, on this Mac alone.
- `select` selects several rows of a list.
- `set` puts a native date field on a date, a time or both, and a look tells it as `2026-12-28 17:30`.

## 0.0.6 (2026-12-28)

- `read` tells all the text of a part, such as a letter or an article. A look cuts long texts, and nothing told the rest. It says now
  how many letters are missing.
- `wait` waits until the app shows a text, or shows it no more, so that an AI need not look again and again.

## 0.0.5 (2026-12-28)

- `scroll` brings a part into sight. In a list that loads its entries bit by bit the last one brings the next.
- `set` puts a slider, a stepper or a number field on a number. Where an app says it took the number and did not, it goes step by step.
- An act in a window that nobody can see, such as a minimised one, was told as "nothing changed" though it had happened. Now it is told as unknown.

## 0.0.4 (2026-12-28)

Closes doors that were open. Whoever uses an earlier version should take this one.

- The Finder and the launcher of macOS stay shut: they start any app or script, a terminal among them. So do Rancher Desktop,
  Docker Desktop, OrbStack and more editors. Godot, Unity, Fork and RStudio take `--app-that-runs-code`.
- `quiet-hand <pid>` asks the same list. Before, it pressed whatever process it was given.
- Two AI sessions no longer work one app at the same time. The second is told so.
- `look` takes `find`: only the parts that hold a text, with their whole row. An answer ends at 40,000 letters and says what is left out.
- What a kept way typed is kept out of the log like the rest, and 500 texts are remembered for that instead of 50.
- `bundle_id_of` tells a program that builds on this which app a process is.

## 0.0.3 (2026-12-27)

- Blender can be opened to an AI again. It can run any code, so it takes a word of its own, `--app-that-runs-code "Blender"`, and
  `--app` alone says why not. GIMP now takes that word too. `runs_code` tells it to a program that builds on this.

## 0.0.2 (2026-12-27)

Repairs what a security review of the first release found. Whoever uses 0.0.1 should take this one.

- An app that did what it was asked and then answered with an error was told as "nothing was done", and a model could do it
  a second time. Now it is told as "it may have happened, so look before doing it again".
- Return in a field was sent a second time as a key when the app answered late. In a chat that could send twice.
- A stop, and a person who comes to the app, are asked for once more right before each thing that goes to the app, also after
  the part was looked for.
- A part that is drawn for a pointer alone is only clicked where the app itself says that it lies there. What has come to lie
  over it gets no click.
- `Hand::sent` tells a program that builds on this whether anything of an act has gone out, so that it can tell so after a stop.
- More apps stay shut: Keeper, NordPass, Strongbox, RoboForm; Tabby, Wave, Rio; Kiro, Trae; Perplexity, LM Studio, Msty, Jan;
  Python's IDLE and Blender, which run any Python; Activity Monitor, Migration Assistant and VoiceOver Utility.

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
- Other programs can build on it: `never` tells which apps stay shut, `permission_at_all` puts the program into macOS's list,
  and without the default feature `hand` only the types and rules are left, on any system. `App` tells where the app lies.
- Stop also holds for an act that is still looking: whether it was called off, and whether the person has come to the app, is
  asked again right before anything is sent.
- A person who clicks on the app that is worked keeps it in front.
- After the app was opened anew, a number of before means no part instead of another one.
- A text with line breaks is never typed as keys: Return would send what is written so far in a chat.
- A way kept in an app that was only just started knows which app it belongs to.
- The menu of services is not used, since it starts other apps. More apps stay shut: remote computers, launchers, more AI apps.
