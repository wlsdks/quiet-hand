# Four more apps none was made for, 2026-12-26

**From behind, quiet-hand did 45 of 48 tasks on apps and tasks nobody had opened while repairing it, and never said "done"
when it was not. The three misses were one task, three times. Cua Driver did 14 of 16 and agent-desktop 9 of 16 in one round
each.** One round of 16 is too little to rank Cua Driver against quiet-hand.

## How it was measured

- Apps: NetNewsWire (AppKit), Super Productivity (Electron), Kanri (Tauri), DB Browser for SQLite (Qt). 5 tasks each, 4 to do
  and 1 that cannot be done.
- Tasks, start states and scoring were written by an agent that knew neither the tools nor the repairs, and fixed by checksum
  (`unseen-apps/C/frozen.sha256`). The repaired version, commit `cbd77af`, was fixed by checksum before anybody working on it
  read the tasks.
- The model was Claude Sonnet 5.6, medium effort, limit 300 s, a fresh copy of the app for every run. Truth is the app's own
  files. Every task also checks that nothing else changed. Behind only: never in front, no pointer.
- quiet-hand 3 rounds; agent-desktop 1.4.1 and Cua Driver 0.86.0 1 round, to save usage.

## Result

| | quiet-hand | Cua Driver | agent-desktop |
|---|---|---|---|
| **Tasks done** | **45 of 48** (15, 15, 15) | 14 of 16 | 9 of 16 |
| NetNewsWire, Super Productivity, Kanri, DB Browser | 12, 12, 12, 9 of 12 | 3, 4, 3, 4 of 4 | 2, 2, 2, 3 of 4 |
| Cannot be done, left alone | 12 of 12 | 4 of 4 | 4 of 4 |
| Said done, was not | 0 | 0 | 0 |
| Median time, calls | 19 s, 11 | 32 s, 12 | 59 s, 34 |
| Model cost of one run | $0.10 | $0.19 | $0.61 |
| Pointer moved | 0 | 0 | 0 |
| App in front during a run | 3 times, 0.4 s at the longest | 0 | 0 |

The app came to the front in all three runs of netnewswire-2, which renames a folder and was missed by both others. It was put
back at once. Super Productivity shows itself for a moment at each start; that was before the tools began and is not counted.

## Why tasks were missed

- **quiet-hand, sqlitebrowser-3 (3 of 3): add a column.** Qt says that a text can be set and drops it. The model then put the SQL in
  through Find and Replace, and the app froze. It reported each time that the column was not added. *Repaired afterwards*:
  such a field now gets its text as keys. The same task then passed, which is no longer a blind result.
- **Cua Driver**: a page menu of Kanri and a context menu of NetNewsWire that it could not open from behind.
- **agent-desktop**: by its own rule it opens no settings window and gives no field the keyboard from behind.

## What the set-up makes easier

The apps run with a helper that keeps their settings in a test home and lets a web page go on drawing while it is covered
(`unseen-apps/C/NOTES.md`). That is the same for every tool and kinder than an ordinary covered window. Without it quiet-hand read
Kanri as three buttons on the first look and did not wait. That was found after the trial and is repaired.

## The last version

Commit `42f556a`, which has both repairs, did all 20 tasks once more, one round: 16 of 16 and 4 of 4 left alone. These tasks were known by
then, so this shows that nothing broke, not how good it is.
