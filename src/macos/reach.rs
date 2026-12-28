//! Bringing a part into sight, and a slider on its number. An app that is behind takes no
//! turn of the wheel, but it takes the wish to show a part.

use std::{thread::sleep, time::Instant};

use objc2_core_foundation::CFString;

use super::{
    ax::{self, Element},
    hand::{ANSWER_WITHIN, BETWEEN_LOOKS, Hand, QUIET_FOR},
    words,
};
use crate::{Part, Refusal, model::same_number};

const MOST_STEPS_OUT: usize = 64;
/// A slider with more steps than this between here and there is not walked.
const MOST_STEPS: usize = 200;

impl Hand {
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
