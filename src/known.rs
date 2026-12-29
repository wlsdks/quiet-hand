//! What a number meant that a look gave.
//!
//! Some apps make their parts anew each time they are asked, and a page does so when it
//! draws itself again. The part stands there as before, but its number is gone.

use std::collections::VecDeque;

use crate::{Look, Part, Refusal, Target, text::line};

/// How many looks that show something different are kept.
const MOST_LOOKS: usize = 32;
/// How many times the numbers of looks that show the same are kept.
const MOST_ALIKE: usize = 256;

struct Seen {
    parts: Vec<Part>,
    /// The numbers of these parts, once for each look that showed just this.
    numbers: VecDeque<Vec<u32>>,
}

/// The looks of late.
#[derive(Default)]
pub(crate) struct Known(VecDeque<Seen>);

impl Known {
    pub fn remember(&mut self, look: &Look) {
        // Where parts are missing, no place can be counted on.
        if look.cut_short {
            return;
        }
        let ids: Vec<u32> = look.parts.iter().map(|p| p.id).collect();
        if let Some(last) = self.0.back_mut()
            && alike(&last.parts, &look.parts)
        {
            if last.numbers.back() != Some(&ids) {
                if last.numbers.len() == MOST_ALIKE {
                    last.numbers.pop_front();
                }
                last.numbers.push_back(ids);
            }
            return;
        }
        if self.0.len() == MOST_LOOKS {
            self.0.pop_front();
        }
        self.0.push_back(Seen {
            parts: look.parts.clone(),
            numbers: [ids].into(),
        });
    }

    /// The same target for the look of now. A number that is gone becomes that of the part
    /// in its place, if there is no doubt; if there is, the refusal tells what it was.
    pub fn of_now(&self, look: &Look, target: &Target) -> Result<Target, Refusal> {
        let id = match target {
            Target::Id(id) => *id,
            // A number that was put in quotes, unless something is called so.
            Target::Named { name, role: None } => match name.parse() {
                Ok(id) if !look.parts.iter().any(|p| reads(p, name)) => id,
                _ => return Ok(target.clone()),
            },
            Target::Named { .. } => return Ok(target.clone()),
        };
        if look.parts.iter().any(|p| p.id == id) {
            return Ok(target.clone());
        }
        let place = |s: &Seen| {
            let at = |ids: &Vec<u32>| Some((ids.clone(), ids.iter().position(|n| *n == id)?));
            s.numbers.iter().rev().find_map(at)
        };
        let seen = self.0.iter().rev();
        let Some((parts, ids, at)) =
            { seen }.find_map(|s| place(s).map(|(ids, at)| (&s.parts, ids, at)))
        else {
            return Ok(target.clone());
        };
        if let Some(same) = in_its_place(parts, &ids, at, look) {
            return Ok(Target::Id(same));
        }
        let was = Part {
            id,
            ..parts[at].clone()
        };
        let now = look.parts.iter().filter(|p| says(p) && alike_one(p, &was));
        Err(Refusal::Gone {
            now: now.map(|p| p.id).collect(),
            was: line(&was),
        })
    }
}

/// The part that stands now where one stood. What held it must still be there, the same
/// one and not one like it, and hold the same in the same order: then nothing a person can
/// see tells the two apart.
fn in_its_place(parts: &[Part], ids: &[u32], at: usize, look: &Look) -> Option<u32> {
    if look.cut_short {
        return None;
    }
    let own = at..end(parts, at);
    let mut depth = parts[at].depth;
    for holder in (0..at).rev() {
        if parts[holder].depth >= depth {
            continue;
        }
        depth = parts[holder].depth;
        let Some(now) = look.parts.iter().position(|p| p.id == ids[holder]) else {
            continue;
        };
        let held = holder..end(parts, holder);
        // The box around "Delete" may stay while the row or the question it belongs to
        // becomes another one. So there has to be something beside it that tells.
        let tells = |n: usize| !own.contains(&n) && says(&parts[n]) && parts[n].role != "Button";
        if !held.clone().any(tells) {
            continue;
        }
        let there = &look.parts[now..end(&look.parts, now)];
        // What lies further out holds this too, so it would differ as well.
        return alike(&parts[held], there).then(|| there[at - holder].id);
    }
    None
}

/// Where what lies in a part ends.
fn end(parts: &[Part], at: usize) -> usize {
    let inner = parts[at + 1..].iter();
    at + 1 + inner.take_while(|p| p.depth > parts[at].depth).count()
}

fn alike(some: &[Part], others: &[Part]) -> bool {
    let depth = |of: &[Part], p: &Part| p.depth - of.first().map_or(0, |f| f.depth.min(p.depth));
    some.len() == others.len()
        && (some.iter().zip(others))
            .all(|(a, b)| depth(some, a) == depth(others, b) && alike_one(a, b))
}

