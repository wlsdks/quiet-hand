//! Bringing a part into sight, and a slider on its number. An app that is behind takes no
//! turn of the wheel, but it takes the wish to show a part.

use std::{thread::sleep, time::Instant};

use objc2_core_foundation::{CFDate, CFString};

use super::{
    awake,
    ax::{self, Element},
    dates,
    hand::{ANSWER_WITHIN, BETWEEN_LOOKS, Hand, QUIET_FOR},
    peek, words,
};
use crate::{Part, Refusal, model::same_number};

const MOST_STEPS_OUT: usize = 64;
/// A slider with more steps than this between here and there is not walked.
const MOST_STEPS: usize = 200;

impl Hand {
    /// Between two points of the screen in one window of the app.
    pub(super) fn drag(&mut self, from: (f64, f64), to: (f64, f64)) -> Result<(), Refusal> {
        let windows = peek::windows().into_iter();
        let window = windows
            .filter(|w| w.owner == self.pid)
            .find(|w| w.frame.holds(from));
        let window = window.filter(|w| w.frame.holds(to));
        let window = window.ok_or(Refusal::CannotPress)?;
        let inner = |(x, y): (f64, f64)| (x - window.frame.x, y - window.frame.y);
        self.last_word()?;
        let number = window.number as isize;
        match self.awake(|hand| awake::drag(hand.pid, number, inner(from), inner(to))) {
            true => Ok(()),
            false => Err(Refusal::WouldLand),
        }
    }

    /// What is asked for may be a text in a row.
    pub(super) fn select(&mut self, parts: &[Element]) -> Result<(Element, Vec<Element>), Refusal> {
        let mut rows = Vec::new();
        let mut lists = Vec::new();
        for part in parts {
            let is_a_row = |e: &Element| ax::role(e) == "Row";
            let mut here = Some(part.clone());
            for _ in 0..MOST_STEPS_OUT {
                match here {
                    Some(one) if !is_a_row(&one) => here = ax::around(&one).map(|(o, _)| o),
                    _ => break,
                }
            }
            let row = here.ok_or(Refusal::CannotSelect)?;
            let (list, _) = ax::around(&row).ok_or(Refusal::CannotSelect)?;
            if !rows.contains(&row) {
                rows.push(row);
            }
            if !lists.contains(&list) {
                lists.push(list);
            }
        }
        let (Some(list), true) = (lists.pop(), lists.is_empty()) else {
            return Err(Refusal::CannotSelect);
        };
        if !ax::settable(&list, "AXSelectedRows") {
            return Err(Refusal::CannotSelect);
        }
        self.last_word()?;
        self.sent(ax::select_all(&list, &rows))?;
        Ok((list, rows))
    }

    pub(super) fn set_date(&mut self, element: &Element, to: &str) -> Result<(), Refusal> {
        let now = ax::value(element, "AXValue").ok();
        let now = now.and_then(|v| Some(v.downcast_ref::<CFDate>()?.absolute_time()));
        let now = now.ok_or(Refusal::CannotWrite)?;
        let goal = dates::meant(to, now).ok_or_else(|| {
            Refusal::only(vec![
                "a date such as 2026-12-28, 17:30 or 2026-12-28 17:30".into(),
            ])
        })?;
        self.last_word()?;
        self.sent(ax::set_date(element, goal))
    }

    fn type_number(&mut self, element: &Element, to: &str) -> Result<(), Refusal> {
        self.last_word()?;
        // The year, the month and the like, each a box of its own in a field of a page.
        // Nothing can be marked in them, and what is typed takes the place of what was there.
        let holder = |of: &Element| ax::around(of);
        let holders = std::iter::successors(holder(element), |(outer, _)| holder(outer));
        let of_a_date = holders.take(3).any(|(_, role)| role.starts_with("Date"));
        if !of_a_date {
            return words::write_by_keys(self.pid, element, to);
        }
        words::type_over(self.pid, element, to)
    }

    pub(super) fn scroll_to(&mut self, part: &Element) -> Result<(), Refusal> {
        if ax::actions(part).iter().any(|a| a == "AXScrollToVisible") {
            self.last_word()?;
            return self.sent(ax::perform(part, "AXScrollToVisible", ANSWER_WITHIN));
        }
        // An older native list does not offer it; its scroll bar takes a place.
        let (bar, to) = place_of_the_bar(part).ok_or(Refusal::CannotScroll)?;
        self.last_word()?;
        self.sent(ax::set_number(&bar, to))
    }

