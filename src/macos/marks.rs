//! Shows the person where the hand works: a frame around the app's window and a pointer
//! of its own at the part. Both are pictures only. Clicks go through them, they take no
//! focus, and they lie directly above the window they belong to, so what covers the app
//! covers them too.
//!
//! They are drawn by a second process of this program. It gets one line for each act
//! and is not waited for: the work goes on at its own speed, also if this one ends.

use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::atomic::Ordering,
    sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, channel, sync_channel},
    time::{Duration, Instant},
};

use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBezierPath, NSColor,
    NSEventMask, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSLineJoinStyle,
    NSStringDrawing, NSView, NSWindow, NSWindowCollectionBehavior, NSWindowOrderingMode,
    NSWindowStyleMask, NSWorkspace,
};
use objc2_core_graphics::{CGDisplayBounds, CGMainDisplayID};
use objc2_foundation::{
    NSDate, NSDefaultRunLoopMode, NSDictionary, NSPoint, NSRect, NSSize, NSString,
};
use serde::{Deserialize, Serialize};

use super::peek;

/// What the hand is about to do.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Doing {
    pub pid: i32,
    /// The point on the screen, counted from the upper left. None for a key or a command.
    pub at: Option<(f64, f64)>,
}

/// An act more than this behind is of no use to anybody.
const MOST_WAITING: usize = 8;
const FRAME_LASTS: Duration = Duration::from_secs(12);
const MOVES_FOR: f64 = 0.18;
const PRESSES_FOR: f64 = 0.35;
const FADES_FOR: f64 = 0.25;
const BETWEEN_PICTURES: Duration = Duration::from_millis(16);
const BETWEEN_CHECKS: Duration = Duration::from_millis(80);

const LINE: f64 = 3.0;
/// How far the frame stands out around the window.
const OUT: f64 = 3.0;
const ROUND: f64 = 16.0;
const POINTER: NSSize = NSSize::new(64.0, 52.0);
/// Where the tip lies in the picture of the pointer, from its upper left.
const TIP: (f64, f64) = (14.0, 14.0);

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

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Frame,
    Pointer,
}

define_class!(
    // SAFETY: NSView has no needs of its own for a subclass, and there is no Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Kind]
    struct Picture;

    impl Picture {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            match self.ivars() {
                Kind::Frame => draw_frame(self.bounds()),
                Kind::Pointer => draw_pointer(self.bounds()),
            }
        }
    }
);

fn green() -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(0.09, 0.62, 0.44, 1.0)
}

fn draw_frame(bounds: NSRect) {
    let inset = |by: f64| {
        NSRect::new(
            NSPoint::new(bounds.origin.x + by, bounds.origin.y + by),
            NSSize::new(bounds.size.width - 2.0 * by, bounds.size.height - 2.0 * by),
        )
    };
    let line = |by: f64, width: f64, color: &NSColor| {
        let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(inset(by), ROUND, ROUND);
        path.setLineWidth(width);
        color.setStroke();
        path.stroke();
    };
    // A thin light line outside, so that the green shows on dark and on green ground.
    line(
        0.75,
        1.5,
        &NSColor::colorWithSRGBRed_green_blue_alpha(1.0, 1.0, 1.0, 0.75),
    );
    line(0.75 + LINE / 2.0, LINE, &green());
}

