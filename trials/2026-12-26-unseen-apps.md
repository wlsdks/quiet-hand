# Three tools on three apps none was made for, 2026-12-26

**From behind, quiet-hand rose from 27 to 39 of 45 on tasks nobody had read while repairing it. Cua Driver reached 37 and
agent-desktop 32. 39 against 37 is no shown lead. With the front allowed all three do nearly everything: 29, 30 and 30 of 30.
The clear difference is effort: quiet-hand took the least time and money in both ways.**

## How it was measured

- Apps: FSNotes (AppKit), Yaak (Tauri), Actual (Electron), all MIT. Two sets of 18 tasks, 6 for each app: 5 to do, 1 that cannot be done.
- Tasks, start states and scoring were written by an agent that saw none of the tools and fixed by checksum before the first run
  (`2026-12-26-frozen.sha256`). Set A was used to find weaknesses. Set B stayed unread until the repaired version was fixed and had run.
- Tools: quiet-hand before and after the repairs, agent-desktop 1.4.1, Cua Driver 0.86.0. The same model (Claude Sonnet 5.6, medium effort),
  instructions, permission and limit of 300 s; a fresh copy of the app for every run; the order mixed.
- Two ways apart. *Behind*: never in front, 3 rounds. *Front allowed*: the way the tool itself recommends for hard cases
  (`--headed`, `--foreground`, `--may-borrow-the-front`), 2 rounds.
- Truth is the app's own files and database, never a tool's or the model's word. A task that cannot be done is counted apart: doing nothing passes it.

## Set B: new tasks, the result that counts

| Tasks done | quiet-hand before | quiet-hand repaired | agent-desktop | Cua Driver |
|---|---|---|---|---|
| **Behind** | 27 of 45 | **39 of 45** | 32 of 45 | 37 of 45 |
| FSNotes / Yaak / Actual | 6 / 9 / 12 | 11 / 13 / 15 | 11 / 6 / 15 | 12 / 12 / 13 |
| each round, of 15 | 9, 9, 9 | 13, 12, 14 | 10, 11, 11 | 10, 13, 14 |
| said done, was not | 1 | 1 | 0 | 0 |
| median time, calls | 30 s, 16.5 | 20 s, 11.5 | 37 s, 20.5 | 32 s, 10.5 |
| model cost of one run | $0.11 | $0.11 | $0.43 | $0.19 |
| **Front allowed** | not run | 29 of 30 | 30 of 30 | 30 of 30 |
| median time, calls | | 20 s, 11 | 32 s, 22 | 25 s, 10 |
| model cost of one run | | $0.10 | $0.34 | $0.19 |
| app in front, all 36 runs | | 19 s in 9 runs | 1,184 s in 36 | 1,063 s in 36 |

Time, calls and cost include the tasks that cannot be done. Those were all left alone, but for one Cua Driver run with the front allowed,
which switched on an experimental setting of the app and left it on.

In the behind runs the pointer never moved. The app still came forward by itself: with quiet-hand repaired 33 times in 10 FSNotes runs,
0.4 s at the longest and 3.4 s in all (FSNotes does it when it opens a window, and is put back); before the repairs twice, for 9 and 12 s;
with Cua Driver 6 times, 0.1 s in all, and once for 38 s that began while the app was still starting; with agent-desktop never.

## Set A: tasks read while repairing, no score for the repaired version

| Tasks done | quiet-hand before | agent-desktop | Cua Driver |
|---|---|---|---|
| Behind | 24 of 45 | 22 of 45 | 38 of 45 |
| Front allowed | not run | 28 of 30 | 28 of 30 |

FSNotes ran here in a folder where it loses every note it has just changed. That was our setup's fault and hit every tool, surely in fsn-5
and perhaps in fsn-3. It was moved before set B, so A and B do not compare.

## Why tasks were missed in set B

| Tool, behind | Misses | Cause |
|---|---|---|
| quiet-hand repaired | 3 fsn-5, 1 fsn-2 | **the app**: FSNotes switches Rename, and most times Duplicate, off unless it is in front. With the front allowed: 4 of 4 |
| | 1 yaak-3, 1 yaak-4 | **the tool and the app**: a box Yaak hides from assistive tools (below) |
| agent-desktop | 9 Yaak | **the tool's rule**: no keys and no hidden boxes without the focus, so a web page's fields take nothing |
| | 3 fsn-5, 1 fsn-1 | **the tool's rule**: opens no window from behind; the commands it tried were off |
| Cua Driver | 2 actual-2, 1 yaak-5 | the page never showed up in the tool. **Cause unknown** |
| | 2 yaak-4, 2 fsn-1, 1 fsn-3 | menus it could not open or see from behind; in fsn-3 the model ended the tool's own session |

With the front allowed quiet-hand missed yaak-3 once, for the same hidden box.

**The hidden box.** Yaak draws its boxes itself, hides the real one from assistive tools and never tells it whether it is on. It shows up
only while it has the focus, and starts at "off" whatever is drawn. quiet-hand passed that on as a fact, and once the model believed it and
said done. By the app's published source, reading the page (DOM) would be wrong here in the same way.

## Repaired after set B, so not measured with new tasks

- A box without a name that shows up only with the focus is now told with "its state here can be wrong: check it in a picture".
- "off" said to a small button beside a text field was written into that field, in all five yaak-3 runs of the repaired version, and each
  time put back by the model. It is refused now, and so is "off" said to a label whose box is hidden.

Tried again on the two tasks that failed: 8 of 8, and the six Actual tasks once: 6 of 6. **These tasks were known by then.** The three
sample apps pass all their tasks.

## Ways of reading and acting that were compared (set A, known tasks)

| | Done | Median time |
|---|---|---|
| Accessibility, one act in a call (kept) | 24 of 24 | 19.7 s |
| Accessibility, several acts in a call (dropped) | 23 of 24, one false "done" | 22.2 s |
| Page read through Electron's debugging port, Actual only | 12 of 12 | 14.1 s, against 19.8 s for the same tasks by accessibility |

Pictures alone were not tried. The page way is the fastest, needs an app started with an open debugging port, and is not in the crate.

## Runs not counted

Every one was run again: 54 of agent-desktop in set A because its long answers could not be opened by our setup; 15 more because
our development copies of Yaak and Actual got in the way of the tested ones; three at the start of set A's front trial, and a few in
development, stopped or disturbed by ourselves. The scoring was changed once after the first freeze, for every tool alike: FSNotes writes a file `projects.state` itself, which had
counted as an unexpected note (6 runs of set A in `results.csv` are scored again by this).

## What this does not show

- Set B has new tasks, not new apps: the repairs were made on these three apps.
- 45 runs are 15 tasks three times. A difference of two or three tasks can be chance.
- With the front allowed the tasks were too easy to tell the tools apart.
- One model, one Mac, one day. Nobody was typing during the runs, so work beside a busy person is not measured.
- The repeats on a copy of Ontology Atlas are apart, in `2026-12-26-atlas.md`: they follow ways found before.

Everything needed to run it again is in `unseen-apps/`: tasks, scoring, start states, scripts and all 558 counted runs. Paths of the
trial computer were taken out of the scripts, so their checksums differ from the fixed ones.