    /// Some take a number at once, some say so and drop it. Those go step by step, as the
    /// arrows do, for as long as each step comes nearer.
    pub(super) fn set_number(
        &mut self,
        part: &Part,
        element: &Element,
        to: &str,
    ) -> Result<(), Refusal> {
        let slider = part.role == "Slider";
        let low = ax::number(element, "AXMinValue").unwrap_or_default();
        let high = ax::number(element, "AXMaxValue").unwrap_or_default();
        // A field with arrows tells limits that are none.
        let limits = slider && low < high;
        let goal = to.trim().parse::<f64>().ok();
        let goal = goal.filter(|g| g.is_finite() && (!limits || (low..=high).contains(g)));
        let Some(goal) = goal else {
            return Err(Refusal::only(vec![match limits {
                true => format!("a number from {low} to {high}"),
                false => "a number".into(),
            }]));
        };
        let now = || {
            let now = ax::value(element, "AXValue").ok();
            now.and_then(|v| ax::text(&v)).unwrap_or_default()
        };
        if same_number(&now(), to) {
            return Ok(());
        }
        self.last_word()?;
        // A field of a page is emptied by a number and takes the text of one.
        let _ = if slider {
            ax::set_number(element, goal)
        } else {
            words::give_focus(element);
            ax::set(element, "AXValue", &CFString::from_str(to.trim()))
        };
        if wait_until(|| same_number(&now(), to)) {
            return Ok(());
        }
        // By hand it is typed. A step of Qt is a tenth of all it could hold, which made
        // 214748395 of 30, so steps come last.
        if !slider {
            let _ = self.awake(|hand| hand.type_number(element, to.trim()));
            if wait_until(|| same_number(&now(), to)) {
                return Ok(());
            }
        }
        for _ in 0..MOST_STEPS {
            let before = now();
            let Ok(at) = before.trim().parse::<f64>() else {
                break;
            };
            let step = if goal > at {
                "AXIncrement"
            } else {
                "AXDecrement"
            };
            // Steps have gone out already, so a stop is not told as nothing done.
            if self.send(element, step).is_err() || !wait_until(|| now() != before) {
                break;
            }
            if same_number(&now(), to) {
                return Ok(());
            }
            let left = now().trim().parse::<f64>().map(|n| (goal - n).abs());
            if left.is_ok_and(|left| left >= (goal - at).abs()) {
                // What nobody has asked for does not stay.
                let back = match step {
                    "AXIncrement" => "AXDecrement",
                    _ => "AXIncrement",
                };
                if self.send(element, back).is_ok() {
                    wait_until(|| now() == before);
                }
                break;
            }
        }
        Err(Refusal::NotTaken { now: now() })
    }
}

fn wait_until(so: impl Fn() -> bool) -> bool {
    let started = Instant::now();
    while !so() {
        if started.elapsed() > QUIET_FOR {
            return false;
        }
        sleep(BETWEEN_LOOKS);
    }
    true
}

/// The scroll bar of the list the part lies in, and where it has to stand.
fn place_of_the_bar(part: &Element) -> Option<(Element, f64)> {
    let mut here = ax::around(part);
    for _ in 0..MOST_STEPS_OUT {
        let (outer, role) = here?;
        if role == "ScrollArea" {
            let bar = ax::element(&*ax::value(&outer, "AXVerticalScrollBar").ok()?)?;
            let held = ax::elements(&*ax::value(&outer, "AXContents").ok()?);
            let (_, top, _, height) = ax::frame(held.first()?)?;
            let (_, _, _, seen) = ax::frame(&outer)?;
            let (_, y, _, h) = ax::frame(part)?;
            let to = bar_for(y - top, h, seen, height)?;
            return ax::settable(&bar, "AXValue").then_some((bar, to));
        }
        here = ax::around(&outer);
    }
    None
}

/// From 0 to 1, so that the part stands in the middle where it can.
fn bar_for(at: f64, high: f64, seen: f64, all: f64) -> Option<f64> {
    let hidden = all - seen;
    (hidden > 0.0).then(|| ((at + high / 2.0 - seen / 2.0) / hidden).clamp(0.0, 1.0))
}

/// Whether its middle lies in all that holds it.
pub(super) fn in_sight(part: &Element) -> bool {
    let Some((x, y, w, h)) = ax::frame(part) else {
        return false;
    };
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    let mut here = ax::around(part);
    for _ in 0..MOST_STEPS_OUT {
        let Some((outer, role)) = here else {
            return false;
        };
        let holds = ax::frame(&outer).is_none_or(|(l, t, w, h)| {
            w <= 0.0 || h <= 0.0 || x >= l && x <= l + w && y >= t && y <= t + h
        });
        if !holds {
            return false;
        }
        if role == "Window" {
            return true;
        }
        here = ax::around(&outer);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::bar_for;

    #[test]
    fn the_bar_brings_a_row_to_the_middle_and_stays_in_its_ends() {
        assert_eq!(bar_for(0.0, 20.0, 100.0, 1100.0), Some(0.0));
        assert_eq!(bar_for(540.0, 20.0, 100.0, 1100.0), Some(0.5));
        assert_eq!(bar_for(1080.0, 20.0, 100.0, 1100.0), Some(1.0));
        assert_eq!(bar_for(10.0, 20.0, 100.0, 90.0), None);
    }
}
