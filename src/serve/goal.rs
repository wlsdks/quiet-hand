//! Whether the app shows what a task was to bring. The AI says beforehand what that is, and
//! this compares, so that "done" does not rest on what the AI makes of an answer.

use quiet_hand::{Look, part_reads};
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    #[serde(default)]
    shows: Vec<String>,
    #[serde(default)]
    gone: Vec<String>,
}

fn there(look: &Look, text: &str) -> bool {
    look.parts.iter().any(|p| part_reads(p, text))
}

impl Goal {
    /// None if nothing was named. An empty text would be found everywhere.
    pub fn named(self) -> Result<Option<Self>, String> {
        if self
            .shows
            .iter()
            .chain(&self.gone)
            .any(|t| t.trim().is_empty())
        {
            return Err("a goal needs texts that the app shows".into());
        }
        Ok((!self.shows.is_empty() || !self.gone.is_empty()).then_some(self))
    }

    pub fn is_met(&self, now: &Look) -> bool {
        self.shows.iter().all(|t| there(now, t)) && !self.gone.iter().any(|t| there(now, t))
    }

    /// In words, for the AI. `before` is from before the first act.
    pub fn told(&self, before: &Look, now: &Look) -> String {
        let unseen = now.covered || now.cut_short;
        let missing: Vec<_> = self.shows.iter().filter(|t| !there(now, t)).collect();
        let left: Vec<_> = self.gone.iter().filter(|t| there(now, t)).collect();
        // What cannot be seen is no proof that it is not there.
        if !left.is_empty() || !missing.is_empty() && !unseen {
            let mut told = "GOAL NOT REACHED:".to_owned();
            if !missing.is_empty() {
                told += &format!(" the app does not show {missing:?}");
            }
            if !left.is_empty() {
                told += &format!(" it still shows {left:?}");
            }
            return told;
        }
        if unseen && (!missing.is_empty() || !self.gone.is_empty()) {
            return "goal UNKNOWN: not all of the app can be seen".into();
        }
        let shown = self.shows.iter().filter(|t| there(before, t));
        let absent = self.gone.iter().filter(|t| !there(before, t));
        let old: Vec<_> = shown.chain(absent).collect();
        match old.is_empty() {
            true => "goal reached: the app shows it as you said".into(),
            false => format!(
                "goal reached, but {old:?} was so before these acts too, and proves nothing about them"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quiet_hand::Part;

    fn look(names: &[&str]) -> Look {
        let part = |name: &&str| Part {
            name: (*name).into(),
            ..Part::default()
        };
        Look {
            parts: names.iter().map(part).collect(),
            ..Look::default()
        }
    }

    fn goal(shows: &[&str], gone: &[&str]) -> Goal {
        let own = |texts: &[&str]| texts.iter().map(|t| (*t).into()).collect();
        Goal {
            shows: own(shows),
            gone: own(gone),
        }
    }

    #[test]
    fn a_goal_is_reached_only_if_all_of_it_shows() {
        let before = look(&["Saw", "Drill"]);
        let goal = goal(&["Hammer"], &["Saw"]);
        assert!(!goal.is_met(&look(&["Hammer", "Saw"])));
        let told = goal.told(&before, &look(&["Saw"]));
        assert!(told.contains("NOT REACHED"), "{told}");
        assert!(
            told.contains("[\"Hammer\"]") && told.contains("[\"Saw\"]"),
            "{told}"
        );
        let after = look(&["Hammer", "Drill"]);
        assert!(goal.is_met(&after));
        assert!(goal.told(&before, &after).ends_with("as you said"));
    }

    #[test]
    fn what_was_so_before_proves_nothing() {
        let before = look(&["Drill"]);
        for goal in [goal(&["Drill"], &[]), goal(&[], &["Swa"])] {
            let told = goal.told(&before, &before);
            assert!(told.contains("proves nothing"), "{told}");
        }
    }

    #[test]
    fn what_cannot_be_seen_is_not_gone() {
        let before = look(&["Saw"]);
        let mut now = look(&[]);
        now.covered = true;
        for goal in [goal(&[], &["Saw"]), goal(&["Hammer"], &[])] {
            assert!(goal.told(&before, &now).contains("UNKNOWN"));
        }
    }

    #[test]
    fn a_goal_without_a_text_is_none() {
        assert!(Goal::default().named().unwrap().is_none());
        assert!(goal(&[" "], &[]).named().is_err());
    }
}