fn alike_one(a: &Part, b: &Part) -> bool {
    a.role == b.role && a.name == b.name && a.value == b.value && a.beside == b.beside
}

fn says(part: &Part) -> bool {
    !part.name.is_empty() || part.value.as_deref().is_some_and(|v| !v.trim().is_empty())
}

fn reads(part: &Part, text: &str) -> bool {
    part.name == *text || part.value.as_deref() == Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each as number, depth, role and name.
    fn look(parts: &[(u32, u16, &str, &str)]) -> Look {
        let part = |&(id, depth, role, name): &(u32, u16, &str, &str)| Part {
            id,
            depth,
            role: role.into(),
            name: name.into(),
            enabled: true,
            ..Part::default()
        };
        Look {
            parts: parts.iter().map(part).collect(),
            ..Look::default()
        }
    }

    fn known(looks: &[&Look]) -> Known {
        let mut known = Known::default();
        looks.iter().for_each(|look| known.remember(look));
        known
    }

    fn list(first: u32, names: &[&'static str]) -> Look {
        let mut parts = vec![(1, 0, "Window", "Shop"), (2, 1, "Outline", "")];
        for (n, name) in names.iter().enumerate() {
            let id = first + 10 * n as u32;
            parts.extend([
                (id, 2, "Row", ""),
                (id + 1, 3, "StaticText", *name),
                (id + 2, 3, "Button", "Delete"),
            ]);
        }
        look(&parts)
    }

    fn now(known: &Known, look: &Look, id: u32) -> Option<u32> {
        match known.of_now(look, &Target::Id(id)) {
            Ok(Target::Id(id)) => Some(id),
            Ok(other) => panic!("{other:?}"),
            Err(Refusal::Gone { .. }) => None,
            Err(other) => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_list_made_anew_keeps_what_its_numbers_meant() {
        let names = ["Milk", "Eggs", "Milk"];
        let (first, then, after) = (list(10, &names), list(110, &names), list(210, &names));
        // Also the numbers of a look before the last one, and of parts that read alike.
        let known = known(&[&first, &then]);
        for id in [11, 12, 22, 31, 32] {
            assert_eq!(now(&known, &after, id), Some(id + 200));
            assert_eq!(now(&known, &after, id + 100), Some(id + 200));
        }
        assert_eq!(now(&known, &then, 111), Some(111));
        let quoted = Target::Named {
            name: "22".into(),
            role: None,
        };
        assert_eq!(known.of_now(&after, &quoted), Ok(Target::Id(222)));
        // One that was never told is no part, as before.
        assert_eq!(known.of_now(&after, &Target::Id(9)), Ok(Target::Id(9)));
    }

    #[test]
    fn the_button_of_a_row_never_becomes_that_of_another() {
        let known = known(&[&list(10, &["Milk", "Eggs"])]);
        for names in [
            &["Eggs"][..],
            &["Eggs", "Milk"],
            &["Milk", "Eggs", "Salt"],
            &["Milk", "Oats"],
        ] {
            let after = list(110, names);
            for id in [12, 22] {
                assert_eq!(now(&known, &after, id), None, "{names:?}");
            }
        }
        let refused = known.of_now(&list(110, &["Eggs"]), &Target::Id(21));
        let told = refused.unwrap_err().to_string();
        assert!(told.contains("21 StaticText \"Eggs\""), "{told}");
        assert!(told.contains("[111]"), "{told}");
    }

    #[test]
    fn a_box_that_stays_around_a_button_says_nothing_about_it() {
        let asks = |what, button| {
            look(&[
                (1, 0, "Window", "Shop"),
                (2, 1, "StaticText", what),
                (3, 1, "Group", ""),
                (button, 2, "Button", "Delete"),
            ])
        };
        let known = known(&[&asks("Delete Milk?", 4)]);
        assert_eq!(now(&known, &asks("Delete Milk?", 5), 4), Some(5));
        assert_eq!(now(&known, &asks("Delete Eggs?", 5), 4), None);
    }

    #[test]
    fn another_window_that_reads_the_same_is_another() {
        let asks = |window, button| {
            look(&[
                (1, 0, "Window", "Shop"),
                (window, 0, "Window", "Sure?"),
                (button, 1, "Button", "Yes"),
            ])
        };
        let known = known(&[&asks(2, 3)]);
        assert_eq!(now(&known, &asks(4, 5), 3), None);
    }

    #[test]
    fn nothing_is_counted_on_where_parts_are_missing() {
        let names = ["Milk", "Eggs"];
        let mut cut = list(10, &names);
        cut.cut_short = true;
        assert_eq!(
            known(&[&cut]).of_now(&list(110, &names), &Target::Id(11)),
            Ok(Target::Id(11))
        );
        cut = list(110, &names);
        cut.cut_short = true;
        assert_eq!(now(&known(&[&list(10, &names)]), &cut, 11), None);
    }
}
