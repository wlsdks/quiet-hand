//! The menu bar, pop-up menus and the menu of a right click.

use std::{
    collections::HashSet,
    thread::sleep,
    time::{Duration, Instant},
};

use super::{
    awake::Awake,
    ax::{self, Element},
    hand::{ANSWER_WITHIN, BETWEEN_LOOKS, Hand, MENU_OPENS_WITHIN, PRESS_ANSWER_WITHIN, QUIET_FOR},
    keys,
};
use crate::{Key, Look, Part, Refusal};

/// How far out from a part its menu may hang: a row leaves it to its table.
const MOST_STEPS_OUT: usize = 8;
/// The longest the app may be in front for one command.
const LONGEST_BORROWED: Duration = Duration::from_millis(900);
/// Of an inner menu, such as the documents opened of late.
const MOST_INNER_TOLD: usize = 25;
const FRONT_COMES_WITHIN: Duration = Duration::from_millis(300);
/// Time for an app to say anew what is on. Its menu is open meanwhile.
const SAYS_ANEW_WITHIN: Duration = Duration::from_millis(200);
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
        // Another app coming to the front can shut the menu before the choice
        // counts. Choosing the same once more repeats nothing.
        match self.choose_once(before, part, element, option) {
            Err(Refusal::NotTaken { .. }) => self.choose_once(before, part, element, option),
            result => result,
        }
    }

    fn choose_once(
        &mut self,
        before: &Look,
        part: &Part,
        element: &Element,
        option: &str,
    ) -> Result<(), Refusal> {
        let known: HashSet<u32> = before.parts.iter().map(|p| p.id).collect();
        let (look, items) = self.open_menu(part, element, &known)?;
        let picked = items.iter().find(|p| p.name == option);
        let is_new = |p: &&Part| p.role == "Menu" && !known.contains(&p.id);
        let menus = look.parts.iter().filter(is_new);
        let menus: Vec<Element> = menus.map(|p| self.parts[&p.id].clone()).collect();
        let close = || {
            for menu in &menus {
                let _ = ax::perform(menu, "AXCancel", PRESS_ANSWER_WITHIN);
            }
        };
        let Some(item) = picked.filter(|p| p.enabled) else {
            close();
            self.wait_until_gone(items[0].id);
            return Err(match picked {
                Some(_) => Refusal::SwitchedOff,
                None => Refusal::only(items.into_iter().map(|p| p.name).collect()),
            });
        };
        let element_of_item = self.parts[&item.id].clone();
        self.press_here(item, &element_of_item)
            .inspect_err(|_| close())?;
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
        // The window is not the key one afterwards.
        self.menu_was_open = true;
        for _ in 0..2 {
            self.press(part, element)?;
            let started = Instant::now();
            while started.elapsed() < MENU_OPENS_WITHIN {
                let look = self.see()?;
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
        Err(Refusal::only(Vec::new()))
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
        let held_back = |r: &Result<(), Refusal>| match r {
            Err(Refusal::SwitchedOff) => true,
            Err(Refusal::NoSuchOption { switched_off, .. }) => !switched_off.is_empty(),
            _ => false,
        };
        self.stays_here(path)?;
        // A command of a menu can be on and still do nothing while the app is not
        // the active one. Only to read the entries it need not be woken.
        let result = if path.is_empty() {
            self.menu_once(before, element, path)
        } else {
            self.awake(|hand| hand.menu_once(before, element, path))
        };
        if !held_back(&result) {
            return result;
        }
        // Until the app has noticed that it is in front, its entries stay off.
        self.with_the_front(|hand| {
            let started = Instant::now();
            loop {
                let again = hand.menu_once(before, element, path);
                if !held_back(&again) {
                    return again;
                }
                if !hand.borrowing {
                    return again.map_err(off_behind);
                }
                if started.elapsed() > LONGEST_BORROWED {
                    return again;
                }
            }
        })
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
        self.send(&owner, "AXShowMenu")?;
        let started = Instant::now();
        let mut drawn = Vec::new();
        while started.elapsed() < MENU_OPENS_WITHIN {
            sleep(BETWEEN_LOOKS);
            let look = self.see()?;
            let (in_page, of_the_system) = new_parts(&look, &known);
            if of_the_system.iter().any(|p| p.role == "MenuItem") {
                return self.pick_from(&of_the_system, path);
            }
            drawn = in_page;
            let Some((first, inner)) = path.split_first() else {
                if drawn.iter().any(|p| p.pressable) {
                    return Ok(());
                }
                continue;
            };
            if let Some(entry) = called(&drawn, first) {
                self.press_drawn(entry)?;
                return inner.iter().try_for_each(|n| self.pick_drawn(n, &known));
            }
        }
        self.leave_drawn(&drawn)
    }

    /// An entry of a menu that the page itself draws, below the one before.
    fn pick_drawn(&mut self, name: &str, known: &HashSet<u32>) -> Result<(), Refusal> {
        let started = Instant::now();
        let mut drawn = Vec::new();
        while started.elapsed() < MENU_OPENS_WITHIN {
            sleep(BETWEEN_LOOKS);
            drawn = new_parts(&self.see()?, known).0;
            if let Some(entry) = called(&drawn, name) {
                return self.press_drawn(entry);
            }
        }
        self.leave_drawn(&drawn)
    }

    fn press_drawn(&mut self, entry: &Part) -> Result<(), Refusal> {
        if !entry.enabled {
            let _ = keys::press(self.pid, Key::Escape);
            return Err(Refusal::SwitchedOff);
        }
        let element = self.parts[&entry.id].clone();
        self.press(entry, &element)
    }

    /// Tells the entries that are there and shuts the menu.
    fn leave_drawn(&self, drawn: &[Part]) -> Result<(), Refusal> {
        if !drawn.iter().any(|p| p.role == "MenuItem") {
            return Err(Refusal::NoMenu);
        }
        let _ = keys::press(self.pid, Key::Escape);
        Err(told(drawn.iter().filter(|p| p.role == "MenuItem")))
    }

    /// "Close" in another paper than the one that was worked in could lose work.
    pub(super) fn lead_to_window(&self) -> Result<(), Refusal> {
        let Some(window) = self.worked_window() else {
            return Ok(());
        };
        let elsewhere = || ax::is_main(&self.app, window) == Some(false);
        if !elsewhere() {
            return Ok(());
        }
        let _ = ax::set_true(window, "AXMain");
        let started = Instant::now();
        while elsewhere() {
            if started.elapsed() > QUIET_FOR {
                return Err(Refusal::OtherWindow);
            }
            sleep(BETWEEN_LOOKS);
        }
        Ok(())
    }

    /// Apps send many commands to the window in front, and from behind they reach
    /// nothing. So the app is told that it is the active one while `act` runs. If
    /// it may be in front and nobody is using the mouse or the keyboard, it is
    /// put there instead, and the front is given back.
    pub(super) fn with_the_front<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        if self.borrowing || self.awake {
            return act(self);
        }
        if !self.may_borrow_the_front || !keys::hands_are_off() {
            return self.awake(act);
        }
        self.borrowing = true;
        self.staying = None;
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

    /// Runs `act` while the app takes itself for the active one.
    pub(super) fn awake<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        if self.staying.is_some() {
            return act(self);
        }
        let awake = Awake::new(self.pid, self.persons_app.as_ref(), self.goes_to);
        self.awake = true;
        let result = act(self);
        self.awake = false;
        if awake.is_some() {
            sleep(COMMAND_RUNS_WITHIN);
        }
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
                    refusal = Some(told(entries.into_iter().map(|(_, p)| p)));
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
        Err(refusal.unwrap_or_else(|| {
            told(
                menu.iter()
                    .filter(|p| p.role == "MenuItem" && p.depth == depth),
            )
        }))
    }

    /// Refuses a way into the menu of services, which starts other apps, a terminal among
    /// them. In whatever language, it is what opens further inside the app's own menu.
    fn stays_here(&self, path: &[String]) -> Result<(), Refusal> {
        if path.len() < 2 {
            return Ok(());
        }
        let bar = ax::value(&self.app, "AXMenuBar").ok();
        let bar = bar.and_then(|bar| ax::element(&bar));
        // The first is the system's, the second the app's own.
        let own = bar.and_then(|bar| children(&bar).into_iter().nth(1));
        let inner = own.iter().flat_map(children).flat_map(|m| children(&m));
        let services: Vec<String> = inner
            .filter(|entry| !children(entry).is_empty())
            .map(|entry| title(&entry))
            .collect();
        if path.iter().any(|n| services.contains(n)) {
            return Err(Refusal::LeadsElsewhere);
        }
        Ok(())
    }

    /// All commands of the menu bar in words, one menu a line. Nothing is opened, so an
    /// entry that the app adds only on opening can be missing.
    pub fn menu_bar(&self) -> String {
        let bar = ax::value(&self.app, "AXMenuBar").ok();
        let bar = bar.and_then(|bar| ax::element(&bar));
        let mut told = String::new();
        // The first menu is the system's own.
        for (n, menu) in bar.iter().flat_map(children).skip(1).enumerate() {
            let mut entries = Vec::new();
            for entry in children(&menu).iter().flat_map(children) {
                let name = title(&entry);
                if name.is_empty() {
                    continue;
                }
                let inner: Vec<Element> = children(&entry).iter().flat_map(children).collect();
                // What opens further in the app's own menu starts other apps.
                if inner.is_empty() {
                    entries.push(format!("{name:?}"));
                } else if n > 0 {
                    let names = inner.iter().map(title).filter(|t| !t.is_empty());
                    let names: Vec<String> = names.take(MOST_INNER_TOLD).collect();
                    entries.push(format!("{name:?} > {names:?}"));
                }
            }
            told += &format!("{:?}: {}\n", title(&menu), entries.join(", "));
        }
        told
    }

    pub(super) fn menu(&mut self, path: &[String]) -> Result<(), Refusal> {
        let bar = ax::value(&self.app, "AXMenuBar").map_err(ax::refusal)?;
        let mut here = ax::element(&bar).ok_or(Refusal::NoSuchPart)?;
        self.stays_here(path)?;
        if path.is_empty() {
            return Err(Refusal::only(Vec::new()));
        }
        let mut title_in_bar = None;
        for (step, name) in path.iter().enumerate() {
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
                    return Err(Refusal::only(options));
                }
            };
            if step == 0 {
                title_in_bar = Some(here.clone());
            }
        }
        if path.len() < 2 {
            return Err(Refusal::CannotPress);
        }
        let switched_off = || {
            let enabled = ax::value(&here, "AXEnabled").ok();
            enabled.and_then(|e| ax::flag(&e)) == Some(false)
        };
        self.with_the_front(|hand| {
            hand.lead_to_window()?;
            // An app decides what is on only when it opens the menu.
            if switched_off()
                && let Some(title) = title_in_bar
            {
                let _ = ax::perform(&title, "AXPress", ANSWER_WITHIN);
                let started = Instant::now();
                let within = if hand.borrowing {
                    LONGEST_BORROWED
                } else {
                    SAYS_ANEW_WITHIN
                };
                while switched_off() && started.elapsed() < within {
                    sleep(BETWEEN_LOOKS);
                }
                if switched_off() {
                    let _ = ax::perform(&title, "AXCancel", ANSWER_WITHIN);
                }
            }
            if switched_off() {
                return Err(if hand.borrowing {
                    Refusal::SwitchedOff
                } else {
                    Refusal::OffBehind
                });
            }
            hand.send(&here, "AXPress")
        })
    }
}

