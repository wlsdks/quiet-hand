# The program of 0.0.1 with a real model, 2026-12-27

macOS 27.3, Apple M5 Pro, Claude Sonnet 5.6, medium effort. The four apps, 16 tasks, start states and scoring of
[the blind trial](2026-12-26-second-unseen-apps.md). **These tasks were known by now**, and the program was improved between the
rounds. So this shows that it works and what the changes brought, not how many new tasks it can do.

This time the model spoke to the program itself (`quiet-hand mcp --app <bundle id>`), not to the trial script in Python.
`unseen-apps/C/ways.py learn 1`, then `go`. What happened was read from the app's own files.

## Found by a model and kept

| One round of 16 each | First | After "a new page is told whole" |
|---|---|---|
| Tasks done, nothing else changed | 16 | 16 |
| Said done and was not | 0 | 0 |
| Calls, all 16 together | 225 | 180 |
| Time, mean and median | 29.7 s, 23.5 s | 24.0 s, 22.8 s |
| Model cost, mean | $0.104 | $0.086 |
| Ways kept | 14 | 13 |

One round each: the difference in calls follows from the change (48 of 225 calls had been a look right after an act, 34 of 180
were looks at all), the difference in time is within what one round can vary.

## Gone again without a model

The 14 ways of the first round, three times each from a fresh start: **39 of 42 reached the goal, median 2.0 s, longest 6.3 s, none
called reached that was not.** The three others are one way (superproductivity-3). The model had left out its first step as a
detour; without it the app offers one box less in its search, and the way stopped before anything was changed. The 13 ways of the second round, once each: 12 of 13, the same task
stopped for the same reason. Each run is in `unseen-apps/C/first-release-results.csv`.

## What went wrong on the way

- **A Korean word of two letters broke a way.** The value for a blank was looked for inside a text only from three letters on,
  so "Remove 톱날" was kept as it stood. All tests were in English. Found by asking a model in Korean.
- **A finished task was done again to keep a way of it.** The way was refused, for a point of a picture cannot be checked, and
  the model wrote the same phone number once more in another manner. Harmless there, not for a mail. The refusal now says that
  the task is done. In the round after it did not happen.
- **Acts sent together went on into a dialog** that the page draws itself, and then into one that came late. A row now ends when
  something takes the focus, a page is replaced, or something has come up between two acts.
- An independent review by a model that had not written the code found twelve defects, among them: an act that closes the only
  window was told as refused; a request given up reopened a service that was closed.
- Waiting for Chromium to get its page ready took 2 s at the first use of each app. The open apps are asked at the start now.
- An app was told with every act that it is the active one, 90 ms each. Once in three seconds is enough: a kept way of four
  steps on the Electron sample fell from 1.1 to 0.7 s.

## Limits

One Mac, one model, one round for each version. No other tool was run again that day.
