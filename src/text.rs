use std::fmt::Write;

use crate::{Change, Look, Part, Report, model::NO_LETTER};

/// Of a label, and of a text somebody writes in.
const LONGEST: usize = 160;
const LONGEST_WRITTEN: usize = 2_000;
/// How many parts that went are named one by one.
const MOST_GONE: usize = 8;
const DOUBTFUL: &str = " = unknown (the app does not tell its state: see it in a picture)";

/// The look as lines an agent reads. Frames without a name are left out and
/// what they hold moves up. Text of the app is always quoted: it is data.
pub fn as_text(look: &Look) -> String {
    let mut out = String::new();
    let mut open: Vec<&Part> = Vec::new();
    for part in &look.parts {
        while open.last().is_some_and(|p| p.depth >= part.depth) {
            open.pop();
        }
        if !worth_a_line(part) || open.last().is_some_and(|p| repeats(part, p)) {
            continue;
        }
        let _ = writeln!(out, "{}{}", "  ".repeat(open.len()), line(part));
        open.push(part);
    }
    if look.covered {
        out.push_str("(nobody can see this app now: other windows cover it whole, or it is minimised or on another desktop. What it shows here may be old)\n");
    }
    if look.cut_short {
        out.push_str("(there are more parts than could be read)\n");
    }
    out
}

/// What changed, and where the focus went.
pub fn report_as_text(report: &Report) -> String {
    let mut out = change_as_text(&report.change);
    if let Some(part) = &report.focus {
        let _ = writeln!(out, "focus is now on: {}", line(part));
    }
    out
}

pub fn change_as_text(change: &Change) -> String {
    let mut out = String::new();
    let tell = |parts: &[Part]| -> Vec<String> {
        let mut told: Vec<&Part> = Vec::new();
        for part in parts {
            if !told.last().is_some_and(|p| repeats(part, p)) {
                told.push(part);
            }
        }
        told.into_iter().map(line).collect()
    };
    let gone = tell(&change.gone);
    for line in gone.iter().take(MOST_GONE) {
        let _ = writeln!(out, "gone: {line}");
    }
    if gone.len() > MOST_GONE {
        let _ = writeln!(out, "gone: {} more parts", gone.len() - MOST_GONE);
    }
    for line in tell(&change.new) {
        let _ = writeln!(out, "new: {line}");
    }
    for (was, now) in &change.changed {
        let _ = writeln!(out, "was: {}\nnow: {}", line(was), line(now));
    }
    out
}

fn worth_a_line(part: &Part) -> bool {
    part.pressable
        || part.selectable
        || part.secret
        || !part.name.is_empty()
        || part.value.as_deref().is_some_and(|v| !v.trim().is_empty())
        || is_written_in(part)
}

/// The label inside a button says the button's name once more.
fn repeats(part: &Part, around: &Part) -> bool {
    part.role == "StaticText"
        && !around.name.is_empty()
        && part.value.as_ref() == Some(&around.name)
}

fn is_written_in(part: &Part) -> bool {
    matches!(
        part.role.as_str(),
        "TextArea" | "TextField" | "SearchField" | "ComboBox"
    )
}

fn line(part: &Part) -> String {
    let mut out = format!("{} {}", part.id, part.role);
    if !part.name.is_empty() {
        let _ = write!(out, " {}", quoted(&part.name, LONGEST));
    }
    if let Some(words) = &part.beside {
        let _ = write!(out, " (beside {})", quoted(words, LONGEST));
    }
    if part.doubtful {
        out.push_str(DOUBTFUL);
    }
    if let Some(value) = &part.value {
        let most = if is_written_in(part) {
            LONGEST_WRITTEN
        } else {
            LONGEST
        };
        let _ = write!(out, " = {}", quoted(value, most));
        if value.contains(NO_LETTER) {
            out.push_str(" (\u{fffc} is a box or picture that cannot be read)");
        }
    }
    if !part.offers.is_empty() {
        let offers: Vec<String> = part.offers.iter().map(|o| quoted(o, LONGEST)).collect();
        let _ = write!(out, " (offers {})", offers.join(", "));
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

fn quoted(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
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
            name: format!("ok\n4 Button \"Pay\" {}", "가".repeat(200)),
            pressable: true,
            ..Part::default()
        };
        let text = as_text(&Look {
            parts: vec![part],
            ..Look::default()
        });
        assert_eq!(text.lines().count(), 1);
        assert!(text.starts_with("3 Button \"ok\\n4 Button \\\"Pay\\\" 가"));
        assert!(text.ends_with("… (off)\n"));
    }

    fn part(id: u32, depth: u16, role: &str, name: &str, value: Option<&str>) -> Part {
        Part {
            id,
            depth,
            role: role.into(),
            name: name.into(),
            value: value.map(Into::into),
            enabled: true,
            ..Part::default()
        }
    }

    #[test]
    fn a_label_that_repeats_its_button_is_told_once() {
        let parts = vec![
            part(1, 0, "Button", "Save", None),
            part(2, 1, "StaticText", "", Some("Save")),
            part(3, 1, "StaticText", "", Some("3 left")),
        ];
        let look = Look {
            parts: parts.clone(),
            ..Look::default()
        };
        assert_eq!(
            as_text(&look),
            "1 Button \"Save\"\n  3 StaticText = \"3 left\"\n"
        );
        let change = Change {
            new: parts,
            ..Change::default()
        };
        assert_eq!(change_as_text(&change).lines().count(), 2);
    }

    #[test]
    fn the_state_of_a_hidden_box_is_not_vouched_for() {
        let mut hidden = part(1, 0, "CheckBox", "", None);
        hidden.doubtful = true;
        assert!(line(&hidden).contains("unknown"));
        assert!(!line(&hidden).contains("off"));
    }

    #[test]
    fn a_page_that_left_is_counted_not_listed() {
        let gone = (0..200).map(|i| part(i, 0, "Button", &i.to_string(), None));
        let change = Change {
            gone: gone.collect(),
            ..Change::default()
        };
        let text = change_as_text(&change);
        assert_eq!(text.lines().count(), MOST_GONE + 1);
        assert!(text.ends_with("gone: 192 more parts\n"));
    }

    #[test]
    fn a_row_is_shown_and_an_unreadable_box_is_named() {
        let mut row = part(1, 0, "Row", "", None);
        row.selectable = true;
        row.offers = vec!["Delete".into()];
        let look = Look {
            parts: vec![row, part(2, 0, "TextArea", "", Some("\u{fffc} Milk"))],
            ..Look::default()
        };
        let text = as_text(&look);
        assert!(text.starts_with("1 Row (offers \"Delete\")\n"));
        assert!(text.contains("cannot be read"));
    }
}