fn children(element: &Element) -> Vec<Element> {
    ax::value(element, "AXChildren")
        .map(|c| ax::elements(&c))
        .unwrap_or_default()
}

fn title(element: &Element) -> String {
    ax::value(element, "AXTitle")
        .ok()
        .and_then(|t| ax::text(&t))
        .unwrap_or_default()
}

/// The entry of a menu that a page draws. There the key of a command is part of its name,
/// as in "Estimate T", and who saw a picture says "Estimate". Of several none is taken.
fn called<'a>(drawn: &'a [Part], name: &str) -> Option<&'a Part> {
    let mut entries = drawn.iter().filter(|p| p.pressable);
    if let Some(entry) = entries.clone().find(|p| p.name == *name) {
        return Some(entry);
    }
    let is_a_key = |rest: &str| {
        let mut letters = rest.chars();
        let last = letters.next_back();
        last.is_some_and(|l| l.is_ascii_uppercase())
            && (letters.as_str().is_empty()
                || letters
                    .as_str()
                    .ends_with(['+', '\u{2318}', '\u{21e7}', '\u{2325}', '\u{2303}']))
    };
    let with_key = |p: &&Part| {
        let rest = p.name.strip_prefix(name);
        p.role == "MenuItem" && rest.and_then(|r| r.strip_prefix(' ')).is_some_and(is_a_key)
    };
    let found = entries.find(with_key);
    found.filter(|_| !entries.any(|p| with_key(&p)))
}

