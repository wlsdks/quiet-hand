//! Keys for one app. `CGEventPostToPid` hands an event to that process and to
//! no other: the person's keyboard and the app in front get nothing of it.

use std::{thread::sleep, time::Duration};

use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventType,
};

use crate::{Key, Refusal};

const HANDS_OFF_FOR: f64 = 1.0;
const JUST_NOW: f64 = 1.0;
const HELD_FOR: Duration = Duration::from_millis(15);
/// One event holds 20 units at the most; a letter can take two.
const LETTERS_A_KEY: usize = 10;
const BETWEEN_KEYS: Duration = Duration::from_millis(5);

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

/// Types a text as keys, for a field that takes no text in any other way. A key
/// carries letters of its own, so the layout of the keyboard does not matter.
pub fn type_text(pid: i32, text: &str) -> Result<(), Refusal> {
    let letters: Vec<char> = text.chars().collect();
    for some in letters.chunks(LETTERS_A_KEY) {
        let units: Vec<u16> = some.iter().collect::<String>().encode_utf16().collect();
        for down in [true, false] {
            let event = CGEvent::new_keyboard_event(None, 0, down).ok_or(Refusal::NotAllowed)?;
            CGEvent::set_flags(Some(&event), CGEventFlags(0));
            // The letters live as long as the call, which copies them.
            unsafe {
                CGEvent::keyboard_set_unicode_string(
                    Some(&event),
                    units.len() as _,
                    units.as_ptr(),
                );
            }
            CGEvent::post_to_pid(pid, Some(&event));
        }
        sleep(BETWEEN_KEYS);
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

/// The person pressed the mouse a moment ago. A click handed to one app is none of theirs.
pub fn clicked_just_now() -> bool {
    CGEventSource::seconds_since_last_event_type(
        CGEventSourceStateID::HIDSystemState,
        CGEventType::LeftMouseDown,
    ) < JUST_NOW
}
