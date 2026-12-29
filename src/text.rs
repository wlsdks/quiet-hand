use std::fmt::Write;

use crate::{Change, Look, Part, Refusal, Report, Target, model::NO_LETTER};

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

/// All that a part reads, and what lies in it, one text per line: a look cuts long ones.
pub fn all_of(look: &Look, target: &Target) -> Result<String, Refusal> {
    let is_meant = |p: &Part| match target {
        Target::Id(id) => p.id == *id,
        Target::Named { name, role } => {
            (p.name == *name || p.value.as_deref() == Some(name))
                && role.as_ref().is_none_or(|r| p.role == *r)
        }
    };
    let target_parts = |is: &dyn Fn(&Part) -> bool| -> Vec<usize> {
        let parts = look.parts.iter().enumerate();
        parts.filter(|(_, p)| is(p)).map(|(at, _)| at).collect()
    };
    let at = match target_parts(&is_meant)[..] {
        [] => return Err(Refusal::NoSuchPart),
        [at] => at,
        ref several => {
            // The label of a field has its name too; what the field holds is meant.
            let fields = target_parts(&|p| is_meant(p) && is_written_in(p));
            match fields[..] {
                [at] => at,
                _ => {
                    let ids = several.iter().map(|&at| look.parts[at].id).collect();
                    return Err(Refusal::Ambiguous { ids });
                }
            }
        }
    };
    let part = &look.parts[at];
    if part.secret {
        return Err(Refusal::Secret);
    }
    let inner = look.parts[at + 1..].iter();
    let inner = inner.take_while(|p| p.depth > part.depth);
    let mut told: Vec<&str> = Vec::new();
    for part in std::iter::once(part).chain(inner) {
        let value = part.value.as_deref().filter(|v| !v.trim().is_empty());
        let text = value.unwrap_or(&part.name);
        if !text.trim().is_empty() && told.last() != Some(&text) {
            told.push(text);
        }
    }
    Ok(told.join("\n"))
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

pub(crate) fn line(part: &Part) -> String {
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
        if let Some(more) = value.chars().count().checked_sub(most + 1) {
            let _ = write!(out, " (and {} letters more)", more + 1);
        }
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

    #[test]
    fn a_long_text_is_told_as_cut_and_can_be_had_whole() {
        let long = "가".repeat(LONGEST + 5);
        let mut secret = part(5, 1, "TextField", "Code", None);
        secret.secret = true;
        let look = Look {
            parts: vec![
                part(1, 0, "Group", "Letter", None),
                part(2, 1, "StaticText", "", Some(&long)),
                part(3, 1, "StaticText", "", Some("Essay")),
                part(4, 1, "TextArea", "Essay", Some("one\ntwo")),
                secret,
                part(6, 0, "StaticText", "", Some("outside")),
            ],
            ..Look::default()
        };
        assert!(as_text(&look).contains("… (and 5 letters more)"));
        let named = |name: &str| Target::Named {
            name: name.into(),
            role: None,
        };
        assert_eq!(all_of(&look, &Target::Id(2)), Ok(long.clone()));
        assert_eq!(all_of(&look, &named("Essay")), Ok("one\ntwo".into()));
        let whole = format!("Letter\n{long}\nEssay\none\ntwo\nCode");
        assert_eq!(all_of(&look, &named("Letter")), Ok(whole));
        assert_eq!(all_of(&look, &named("Code")), Err(Refusal::Secret));
        assert_eq!(all_of(&look, &named("Gone")), Err(Refusal::NoSuchPart));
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
