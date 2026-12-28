use std::collections::HashMap;

use serde::Serialize;

use crate::{Look, Part};

/// More parts than these gone at once are another page.
const MOST_GONE: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Change {
    pub new: Vec<Part>,
    pub gone: Vec<Part>,
    /// Before and after of a part that stayed.
    pub changed: Vec<(Part, Part)>,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.new.is_empty() && self.gone.is_empty() && self.changed.is_empty()
    }

    /// Whether something came up that a person would read before going on: a window, or
    /// what a page draws like one. That takes the focus to itself, or what was there
    /// before cannot be reached any more. `focus` is the part that has it now.
    pub fn takes_over(&self, focus: Option<u32>) -> bool {
        self.new
            .iter()
            .any(|p| is_a_window(p) || Some(p.id) == focus)
            || self.gone.len() > MOST_GONE
    }
}

/// How it stands with a text that an act was to bring.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Awaited {
    /// It is new, and every window that came up holds it.
    Here,
    NotYet,
    /// A window came up that does not hold it, so it is another one than was thought.
    Other(Vec<Part>),
}

/// Whether what is new since `before` is what somebody counted on. A text that was there
/// already proves nothing, and one beside an unknown window does not make that window known.
pub fn awaited(before: &Look, now: &Look, text: &str) -> Awaited {
    let change = difference(before, now);
    let reads = |p: &Part| part_reads(p, text);
    let fresh = |p: &Part| {
        change.new.iter().any(|n| n.id == p.id && reads(n))
            || (change.changed.iter()).any(|(was, is)| is.id == p.id && !reads(was) && reads(is))
    };
    let known = |id: u32| before.parts.iter().any(|p| p.id == id);
    let mut other = Vec::new();
    for (at, part) in now.parts.iter().enumerate() {
        // By its number and not by `change`, which leaves out a window without a name.
        if !is_a_window(part) || known(part.id) {
            continue;
        }
        let inner = now.parts[at + 1..].iter();
        let mut whole = vec![part];
        whole.extend(inner.take_while(|p| p.depth > part.depth));
        if !whole.iter().any(|p| reads(p)) {
            other.extend(whole.into_iter().cloned());
        }
    }
    if !other.is_empty() {
        Awaited::Other(other)
    } else if now.parts.iter().any(fresh) {
        Awaited::Here
    } else {
        Awaited::NotYet
    }
}

/// Whether a part shows a text, in whatever case.
pub fn part_reads(part: &Part, text: &str) -> bool {
    let text = text.trim().to_lowercase();
    let told = [Some(&part.name), part.value.as_ref(), part.beside.as_ref()];
    (told.into_iter().flatten()).any(|t| t.to_lowercase().contains(&text))
}

fn is_a_window(part: &Part) -> bool {
    matches!(part.role.as_str(), "Window" | "Sheet" | "Dialog")
}

type Shown<'a> = (&'a str, &'a str, Option<&'a str>, bool, bool);

fn shown(part: &Part) -> Shown<'_> {
    (
        &part.role,
        &part.name,
        part.value.as_deref(),
        part.enabled,
        part.selected,
    )
}

/// What a person would see differently. A page that draws itself anew gives
/// every part a new identity; the same part under a new number is no change,
/// and neither is a frame without a name.
pub fn difference(before: &Look, after: &Look) -> Change {
    let old: HashMap<u32, &Part> = before.parts.iter().map(|p| (p.id, p)).collect();
    let mut kept = std::collections::HashSet::new();
    let mut change = Change::default();
    for part in &after.parts {
        match old.get(&part.id) {
            Some(was) => {
                kept.insert(part.id);
                if shown(was) != shown(part) {
                    change.changed.push(((*was).clone(), part.clone()));
                }
            }
            None => change.new.push(part.clone()),
        }
    }
    let mut redrawn: HashMap<Shown<'_>, usize> = HashMap::new();
    let gone: Vec<&Part> = before
        .parts
        .iter()
        .filter(|p| !kept.contains(&p.id))
        .collect();
    for part in &gone {
        *redrawn.entry(shown(part)).or_default() += 1;
    }
    let mut matched: HashMap<Shown<'_>, usize> = HashMap::new();
    let new = std::mem::take(&mut change.new);
    for part in &new {
        let key = shown(part);
        match redrawn.get_mut(&key) {
            Some(left) if *left > 0 => {
                *left -= 1;
                *matched.entry(key).or_default() += 1;
            }
            _ if says_something(part) => change.new.push(part.clone()),
            _ => {}
        }
    }
    for part in gone {
        match matched.get_mut(&shown(part)) {
            Some(left) if *left > 0 => *left -= 1,
            _ if says_something(part) => change.gone.push(part.clone()),
            _ => {}
        }
    }
    change
}

