use std::{
    collections::{HashMap, HashSet},
    thread::sleep,
    time::{Duration, Instant},
};

use objc2_application_services::AXError;
use objc2_core_foundation::CFString;

use super::ax::{self, Element, Names};
use crate::{Act, Look, Outcome, Part, Refusal, Report, Target, difference};

const MOST_PARTS: usize = 5_000;
const LONGEST_LOOK: Duration = Duration::from_secs(5);
const ANSWER_WITHIN: f32 = 1.0;
const PRESS_ANSWER_WITHIN: f32 = 0.25;
/// A press that changes nothing for this long has changed nothing.
const QUIET_FOR: Duration = Duration::from_millis(500);
const LONGEST_WAIT: Duration = Duration::from_secs(3);
/// A busy app takes over a second to open a menu.
const MENU_OPENS_WITHIN: Duration = Duration::from_millis(1_500);
/// How long the app has to show the same before it counts as settled.
const SETTLED_FOR: Duration = Duration::from_millis(100);
/// Chromium takes about two seconds to become ready.
const LONGEST_START: Duration = Duration::from_secs(4);
const BETWEEN_LOOKS: Duration = Duration::from_millis(25);

const ROLE: usize = 0;
const SUBROLE: usize = 1;
const TITLE: usize = 2;
const DESCRIPTION: usize = 3;
const LABEL: usize = 4;
const PLACEHOLDER: usize = 5;
const HELP: usize = 6;
const ENABLED: usize = 7;
const FOCUSED: usize = 8;
const SELECTED: usize = 9;
const CHILDREN: usize = 10;
const ASKED: [&str; 11] = [
    "AXRole",
    "AXSubrole",
    "AXTitle",
    "AXDescription",
    "AXTitleUIElement",
    "AXPlaceholderValue",
    "AXHelp",
    "AXEnabled",
    "AXFocused",
    "AXSelected",
    "AXChildren",
];

/// A hand on one running app.
pub struct Hand {
    app: Element,
    asked: Names,
    numbers: HashMap<Element, u32>,
    next: u32,
    /// The parts of the last look, by number.
    parts: HashMap<u32, Element>,
    /// The app draws with Chromium and may still be getting ready.
    starting: bool,
    /// Refuse to act while the person has the app in front.
    pub leave_front_app_alone: bool,
}

impl Hand {
    pub fn on(pid: i32) -> Result<Self, Refusal> {
        ax::answer_within(ANSWER_WITHIN);
        let app = ax::app(pid);
        // Apps drawn by Chromium build their tree only once somebody asks.
        // Others answer that they do not know the attribute.
        let starting = ax::set_true(&app, "AXManualAccessibility").is_ok();
        match ax::value(&app, "AXRole") {
            Ok(_) => {}
            Err(AXError::InvalidUIElement | AXError::Failure) => return Err(Refusal::AppGone),
            Err(error) => return Err(ax::refusal(error)),
        }
        Ok(Self {
            app,
            asked: Names::new(&ASKED),
            numbers: HashMap::new(),
            next: 1,
            parts: HashMap::new(),
            starting,
            leave_front_app_alone: true,
        })
    }

    pub fn in_front(&self) -> bool {
        ax::value(&self.app, "AXFrontmost")
            .ok()
            .and_then(|v| ax::flag(&v))
            .unwrap_or(false)
    }

    /// Reads every window. The menu bar is left out: its first menu names the
    /// person's recent files, and `Act::Menu` reaches the commands by name.
    pub fn look(&mut self) -> Result<Look, Refusal> {
        let started = Instant::now();
        // Until Chromium is ready it shows a first sketch of the page, answers
        // "done" to a press and drops it.
        while self.starting {
            let look = self.walk()?;
            let mut pages = look.parts.iter().filter(|p| p.role == "WebArea").peekable();
            let ready = pages.peek().is_some()
                && pages.all(|p| ax::offers(&self.parts[&p.id], "AXLanguage"));
            if ready || started.elapsed() > LONGEST_START {
                self.starting = false;
            } else {
                sleep(BETWEEN_LOOKS);
            }
        }
        self.walk()
    }

    fn walk(&mut self) -> Result<Look, Refusal> {
        let started = Instant::now();
        let mut look = Look::default();
        let mut waiting: Vec<(Element, u16)> =
            self.roots()?.into_iter().rev().map(|w| (w, 0)).collect();
        let mut numbers = HashMap::with_capacity(self.numbers.len());
        self.parts.clear();
        while let Some((element, depth)) = waiting.pop() {
            if look.parts.len() >= MOST_PARTS || started.elapsed() > LONGEST_LOOK {
                look.cut_short = true;
                break;
            }
            // Two ways can lead to the same part, and a broken app may even
            // name a part as its own child.
            if numbers.contains_key(&element) {
                continue;
            }
            let id = *self.numbers.get(&element).unwrap_or(&self.next);
            let (part, children) = match self.read(&element, id, depth) {
                Ok(read) => read,
                Err(AXError::APIDisabled) if look.parts.is_empty() => {
                    return Err(Refusal::NotAllowed);
                }
                Err(AXError::CannotComplete) => return Err(Refusal::Stuck),
                // Gone between the list and the question.
                Err(_) => continue,
            };
            if id == self.next {
                self.next += 1;
            }
            // The columns of a table hold its cells a second time.
            if part.role != "Column" && part.role != "MenuBar" {
                waiting.extend(children.into_iter().rev().map(|c| (c, depth + 1)));
            }
            numbers.insert(element.clone(), id);
            self.parts.insert(id, element);
            look.parts.push(part);
        }
        self.numbers = numbers;
        look.took_ms = started.elapsed().as_millis() as u64;
        Ok(look)
    }

