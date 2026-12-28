# How tools are compared here

Fixed before the first run of a comparison, by a commit. What is not in here is not decided afterwards.

## The same for every tool

1. **The same tasks, the same number of times.** A table never sets three rounds of one tool beside one round of another. If the budget
   ends early, whole rounds are dropped for all of them.
2. **The same model, effort, instruction, time limit, start state and Mac**, a fresh copy of the app for each run, and the order of the
   tools shuffled within each round with a fixed seed.
3. **The newest release of each tool** on the day of the freeze, as its makers ship it, with its own instructions to the model. quiet-hand is
   a published release too, never a working copy. Versions and checksums are written down.
4. **One way of working for all**: the person is at the Mac, so the app stays behind and the pointer still. What a tool can do beyond that is
   named next to the result, not left out.

## The tasks

5. Written, with start states and scoring, by an agent that has seen neither the code nor the documents nor results of any tool. It is told
   what a person does in such apps, not what a tool can do. Nobody who works on quiet-hand reads them before the last run.
6. Tasks that fail for a tool stay in. So do kinds of work that quiet-hand is known to be bad at.
7. Truth is the app's own files, never the word of a tool or a model. Anything else that was changed fails the task.
8. Tasks that cannot be done are counted apart, for doing nothing passes them.
9. Tasks, scoring and tools are fixed by checksum, and no tool is changed between the freeze and the last run.

## What counts

10. **First: tasks done**, of all runs. With it always the difference between two tools and its 95% interval, drawn anew over tasks and not
    over runs, because three goes at one task are not three tasks. One tool is called better **only if that interval leaves out zero**.
    Otherwise the text says that no difference was shown.
11. Then, over the same runs: median time, calls, model cost, how often "done" was said and was not so, what else was changed, how long the
    app was in front, whether the pointer moved.
12. A run is left out only for a fault of the set-up that has nothing to do with a tool, and then for all tools alike, and it is listed.
13. All runs are published, the lost ones too. The README shows the newest comparison made by these rules, whoever leads.

## The comparison begun on 2026-12-28

- quiet-hand 0.0.8, agent-desktop and Cua Driver in their newest releases; Claude Sonnet 5.6, medium effort, 300 s.
- Four apps (AppKit, Electron, Tauri, Qt) with new tasks: four to do and one that cannot be done for each. Three rounds: 60 runs for each
  tool, 48 of them tasks to do.
- quiet-hand runs with `--do-not-ask`, because nobody sits there to answer. The others do not ask.
- Budget: 80 dollars of model use. By the last trials about 55 are expected.
- What can be told from this: with 16 tasks only a large difference shows. A small one will read "no difference shown".
- The apps and the harness are those of an earlier trial, which quiet-hand was repaired after. That may favour it, and is said with the result.

Fixed before the first run, in `2026-12-28-equal/frozen.sha256`: quiet-hand 0.0.8, Cua Driver 0.87.0 (marked as a preview by its makers, as their
other releases of this program are), agent-desktop 1.4.1, the harness, and by the checksum of its own list the tasks, start states and scoring. The tasks are published after the
last run, so that nobody who works on quiet-hand has read them before. agent-desktop runs behind `guard.py`, which keeps it to the test app;
the other two are kept to it by an option of their own. Cua Driver runs with `--pid`, which offers its `computer` tool alone.

**Added at 15:46, during round 1**, when 41 runs were over. Some had been seen as passed or missed, none looked into: other work on the same Mac, some of it on quiet-hand
itself, brought its load to 69. The order of the tools is shuffled, so that hits all of them, but not evenly in each task. So from
now on the load is written down every ten seconds. A run that reached the limit of 300 s while the load was over twice the number of cores is
done again, and with it the same task and round of the other two tools; both results are published, and the later one counts. Times are told
together with the load. The tasks done stay what counts first.

**Round 1 was broken off at 15:55 and is void, for all tools.** On the overloaded Mac (load 40 to 84 on 18 cores) Cua Driver got no picture of
the window in stretches of a few minutes, in several apps at once, and lost six runs in them; tried alone on a sample it got one each time. That is
a fault of the set-up, and it favoured quiet-hand, which reads without pictures. What had been run is published with the rest, as void.

It begins anew with the same tools, tasks and scoring, which nobody has read. New in the harness: a run starts only while the load is under 1.5 for
each core, and the load is written down during every run. If it goes over 2 for each core within a run, that task and round is done again for all
three tools. Nothing is built or tested on this Mac for quiet-hand meanwhile. This takes the place of the paragraph above. The void round's
21.57 dollars count toward the budget, which the owner raised to 90 before the new start, so that three rounds fit.

**The second start was unfair to Cua Driver too, and the reason given above was wrong.** All 180 runs were over at 20:15. Cua Driver 0.87.0 gets no
picture while a second Cua Driver runs on the same Mac; the harness ran four apps side by side. Its tasks to do went right in 19 of 24 runs without
another one beside it and in 0 of 24 with one. Tried without a model (`2026-12-28-equal/two-at-once.py`), one alone got 12 pictures, two at once got
none, one alone again 12. The load was not the cause. Version 0.86.0 got its pictures two at once as well, so the earlier trials stand.

So no result of the second start is told as a comparison. The harness now never runs a tool beside itself, any of the three. Done again, for all three
tools, are the 40 task-rounds of `2026-12-28-equal/again.txt`: 32 with two Cua Drivers at once, 19 with a load over 2 for each core, 11 with both. The
list follows from start, end and load alone, not from passed or missed. The other 20 stand. Both results will be published, and the tasks are still
unread. The second start cost 55.76 dollars.