fn says_something(part: &Part) -> bool {
    part.doubtful || !part.name.is_empty() || part.value.as_deref().is_some_and(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: u32, role: &str, name: &str, value: Option<&str>) -> Part {
        Part {
            id,
            depth: 0,
            role: role.into(),
            name: name.into(),
            value: value.map(Into::into),
            enabled: true,
            ..Part::default()
        }
    }
    fn look(parts: Vec<Part>) -> Look {
        Look {
            parts,
            ..Look::default()
        }
    }

    #[test]
    fn a_page_drawn_anew_is_no_change() {
        let before = look(vec![
            part(1, "Button", "Save", None),
            part(2, "Button", "Save", None),
        ]);
        let after = look(vec![
            part(8, "Button", "Save", None),
            part(9, "Button", "Save", None),
        ]);
        assert!(difference(&before, &after).is_empty());
    }

    #[test]
    fn one_of_two_equal_rows_gone_is_told_once() {
        let before = look(vec![
            part(1, "Row", "Drill", None),
            part(2, "Row", "Drill", None),
        ]);
        let after = look(vec![part(9, "Row", "Drill", None)]);
        let change = difference(&before, &after);
        assert_eq!((change.new.len(), change.gone.len()), (0, 1));
    }

    #[test]
    fn a_new_value_is_told_with_both_sides() {
        let before = look(vec![part(1, "TextField", "Name", Some("a"))]);
        let after = look(vec![part(1, "TextField", "Name", Some("b"))]);
        let change = difference(&before, &after);
        assert_eq!(change.changed[0].0.value.as_deref(), Some("a"));
        assert_eq!(change.changed[0].1.value.as_deref(), Some("b"));
    }

    #[test]
    fn a_nameless_frame_is_not_told_and_focus_is_no_change() {
        let mut focused = part(1, "TextField", "Name", None);
        focused.focused = true;
        let before = look(vec![part(1, "TextField", "Name", None)]);
        let after = look(vec![focused, part(2, "Group", "", None)]);
        assert!(difference(&before, &after).is_empty());
    }

    #[test]
    fn what_was_awaited_has_to_be_new_and_in_the_window_that_came_up() {
        let at = |depth, p: Part| Part { depth, ..p };
        let base = [
            part(1, "Window", "Tools", None),
            at(1, part(2, "Text", "Ready", None)),
        ];
        let with = |more: Vec<Part>| look(base.iter().cloned().chain(more).collect());
        let asks = |id, text: &str| {
            [
                at(1, part(id, "Dialog", "", None)),
                at(2, part(id + 1, "Text", text, None)),
            ]
        };
        let before = with(vec![]);
        assert_eq!(awaited(&before, &before, "ready"), Awaited::NotYet);
        let sure = with(asks(3, "Remove every tool?").into());
        assert_eq!(awaited(&before, &sure, "remove every"), Awaited::Here);
        // The text is new, but a second window came up that nobody counted on.
        let both = [asks(3, "Remove every tool?"), asks(5, "The disk is full")].concat();
        let Awaited::Other(other) = awaited(&before, &with(both), "remove every") else {
            panic!("an unknown window was taken for known");
        };
        assert!(other.iter().any(|p| p.name == "The disk is full"));
        // Beside a window it does not make that window known either.
        let mut beside = vec![at(1, part(9, "Text", "Saved", None))];
        beside.extend(asks(5, "The disk is full"));
        assert!(matches!(
            awaited(&before, &with(beside), "saved"),
            Awaited::Other(_)
        ));
        let mut empty = vec![at(1, part(9, "Text", "Saved", None))];
        empty.push(at(1, part(5, "Dialog", "", None)));
        assert!(matches!(
            awaited(&before, &with(empty), "saved"),
            Awaited::Other(_)
        ));
    }
}