    /// Does one act and tells what the app shows differently afterwards.
    pub fn act(&mut self, act: &Act) -> Result<Report, Refusal> {
        let started = Instant::now();
        if self.leave_front_app_alone && self.in_front() {
            return Err(Refusal::InFront);
        }
        let before = self.look()?;
        match act {
            Act::Press { part } => {
                let (part, element) = self.find(&before, part)?;
                self.press(&part, &element)?;
            }
            Act::Write { part, text } => {
                let (part, element) = self.find(&before, part)?;
                write(&part, &element, text)?;
            }
            Act::Choose { part, option } => {
                let (part, element) = self.find(&before, part)?;
                self.choose(&before, &part, &element, option)?;
            }
            Act::Menu { path } => self.menu(path)?,
        }
        let mut report = self.settle(&before);
        report.took_ms = started.elapsed().as_millis() as u64;
        Ok(report)
    }

    fn roots(&self) -> Result<Vec<Element>, Refusal> {
        let mut roots = match ax::value(&self.app, "AXWindows") {
            Ok(windows) => ax::elements(&windows),
            Err(AXError::NoValue | AXError::AttributeUnsupported) => Vec::new(),
            Err(AXError::InvalidUIElement) => return Err(Refusal::AppGone),
            Err(error) => return Err(ax::refusal(error)),
        };
        // An open pop-up menu may hang on the app itself.
        if let Ok(children) = ax::value(&self.app, "AXChildren") {
            for child in ax::elements(&children) {
                let role = ax::value(&child, "AXRole").ok().and_then(|r| ax::text(&r));
                if role.as_deref() != Some("AXMenuBar") && !roots.contains(&child) {
                    roots.push(child);
                }
            }
        }
        Ok(roots)
    }

    fn read(
        &self,
        element: &Element,
        id: u32,
        depth: u16,
    ) -> Result<(Part, Vec<Element>), AXError> {
        let got = ax::values(element, &self.asked)?;
        let text = |i: usize| {
            got.get(i)
                .and_then(|v| ax::text(v))
                .filter(|t| !t.trim().is_empty())
        };
        let flag = |i: usize| got.get(i).and_then(|v| ax::flag(v));
        let role = text(ROLE).unwrap_or_default();
        let role = role.strip_prefix("AX").unwrap_or(&role).to_owned();
        let secret = text(SUBROLE).as_deref() == Some("AXSecureTextField");
        let value = (!secret && holds_a_value(&role))
            .then(|| {
                ax::value(element, "AXValue")
                    .ok()
                    .and_then(|v| ax::text(&v))
            })
            .flatten();
        let label = || {
            let label = ax::element(got.get(LABEL)?)?;
            ["AXValue", "AXTitle"]
                .into_iter()
                .find_map(|n| ax::value(&label, n).ok().and_then(|v| ax::text(&v)))
        };
        let name = text(TITLE)
            .or_else(|| text(DESCRIPTION))
            .or_else(label)
            .or_else(|| text(PLACEHOLDER))
            .or_else(|| text(HELP))
            .unwrap_or_default();
        let pressable = !matches!(role.as_str(), "StaticText" | "ScrollBar" | "ValueIndicator")
            && ax::actions(element)
                .iter()
                .any(|a| a == "AXPress" || a == "AXPick");
        let part = Part {
            id,
            depth,
            value: value.map(|v| if is_a_switch(&role) { on_or_off(&v) } else { v }),
            role,
            name,
            enabled: flag(ENABLED).unwrap_or(true),
            focused: flag(FOCUSED).unwrap_or(false),
            selected: flag(SELECTED).unwrap_or(false),
            pressable,
            secret,
        };
        Ok((
            part,
            got.get(CHILDREN)
                .map(|c| ax::elements(c))
                .unwrap_or_default(),
        ))
    }

    fn find(&self, look: &Look, target: &Target) -> Result<(Part, Element), Refusal> {
        let found: Vec<&Part> = match target {
            Target::Id(id) => look.parts.iter().filter(|p| p.id == *id).collect(),
            Target::Named { name, role } => look
                .parts
                .iter()
                .filter(|p| p.name == *name && role.as_ref().is_none_or(|r| p.role == *r))
                .collect(),
        };
        match found[..] {
            [] => Err(Refusal::NoSuchPart),
            [part] => {
                let element = self.parts.get(&part.id).ok_or(Refusal::NoSuchPart)?;
                if part.enabled {
                    Ok((part.clone(), element.clone()))
                } else {
                    Err(Refusal::SwitchedOff)
                }
            }
            _ => Err(Refusal::Ambiguous {
                ids: found.iter().map(|p| p.id).collect(),
            }),
        }
    }

