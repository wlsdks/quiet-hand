//! Many Mac apps switch commands off unless they are the active app with a key
//! window. An app decides by itself whether it is that, from events macOS sends
//! it. This sends the same events to that one process. The front app, the order
//! of the windows, the pointer and where the keyboard goes all stay.

use std::{
    thread::sleep,
    time::{Duration, Instant},
};

use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventSubtype, NSEventType};
use objc2_core_graphics::{CGDisplayBounds, CGEvent, CGMainDisplayID};
use objc2_foundation::{NSPoint, NSProcessInfo};

use super::{ax, picture::foremost_window};

const HEARD_WITHIN: Duration = Duration::from_millis(60);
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
    /// `None` if the app shows no window that could be the key one.
    pub fn new(pid: i32, front: Option<&ax::Element>) -> Option<Self> {
        let window = foremost_window(pid)?.number as isize;
        let mut awake = Self {
            pid,
            window,
            told: None,
        };
        awake.again(false, front);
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
    pub fn again(&mut self, after_a_menu: bool, front: Option<&ax::Element>) {
        let before = self.window;
        if let Some(window) = foremost_window(self.pid) {
            self.window = window.number as isize;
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
    let display = CGDisplayBounds(CGMainDisplayID()).size.height;
    let at = NSPoint::new(at.0, display - at.1);
    let kinds = [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp];
    for (nth, kind) in (1..=times).flat_map(|n| kinds.map(|k| (n, k))) {
        let now = NSProcessInfo::processInfo().systemUptime();
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, at, NSEventModifierFlags::empty(), now, window, None, 0, nth, 1.0,
        );
        post(pid, event.as_deref());
        sleep(HELD_FOR);
    }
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
