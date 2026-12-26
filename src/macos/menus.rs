//! The menu bar, pop-up menus and the menu of a right click.

use std::{
    collections::HashSet,
    thread::sleep,
    time::{Duration, Instant},
};

use super::{
    ax::{self, Element},
    hand::{BETWEEN_LOOKS, Hand, MENU_OPENS_WITHIN, PRESS_ANSWER_WITHIN, QUIET_FOR, sent},
    keys,
};
use crate::{Look, Part, Refusal};

/// How far out from a part its menu may hang: a row leaves it to its table.
const MOST_STEPS_OUT: usize = 8;
/// The longest the app may be in front for one command.
const LONGEST_BORROWED: Duration = Duration::from_millis(900);
const FRONT_COMES_WITHIN: Duration = Duration::from_millis(300);
/// A command starts after its menu has closed and needs the front until then.
const COMMAND_RUNS_WITHIN: Duration = Duration::from_millis(150);

impl Hand {
    /// A choice counts once the menu has closed and the button shows it: the
    /// system applies it only after the closing has been drawn.
    pub(super) fn choose(
        &mut self,
        before: &Look,
        part: &Part,
        element: &Element,
        option: &str,
    ) -> Result<(), Refusal> {
        let known: HashSet<u32> = before.parts.iter().map(|p| p.id).collect();
        let (look, items) = self.open_menu(part, element, &known)?;
        let picked = items.iter().find(|p| p.name == option);
        let Some(item) = picked.filter(|p| p.enabled) else {
            for menu in look
                .parts
                .iter()
                .filter(|p| p.role == "Menu" && !known.contains(&p.id))
            {
                let _ = ax::perform(&self.parts[&menu.id], "AXCancel", PRESS_ANSWER_WITHIN);
            }
            self.wait_until_gone(items[0].id);
            return Err(match picked {
                Some(_) => Refusal::SwitchedOff,
                None => Refusal::NoSuchOption {
                    options: items.into_iter().map(|p| p.name).collect(),
                },
            });
        };
        let element_of_item = self.parts[&item.id].clone();
        self.press_here(item, &element_of_item)?;
        // A menu of commands, unlike a choice, shows no value of its own.
        if part.value.is_none() {
            return Ok(());
        }
        let started = Instant::now();
        loop {
            let now = ax::value(element, "AXValue")
                .ok()
                .and_then(|v| ax::text(&v))
                .unwrap_or_default();
            if now == option {
                return Ok(());
            }
            if started.elapsed() > QUIET_FOR {
                return Err(Refusal::NotTaken { now });
            }
            sleep(BETWEEN_LOOKS);
        }
    }

    /// The system sometimes answers "done" to the first press and opens
    /// nothing. As no menu came, pressing once more repeats nothing.
    fn open_menu(
        &mut self,
        part: &Part,
        element: &Element,
        known: &HashSet<u32>,
    ) -> Result<(Look, Vec<Part>), Refusal> {
        for _ in 0..2 {
            self.press(part, element)?;
            let started = Instant::now();
            while started.elapsed() < MENU_OPENS_WITHIN {
                let look = self.look()?;
                // Chromium keeps entries without a name after the menu closed.
                let items: Vec<Part> = look
                    .parts
                    .iter()
                    .filter(|p| {
                        p.role == "MenuItem" && !p.name.is_empty() && !known.contains(&p.id)
                    })
                    .cloned()
                    .collect();
                if !items.is_empty() {
                    return Ok((look, items));
                }
                sleep(BETWEEN_LOOKS);
            }
        }
        Err(Refusal::NoSuchOption {
            options: Vec::new(),
        })
    }

    /// Opens what a right click opens. A menu of the system is shut again when
    /// no entry was named, for it holds the app up; one that a page draws stays
    /// open and its entries can be pressed.
    pub(super) fn menu_of(
        &mut self,
        before: &Look,
        element: &Element,
        path: &[String],
    ) -> Result<(), Refusal> {
        match self.menu_once(before, element, path) {
            Err(Refusal::SwitchedOff) => self.in_front_for_a_moment(|hand| {
                // Until the app has noticed, its entries stay switched off.
                hand.in_front()
                    .then(|| hand.menu_once(before, element, path))
                    .filter(|r| *r != Err(Refusal::SwitchedOff))
            }),
            result => result,
        }
    }

