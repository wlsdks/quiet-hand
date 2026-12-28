//! What an app does when something in it is pressed, learned while working it. An AI that
//! is told so at its first look can think out a whole task at once, instead of pressing,
//! looking and thinking anew. It is a hint and never a proof: an act that counts on it says
//! so in `then`, and all stops if the app does something else.

use std::collections::{BTreeMap, HashSet};

use quiet_hand::{Change, Look, Part};
use serde::{Deserialize, Serialize};

/// What comes up is a dialog or a menu. More than this is another page, and no page is kept.
const MOST_BROUGHT: usize = 16;
const MOST_KNOWN: usize = 300;
const MOST_TOLD: usize = 25;
/// A longer name is rather a text of the person than the name of a control.
const LONGEST_NAME: usize = 40;

/// By what was done, such as `press Button "Rename…"`, the controls it brought.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Map(BTreeMap<String, Vec<String>>);

impl Map {
    /// Takes in what an act brought. `typed` holds texts that were written for the person:
    /// a control that bears one is theirs and not the app's. True if the map is another now.
    pub fn learn(&mut self, did: &str, change: &Change, typed: &[String]) -> bool {
        if holds_any(did, typed) {
            return false;
        }
        let brought = change.new.iter().filter(|p| is_a_control(p));
        let brought: Vec<&Part> = brought.collect();
        if brought.len() > MOST_BROUGHT {
            return self.forget(did);
        }
        let named = brought.iter().map(|p| called(&p.role, &p.name));
        self.put(did, named.filter(|n| !holds_any(n, typed)).collect())
    }

    /// What was counted on did not come. True if the map is another now.
    pub fn forget(&mut self, did: &str) -> bool {
        self.0.remove(did).is_some()
    }

    pub fn learn_menu(&mut self, of: &str, entries: &[String], typed: &[String]) -> bool {
        let short = |e: &&String| e.chars().count() <= LONGEST_NAME && !holds_any(e, typed);
        let entries = entries.iter().filter(short).take(MOST_BROUGHT);
        self.put(
            &format!("menu_of {of}"),
            entries.map(|e| format!("{e:?}")).collect(),
        )
    }

    fn put(&mut self, did: &str, brought: Vec<String>) -> bool {
        let full = self.0.len() >= MOST_KNOWN && !self.0.contains_key(did);
        if brought.is_empty() || full || self.0.get(did) == Some(&brought) {
            return false;
        }
        self.0.insert(did.into(), brought);
        true
    }

    /// What can be reached from what is shown now, also through what that brings.
    pub fn told(&self, look: &Look) -> Option<String> {
        let mut there: HashSet<String> = look.parts.iter().map(of).collect();
        let mut told = Vec::new();
        let mut left: Vec<_> = self.0.iter().collect();
        loop {
            let before = left.len();
            left.retain(|(did, brought)| {
                let part = did.split_once(' ').map_or("", |(_, part)| part);
                if !did.starts_with("menu [") && !there.contains(part) {
                    return true;
                }
                there.extend(brought.iter().cloned());
                told.push(format!("{did} brings {}", brought.join(", ")));
                false
            });
            if left.len() == before {
                break;
            }
        }
        told.truncate(MOST_TOLD);
        (!told.is_empty()).then(|| told.join("\n"))
    }
}

/// How a part is known in the map. Of a list each row is the person's, and what one does,
/// the others do.
pub fn of(part: &Part) -> String {
    match part.role.as_str() {
        role @ ("Row" | "Cell" | "StaticText" | "Link" | "Group" | "Image") => format!("a {role}"),
        role => called(role, &part.name),
    }
}

fn called(role: &str, name: &str) -> String {
    format!("{role} {name:?}")
}

fn is_a_control(part: &Part) -> bool {
    let control = matches!(
        part.role.as_str(),
        "Button"
            | "TextField"
            | "TextArea"
            | "CheckBox"
            | "RadioButton"
            | "PopUpButton"
            | "ComboBox"
            | "MenuItem"
            | "Tab"
            | "Slider"
            | "Incrementor"
            | "Switch"
    );
    control && !part.name.trim().is_empty() && part.name.chars().count() <= LONGEST_NAME
}

fn holds_any(text: &str, typed: &[String]) -> bool {
    let holds = |t: &String| t.trim().chars().count() > 1 && text.contains(t.trim());
    typed.iter().any(holds)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(role: &str, name: &str) -> Part {
        Part {
            role: role.into(),
            name: name.into(),
            ..Part::default()
        }
    }

    fn brings(parts: Vec<Part>) -> Change {
        Change {
            new: parts,
            ..Change::default()
        }
    }

    fn look(parts: Vec<Part>) -> Look {
        Look {
            parts,
            ..Look::default()
        }
    }

    #[test]
    fn a_dialog_and_what_lies_behind_it_are_told_where_they_can_be_reached() {
        let mut map = Map::default();
        let first = brings(vec![
            part("Button", "Advanced…"),
            part("StaticText", "Dear Ann"),
        ]);
        assert!(map.learn("press Button \"Share\"", &first, &[]));
        assert!(!map.learn("press Button \"Share\"", &first, &[]));
        let second = brings(vec![part("CheckBox", "Read only")]);
        assert!(map.learn("press Button \"Advanced…\"", &second, &[]));
        let told = map.told(&look(vec![part("Button", "Share")])).unwrap();
        assert!(
            told.contains("press Button \"Share\" brings Button \"Advanced…\""),
            "{told}"
        );
        assert!(told.contains("CheckBox \"Read only\""), "{told}");
        // Texts of a dialog can be the person's.
        assert!(!told.contains("Ann"), "{told}");
        assert_eq!(map.told(&look(vec![part("Button", "Other")])), None);
    }

    #[test]
    fn what_a_person_wrote_and_their_rows_are_not_kept() {
        let mut map = Map::default();
        let typed = ["Wrench".to_owned()];
        let change = brings(vec![
            part("Button", "Remove Wrench"),
            part("Button", "Cancel"),
        ]);
        map.learn("press Button \"Edit\"", &change, &typed);
        assert!(!map.learn("press Button \"Remove Wrench\"", &change, &typed));
        map.learn_menu(
            &of(&part("Row", "Letter to Ann")),
            &["Rename…".into()],
            &typed,
        );
        let kept = serde_json::to_string(&map).unwrap();
        assert!(!kept.contains("Wrench") && !kept.contains("Ann"), "{kept}");
        let told = map.told(&look(vec![part("Row", "Letter to Bob")])).unwrap();
        assert_eq!(told, "menu_of a Row brings \"Rename…\"");
    }

    #[test]
    fn what_no_longer_comes_is_forgotten_and_a_page_is_not_kept() {
        let mut map = Map::default();
        let did = "press Button \"Next\"";
        assert!(map.learn(did, &brings(vec![part("Button", "OK")]), &[]));
        assert!(map.forget(did));
        let page = (0..30).map(|n| part("Button", &format!("B{n}"))).collect();
        assert!(!map.learn(did, &brings(page), &[]));
        assert_eq!(map, Map::default());
    }
}
