//! Many Mac apps switch commands off unless they are the active app with a key
//! window. An app decides by itself whether it is that, from events macOS sends
//! it. This sends the same events to that one process. The front app, the order
//! of the windows, the pointer and where the keyboard goes all stay.

use std::{thread::sleep, time::Duration};

use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventSubtype, NSEventType};
use objc2_core_graphics::CGEvent;
use objc2_foundation::NSPoint;

use super::{ax, picture::foremost_window};

const HEARD_WITHIN: Duration = Duration::from_millis(60);
/// Beside the window, where no part of it lies: the window becomes the key one
/// and nothing in it is pressed.
const BESIDE: NSPoint = NSPoint { x: -20.0, y: -20.0 };

/// For as long as this lives, the app takes itself for the active one.
pub struct Awake {
    pid: i32,
    window: isize,
}

impl Awake {
    /// `None` if the app shows no window that could be the key one.
    pub fn new(pid: i32) -> Option<Self> {
        let window = foremost_window(pid)? as isize;
        let awake = Self { pid, window };
        awake.tell(NSEventSubtype::ApplicationActivated);
        sleep(HEARD_WITHIN);
        for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
            let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind, BESIDE, NSEventModifierFlags::empty(), 0.0, window, None, 0, 1, 1.0,
            );
            awake.post(event.as_deref());
        }
        sleep(HEARD_WITHIN);
        Some(awake)
    }

    fn tell(&self, what: NSEventSubtype) {
        let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::AppKitDefined, NSPoint::ZERO, NSEventModifierFlags::empty(), 0.0,
            self.window, None, what.0, 0, 0,
        );
        self.post(event.as_deref());
    }

    fn post(&self, event: Option<&NSEvent>) {
        let event = event.and_then(NSEvent::CGEvent);
        CGEvent::post_to_pid(self.pid, event.as_deref());
    }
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
