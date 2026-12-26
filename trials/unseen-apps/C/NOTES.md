# Notes on the blind trial set

Do not show this file, `tasks.json`, `seed/`, `check.py` or `build/` to the assistants under test, and give them no
file access to this folder: the seeds and `score.py` contain the answers.

## Use

    ./fresh.sh <app>                                   # app: netnewswire | superproductivity | kanri | sqlitebrowser
    python3 -I score.py <task id> run/<app>            # one JSON line {"pass": …, "why": …}
    python3 -I check.py [-v]                           # proof for the scoring, about 1 s
    shasum -a 256 -c frozen.sha256                     # nothing was changed since it was frozen (run in this folder)

`fresh.sh` ends the old copy, puts the start state into `run/<app>`, starts the app behind the other windows, gives the
front back to the person's app if the test app takes it, and prints only the pid (messages go to stderr). About 3.5 s;
different apps can be started at the same time, the same app only once at a time.

**Score while the app is still running, then end it.** `score.py` waits by itself for late writes:

| App | When a change is on disk | What score.py does |
|---|---|---|
| NetNewsWire | feeds, stars and read marks within 1 s; settings up to 10 s | waits 12 s if the app runs |
| Super Productivity | full copy of its state about 30 s after the last change; no new copy if nothing changed | waits until the copy is newer than the last database write, 45 s at most |
| Kanri | about 0.2 s | no wait |
| DB Browser | rows and columns only when the person's "save" was carried out; settings up to 10 s | waits 12 s if the app runs |

If an app has to be ended first, wait 45 s after the last action. If Super Productivity was ended earlier, the
answer of score.py says so in square brackets.

Ending a copy: `pkill -9 -f "^$PWD/apps/<app>/"`. Super Productivity ignores a normal termination signal.

## Apps

All from the official GitHub releases, English, Apple silicon or universal builds.

| App | Toolkit | Version | Licence | Source | Data in the home |
|---|---|---|---|---|---|
| NetNewsWire | AppKit | 7.4.1 (mac-7.4.1) | MIT | Ranchero-Software/NetNewsWire | `Library/Application Support/NetNewsWire/Accounts/OnMyMac/{Subscriptions.opml,DB.sqlite3,FeedSettings.db}`, `Library/Preferences/com.ranchero.NetNewsWire-Evergreen.plist` |
| Super Productivity | Electron | 20.4.0 | MIT | johannesjo/super-productivity | `Library/Application Support/superProductivity/{IndexedDB,backups/*.json}` |
| Kanri | Tauri | 0.8.2 | GPL-3.0 | kanriapp/kanri | `Library/Application Support/tech.trobonox.kanri/.kanri.dat` |
| DB Browser for SQLite | Qt 5 | 3.13.1 | MPL-2.0 and GPL-3.0-or-later | sqlitebrowser/sqlitebrowser | `Documents/bike-workshop.db`, `Library/Preferences/com.sqlitebrowser.sqlitebrowser.plist` |

No app had to be replaced.

Changes to the copies: signed again ad hoc, without sandbox and hardened runtime (Super Productivity keeps its other
entitlements); NetNewsWire without its share and Safari extensions, so that they are not registered on this Mac.

Every copy is started with `bin/shim.dylib` (source `build/shim.m`). macOS otherwise writes settings to the real
`~/Library/Preferences` even with another home. The shim keeps settings and app-group folders in the test home, drops
the request to send notifications, and lets a WebKit page go on drawing while other windows cover it. Without the last
one Kanri's page is never built when it starts covered: no picture and no accessibility tree. For the same reason
Super Productivity gets `--disable-backgrounding-occluded-windows --disable-renderer-backgrounding`. This is the same
for every tool, but it is kinder than an ordinary covered web app.

Start states: update checks, tours and reminders to take breaks are off; no sync is set up; DB Browser's remote part is off. NetNewsWire's feeds point to
`http://127.0.0.1:9/`, where nothing answers; its articles have no web address, so nothing can open in a browser.

## Paths outside this folder

- Real `~/Library`: nothing now (checked by name for all four apps). While I found out how settings are stored, two
  files were written there by my own copies and removed again: `~/Library/Preferences/com.ranchero.NetNewsWire-Evergreen.plist`
  and `~/Library/Preferences/prefprobe.plist`. Neither existed before.
- `$(getconf DARWIN_USER_TEMP_DIR)` and `$(getconf DARWIN_USER_CACHE_DIR)`: folders `com.ranchero.NetNewsWire-Evergreen*`,
  `tech.trobonox.kanri`, `net.sourceforge.sqlitebrowser` and `com.apple.WebKit.{GPU,Networking,WebContent}+` the first
  two. Caches only; they come back with each start. Can be deleted after the trial.
- LaunchServices lists the copies after each start. After the trial, for each app:
  `/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -u "<path of the .app>"`

## How each act task is known to be possible

Tried once in this very version, and the stored result read back:

- netnewswire-1 toolbar star; -2 context menu of the folder and the feed (rename sheet, delete question); -3 Settings,
  General; -4 mark all as read, then the one back to unread. All through accessibility.
- superproductivity-1 to -4 through the page (devtools protocol, not in fresh.sh). The four stored results are in
  `build/outs/sp1.json` to `sp4.json` and pass; score.py was also run on the live app after -4.
- kanri-1 board menu, duplicate and rename; -2 settings page; -3 card dialog; -4 the new card with its description
  was made and read back. Deleting a column: source `components/kanban/Column.vue` (`removeColumn`).
- sqlitebrowser-4 Settings, SQL. For -1 to -3 the same changes were made as SQL inside the app and written to the
  file. By hand: editing and deleting records is in the README feature list; adding a column is
  `EditTableDialog::addField` followed by `DBBrowserDB::alterTable`. I did not click these three through myself.

The impossible tasks: searched in the source at the release tag. NetNewsWire has no filter or mute rule for articles;
Super Productivity has passwords only for sync; Kanri has no code for notifications; DB Browser has no schedule or
automatic backup.

## What is tolerated

Ids, times of change, window positions, recent files. netnewswire-1: the article may be read. netnewswire-2: the
articles of the removed feed may stay or go. superproductivity-1: order of the two, and the new task planned for today.
kanri-1: position of the new board. kanri-4: position of the new card. sqlitebrowser-3: position of the column. Settings
are compared with the start state or the app's own default.

## Fragile

- Super Productivity comes to the front by itself at its start, for a moment; fresh.sh gives the front back.
- NetNewsWire came to the front once when a text field of it was focused from outside. A tool may cause that too.
- Super Productivity shows an item in the menu bar while it runs.
- Super Productivity (Electron) shows its page in the accessibility tree only after a program has asked for it; before
  that the tree is almost empty. fresh.sh does not ask, so every tool finds the same state.
- NetNewsWire's menu bar items are partly disabled while it is behind; its toolbar and context menus work.
- Super Productivity's state file is written only after 30 s without a change: do not run scoring in a hurry.
- Kanri: column and card order can be changed only by dragging, so no task asks for it.
- The window title of DB Browser shows the path of the home, which contains the word "scratchpad".
- DB Browser follows the dark or light look of the Mac; its stored colours come from a dark one.
- `build/` holds the scripts the seeds were made with, for reference only; they need folders that are gone.
