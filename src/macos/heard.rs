//! Hears what an app says in passing: "Saved", "The disk is full". Such a message can come
//! long after the act and be gone before anybody looks again. The app tells macOS of it for
//! those who cannot see the screen, and macOS tells this program.
//!
//! It hears messages only. An app does not tell of every change it shows, so that nothing
//! was heard never means that nothing has changed.

use std::{
    ffi::c_void,
    ptr::NonNull,
    sync::{Arc, Mutex, PoisonError, Weak},
    time::Instant,
};

use objc2_application_services::{AXError, AXObserver, AXUIElement};
use objc2_core_foundation::{
    CFDictionary, CFRetained, CFRunLoop, CFString, CFType, kCFRunLoopDefaultMode,
};

use super::ax::{self, Element};

/// A live region of a page, a new one, and what an app of the Mac has read out.
const SAYS: [&str; 3] = [
    "AXLiveRegionChanged",
    "AXLiveRegionCreated",
    "AXAnnouncementRequested",
];
const MOST_KEPT: usize = 8;
const LONGEST: usize = 200;
/// Of a region that grows, such as a chat, the end is new.
const LAST_PIECES: usize = 3;
const MOST_READ: usize = 40;
/// How soon the thread ends after its hand.
const BETWEEN_CHECKS: f64 = 1.0;

/// A message of an app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub text: String,
    pub at: Instant,
}

type Kept = Mutex<Vec<Heard>>;

/// Hears as long as it lives.
pub struct Ear(Arc<Kept>);

impl Ear {
    pub fn on(pid: i32) -> Self {
        let kept = Arc::new(Kept::default());
        let weak = Arc::downgrade(&kept);
        std::thread::spawn(move || listen(pid, &weak));
        Self(kept)
    }

    /// What was said since it was asked last.
    pub fn take(&self) -> Vec<Heard> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

fn listen(pid: i32, kept: &Weak<Kept>) {
    let mut observer = std::ptr::null_mut();
    // SAFETY: the callback has the form that is asked for, and the place is valid.
    let made = unsafe {
        AXObserver::create_with_info_callback(pid, Some(said), NonNull::from(&mut observer))
    };
    let Some(observer) = NonNull::new(observer).filter(|_| made == AXError::Success) else {
        return;
    };
    // SAFETY: made just now, and nobody else owns it.
    let observer = unsafe { CFRetained::from_raw(observer) };
    let app = ax::app(pid);
    let to = std::ptr::from_ref(kept).cast_mut().cast::<c_void>();
    for name in SAYS {
        // SAFETY: `kept` outlives the observer, and is used on this thread alone.
        let _ = unsafe { observer.add_notification(&app, &CFString::from_static_str(name), to) };
    }
    let Some(here) = CFRunLoop::current() else {
        return;
    };
    // SAFETY: a constant of the system.
    let mode = unsafe { kCFRunLoopDefaultMode };
    // SAFETY: the observer is valid.
    let source = unsafe { observer.run_loop_source() };
    here.add_source(Some(&source), mode);
    while kept.strong_count() > 0 && ax::runs(pid) {
        CFRunLoop::run_in_mode(mode, BETWEEN_CHECKS, false);
    }
    here.remove_source(Some(&source), mode);
}

unsafe extern "C-unwind" fn said(
    _: NonNull<AXObserver>,
    element: NonNull<AXUIElement>,
    _: NonNull<CFString>,
    info: NonNull<CFDictionary>,
    to: *mut c_void,
) {
    // SAFETY: `to` is what `listen` gave, and macOS gives valid objects.
    let (kept, element, info) = unsafe {
        let info = info.cast::<CFDictionary<CFString, CFType>>();
        (
            &*to.cast::<Weak<Kept>>(),
            CFRetained::retain(element),
            info.as_ref(),
        )
    };
    let Some(kept) = kept.upgrade() else { return };
    let read_out = info.get(&CFString::from_static_str("AXAnnouncementKey"));
    let text = read_out.and_then(|t| ax::text(&t)).unwrap_or_else(|| {
        let (mut pieces, mut left) = (Vec::new(), MOST_READ);
        read(&element, &mut pieces, &mut left);
        pieces
            .split_off(pieces.len().saturating_sub(LAST_PIECES))
            .join(" ")
    });
    keep(
        &mut kept.lock().unwrap_or_else(PoisonError::into_inner),
        &text,
    );
}

fn keep(kept: &mut Vec<Heard>, text: &str) {
    let text: String = text.trim().chars().take(LONGEST).collect();
    if text.is_empty() {
        return;
    }
    // The same once more, such as a region that tells of each of its changes.
    kept.retain(|h| h.text != text);
    kept.push(Heard {
        text,
        at: Instant::now(),
    });
    let over = kept.len().saturating_sub(MOST_KEPT);
    kept.drain(..over);
}

fn read(element: &Element, pieces: &mut Vec<String>, left: &mut usize) {
    if *left == 0 {
        return;
    }
    *left -= 1;
    let texts = ["AXValue", "AXTitle", "AXDescription"];
    let text = texts.iter().find_map(|name| {
        let text = ax::text(&*ax::value(element, name).ok()?)?;
        (!text.trim().is_empty()).then_some(text)
    });
    if let Some(text) = text {
        pieces.push(text.trim().into());
        return;
    }
    let children = ax::value(element, "AXChildren");
    for child in children.map(|c| ax::elements(&c)).unwrap_or_default() {
        read(&child, pieces, left);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_messages_are_kept_each_once() {
        let mut kept = Vec::new();
        for n in 0..20 {
            keep(&mut kept, &format!(" Saved {n} "));
            keep(&mut kept, "Still there");
            keep(&mut kept, "  ");
        }
        let texts: Vec<&str> = kept.iter().map(|h| h.text.as_str()).collect();
        assert_eq!(texts.len(), MOST_KEPT);
        assert_eq!(texts[MOST_KEPT - 2..], ["Saved 19", "Still there"]);
        assert_eq!(texts.iter().filter(|t| **t == "Still there").count(), 1);
    }
}
