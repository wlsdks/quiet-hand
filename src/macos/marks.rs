//! Shows the person where the hand works: a ring around the app's window and a pointer
//! of its own at the part. Both are pictures only. Clicks go through them, they take no
//! focus, and they lie directly above the window they belong to, so what covers the app
//! covers them too.
//!
//! They are drawn by a second process of this program. It gets one line for each act
//! and never answers, so the work goes on also if this one ends. The hand knows how long the
//! pointer is under way and presses when it is there.

use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::atomic::Ordering,
    sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, channel, sync_channel},
    time::{Duration, Instant},
};

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSEventMask, NSWorkspace};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode};
use objc2_quartz_core::CATransaction;
use serde::{Deserialize, Serialize};

use super::{
    overlay::{GOES, Overlay},
    peek,
};

/// What the hand is about to do.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Doing {
    pub pid: i32,
    /// The point on the screen, counted from the upper left. None for a key or a command.
    pub at: Option<(f64, f64)>,
    /// It goes to the app at this moment. Before that the hand is only on its way, and may
    /// still wait for the person to agree.
    #[serde(default)]
    pub now: bool,
}

/// An act more than this behind is of no use to anybody.
const MOST_WAITING: usize = 8;
const LASTS: Duration = Duration::from_secs(12);
/// While the person moves the window, and otherwise.
const BETWEEN_MOVES: Duration = Duration::from_millis(8);
const BETWEEN_CHECKS: Duration = Duration::from_millis(60);
const STILL_MOVING: Duration = Duration::from_millis(400);

/// The end the hand holds.
pub struct Marks {
    child: Child,
    send: Option<SyncSender<Doing>>,
}

impl Marks {
    /// Starts `program`, which has to call [`draw`].
    pub fn start(mut program: Command) -> std::io::Result<Self> {
        let mut child = program
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let mut to = child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
        let (send, doings) = sync_channel::<Doing>(MOST_WAITING);
        std::thread::spawn(move || {
            for doing in doings {
                let line = serde_json::to_string(&doing).unwrap_or_default();
                if writeln!(to, "{line}").is_err() {
                    return;
                }
            }
        });
        peek::MARKS_DRAWN_BY.store(child.id().cast_signed(), Ordering::Relaxed);
        let send = Some(send);
        Ok(Self { child, send })
    }

    pub fn teller(&self) -> Option<SyncSender<Doing>> {
        self.send.clone()
    }
}

impl Drop for Marks {
    fn drop(&mut self) {
        self.send = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Never waits. A picture that comes too late is left out, and one missing is all that is lost.
pub(super) fn tell(to: Option<&SyncSender<Doing>>, doing: Doing) {
    if let Some(to) = to {
        let _ = to.try_send(doing);
    }
}

struct Shown {
    pid: i32,
    since: Instant,
    frame: peek::Frame,
    moved: Instant,
    going: bool,
}

/// Draws what comes in, line by line, until the input ends. Call it on the main thread.
pub fn draw(input: impl std::io::Read + Send + 'static) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let (send, doings) = channel::<Doing>();
    std::thread::spawn(move || {
        for line in BufReader::new(input).lines().map_while(Result::ok) {
            if let Ok(doing) = serde_json::from_str(&line)
                && send.send(doing).is_err()
            {
                return;
            }
        }
    });
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.finishLaunching();
    let still = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
    let mut overlay = Overlay::new(mtm, still);
    let mut shown: Option<Shown> = None;
    while let Ok(new) = next(&doings, shown.as_ref()) {
        if let Some(doing) = new {
            begin(&mut overlay, &mut shown, doing);
            if doing.now && shown.is_some() {
                overlay.press();
            }
        }
        if let Some(now) = &mut shown
            && !stay(&mut overlay, now)
        {
            overlay.put_away();
            shown = None;
        }
        CATransaction::flush();
        serve_the_system(&app);
    }
}

fn serve_the_system(app: &NSApplication) {
    let now = NSDate::now();
    // SAFETY: a constant of the system.
    let mode = unsafe { NSDefaultRunLoopMode };
    while let Some(event) =
        app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&now), mode, true)
    {
        app.sendEvent(&event);
    }
}

/// Waits for the next act, or until it is time to look where the window is.
fn next(doings: &Receiver<Doing>, shown: Option<&Shown>) -> Result<Option<Doing>, ()> {
    let Some(shown) = shown else {
        return doings.recv().map(Some).map_err(drop);
    };
    let moves = shown.moved.elapsed() < STILL_MOVING;
    let wait = if moves { BETWEEN_MOVES } else { BETWEEN_CHECKS };
    match doings.recv_timeout(wait) {
        Ok(doing) => Ok(Some(doing)),
        Err(RecvTimeoutError::Timeout) => Ok(None),
        Err(RecvTimeoutError::Disconnected) => Err(()),
    }
}

fn target(pid: i32) -> Option<peek::Window> {
    let mut windows = peek::windows().into_iter();
    windows.find(|w| w.owner == pid && w.seen && w.frame.w > 40.0 && w.frame.h > 40.0)
}

fn begin(overlay: &mut Overlay, shown: &mut Option<Shown>, doing: Doing) {
    let Some(window) = target(doing.pid) else {
        return;
    };
    if shown.as_ref().is_some_and(|s| s.pid != doing.pid) {
        overlay.put_away();
        *shown = None;
    }
    let frame = window.frame;
    overlay.around(frame, window.number as isize);
    if shown.as_ref().is_none_or(|s| s.going) {
        overlay.appear();
    }
    // A part that is scrolled out of the window has no place to show.
    let at = doing.at.filter(|at| frame.holds(*at));
    if let Some((x, y)) = at {
        overlay.go_to((x - frame.x, y - frame.y));
    }
    let now = Instant::now();
    *shown = Some(Shown {
        pid: doing.pid,
        since: now,
        frame,
        moved: shown.as_ref().map_or(now, |s| s.moved),
        going: false,
    });
}

/// Goes with the window. False once it is over.
fn stay(overlay: &mut Overlay, shown: &mut Shown) -> bool {
    let age = shown.since.elapsed();
    if age > LASTS + Duration::from_secs_f64(GOES) {
        return false;
    }
    let Some(window) = target(shown.pid) else {
        return false;
    };
    if window.frame != shown.frame {
        shown.frame = window.frame;
        shown.moved = Instant::now();
    }
    overlay.around(window.frame, window.number as isize);
    if age > LASTS && !shown.going {
        shown.going = true;
        overlay.go();
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_nobody_takes_holds_nothing_up() {
        let (send, _doings) = sync_channel(1);
        let doing = Doing {
            pid: 1,
            at: None,
            now: false,
        };
        for _ in 0..100 {
            tell(Some(&send), doing);
        }
    }
}
