//! Keys for one app. `CGEventPostToPid` hands an event to that process and to
//! no other: the person's keyboard and the app in front get nothing of it.

use std::{thread::sleep, time::Duration};

use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventType,
};

use crate::{Key, Refusal};

const HANDS_OFF_FOR: f64 = 1.0;
const HELD_FOR: Duration = Duration::from_millis(15);

pub fn press(pid: i32, key: Key) -> Result<(), Refusal> {
    let code = match key {
        Key::Enter => 36,
        Key::Tab => 48,
        Key::Space => 49,
        Key::Delete => 51,
        Key::Escape => 53,
        Key::Left => 123,
        Key::Right => 124,
        Key::Down => 125,
        Key::Up => 126,
    };
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(None, code, down).ok_or(Refusal::NotAllowed)?;
        // Keys the person holds down at this moment are not part of it.
        CGEvent::set_flags(Some(&event), CGEventFlags(0));
        CGEvent::post_to_pid(pid, Some(&event));
        sleep(HELD_FOR);
    }
    Ok(())
}

/// Nobody has used the mouse or the keyboard for a moment. Only the time of the
/// last event is asked for, never what it was.
pub fn hands_are_off() -> bool {
    let any = CGEventType(u32::MAX);
    CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::HIDSystemState, any)
        > HANDS_OFF_FOR
}
