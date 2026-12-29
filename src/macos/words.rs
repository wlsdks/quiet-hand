//! Text into fields.

use std::{
    thread::sleep,
    time::{Duration, Instant},
};

use objc2_core_foundation::CFString;

use super::{
    ax::{self, Element},
    hand::{BETWEEN_LOOKS, QUIET_FOR},
    keys,
};
use objc2_application_services::AXError;

use crate::{Key, Part, Refusal, model::NO_LETTER};

pub fn takes_text(part: &Part) -> bool {
    matches!(
        part.role.as_str(),
        "TextField" | "TextArea" | "ComboBox" | "SearchField"
    )
}

/// What the field holds afterwards tells whether it took the text.
fn sent(result: Result<(), AXError>) -> Result<(), Refusal> {
    match result.err().and_then(ax::never_sent) {
        Some(refusal) => Err(refusal),
        None => Ok(()),
    }
}

/// Replaces the whole text.
pub fn write(part: &Part, element: &Element, text: &str, within: Duration) -> Result<(), Refusal> {
    may_write(part, element)?;
    if part.value.as_deref().is_some_and(|v| v.contains(NO_LETTER)) {
        return Err(Refusal::WouldLose);
    }
    give_focus(element);
    let started = Instant::now();
    loop {
        sent(ax::set(element, "AXValue", &CFString::from_str(text)))?;
        let now = ax::value(element, "AXValue")
            .ok()
            .and_then(|v| ax::text(&v))
            .unwrap_or_default();
        if now == text {
            return Ok(());
        }
        if started.elapsed() > within {
            return Err(Refusal::NotTaken { now });
        }
        sleep(BETWEEN_LOOKS);
    }
}

/// Replaces the whole text by keys, for a field that says it takes a text and does
/// not. Only while that very field has the focus: keys go wherever the focus is.
pub fn write_by_keys(pid: i32, element: &Element, text: &str) -> Result<(), Refusal> {
    give_focus(element);
    sleep(BETWEEN_LOOKS);
    let old = now(element);
    let not_taken = |now: String| Err(Refusal::NotTaken { now });
    // A new line would be the Return key, and in a chat that sends what is written so far.
    if !has_focus(element) || text.contains('\n') {
        return not_taken(old);
    }
    if !old.is_empty() {
        let units = old.encode_utf16().count() as isize;
        if ax::mark(element, 0, units).is_err() || ax::marked(element).as_deref() != Some(&*old) {
            return not_taken(old);
        }
    }
    if text.is_empty() {
        keys::press(pid, Key::Delete)?;
    } else {
        keys::type_text(pid, text)?;
    }
    let started = Instant::now();
    loop {
        let now = now(element);
        if now == text {
            return Ok(());
        }
        if started.elapsed() > QUIET_FOR {
            return not_taken(now);
        }
        sleep(BETWEEN_LOOKS);
    }
}

/// Types digits into a box that drops what it held at the first of them.
pub fn type_over(pid: i32, element: &Element, digits: &str) -> Result<(), Refusal> {
    give_focus(element);
    sleep(BETWEEN_LOOKS);
    if !has_focus(element) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Refusal::NotTaken { now: now(element) });
    }
    // It takes one digit from a key, whatever else the key carries.
    for at in 0..digits.len() {
        keys::type_text(pid, &digits[at..=at])?;
    }
    Ok(())
}

/// Marks the first place where the text holds these words.
pub fn mark(part: &Part, element: &Element, words: &str) -> Result<(), Refusal> {
    may_write(part, element)?;
    let text = now(element);
    let at = text.find(words).ok_or(Refusal::NoSuchPart)?;
    let units = |t: &str| t.encode_utf16().count() as isize;
    give_focus(element);
    ax::mark(element, units(&text[..at]), units(words)).map_err(ax::refusal)
}

/// Types behind the end, so that what a field holds stays as it is.
pub fn append(part: &Part, element: &Element, text: &str) -> Result<(), Refusal> {
    may_write(part, element)?;
    give_focus(element);
    let before = now(element);
    // A new line after a text that ends its last one needs no second break.
    let text = match text.strip_prefix('\n') {
        Some(line) if before.is_empty() || before.ends_with('\n') => line,
        _ => text,
    };
    // The system counts as UTF-16 does.
    ax::mark(element, before.encode_utf16().count() as isize, 0).map_err(ax::refusal)?;
    sent(ax::set(
        element,
        "AXSelectedText",
        &CFString::from_str(text),
    ))?;
    let started = Instant::now();
    loop {
        let now = now(element);
        if now.len() > before.len() && now.trim_end().ends_with(text.trim_end()) {
            return Ok(());
        }
        if started.elapsed() > QUIET_FOR {
            return Err(Refusal::NotTaken { now });
        }
        sleep(BETWEEN_LOOKS);
    }
}

fn now(element: &Element) -> String {
    ax::value(element, "AXValue")
        .ok()
        .and_then(|v| ax::text(&v))
        .unwrap_or_default()
}

fn may_write(part: &Part, element: &Element) -> Result<(), Refusal> {
    if part.secret {
        return Err(Refusal::Secret);
    }
    if !takes_text(part) || !ax::settable(element, "AXValue") {
        return Err(Refusal::CannotWrite);
    }
    Ok(())
}

/// A web page takes a text only into the field that has the focus. One that has
/// it is not asked again: WebKit would drop the focus first, and a field that
/// closes when left takes the whole page down with it.
pub(super) fn give_focus(element: &Element) {
    if !has_focus(element) {
        let _ = ax::set_true(element, "AXFocused");
    }
}

fn has_focus(element: &Element) -> bool {
    let focus = ax::value(element, "AXFocused").ok();
    focus.and_then(|f| ax::flag(&f)) == Some(true)
}
