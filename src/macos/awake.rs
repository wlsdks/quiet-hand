//! Many Mac apps switch commands off unless they are the active app with a key
//! window. An app decides by itself whether it is that, from events macOS sends
//! it. This sends the same events to that one process. The front app, the order
//! of the windows, the pointer and where the keyboard goes all stay.

use std::{
    thread::sleep,
    time::{Duration, Instant},
};

use objc2_app_kit::{
    NSEvent, NSEventModifierFlags, NSEventSubtype, NSEventType, NSPasteboard, NSPasteboardNameDrag,
};
use objc2_core_graphics::{CGDisplayBounds, CGEvent, CGMainDisplayID};
use objc2_foundation::{NSPoint, NSProcessInfo};

use super::{ax, keys, picture::foremost_window};
use crate::Key;

const HEARD_WITHIN: Duration = Duration::from_millis(60);
const DRAG_STEPS: u8 = 12;
/// An app that begins a drag of the system does so at the first few moves.
const APP_DECIDES_WITHIN: Duration = Duration::from_millis(250);
const HELD_FOR: Duration = Duration::from_millis(15);
/// The state is told anew after this long, even if nothing seems to have changed.
const HOLDS_FOR: Duration = Duration::from_secs(3);
/// Beside the window, where no part of it lies: the window becomes the key one
/// and nothing in it is pressed.
const BESIDE: (f64, f64) = (-20.0, -20.0);

/// For as long as this lives, the app takes itself for the active one.
pub struct Awake {
    pid: i32,
    window: isize,
    /// When it was told last, and who was in front then.
    told: Option<(Instant, Option<ax::Element>)>,
}

impl Awake {
    /// `None` if the app shows no window that could be the key one. That is the foremost
    /// one, unless another is meant.
    pub fn new(pid: i32, front: Option<&ax::Element>, meant: Option<isize>) -> Option<Self> {
        let window = foremost_window(pid)?.number as isize;
        let window = meant.unwrap_or(window);
        let mut awake = Self {
            pid,
            window,
            told: None,
        };
        awake.again(false, front, meant);
        Some(awake)
    }

    /// The app may have lost it meanwhile: the person went to another app, or
    /// another window of its own came.
    ///
    /// Behind a system menu the window stops being the key one, and a click alone
    /// does not always make it so again: the app has to go to rest first.
    ///
    /// In a row of acts it lasts: with the same window, the same app in front and
    /// only a moment gone, nothing has to be said.
    pub fn again(&mut self, after_a_menu: bool, front: Option<&ax::Element>, meant: Option<isize>) {
        let before = self.window;
        let foremost = || foremost_window(self.pid).map(|w| w.number as isize);
        if let Some(window) = meant.or_else(foremost) {
            self.window = window;
        }
        let app = ax::app(self.pid);
        let lasts = |(at, who): &(Instant, Option<ax::Element>)| {
            at.elapsed() < HOLDS_FOR && who.as_ref() == front
        };
        if !after_a_menu
            && before == self.window
            && self.told.as_ref().is_some_and(lasts)
            && ax::feels_active(&app)
        {
            return;
        }
        if after_a_menu && !ax::in_front(self.pid) {
            self.tell(NSEventSubtype::ApplicationDeactivated);
            sleep(HEARD_WITHIN);
        }
        if !ax::feels_active(&app) {
            self.tell(NSEventSubtype::ApplicationActivated);
            sleep(HEARD_WITHIN);
        }
        click(self.pid, self.window, BESIDE, 1);
        sleep(HEARD_WITHIN);
        self.told = Some((Instant::now(), front.cloned()));
    }

    fn tell(&self, what: NSEventSubtype) {
        let now = NSProcessInfo::processInfo().systemUptime();
        let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::AppKitDefined, NSPoint::ZERO, NSEventModifierFlags::empty(), now,
            self.window, None, what.0, 0, 0,
        );
        post(self.pid, event.as_deref());
    }
}

/// A click handed to one window of one app; the pointer of the person stays where
/// it is. `at` counts from the upper left corner of the window. This process does
/// not know the window of another, so `NSEvent` turns the height round by the main
/// display, and the app that gets the event takes the outcome for its window's own.
pub fn click(pid: i32, window: isize, at: (f64, f64), times: isize) {
    let kinds = [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp];
    for (nth, kind) in (1..=times).flat_map(|n| kinds.map(|k| (n, k))) {
        mouse(pid, window, kind, at, nth);
    }
}

fn mouse(pid: i32, window: isize, kind: NSEventType, at: (f64, f64), nth: isize) {
    let display = CGDisplayBounds(CGMainDisplayID()).size.height;
    let at = NSPoint::new(at.0, display - at.1);
    let now = NSProcessInfo::processInfo().systemUptime();
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind, at, NSEventModifierFlags::empty(), now, window, None, 0, nth, 1.0,
    );
    post(pid, event.as_deref());
    sleep(HELD_FOR);
}

/// The system keeps what is dragged from app to app on a board of its own. The number goes
/// up the moment such a drag begins.
fn drags_so_far() -> isize {
    NSPasteboard::pasteboardWithName(unsafe { NSPasteboardNameDrag }).changeCount()
}

/// Presses at one point of a window, goes to another and lets go there, all told to this one
/// app. False if it was called off.
///
/// Many apps move things themselves and see only these events. Others begin a drag of the
/// system, and that goes by the points of the screen: let go, it would land in whatever
/// window lies there. So it is watched for all the way, and ended by Escape before the
/// button is let go.
pub fn drag(pid: i32, window: isize, from: (f64, f64), to: (f64, f64)) -> bool {
    let before = drags_so_far();
    let begun = || drags_so_far() != before;
    let call_off = || {
        let _ = keys::press(pid, Key::Escape);
        sleep(APP_DECIDES_WITHIN);
        mouse(pid, window, NSEventType::LeftMouseUp, from, 1);
        false
    };
    mouse(pid, window, NSEventType::LeftMouseDown, from, 1);
    for step in 1..=DRAG_STEPS {
        let part = f64::from(step) / f64::from(DRAG_STEPS);
        let at = (
            from.0 + (to.0 - from.0) * part,
            from.1 + (to.1 - from.1) * part,
        );
        mouse(pid, window, NSEventType::LeftMouseDragged, at, 1);
        // A page asks another process before it begins one.
        if step == 3 || step == DRAG_STEPS {
            sleep(APP_DECIDES_WITHIN);
        }
        if begun() {
            return call_off();
        }
    }
    // One that is too busy to answer may not have come to these events yet.
    if ax::value(&ax::app(pid), "AXRole").is_err() || begun() {
        return call_off();
    }
    mouse(pid, window, NSEventType::LeftMouseUp, to, 1);
    // A very late one has nothing that lets it go any more, and is ended here.
    sleep(APP_DECIDES_WITHIN);
    if begun() {
        return call_off();
    }
    true
}

fn post(pid: i32, event: Option<&NSEvent>) {
    let event = event.and_then(NSEvent::CGEvent);
    CGEvent::post_to_pid(pid, event.as_deref());
}

impl Drop for Awake {
    fn drop(&mut self) {
        // In front by now, it is what it takes itself for.
        if ax::in_front(self.pid) {
            return;
        }
        let app = ax::app(self.pid);
        // A menu that is just closing can swallow it.
        for _ in 0..3 {
            self.tell(NSEventSubtype::ApplicationDeactivated);
            sleep(HEARD_WITHIN);
            if !ax::feels_active(&app) {
                break;
            }
        }
    }
}
