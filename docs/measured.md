# Measured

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
| NetNewsWire, Super Productivity, Kanri, DB Browser ([trial](../trials/2026-12-26-second-unseen-apps.md)) | 15 of 16 | 14 of 16 | 9 of 16 |
| FSNotes, Yaak, Actual, an earlier version ([trial](../trials/2026-12-26-unseen-apps.md)) | 39 of 45 | 37 of 45 | 32 of 45 |
| Median time, model cost of one run, first row | 19 s, $0.10 | 32 s, $0.19 | 59 s, $0.61 |
| Said done and was not, first row | 0 | 0 | 0 |

The first row is one round for each. quiet-hand alone did two more, 15 of 16 both times; an earlier text here set its 45 of 48 beside
one round of the others, which was no fair table. How it is done from now on stands in [the rules](../trials/PROTOCOL.md).

**The same again without a model**: 39 of 42 goes of 14 ways reached the goal, median 2.0 s ([trial](../trials/2026-12-27-first-release.md)). An earlier version did 39 of 39 on 13 ways, median 2.5 s
([trial](../trials/2026-12-27-ways.md)). These tasks were known by then.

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
([trial](../trials/2026-12-26-atlas.md)). Not tried yet: the permission limited to chosen apps, a person typing meanwhile.