fn draw_pointer(bounds: NSRect) {
    let top = bounds.size.height;
    let at = |x: f64, y: f64| NSPoint::new(TIP.0 + x, top - TIP.1 - y);
    // A leaf with its point at the part, unlike the arrow of the person.
    let path = NSBezierPath::bezierPath();
    path.moveToPoint(at(0.0, 0.0));
    path.lineToPoint(at(20.0, 7.5));
    path.lineToPoint(at(11.0, 11.0));
    path.lineToPoint(at(7.5, 20.0));
    path.closePath();
    path.setLineJoinStyle(NSLineJoinStyle::Round);
    path.setLineWidth(4.0);
    NSColor::whiteColor().setStroke();
    path.stroke();
    green().setFill();
    path.fill();

    let label = NSRect::new(at(16.0, 32.0), NSSize::new(27.0, 17.0));
    let pill = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(label, 8.5, 8.5);
    pill.setLineWidth(2.0);
    pill.stroke();
    pill.fill();
    let font = NSFont::boldSystemFontOfSize(11.0);
    let white = NSColor::whiteColor();
    // SAFETY: both keys take exactly these kinds of values.
    unsafe {
        let look = NSDictionary::from_slices::<NSString>(
            &[NSFontAttributeName, NSForegroundColorAttributeName],
            &[font.as_ref(), white.as_ref()],
        );
        let text = NSString::from_str("AI");
        let size = text.sizeWithAttributes(Some(&look));
        let x = label.origin.x + (label.size.width - size.width) / 2.0;
        let y = label.origin.y + (label.size.height - size.height) / 2.0;
        text.drawAtPoint_withAttributes(NSPoint::new(x, y), Some(&look));
    }
}

fn window(mtm: MainThreadMarker, kind: Kind) -> Retained<NSWindow> {
    let nowhere = NSRect::new(NSPoint::ZERO, POINTER);
    // SAFETY: the window is not released when closed, so `Retained` alone owns it.
    let window = unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            nowhere,
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        );
        window.setReleasedWhenClosed(false);
        window
    };
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setIgnoresMouseEvents(true);
    window.setHasShadow(false);
    window.setAlphaValue(0.0);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::IgnoresCycle | NSWindowCollectionBehavior::Transient,
    );
    let view = Picture::alloc(mtm).set_ivars(kind);
    // SAFETY: the initializer of NSView, on the main thread.
    let view: Retained<Picture> = unsafe { msg_send![super(view), initWithFrame: nowhere] };
    window.setContentView(Some(&view));
    window
}

/// The place on the screen as macOS counts it here: from the lower left of the main display.
fn placed(x: f64, y: f64, size: NSSize) -> NSRect {
    let height = CGDisplayBounds(CGMainDisplayID()).size.height;
    NSRect::new(NSPoint::new(x, height - y - size.height), size)
}

struct Shown {
    pid: i32,
    since: Instant,
    from: (f64, f64),
    /// In the window of the app, so that the pointer goes with it.
    to: Option<(f64, f64)>,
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
    let frame = window(mtm, Kind::Frame);
    let pointer = window(mtm, Kind::Pointer);
    let mut shown: Option<Shown> = None;
    loop {
        let Ok(new) = next(&doings, shown.as_ref()) else {
            return;
        };
        if let Some(doing) = new {
            shown = Some(follow(shown.as_ref(), doing));
        }
        let until = NSDate::dateWithTimeIntervalSinceNow(0.001);
        // SAFETY: a constant of the system.
        let mode = unsafe { NSDefaultRunLoopMode };
        while let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            Some(&until),
            mode,
            true,
        ) {
            app.sendEvent(&event);
        }
        if shown
            .as_ref()
            .is_some_and(|s| !show(s, &frame, &pointer, still))
        {
            frame.orderOut(None);
            pointer.orderOut(None);
            shown = None;
        }
    }
}