    fn press(&mut self, part: &Part, element: &Element) -> Result<(), Refusal> {
        let actions = ax::actions(element);
        if actions.iter().any(|a| a == "AXScrollToVisible") {
            let _ = ax::perform(element, "AXScrollToVisible", ANSWER_WITHIN);
        }
        for action in ["AXPress", "AXPick", "AXConfirm"] {
            if actions.iter().any(|a| a == action) {
                sent(ax::perform(element, action, PRESS_ANSWER_WITHIN))?;
                // The system lights the entry up, closes the menu and only
                // then runs the command.
                if part.role == "MenuItem" {
                    self.wait_until_gone(part.id);
                }
                return Ok(());
            }
        }
        // A row of a native list is not pressed but selected.
        if matches!(part.role.as_str(), "Row" | "Cell") && ax::settable(element, "AXSelected") {
            return ax::set_true(element, "AXSelected").map_err(ax::refusal);
        }
        Err(Refusal::CannotPress)
    }

    /// A choice counts once the menu has closed and the button shows it: the
    /// system applies it only after the closing has been drawn.
    fn choose(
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
        self.press(item, &element_of_item)?;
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

    fn wait_until_gone(&mut self, id: u32) {
        let started = Instant::now();
        while started.elapsed() < MENU_OPENS_WITHIN
            && self
                .look()
                .is_ok_and(|l| l.parts.iter().any(|p| p.id == id))
        {
            sleep(BETWEEN_LOOKS);
        }
    }

    fn menu(&self, path: &[String]) -> Result<(), Refusal> {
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
            return Err(Refusal::SwitchedOff);
        }
        sent(ax::perform(&here, "AXPress", PRESS_ANSWER_WITHIN))
    }

    /// Looks until the app has stopped changing.
    fn settle(&mut self, before: &Look) -> Report {
        let started = Instant::now();
        let mut last: Option<(Look, Instant)> = None;
        loop {
            sleep(BETWEEN_LOOKS);
            let waited = started.elapsed();
            let Ok(now) = self.look() else {
                if waited < LONGEST_WAIT {
                    continue;
                }
                return report(Outcome::Unknown, Default::default(), true);
            };
            let change = difference(before, &now);
            let since = match &last {
                Some((look, since)) if difference(look, &now).is_empty() => *since,
                _ => Instant::now(),
            };
            if !change.is_empty() && since.elapsed() >= SETTLED_FOR {
                return report(Outcome::Changed, change, false);
            }
            if change.is_empty() && waited > QUIET_FOR {
                return report(Outcome::NothingChanged, change, false);
            }
            if waited > LONGEST_WAIT {
                return report(Outcome::Changed, change, true);
            }
            last = Some((now, since));
        }
    }
}

fn report(outcome: Outcome, change: crate::Change, still_changing: bool) -> Report {
    Report {
        outcome,
        change,
        still_changing,
        took_ms: 0,
    }
}

fn sent(result: Result<(), AXError>) -> Result<(), Refusal> {
    match result {
        // The app is busy with what the press opened. The next look tells.
        Ok(()) | Err(AXError::CannotComplete) => Ok(()),
        Err(error) => Err(ax::refusal(error)),
    }
}

fn write(part: &Part, element: &Element, text: &str) -> Result<(), Refusal> {
    if part.secret {
        return Err(Refusal::Secret);
    }
    if !matches!(
        part.role.as_str(),
        "TextField" | "TextArea" | "ComboBox" | "SearchField"
    ) || !ax::settable(element, "AXValue")
    {
        return Err(Refusal::CannotWrite);
    }
    // A web page takes a text only into the field that has the focus.
    let _ = ax::set_true(element, "AXFocused");
    let started = Instant::now();
    loop {
        ax::set(element, "AXValue", &CFString::from_str(text)).map_err(ax::refusal)?;
        let now = ax::value(element, "AXValue")
            .ok()
            .and_then(|v| ax::text(&v))
            .unwrap_or_default();
        if now == text {
            return Ok(());
        }
        if started.elapsed() > QUIET_FOR {
            return Err(Refusal::NotTaken { now });
        }
        sleep(BETWEEN_LOOKS);
    }
}

fn is_a_switch(role: &str) -> bool {
    matches!(role, "CheckBox" | "RadioButton" | "Switch" | "Toggle")
}

fn on_or_off(value: &str) -> String {
    match value {
        "0" | "off" => "off",
        "1" | "on" => "on",
        _ => "mixed",
    }
    .into()
}

fn holds_a_value(role: &str) -> bool {
    is_a_switch(role)
        || matches!(
            role,
            "StaticText"
                | "TextField"
                | "TextArea"
                | "SearchField"
                | "ComboBox"
                | "PopUpButton"
                | "Slider"
                | "Incrementor"
                | "ProgressIndicator"
                | "LevelIndicator"
                | "DateTimeArea"
        )
}
