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
        let window = |p: &Part| matches!(p.role.as_str(), "Window" | "Sheet" | "Dialog");
        self.new.iter().any(|p| window(p) || Some(p.id) == focus) || self.gone.len() > MOST_GONE
    }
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
}