    fn menu_once(
        &mut self,
        before: &Look,
        element: &Element,
        path: &[String],
    ) -> Result<(), Refusal> {
        let known: HashSet<u32> = before.parts.iter().map(|p| p.id).collect();
        let mut here = element.clone();
        let mut menu_owner = None;
        for _ in 0..MOST_STEPS_OUT {
            let role = ax::role(&here);
            if role == "Row" && ax::settable(&here, "AXSelected") {
                let _ = ax::select(&here);
            }
            if ax::actions(&here).iter().any(|a| a == "AXShowMenu") {
                menu_owner = Some(here);
                break;
            }
            match ax::around(&here) {
                Some((outer, role)) if role != "Window" && role != "Application" => here = outer,
                _ => break,
            }
        }
        let owner = menu_owner.ok_or(Refusal::NoMenu)?;
        sent(ax::perform(&owner, "AXShowMenu", PRESS_ANSWER_WITHIN))?;
        let started = Instant::now();
        while started.elapsed() < MENU_OPENS_WITHIN {
            sleep(BETWEEN_LOOKS);
            let look = self.look()?;
            let new: Vec<Part> = look
                .parts
                .iter()
                .filter(|p| !known.contains(&p.id))
                .cloned()
                .collect();
            let native = new.iter().any(|p| p.role == "MenuItem");
            if native {
                return self.pick_from(&new, path);
            }
            let Some(first) = path.first() else {
                if new.iter().any(|p| p.pressable) {
                    return Ok(());
                }
                continue;
            };
            if let Some(entry) = new.iter().find(|p| p.pressable && p.name == *first) {
                let element = self.parts[&entry.id].clone();
                return self.press(entry, &element);
            }
        }
        Err(Refusal::NoMenu)
    }

    /// Tries a command that is switched off from behind once more in front.
    fn in_front_for_a_moment(
        &mut self,
        act: impl Fn(&mut Self) -> Option<Result<(), Refusal>>,
    ) -> Result<(), Refusal> {
        self.with_the_front(|hand| {
            let started = Instant::now();
            while hand.borrowing && started.elapsed() < LONGEST_BORROWED {
                if let Some(result) = act(hand) {
                    return result;
                }
                sleep(BETWEEN_LOOKS);
            }
            Err(Refusal::SwitchedOff)
        })
    }

