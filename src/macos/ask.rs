//! Asks the person, by an alert of the system. It takes neither the front nor the keys, and no
//! hand can press it: it belongs to no app that anyone can allow.

use std::time::Duration;

use objc2_core_foundation::{CFLocale, CFString, CFUserNotification};

/// The button beside the first one.
const SECOND: usize = 1;
const CAUTION: usize = 2;

/// True only if the person has pressed yes. Enter means no, and so does no answer.
pub fn ask(title: &str, text: &str, no: &str, yes: &str, within: Duration) -> bool {
    let words = [title, text, no, yes].map(CFString::from_str);
    let mut answer = 0;
    let failed = unsafe {
        CFUserNotification::display_alert(
            within.as_secs_f64(),
            CAUTION,
            None,
            None,
            None,
            Some(&words[0]),
            Some(&words[1]),
            Some(&words[2]),
            Some(&words[3]),
            None,
            &raw mut answer,
        )
    };
    failed == 0 && answer & 3 == SECOND
}

/// Whether the person has their Mac in Korean.
pub fn in_korean() -> bool {
    let all = CFLocale::preferred_languages();
    let all = all.map(|l| unsafe { l.cast_unchecked::<CFString>() }.get(0));
    all.flatten()
        .is_some_and(|l| l.to_string().starts_with("ko"))
}
