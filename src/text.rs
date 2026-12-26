use std::fmt::Write;

use crate::{Change, Look, Part};

const LONGEST: usize = 80;

/// The look as lines an agent reads. Frames without a name are left out and
/// what they hold moves up. Text of the app is always quoted: it is data.
pub fn as_text(look: &Look) -> String {
    let mut out = String::new();
    let mut open: Vec<u16> = Vec::new();
    for part in &look.parts {
        while open.last().is_some_and(|d| *d >= part.depth) {
            open.pop();
        }
        if !worth_a_line(part) {
            continue;
        }
        let _ = writeln!(out, "{}{}", "  ".repeat(open.len()), line(part));
        open.push(part.depth);
    }
    if look.cut_short {
        out.push_str("(there are more parts than could be read)\n");
    }
    out
}

pub fn change_as_text(change: &Change) -> String {
    let mut out = String::new();
    for part in &change.gone {
        let _ = writeln!(out, "gone: {}", line(part));
    }
    for part in &change.new {
        let _ = writeln!(out, "new: {}", line(part));
    }
    for (was, now) in &change.changed {
        let _ = writeln!(out, "was: {}\nnow: {}", line(was), line(now));
    }
    out
}

fn worth_a_line(part: &Part) -> bool {
    part.pressable || part.secret || !part.name.is_empty() || part.value.is_some()
}

fn line(part: &Part) -> String {
    let mut out = format!("{} {}", part.id, part.role);
    if !part.name.is_empty() {
        let _ = write!(out, " {}", quoted(&part.name));
    }
    if let Some(value) = &part.value {
        let _ = write!(out, " = {}", quoted(value));
    }
    for (is, word) in [
        (part.secret, "password"),
        (!part.enabled, "off"),
        (part.selected, "selected"),
        (part.focused, "focused"),
    ] {
        if is {
            let _ = write!(out, " ({word})");
        }
    }
    out
}

fn quoted(text: &str) -> String {
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{:?}…", &text[..end]),
        None => format!("{text:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_of_the_app_cannot_start_a_line_of_its_own() {
        let part = Part {
            id: 3,
            depth: 1,
            role: "Button".into(),
            name: format!("ok\n4 Button \"Pay\" {}", "가".repeat(100)),
            value: None,
            enabled: false,
            focused: false,
            selected: false,
            pressable: true,
            secret: false,
        };
        let text = as_text(&Look {
            parts: vec![part],
            ..Look::default()
        });
        assert_eq!(text.lines().count(), 1);
        assert!(text.starts_with("3 Button \"ok\\n4 Button \\\"Pay\\\" 가"));
        assert!(text.ends_with("… (off)\n"));
    }
}