/// What has come up, apart what a page draws and what the system does.
fn new_parts(look: &Look, known: &HashSet<u32>) -> (Vec<Part>, Vec<Part>) {
    let mut page = None;
    let mut new = (Vec::new(), Vec::new());
    for part in &look.parts {
        if page.is_some_and(|depth| part.depth <= depth) {
            page = None;
        }
        if page.is_none() && part.role == "WebArea" {
            page = Some(part.depth);
        }
        if known.contains(&part.id) {
            continue;
        }
        let side = if page.is_some() {
            &mut new.0
        } else {
            &mut new.1
        };
        side.push(part.clone());
    }
    new
}

fn off_behind(refusal: Refusal) -> Refusal {
    match refusal {
        Refusal::SwitchedOff => Refusal::OffBehind,
        other => other,
    }
}

/// The entries of a menu, those that cannot be picked now apart.
fn told<'a>(entries: impl Iterator<Item = &'a Part>) -> Refusal {
    let named = entries.filter(|p| !p.name.is_empty());
    let (on, off): (Vec<&Part>, Vec<&Part>) = named.partition(|p| p.enabled);
    let names = |parts: Vec<&Part>| parts.into_iter().map(|p| p.name.clone()).collect();
    Refusal::NoSuchOption {
        options: names(on),
        switched_off: names(off),
    }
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
    fn the_key_of_a_command_may_be_left_out() {
        let menu = |names: &[&str]| -> Vec<Part> {
            let entry = |name: &&str| Part {
                role: "MenuItem".into(),
                name: (*name).into(),
                pressable: true,
                ..Part::default()
            };
            names.iter().map(entry).collect()
        };
        let found = |names: &[&str], name| called(&menu(names), name).map(|p| p.name.clone());
        let all = ["Estimate T", "Delete Ctrl+D", "Move to Someday", "Level 1"];
        assert_eq!(found(&all, "Estimate").as_deref(), Some("Estimate T"));
        assert_eq!(found(&all, "Delete").as_deref(), Some("Delete Ctrl+D"));
        for no in ["Move", "Move to", "Level", "Est", ""] {
            assert_eq!(found(&all, no), None, "{no}");
        }
        assert_eq!(found(&["Plan A", "Plan B"], "Plan"), None);
        let exact = found(&["Plan A", "Plan"], "Plan");
        assert_eq!(exact.as_deref(), Some("Plan"));
    }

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
        let names = |from, depth| -> Vec<String> {
            let entries = entries(&menu, from, depth);
            entries.into_iter().map(|(_, p)| p.name.clone()).collect()
        };
        assert_eq!(names(0, 2), ["Open", "Move", "Share"]);
        assert_eq!(names(3, 4), ["Trash", "Work"]);
    }
}