/// Waits as long as nothing moves.
fn next(doings: &Receiver<Doing>, shown: Option<&Shown>) -> Result<Option<Doing>, ()> {
    let Some(shown) = shown else {
        return doings.recv().map(Some).map_err(drop);
    };
    let age = shown.since.elapsed();
    let moves = age.as_secs_f64() < MOVES_FOR + PRESSES_FOR || age > FRAME_LASTS;
    let wait = if moves {
        BETWEEN_PICTURES
    } else {
        BETWEEN_CHECKS
    };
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

fn follow(before: Option<&Shown>, doing: Doing) -> Shown {
    let window = target(doing.pid);
    let origin = window
        .as_ref()
        .map_or((0.0, 0.0), |w| (w.frame.x, w.frame.y));
    let before = before.filter(|b| b.pid == doing.pid);
    let last = before.and_then(|b| b.to);
    // A part that is scrolled out of the window has no place to show.
    let inside = |at: &(f64, f64)| window.as_ref().is_some_and(|w| w.frame.holds(*at));
    let to = match doing.at {
        Some(at) => Some(at)
            .filter(inside)
            .map(|(x, y)| (x - origin.0, y - origin.1)),
        None => last,
    };
    let from = before.and_then(|b| b.to.map(|to| between(b, to, false).0));
    Shown {
        pid: doing.pid,
        since: Instant::now(),
        from: from.or(to).unwrap_or_default(),
        to,
    }
}

/// Where the pointer is now, and how far it is pressed.
fn between(shown: &Shown, to: (f64, f64), still: bool) -> ((f64, f64), f64) {
    let age = shown.since.elapsed().as_secs_f64();
    if still {
        return (to, 0.0);
    }
    let left = (1.0 - age / MOVES_FOR).clamp(0.0, 1.0).powi(3);
    let at = (
        to.0 + (shown.from.0 - to.0) * left,
        to.1 + (shown.from.1 - to.1) * left,
    );
    let pressed = ((age - MOVES_FOR) / PRESSES_FOR).clamp(0.0, 1.0);
    (at, (pressed * std::f64::consts::PI).sin())
}

/// False once it is over.
fn show(shown: &Shown, frame: &NSWindow, pointer: &NSWindow, still: bool) -> bool {
    let age = shown.since.elapsed();
    let over = age.saturating_sub(FRAME_LASTS).as_secs_f64() / FADES_FOR;
    let Some(window) = target(shown.pid).filter(|_| over < 1.0) else {
        return false;
    };
    let alpha = 1.0 - over;
    let of = &window.frame;
    let size = NSSize::new(of.w + 2.0 * OUT, of.h + 2.0 * OUT);
    frame.setFrame_display(placed(of.x - OUT, of.y - OUT, size), true);
    frame.setAlphaValue(alpha);
    let number = window.number as isize;
    frame.orderWindow_relativeTo(NSWindowOrderingMode::Above, number);
    if let Some(to) = shown.to {
        let ((x, y), pressed) = between(shown, to, still);
        let (x, y) = (of.x + x - TIP.0, of.y + y - TIP.1);
        pointer.setFrame_display(placed(x + 2.0 * pressed, y + 2.0 * pressed, POINTER), true);
        pointer.setAlphaValue(alpha);
        pointer.orderWindow_relativeTo(NSWindowOrderingMode::Above, frame.windowNumber());
    } else {
        pointer.orderOut(None);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(ago: f64) -> Shown {
        Shown {
            pid: 1,
            since: Instant::now() - Duration::from_secs_f64(ago),
            from: (0.0, 0.0),
            to: Some((100.0, 50.0)),
        }
    }

    #[test]
    fn the_pointer_goes_there_and_stays() {
        let to = (100.0, 50.0);
        let (start, _) = between(&shown(0.0), to, false);
        assert!(start.0 < 10.0, "{start:?}");
        let (on_the_way, _) = between(&shown(MOVES_FOR / 2.0), to, false);
        assert!((50.0..100.0).contains(&on_the_way.0), "{on_the_way:?}");
        let (there, pressed) = between(&shown(5.0), to, false);
        assert_eq!(there, to);
        assert!(pressed.abs() < 1e-9);
    }

    #[test]
    fn it_does_not_glide_for_who_wants_less_motion() {
        let to = (100.0, 50.0);
        assert_eq!(between(&shown(0.0), to, true), (to, 0.0));
    }

    #[test]
    fn a_picture_nobody_takes_holds_nothing_up() {
        let (send, _doings) = sync_channel(1);
        let doing = Doing { pid: 1, at: None };
        for _ in 0..100 {
            tell(Some(&send), doing);
        }
    }
}