    /// Runs `act` with the app in front if that is allowed and nobody is using
    /// the mouse or the keyboard, and gives the front back. Apps send many
    /// commands to the window in front, and from behind they reach nothing.
    pub(super) fn with_the_front<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        if self.borrowing || !self.may_borrow_the_front || !keys::hands_are_off() {
            return act(self);
        }
        self.borrowing = true;
        let _ = ax::set_true(&self.app, "AXFrontmost");
        let started = Instant::now();
        while !self.in_front() && started.elapsed() < FRONT_COMES_WITHIN {
            sleep(BETWEEN_LOOKS);
        }
        let result = act(self);
        sleep(COMMAND_RUNS_WITHIN);
        self.borrowing = false;
        self.give_the_front_back();
        result
    }

    /// `menu` holds the menu and all its entries, those of inner menus deeper.
    fn pick_from(&mut self, menu: &[Part], path: &[String]) -> Result<(), Refusal> {
        let mut from = 0;
        let mut depth = menu
            .iter()
            .filter(|p| p.role == "MenuItem")
            .map(|p| p.depth)
            .min()
            .unwrap_or_default();
        let mut refusal = None;
        for (step, name) in path.iter().enumerate() {
            let entries = entries(menu, from, depth);
            match entries.iter().find(|(_, p)| p.name == *name) {
                Some((_, p)) if !p.enabled => refusal = Some(Refusal::SwitchedOff),
                Some((at, p)) if step + 1 == path.len() => {
                    let element = self.parts[&p.id].clone();
                    return self.press(p, &element);
                }
                Some((at, _)) => {
                    // Under the entry lies its menu, and in that its entries.
                    from = at + 1;
                    depth += 2;
                    continue;
                }
                None => {
                    refusal = Some(Refusal::NoSuchOption {
                        options: names(entries.into_iter().map(|(_, p)| p)),
                    });
                }
            }
            break;
        }
        let first = menu.iter().find(|p| p.role == "MenuItem").map(|p| p.id);
        if let Some(outer) = menu.iter().find(|p| p.role == "Menu") {
            let _ = ax::perform(&self.parts[&outer.id], "AXCancel", PRESS_ANSWER_WITHIN);
        }
        if let Some(first) = first {
            self.wait_until_gone(first);
        }
        Err(refusal.unwrap_or_else(|| Refusal::NoSuchOption {
            options: names(
                menu.iter()
                    .filter(|p| p.role == "MenuItem" && p.depth == depth),
            ),
        }))
    }

    pub(super) fn menu(&mut self, path: &[String]) -> Result<(), Refusal> {
        let bar = ax::value(&self.app, "AXMenuBar").map_err(ax::refusal)?;
        let mut here = ax::element(&bar).ok_or(Refusal::NoSuchPart)?;
        for (step, name) in path.iter().enumerate() {
            let children = |e: &Element| {
                ax::value(e, "AXChildren")
                    .map(|c| ax::elements(&c))
                    .unwrap_or_default()
            };
            let title = |e: &Element| {
                ax::value(e, "AXTitle")
                    .ok()
                    .and_then(|t| ax::text(&t))
                    .unwrap_or_default()
            };
            let mut entries = children(&here);
            if step == 0 {
                // The system's own menu.
                entries.drain(..entries.len().min(1));
            } else {
                entries = entries.iter().flat_map(children).collect();
            }
            here = match entries.iter().find(|e| title(e) == *name) {
                Some(entry) => entry.clone(),
                None => {
                    let options = entries
                        .iter()
                        .map(title)
                        .filter(|t| !t.is_empty())
                        .collect();
                    return Err(Refusal::NoSuchOption { options });
                }
            };
        }
        if path.len() < 2 {
            return Err(Refusal::CannotPress);
        }
        if ax::value(&here, "AXEnabled")
            .ok()
            .and_then(|e| ax::flag(&e))
            == Some(false)
        {
            return self.in_front_for_a_moment(|_| {
                (ax::value(&here, "AXEnabled")
                    .ok()
                    .and_then(|e| ax::flag(&e))
                    == Some(true))
                .then(|| sent(ax::perform(&here, "AXPress", PRESS_ANSWER_WITHIN)))
            });
        }
        self.with_the_front(|_| sent(ax::perform(&here, "AXPress", PRESS_ANSWER_WITHIN)))
    }
}

/// The entries that can be picked now.
fn names<'a>(entries: impl Iterator<Item = &'a Part>) -> Vec<String> {
    entries
        .filter(|p| p.enabled && !p.name.is_empty())
        .map(|p| p.name.clone())
        .collect()
}

/// The entries at one depth, from a place on until that menu ends.
fn entries(menu: &[Part], from: usize, depth: u16) -> Vec<(usize, &Part)> {
    menu.iter()
        .enumerate()
        .skip(from)
        .take_while(|(_, p)| p.depth + 1 >= depth)
        .filter(|(_, p)| p.role == "MenuItem" && p.depth == depth && !p.name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entries_of_an_inner_menu_are_its_own() {
        let part = |depth, role: &str, name: &str| Part {
            depth,
            role: role.into(),
            name: name.into(),
            enabled: true,
            ..Part::default()
        };
        let menu = [
            part(1, "Menu", ""),
            part(2, "MenuItem", "Open"),
            part(2, "MenuItem", "Move"),
            part(3, "Menu", ""),
            part(4, "MenuItem", "Trash"),
            part(4, "MenuItem", ""),
            part(4, "MenuItem", "Work"),
            part(2, "MenuItem", "Share"),
            part(3, "Menu", ""),
            part(4, "MenuItem", "Mail"),
        ];
        let told = |from, depth| names(entries(&menu, from, depth).into_iter().map(|(_, p)| p));
        assert_eq!(told(0, 2), ["Open", "Move", "Share"]);
        assert_eq!(told(3, 4), ["Trash", "Work"]);
    }
}
