# Can Windows and Linux be worked from behind? 2026-12-28

**On Windows yes, on the two samples tried. On Linux with X11 a GTK app yes; Electron came to the front.** quiet-hand itself runs on macOS only.
These were trials with small programs on machines of GitHub, to know whether it can be built. No real app was tried.

## Windows

[The program](other-systems/windows.rs) asks through UI Automation, as screen readers do. Plainly asked, an app may come to the front. So for the moment of an act its
window bears `WS_EX_NOACTIVATE`, which tells Windows not to make it the active one, and gets its old style back 150 ms after.

| Two rounds, the front looked at every millisecond | Electron | WinForms |
|---|---|---|
| Acts the app took without an error | 18 of 18 | 18 of 18 |
| Times the front moved | 0 | 0 |
| A whole look, median of 30 | 26 ms | 15 ms |

The acts were writing into a field, `Invoke`, `Toggle`, `DoDefaultAction` and a click posted to the window.

## Linux

[The program](other-systems/linux.py) asks through AT-SPI, under X11 with the window manager Openbox.

- **GTK 3**: writing, pressing and ticking a box worked, and the front and the pointer stayed. A click sent to a drawn box did nothing.
- **Electron** told only 2 parts until it was started with `--force-renderer-accessibility`, then 90 in 12 ms. A click sent to it did nothing there
  and brought it to the front.
- Wayland was not tried. It lets no program send a click to another one's window.
