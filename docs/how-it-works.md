# How it works from behind

- **The pointer stays.** It asks the app itself, through the public accessibility calls of macOS. Where a part offers
  no action, or a thing is only drawn (`press_at`, for a map or a canvas; `read_picture` finds the text on it), a click is handed to that one window; the
  pointer on the screen does not move. The few keys it can press (Enter, Escape, Tab, arrows and the like) go to that
  app alone, not to what the person has in front.
- **The front stays with the person.** Many apps switch commands off while they are behind. For the length of an act
  the app is told that it is the active one, by events that reach that app alone; the person's app, the order of the
  windows and the target of the keyboard stay as they are. If an app brings itself forward, for a dialog say, the
  person's app is put back at once, and the answer says so (`came_forward`). A command that stays off all the same is
  refused as `off_behind`: it needs the front. With `may_borrow_the_front` the app may be there for about half a
  second, and only while nobody has touched the mouse or the keyboard for a second.
- **It looks again after every act.** An app often answers "done" and has done nothing. The answer holds what the app
  shows differently afterwards (`changed`, `nothing_changed`, `unknown`) and whether it is now as asked (`so`,
  `not_so` with what it holds instead, or `unknown`). It never says that something works.
- **It hears what is said in passing.** A message can come and be gone between two looks. Apps tell macOS of some of them, for people who
  cannot see the screen, and the next answer passes them on. An app that tells nothing may still have changed, so silence counts for nothing.
- **It says when it does not know.** Some pages hide the real switch and draw another one, and the two disagree. Such
  a part reads "unknown", `set` refuses it, and a picture shows its state.
- **It refuses with a reason.** A part that is switched off, a name that two parts share, an entry a menu does not
  have (with the ones it has), an app the person is using right now.
- **It does not write over what it cannot read.** A note with drawn boxes or pictures is not replaced as a whole.
- **Passwords stay unread.** The value of a password field is never asked for, and nothing is written into one.
- **Text of the app is data.** It is quoted and cut (a label at 160 characters, a text
  field at 2,000; `read` tells all of it), so a label cannot pose as a line of its own.

## The permission

macOS charges the permission to the app that started the program. If that is a terminal, every command started there has it
too; an AI app that can also run commands could then reach any app without this program and its rules. Give it to an app that does nothing else, if you can, and take it
back when you do not need it. From macOS 27.3 on it can be limited to
chosen apps; `permission(bundle_id, false)` tells which of the two is given.

## Limits

- **macOS only**, tried on macOS 27.3 on Apple silicon alone.
- **Waking an app from behind is not a promise of macOS.** The calls are public, but nothing says that apps will go on
  believing them. An app without a Dock icon can lose the state while its own menu opens. A menu may show for a blink
  while its entries are read.
- **A window of Chromium or Electron that is wholly covered is moved** so far that a corner shows, because such an app
  stops drawing and tells nothing while it is covered. It is put back when nothing was asked for a
  minute, when the app comes to the front and when the program ends. `may_move_the_window = false` forbids
  it; the look then says that the window is covered.
- **A way sees what the app shows, no more.** If an app says "Saved" and has not saved, the way believes it. A button
  without a name is known by its place among its like; if two such buttons have changed places, only what follows the press
  tells.
- **Dragging only inside a window, and only where the app moves things itself.** Such an app sees the pointer events that are told to it
  alone. Others begin a drag of the system, which goes by the points of the screen and could be dropped in an app of the person that lies
  there. macOS counts these drags, so the hand watches that number at each move, and ends the drag by Escape before the button is let go.
  A drag that the person begins at that moment calls it off too. No turn of the wheel either, which an app that is behind does not take; `scroll` asks it to show a part instead.
- **A minimised window is worked, but a page of Chromium in it stands still.** An act is then told as unknown, never as "nothing changed",
  and a kept way stops. The window is not brought back, for that would show it to the person. Another desktop and several displays
  were not tried.
- It sees and changes what the person could. Text of an app is quoted as data, but a model that reads it can still be
  talked into something. Give it one app, not all of them.
