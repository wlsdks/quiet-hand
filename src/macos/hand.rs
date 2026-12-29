use std::{
    cell::Cell,
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc::SyncSender,
    },
    thread::sleep,
    time::{Duration, Instant},
};

use objc2_application_services::AXError;

use super::{
    awake::{self, Awake},
    ax::{self, Element, Names},
    dates,
    heard::{Ear, Heard},
    keys,
    marks::{self, Doing},
    overlay::ARRIVES,
    peek,
    picture::{self, foremost_window},
    reach, words,
};
use crate::{
    Act, Asked, Key, Look, Outcome, Part, Refusal, Report, Target, difference,
    known::Known,
    model::{is_a_number, is_a_switch, same_number},
    way::{self, Done},
    weighty::{self, is_weighty},
};

const MOST_PARTS: usize = 5_000;
/// How far out something is looked for in what holds it.
const DEEPEST: usize = 64;
const LONGEST_LOOK: Duration = Duration::from_secs(5);
pub(super) const ANSWER_WITHIN: f32 = 1.0;
pub(super) const PRESS_ANSWER_WITHIN: f32 = 0.25;
/// A press that changes nothing for this long has changed nothing.
pub(super) const QUIET_FOR: Duration = Duration::from_millis(500);
/// More than an app without a page needs to show a text it has taken.
const ANSWERS_AT_ONCE: Duration = Duration::from_millis(150);
const LONGEST_WAIT: Duration = Duration::from_secs(3);
/// How often is looked again when a part was made anew at that very moment.
const MOST_ANEW: usize = 2;
/// So long the pointer in the picture stays where it has pressed.
const POINTER_STAYS: Duration = Duration::from_millis(120);
/// A busy app takes over a second to open a menu.
pub(super) const MENU_OPENS_WITHIN: Duration = Duration::from_millis(1_500);
/// A list that is open lies over the person's windows, so nobody waits long for its reading.
const LIST_READ_WITHIN: Duration = Duration::from_secs(3);
/// How long the app has to show the same before it counts as settled.
const SETTLED_FOR: Duration = Duration::from_millis(100);
/// Chromium takes about two seconds to become ready.
const LONGEST_START: Duration = Duration::from_secs(4);
/// A page that comes into sight draws what it has missed.
const PAGE_CATCHES_UP: Duration = Duration::from_millis(300);
/// How late an app still brings itself forward because of an act.
const COMES_FORWARD_WITHIN: Duration = Duration::from_secs(1);
const LONGEST_BARE: Duration = Duration::from_secs(2);
pub(super) const BETWEEN_LOOKS: Duration = Duration::from_millis(25);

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

/// How far out from a text the thing to press may lie.
const MOST_STEPS_OUT: usize = 6;
/// Asking where every text stands takes time, and in a long list of boxes it
/// would be asked at every look.
const MOST_NAMELESS: usize = 40;
/// How far behind its label a control may stand.
const MOST_PARTS_TO_CONTROL: usize = 6;

/// The highest number a part has got in this program. A new hand counts on from there: after
/// the app was opened anew, a number of before then means no part instead of another one.
static HIGHEST: AtomicU32 = AtomicU32::new(0);

/// What a part shall be once the act is over.
struct Aim {
    part: Part,
    end: String,
    /// The end is what the text closes with, not all of it.
    behind: bool,
}

/// Puts the words of an act to the person, and tells whether they agree.
pub type Asks = Box<dyn Fn(&str) -> bool + Send>;

/// A hand on one running app.
pub struct Hand {
    pub(super) app: Element,
    pub(super) pid: i32,
    asked: Names,
    numbers: HashMap<Element, u32>,
    next: u32,
    first: u32,
    /// The parts of the last look, by number.
    pub(super) parts: HashMap<u32, Element>,
    /// What numbers meant that are gone since.
    known: Known,
    ear: Ear,
    /// Something went while the last look was going on.
    torn: bool,
    /// What was named in the last look and was not there.
    dead: HashSet<Element>,
    /// The app draws with Chromium and may still be getting ready.
    starting: bool,
    /// A page of it is drawn only while its window is in sight.
    needs_sight: bool,
    covered: bool,
    /// Windows that were put a little way into sight.
    moved: Vec<peek::Moved>,
    /// Windows that have been given their time to show something.
    waited_for: HashSet<u32>,
    /// Switches that were seen without the focus, by number and by name: they
    /// are in the page like any other part and tell their state.
    open_switches: HashSet<u32>,
    open_names: HashSet<String>,
    /// Switches that showed up only with the focus. A page hides such a box from
    /// everybody but the keyboard, draws another one and does not keep the two alike.
    doubted: HashSet<u32>,
    /// Switches that read the same after a press, and what they read.
    mute: HashMap<u32, Option<String>>,
    /// Whose front it was when the act began.
    pub(super) persons_app: Option<Element>,
    /// The app answered the act with an error that leaves open whether it did it.
    unsure: Cell<bool>,
    /// When the last act was over; `None` while one is under way.
    acted: Option<Instant>,
    pub(super) came_forward: bool,
    pub(super) borrowing: bool,
    /// The app takes itself for the active one, but is not in front.
    pub(super) awake: bool,
    /// The same for as long as this hand works a page: a page that is not the
    /// active one gets no focus events, and a field that suggests entries drops
    /// its text the moment the page stops being it.
    pub(super) staying: Option<Awake>,
    /// The window that was worked in last, and which one lay foremost afterwards.
    worked: Option<(Element, i32)>,
    /// The window that this act is for, if it is not the foremost one.
    pub(super) goes_to: Option<isize>,
    /// The act before opened a menu of the system.
    pub(super) menu_was_open: bool,
    shows_a_page: bool,
    /// What was done so far, for a way to keep.
    pub(super) done: VecDeque<Done>,
    pub(super) forgotten: usize,
    /// What the app showed when the last act was over.
    after: Option<Look>,
    /// Refuse an act if something has come up since the one before. For acts in a row
    /// that were thought out together: a dialog can be late.
    pub wary: bool,
    /// What the act after this one is about, if it is known already. The pointer in the
    /// picture sets out for it while the app settles, so it is there when the act goes out.
    pub then_at: Option<Target>,
    /// Is told what the hand is about to do, for a picture of it.
    pub marks: Option<SyncSender<Doing>>,
    /// Where the pointer in the picture went last, and when it set out.
    under_way: Cell<Option<((f64, f64), Instant)>>,
    /// Where it was led for the act that is going on.
    led_to: Cell<Option<(f64, f64)>>,
    /// Set it from another thread, and neither an act nor the next step of a way starts.
    pub halt: Arc<AtomicBool>,
    /// Whether anything of the act has gone to the app, or is just going. False from the start
    /// of each act. Whoever sets `halt` and then finds this false, both with `SeqCst`, knows
    /// that nothing of the act goes out any more.
    pub sent: Arc<AtomicBool>,
    /// Is asked before anything is done that a person would want to know of, such as sending or
    /// deleting, with the words the app has for it. False, and it is not done.
    pub ask: Option<Asks>,
    /// Nothing is done in the app; it can only be looked at.
    pub look_only: bool,
    /// What a picture shows at the point that is pressed next, if somebody has read it.
    pub drawn: Option<String>,
    /// Refuse to act while the person has the app in front.
    pub leave_front_app_alone: bool,
    /// Some apps switch their commands off unless they are in front. With this
    /// the app may be in front for a moment, while nobody touches the mouse or
    /// the keyboard, and only for a command that is switched off otherwise.
    pub may_borrow_the_front: bool,
    /// A page drawn by Chromium stands still while other windows cover it whole.
    /// With this its window is moved, behind the others, until a corner of it is
    /// in sight, and put back when the hand is dropped or the person comes.
    pub may_move_the_window: bool,
}

impl Drop for Hand {
    fn drop(&mut self) {
        peek::back(&mut self.moved);
    }
}

impl Hand {
    pub fn on(pid: i32) -> Result<Self, Refusal> {
        ax::answer_within(ANSWER_WITHIN);
        let app = ax::app(pid);
        // Apps drawn by Chromium build their tree only once somebody asks.
        // Others answer that they do not know the attribute.
        // An app that is just starting may not answer yet. Missing the request,
        // it would never show its page.
        let began = Instant::now();
        let starting = loop {
            match ask_for_the_page(&app) {
                Err(AXError::CannotComplete) if began.elapsed() < LONGEST_START => {
                    sleep(BETWEEN_LOOKS);
                }
                asked => break asked.is_ok(),
            }
        };
        match ax::value(&app, "AXRole") {
            Ok(_) => {}
            Err(AXError::InvalidUIElement | AXError::Failure) => return Err(Refusal::AppGone),
            Err(error) => return Err(ax::refusal(error)),
        }
        let first = HIGHEST.load(Ordering::Relaxed) + 1;
        Ok(Self {
            app,
            pid,
            asked: Names::new(&ASKED),
            numbers: HashMap::new(),
            next: first,
            first,
            parts: HashMap::new(),
            known: Known::default(),
            ear: Ear::on(pid),
            torn: false,
            dead: HashSet::new(),
            starting,
            needs_sight: starting,
            covered: false,
            moved: Vec::new(),
            waited_for: HashSet::new(),
            open_switches: HashSet::new(),
            open_names: HashSet::new(),
            doubted: HashSet::new(),
            mute: HashMap::new(),
            persons_app: None,
            acted: None,
            came_forward: false,
            unsure: Cell::new(false),
            borrowing: false,
            awake: false,
            staying: None,
            worked: None,
            goes_to: None,
            menu_was_open: false,
            shows_a_page: false,
            done: VecDeque::new(),
            forgotten: 0,
            after: None,
            wary: false,
            then_at: None,
            marks: None,
            under_way: Cell::new(None),
            led_to: Cell::new(None),
            halt: Arc::default(),
            sent: Arc::default(),
            ask: None,
            look_only: false,
            drawn: None,
            leave_front_app_alone: true,
            may_borrow_the_front: false,
            may_move_the_window: true,
        })
    }

    pub fn in_front(&self) -> bool {
        ax::in_front(self.pid)
    }

    /// Reads every window. The menu bar is left out: its first menu names the
    /// person's recent files, and `Act::Menu` reaches the commands by name.
    pub fn look(&mut self) -> Result<Look, Refusal> {
        let look = self.see()?;
        self.known.remember(&look);
        Ok(look)
    }

    /// The part that is meant, in the look of now: some apps give a part a new number at
    /// each look, and a number of before then stands for the part in its place.
    pub fn meant_now(&self, look: &Look, target: &Target) -> Result<Target, Refusal> {
        self.known.of_now(look, target)
    }

    /// A look whose numbers nobody is told.
    pub(super) fn see(&mut self) -> Result<Look, Refusal> {
        let started = Instant::now();
        if self.needs_sight {
            self.come_into_sight();
        }
        // Until Chromium is ready it shows a first sketch of the page, answers
        // "done" to a press and drops it.
        while self.starting {
            let look = self.walk_whole()?;
            let mut pages = look.parts.iter().filter(|p| p.role == "WebArea").peekable();
            let ready = pages.peek().is_some()
                && pages.all(|p| ax::offers(&self.parts[&p.id], "AXLanguage"));
            if ready || started.elapsed() > LONGEST_START {
                self.starting = false;
            } else {
                sleep(BETWEEN_LOOKS);
            }
        }
        // WebKit hands its page over about a second after the first question;
        // until then the window shows its three buttons only.
        let mut look = self.walk_whole()?;
        if !bare_windows(&look).is_empty() {
            let _ = ask_for_the_page(&self.app);
        }
        while let Some(bare) = bare_windows(&look)
            .into_iter()
            .find(|w| !self.waited_for.contains(w))
        {
            let sought = if self.needs_sight { 2 } else { 1 };
            if started.elapsed() > LONGEST_BARE * sought {
                // A page may also wait for its window to be in sight.
                if !self.needs_sight && peek::is_covered(self.pid) {
                    self.needs_sight = true;
                    self.come_into_sight();
                    continue;
                }
                self.waited_for.insert(bare);
            } else {
                sleep(BETWEEN_LOOKS);
                look = self.walk_whole()?;
            }
        }
        Ok(look)
    }

    fn come_into_sight(&mut self) {
        if self.in_front() {
            self.covered = false;
            return peek::back(&mut self.moved);
        }
        if !self.may_move_the_window {
            self.covered = peek::is_covered(self.pid);
            return;
        }
        let sight = peek::into_sight(&self.app, self.pid, &mut self.moved);
        self.covered = sight == peek::Sight::Covered;
        if sight == peek::Sight::JustMoved {
            sleep(PAGE_CATCHES_UP);
        }
    }

    /// Tells the picture where the hand goes. Nobody waits for it.
    fn mark(&self, part: Option<&Element>) {
        if self.marks.is_some() {
            let frame = part.and_then(|part| ax::frame(part));
            self.mark_at(frame.map(|(x, y, w, h)| (x + w / 2.0, y + h / 2.0)));
        }
    }

    /// Shows where the next act will be, once that is in sight and there is no doubt which.
    fn set_out(&mut self, look: &Look) {
        let then_at = self.then_at.as_ref();
        let then_at = then_at.and_then(|target| self.meant_now(look, target).ok());
        let meant = |p: &&Part| match &then_at {
            Some(Target::Id(id)) => p.id == *id,
            Some(Target::Named { name, .. }) => p.name == *name,
            None => false,
        };
        let mut found = look.parts.iter().filter(meant).map(|p| p.id);
        if let (Some(id), None) = (found.next(), found.next()) {
            self.mark(self.parts.get(&id));
            self.then_at = None;
        }
    }

    /// Goes on only if the person agrees, where there is something to agree to.
    fn agreed(&self, to: Option<String>) -> Result<(), Refusal> {
        match (&self.ask, to) {
            (Some(ask), Some(to)) if !ask(&to) => Err(Refusal::NotAgreed { to }),
            _ => Ok(()),
        }
    }

    /// The same for a command that is known by its words alone.
    fn agreed_by_name(&self, command: Option<&String>) -> Result<(), Refusal> {
        self.agreed(command.filter(|c| is_weighty(c)).cloned())
    }

    /// And for a point of the screen: what lies there, or what is drawn there. The app is not
    /// asked what lies there, for Chromium now and then names what is around it instead.
    fn agreed_at(&self, look: &Look, (x, y): (f64, f64)) -> Result<(), Refusal> {
        let holds_it = |id: &u32| {
            let frame = self.parts.get(id).and_then(|e| ax::frame(e));
            // One that does not tell its place may lie there.
            frame.is_none_or(|(left, top, w, h)| {
                (left..=left + w).contains(&x) && (top..=top + h).contains(&y)
            })
        };
        let pressable = look.parts.iter().filter(|p| p.pressable);
        let mut there = pressable.filter_map(|p| Some((p.id, weighty::press(look, p.id)?)));
        let there = there.find(|(id, _)| holds_it(id)).map(|(_, to)| to);
        let drawn = || self.drawn.clone().filter(|d| is_weighty(d));
        self.agreed(there.or_else(drawn))
    }

    /// Sends the pointer in the picture to what the act means, and waits until it is there:
    /// a person sees where it goes before anything happens. False if there was no need to
    /// wait. A doubt about the part is left to the act itself.
    fn lead_there(&self, look: &Look, act: &Act) -> bool {
        if self.marks.is_none() {
            return false;
        }
        let part = |found: Result<(Part, Element), Refusal>| {
            let (x, y, w, h) = ax::frame(&found.ok()?.1)?;
            Some((x + w / 2.0, y + h / 2.0))
        };
        let on_screen = |x: f64, y: f64| {
            let window = foremost_window(self.pid)?;
            Some((window.frame.x + x, window.frame.y + y))
        };
        let at = match act {
            Act::Press { part: p } => part(self.find(look, p, can_be_pressed)),
            Act::Write { part: p, .. }
            | Act::Mark { part: p, .. }
            | Act::Append { part: p, .. } => part(self.find(look, p, words::takes_text)),
            Act::Set { part: p, to } => part(self.find_control(look, p, to)),
            Act::Choose { part: p, .. } => part(self.find(look, p, |p| p.pressable)),
            Act::MenuOf { part: p, .. } => part(self.find(look, p, |_| true)),
            Act::Offer { part: p, name } => part(self.find(look, p, |p| p.offers.contains(name))),
            Act::Drag { part: p, .. } | Act::Scroll { part: p } => part(self.find_any(look, p)),
            Act::Select { parts } => parts.first().and_then(|p| part(self.find_any(look, p))),
            Act::PressAt { x, y, .. } | Act::DragAt { x, y, .. } => on_screen(*x, *y),
            Act::Key { .. } | Act::Menu { .. } => None,
        };
        let seen = |at: &(f64, f64)| {
            let mut windows = peek::windows().into_iter();
            let there = windows.find(|w| w.seen && w.frame.holds(*at));
            there.is_some_and(|w| w.owner == self.pid)
        };
        // Where nobody can see it, nobody has to wait for it.
        let Some(at) = at.filter(seen) else {
            return false;
        };
        self.mark_at(Some(at));
        self.led_to.set(Some(at));
        let left = self.under_way.get().map_or(Duration::ZERO, |(_, since)| {
            Duration::from_secs_f64(ARRIVES).saturating_sub(since.elapsed())
        });
        sleep(left);
        !left.is_zero()
    }

    fn mark_at(&self, at: Option<(f64, f64)>) {
        if at.is_some() && at == self.led_to.get() {
            return;
        }
        if let Some(at) = at
            && self.under_way.get().is_none_or(|(to, _)| to != at)
        {
            self.under_way.set(Some((at, Instant::now())));
        }
        let pid = self.pid;
        let now = false;
        marks::tell(self.marks.as_ref(), Doing { pid, at, now });
    }

    /// Messages of the app since this was asked last, also those that are gone again.
    /// None does not mean that nothing has changed: apps do not tell of everything.
    pub fn heard(&self) -> Vec<Heard> {
        self.ear.take()
    }

    /// What the app showed when the last act was over, if it answered.
    pub fn shown(&self) -> Option<&Look> {
        self.after.as_ref()
    }

    /// Takes a look for known, so that `wary` goes by it from here on.
    pub fn reckon_with(&mut self, look: Look) {
        self.after = Some(look);
    }

    /// To be called when no act follows for a while: windows go back to their place, and
    /// the app learns that it is not the active one.
    pub fn rest(&mut self) {
        self.staying = None;
        peek::back(&mut self.moved);
    }

    /// For an app that came forward by itself. If the person clicked on it, or it comes when
    /// no act is behind it any more, the front is theirs to give.
    pub(super) fn give_the_front_back(&mut self) {
        if self
            .acted
            .is_some_and(|at| at.elapsed() > COMES_FORWARD_WITHIN)
            || keys::clicked_just_now() && peek::is_under_the_pointer(self.pid)
        {
            self.persons_app = None;
        }
        if let Some(theirs) = &self.persons_app
            && self.in_front()
        {
            self.came_forward = true;
            let _ = ax::set_true(theirs, "AXFrontmost");
        }
    }

    /// A page that draws a list anew while it is read shows a part of it only. So it is read
    /// again if something went in the middle of it.
    fn walk_whole(&mut self) -> Result<Look, Refusal> {
        let mut look = self.walk()?;
        for _ in 0..MOST_ANEW {
            if !self.torn {
                break;
            }
            sleep(BETWEEN_LOOKS);
            look = self.walk()?;
        }
        Ok(look)
    }

    fn walk(&mut self) -> Result<Look, Refusal> {
        if !self.borrowing {
            self.give_the_front_back();
        }
        let started = Instant::now();
        let first_new = self.next;
        let mut look = Look::default();
        let mut waiting: Vec<(Element, u16)> =
            self.roots()?.into_iter().rev().map(|w| (w, 0)).collect();
        let mut numbers = HashMap::with_capacity(self.numbers.len());
        self.parts.clear();
        // Some apps always name a part that is not there. That one tears nothing.
        let known_dead = std::mem::take(&mut self.dead);
        self.torn = false;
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
                Err(error) => {
                    if error == AXError::InvalidUIElement {
                        self.torn |= !known_dead.contains(&element);
                        self.dead.insert(element);
                    }
                    continue;
                }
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
        self.add_open_cell(&mut look, &mut numbers);
        self.numbers = numbers;
        HIGHEST.fetch_max(self.next - 1, Ordering::Relaxed);
        self.doubt(&mut look, first_new);
        look.covered = self.covered;
        look.took_ms = started.elapsed().as_millis() as u64;
        Ok(look)
    }

    /// The field that a table of Qt opens over a cell is no child of the table. Only the
    /// focus tells of it.
    fn add_open_cell(&mut self, look: &mut Look, numbers: &mut HashMap<Element, u32>) {
        if look.parts.iter().any(|p| p.focused && words::takes_text(p)) {
            return;
        }
        let element = |of: &Element, name: &'static str| {
            ax::value(of, name).ok().and_then(|v| ax::element(&v))
        };
        let Some(field) = element(&self.app, "AXFocusedUIElement") else {
            return;
        };
        if numbers.contains_key(&field) {
            return;
        }
        let holder = element(&field, "AXParent").and_then(|p| numbers.get(&p).copied());
        let Some(at) = look.parts.iter().position(|p| Some(p.id) == holder) else {
            return;
        };
        let depth = look.parts[at].depth;
        let id = *self.numbers.get(&field).unwrap_or(&self.next);
        let Ok((mut part, _)) = self.read(&field, id, depth + 1) else {
            return;
        };
        if !words::takes_text(&part) {
            return;
        }
        if id == self.next {
            self.next += 1;
        }
        part.focused = true;
        let inside = look.parts[at + 1..].iter().take_while(|p| p.depth > depth);
        let end = at + 1 + inside.count();
        numbers.insert(field.clone(), id);
        self.parts.insert(id, field);
        look.parts.insert(end, part);
    }

    /// Takes away the state of a switch that is there for the keyboard only.
    fn doubt(&mut self, look: &mut Look, first_new: u32) {
        let new = |p: &Part| p.id >= first_new && !(p.name.is_empty() && p.value.is_none());
        let new_ones = look.parts.iter().filter(|p| new(p)).count();
        for part in look.parts.iter_mut().filter(|p| is_a_switch(&p.role)) {
            if part.focused {
                let known = self.open_switches.contains(&part.id)
                    || !part.name.is_empty() && self.open_names.contains(&part.name);
                let came_alone = first_new > self.first && new(part) && new_ones == 1;
                if !known && (part.name.is_empty() || came_alone) {
                    self.doubted.insert(part.id);
                }
            } else if !self.doubted.contains(&part.id) {
                self.open_switches.insert(part.id);
                self.open_names.insert(part.name.clone());
            }
            // One that reads differently after all does tell.
            self.mute
                .retain(|id, read| *id != part.id || *read == part.value);
            // A hidden box stays among the parts after it has lost the focus,
            // and a page that hides one hides them all.
            part.doubtful = self.doubted.contains(&part.id)
                || self.mute.contains_key(&part.id)
                || part.name.is_empty() && !self.doubted.is_empty();
            if part.doubtful {
                part.value = None;
            }
        }
        tell_what_is_chosen(look);
        self.tell_what_is_beside(look);
    }

    /// The words drawn on the same line, for a switch without a name.
    fn tell_what_is_beside(&self, look: &mut Look) {
        let nameless = |p: &Part| is_a_switch(&p.role) && p.name.is_empty();
        let count = look.parts.iter().filter(|p| nameless(p)).count();
        if count == 0 || count > MOST_NAMELESS {
            return;
        }
        let frame = |p: &Part| self.parts.get(&p.id).and_then(|e| ax::frame(e));
        let texts: Vec<_> = look
            .parts
            .iter()
            .filter(|p| p.role == "StaticText")
            .filter_map(|p| Some((frame(p)?, p.value.as_ref().or(Some(&p.name))?.clone())))
            .filter(|(_, words)| !words.trim().is_empty())
            .collect();
        for part in look.parts.iter_mut().filter(|p| nameless(p)) {
            let Some((x, y, w, h)) = frame(part) else {
                continue;
            };
            let middle = y + h / 2.0;
            let gap = |(tx, _, tw, _): (f64, f64, f64, f64)| (tx - x - w).max(x - tx - tw);
            part.beside = texts
                .iter()
                .filter(|((_, ty, _, th), _)| middle > *ty && middle < ty + th)
                .min_by(|a, b| gap(a.0).total_cmp(&gap(b.0)))
                .map(|(_, words)| words.clone());
        }
    }

    /// Does one act and tells what the app shows differently afterwards.
    pub fn act(&mut self, act: &Act) -> Result<Report, Refusal> {
        self.acted = None;
        let known = self.after.clone().filter(|_| self.wary);
        let mut report = self.act_now(act);
        // The app has made the part anew between the look and the act, or was seen half drawn.
        // Nothing has gone to it, so nothing is done twice.
        for _ in 0..MOST_ANEW {
            let missed = matches!(report, Err(Refusal::NoSuchPart | Refusal::Gone { .. }));
            if !missed || self.sent.load(Ordering::SeqCst) {
                break;
            }
            sleep(BETWEEN_LOOKS);
            self.after.clone_from(&known);
            report = self.act_now(act);
        }
        self.acted = Some(Instant::now());
        self.then_at = None;
        report
    }

    fn act_now(&mut self, act: &Act) -> Result<Report, Refusal> {
        if self.look_only {
            return Err(Refusal::LookOnly);
        }
        let started = Instant::now();
        self.persons_app = ax::in_front_beside(self.pid);
        self.sent.store(false, Ordering::SeqCst);
        self.may_go_on()?;
        // Some apps bring themselves forward when they open a dialog. Nobody
        // can keep them from it, but the person gets the front back at once.
        self.came_forward = false;
        // A refusal can name its numbers.
        self.led_to.set(None);
        self.lead_into_window(act);
        let mut before = self.look()?;
        if self.lead_there(&before, act) {
            // Meanwhile something may have come up, or the part may be gone.
            before = self.look()?;
        }
        let focus = before.parts.iter().rfind(|p| p.focused).map(|p| p.id);
        if let Some(after) = self.after.take().filter(|_| self.wary) {
            let since = difference(&after, &before);
            if since.takes_over(focus) {
                let new = way::texts_of(&since.new);
                return Err(Refusal::CameUp { new });
            }
        }
        self.shows_a_page = before.parts.iter().any(|p| p.role == "WebArea");
        // A cell that is open for writing shuts as soon as the app goes to rest.
        let opens_a_cell = matches!(act, Act::PressAt { twice: true, .. });
        let stays = self.needs_sight || self.shows_a_page || opens_a_cell;
        if (stays || self.staying.is_some()) && !self.in_front() {
            let person = self.persons_app.as_ref();
            match &mut self.staying {
                Some(awake) => awake.again(self.menu_was_open, person, self.goes_to),
                none => *none = Awake::new(self.pid, person, self.goes_to),
            }
        }
        self.menu_was_open = matches!(
            act,
            Act::Choose { .. } | Act::Menu { .. } | Act::MenuOf { .. }
        );
        // Looking can take seconds.
        self.may_go_on()?;
        self.unsure.set(false);
        let mut aim = None;
        let mut blind = false;
        let mut meant = None;
        let mut scrolled_to = None;
        let mut chosen = None;
        // It means a second part, which a way could not find again.
        let mut several = false;
        match act {
            Act::Press { part } => {
                let (part, element) = self.find(&before, part, can_be_pressed)?;
                self.mark(Some(&element));
                meant = Some(part.id);
                blind = part.doubtful;
                self.agreed(weighty::press(&before, part.id))?;
                let shut = |list: &&Part| self.is_shut_list(&before, list.id);
                if let Some(list) = way_in(&before, part.id).filter(shut) {
                    // An entry of a list that is shut, or that was opened by the act before.
                    let list = list.clone();
                    let holder = self.parts.get(&list.id).cloned();
                    let holder = holder.ok_or(Refusal::NoSuchPart)?;
                    self.choose_drawn(&list, &holder, &part.name)?;
                    aim = Some(Aim::whole(list, &part.name));
                } else if let Some((window, at)) = self.opened_around(&part, &element) {
                    self.click_opened(&window, at)?;
                } else {
                    self.press(&part, &element)?;
                }
            }
            Act::PressAt { x, y, twice } => {
                let window = foremost_window(self.pid);
                let window = window.ok_or(Refusal::NoSuchPart)?;
                let at = (window.frame.x + x, window.frame.y + y);
                self.mark_at(Some(at));
                self.agreed_at(&before, at)?;
                self.click(at, if *twice { 2 } else { 1 })?;
            }
            Act::Drag { part, onto } => {
                let (part, element) = self.find_any(&before, part)?;
                let (target, there) = self.find_any(&before, onto)?;
                self.mark(Some(&element));
                meant = Some(part.id);
                let middle = |e: &Element| {
                    let (x, y, w, h) = ax::frame(e).ok_or(Refusal::CannotPress)?;
                    Ok((x + w / 2.0, y + h / 2.0))
                };
                self.agreed_by_name(Some(&target.name))?;
                self.drag(middle(&element)?, middle(&there)?)?;
                several = true;
            }
            Act::DragAt { x, y, to_x, to_y } => {
                let window = foremost_window(self.pid).ok_or(Refusal::NoSuchPart)?;
                let on_screen = |x: &f64, y: &f64| (window.frame.x + x, window.frame.y + y);
                self.mark_at(Some(on_screen(x, y)));
                self.agreed_at(&before, on_screen(to_x, to_y))?;
                self.drag(on_screen(x, y), on_screen(to_x, to_y))?;
            }
            Act::Select { parts } => {
                let found = parts.iter().map(|p| Ok(self.find_any(&before, p)?.1));
                let found: Vec<Element> = found.collect::<Result<_, Refusal>>()?;
                self.mark(found.first());
                chosen = Some(self.select(&found)?);
            }
            Act::Write { part, text } => {
                let (part, element) = self.find(&before, part, words::takes_text)?;
                self.mark(Some(&element));
                meant = Some(part.id);
                self.write(&part, &element, text)?;
                aim = Some(Aim::whole(part, text));
            }
            Act::Set { part, to } => {
                let (part, element) = self.find_control(&before, part, to)?;
                self.mark(Some(&element));
                meant = Some(part.id);
                if matches!(part.role.as_str(), "PopUpButton" | "ComboBox") {
                    self.agreed_by_name(Some(to))?;
                }
                self.set(&before, &part, &element, to)?;
                aim = Some(Aim::whole(part, to));
            }
            Act::Mark { part, text } => {
                let (part, element) = self.find(&before, part, words::takes_text)?;
                self.mark(Some(&element));
                meant = Some(part.id);
                self.last_word()?;
                words::mark(&part, &element, text)?;
            }
            Act::Append { part, text } => {
                let (part, element) = self.find(&before, part, words::takes_text)?;
                self.mark(Some(&element));
                meant = Some(part.id);
                self.last_word()?;
                words::append(&part, &element, text)?;
                aim = Some(Aim {
                    behind: true,
                    ..Aim::whole(part, text)
                });
            }
            Act::MenuOf { part, path } => {
                let (part, element) = self.find(&before, part, |_| true)?;
                self.mark(Some(&element));
                meant = Some(part.id);
                self.agreed_by_name(path.last())?;
                self.menu_of(&before, &element, path)?;
            }
            Act::Offer { part, name } => {
                let (part, element) = self.find(&before, part, |p| p.offers.contains(name))?;
                self.mark(Some(&element));
                meant = Some(part.id);
                self.agreed_by_name(Some(name))?;
                self.offer(&element, name)?;
            }
            Act::Scroll { part } => {
                let (part, element) = self.find_any(&before, part)?;
                self.mark(Some(&element));
                meant = Some(part.id);
                self.scroll_to(&element)?;
                scrolled_to = Some(element);
            }
            Act::Key { key } => {
                self.mark(None);
                blind = matches!(key, Key::Space | Key::Enter)
                    && before.parts.iter().any(|p| p.focused && p.doubtful);
                meant = before.parts.iter().rfind(|p| p.focused).map(|p| p.id);
                self.agreed(match key {
                    Key::Enter => weighty::enter(&before),
                    Key::Delete => weighty::delete(&before),
                    Key::Space => meant.and_then(|id| weighty::press(&before, id)),
                    _ => None,
                })?;
                self.lead_to_window()?;
                self.key(*key)?;
            }
            Act::Choose { part, option } => {
                let (part, element) = self.find(&before, part, |p| p.pressable)?;
                self.mark(Some(&element));
                meant = Some(part.id);
                self.agreed_by_name(Some(option))?;
                self.choose(&before, &part, &element, option)?;
                // A menu of commands shows no choice of its own.
                aim = part.value.is_some().then(|| Aim::whole(part, option));
            }
            Act::Menu { path } => {
                self.mark(None);
                self.agreed_by_name(path.last())?;
                self.menu(path)?;
            }
        }
        let (mut report, after) = self.settle(&before);
        // A page nobody can see stands still: what it shows says nothing about the act.
        let unseen = || {
            after.as_ref().is_some_and(|look| look.covered)
                || !peek::windows().iter().any(|w| w.owner == self.pid)
        };
        if report.outcome == Outcome::NothingChanged && (self.unsure.get() || unseen()) {
            report.outcome = Outcome::Unknown;
        }
        report.focus = after.as_ref().and_then(|after| {
            let focus = |look: &Look| look.parts.iter().rfind(|p| p.focused).cloned();
            focus(after).filter(|now| focus(&before).is_none_or(|was| was.id != now.id))
        });
        report.asked = match (aim, &after) {
            // Pressed, and it reads as before: the app does not tell what it did.
            // Pressing again could undo it.
            (Some(aim), Some(after)) if aim.pressed_in_vain(after) => {
                self.mute.insert(aim.part.id, aim.part.value);
                Asked::Unknown
            }
            (Some(aim), Some(after)) => aim.met_by(after),
            (Some(_), None) => Asked::Unknown,
            (None, _) if let Some((list, rows)) = &chosen => {
                match ax::value(list, "AXSelectedRows").map(|v| ax::elements(&v)) {
                    Ok(now) if now.len() == rows.len() && rows.iter().all(|r| now.contains(r)) => {
                        Asked::So
                    }
                    _ => Asked::Unknown,
                }
            }
            (None, _) if let Some(part) = &scrolled_to => match reach::in_sight(part) {
                true => Asked::So,
                false => Asked::Unknown,
            },
            (None, _) if blind => Asked::Unknown,
            (None, _) => Asked::NoEnd,
        };
        report.came_forward = self.came_forward;
        report.took_ms = started.elapsed().as_millis() as u64;
        let meant = meant.filter(|_| !several);
        self.remember_window(meant);
        self.note(act, meant, before, &report, after.as_ref());
        if let Some(after) = &after {
            self.known.remember(after);
        }
        self.after = after;
        Ok(report)
    }

    /// The one that was worked in last, as long as nothing has come before the others since.
    /// None if it is the foremost one, which gets keys and commands anyway. Not every app
    /// tells that of a dialog.
    pub(super) fn worked_window(&self) -> Option<&Element> {
        let (window, foremost) = self.worked.as_ref()?;
        let behind = self.number_of(window) != Some(*foremost as isize);
        (behind && foremost_window(self.pid)?.number == *foremost).then_some(window)
    }

    /// Keys and the commands of the menu bar go to the key window, whichever that is. So the
    /// one that was worked in has to be that, before the look that tells where the focus is.
    fn lead_into_window(&mut self, act: &Act) {
        self.goes_to = None;
        let to_the_key_one = matches!(act, Act::Menu { .. } | Act::Key { .. });
        let Some(window) = self.worked_window().filter(|_| to_the_key_one) else {
            return;
        };
        if ax::is_key(&self.app, window) != Some(false) || self.in_front() {
            return;
        }
        self.goes_to = self.number_of(window);
        let (person, meant) = (self.persons_app.as_ref(), self.goes_to);
        if meant.is_some() {
            match &mut self.staying {
                Some(awake) => awake.again(self.menu_was_open, person, meant),
                none => *none = Awake::new(self.pid, person, meant),
            }
        }
    }

    /// Its number, which no app tells: it is the one with the same frame.
    fn number_of(&self, window: &Element) -> Option<isize> {
        let frame = ax::frame(window)?;
        let same = |(x, y, w, h): (f64, f64, f64, f64)| {
            let gaps = [x - frame.0, y - frame.1, w - frame.2, h - frame.3];
            gaps.iter().all(|gap| gap.abs() < 1.0)
        };
        let told = ax::elements(&*ax::value(&self.app, "AXWindows").ok()?);
        let told = told.iter().filter(|w| ax::frame(w).is_some_and(same));
        let told: Vec<&Element> = told.collect();
        let ours = peek::windows().into_iter().filter(|w| {
            w.owner == self.pid && w.seen && same((w.frame.x, w.frame.y, w.frame.w, w.frame.h))
        });
        let ours: Vec<_> = ours.collect();
        // Papers opened one after another can lie exactly on each other. Both lists go from
        // the front to the back.
        let nth = told.iter().position(|w| *w == window)?;
        (told.len() == ours.len()).then(|| ours[nth].number as isize)
    }

    fn remember_window(&mut self, meant: Option<u32>) {
        let foremost = foremost_window(self.pid).map(|w| w.number);
        let part = meant.and_then(|id| self.parts.get(&id));
        self.worked = match part {
            Some(part) => window_around(part).zip(foremost),
            // A command can bring another window, and that is the one meant from there on.
            None => self.worked.take().filter(|(window, before)| {
                foremost == Some(*before) && ax::is_key(&self.app, window) != Some(false)
            }),
        };
    }

    /// Asked right before anything goes to the app. Finding the part takes time too.
    pub(super) fn last_word(&self) -> Result<(), Refusal> {
        // Told first and asked then, so that no stop falls between the two.
        let before = self.sent.swap(true, Ordering::SeqCst);
        let go = match self.borrowing && !self.halt.load(Ordering::SeqCst) {
            true => Ok(()),
            false => self.may_go_on(),
        };
        if go.is_ok() && !before {
            let (pid, at, now) = (self.pid, None, true);
            marks::tell(self.marks.as_ref(), Doing { pid, at, now });
        }
        go.inspect_err(|_| self.sent.store(before, Ordering::SeqCst))
    }

    pub(super) fn send(&self, element: &Element, action: &str) -> Result<(), Refusal> {
        self.last_word()?;
        self.sent(ax::perform(element, action, PRESS_ANSWER_WITHIN))
    }

    /// After an error that does not say that nothing was done, only the next look tells.
    pub(super) fn sent(&self, result: Result<(), AXError>) -> Result<(), Refusal> {
        let Err(error) = result else { return Ok(()) };
        if let Some(refusal) = ax::never_sent(error) {
            return Err(refusal);
        }
        self.unsure.set(true);
        Ok(())
    }

    /// Whether an act may start: nobody has called the hand off, and the person does not
    /// use the app.
    fn may_go_on(&self) -> Result<(), Refusal> {
        if self.halt.load(Ordering::SeqCst) {
            return Err(Refusal::CalledOff);
        }
        // Left in front by nobody's hand, an app may be worked there.
        let nobody_uses_it = || self.may_borrow_the_front && keys::hands_are_off();
        if self.leave_front_app_alone && self.in_front() && !nobody_uses_it() {
            return Err(Refusal::InFront);
        }
        Ok(())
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
        let role = role.trim_prefix("AX").to_owned();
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
        let actions = ax::actions(element);
        let pressable = !matches!(role.as_str(), "StaticText" | "ScrollBar" | "ValueIndicator")
            && actions.iter().any(|a| a == "AXPress" || a == "AXPick");
        let part = Part {
            id,
            depth,
            value: value.map(|v| if is_a_switch(&role) { on_or_off(&v) } else { v }),
            name,
            enabled: flag(ENABLED).unwrap_or(true),
            // Every cell of a native list says it has the focus.
            focused: flag(FOCUSED).unwrap_or(false) && !matches!(role.as_str(), "Cell" | "Row"),
            selected: flag(SELECTED).unwrap_or(false),
            pressable,
            selectable: is_a_row(&role) && ax::settable(element, "AXSelected"),
            offers: ax::offered(&actions),
            role,
            secret,
            doubtful: false,
            beside: None,
        };
        Ok((
            part,
            got.get(CHILDREN)
                .map(|c| ax::elements(c))
                .unwrap_or_default(),
        ))
    }

    /// Of several parts with one name, the only one that can do it is meant.
    fn find(
        &self,
        look: &Look,
        target: &Target,
        can: impl Fn(&Part) -> bool,
    ) -> Result<(Part, Element), Refusal> {
        let mut found: Vec<&Part> = match &self.meant_now(look, target)?.settled(look)? {
            Target::Id(id) => look.parts.iter().filter(|p| p.id == *id).collect(),
            Target::Named { name, role } => {
                let called = |by: fn(&Part) -> Option<&str>| -> Vec<&Part> {
                    look.parts
                        .iter()
                        .filter(|p| by(p) == Some(name))
                        .filter(|p| role.as_ref().is_none_or(|r| p.role == *r))
                        .collect()
                };
                let named = called(|p| Some(&p.name));
                if named.is_empty() {
                    called(|p| p.value.as_deref().filter(|_| p.role == "StaticText"))
                } else {
                    named
                }
            }
        };
        if found.len() > 1 && found.iter().filter(|p| can(p)).count() == 1 {
            found.retain(|p| can(p));
        }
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

    /// The part to scroll to, also one that is switched off. Of several, the text itself.
    fn find_any(&self, look: &Look, target: &Target) -> Result<(Part, Element), Refusal> {
        let mut look = look.clone();
        look.parts.iter_mut().for_each(|p| p.enabled = true);
        self.find(&look, target, |p| p.role == "StaticText")
    }

    /// A page often shows a label and beside it a control without a name. The
    /// label then stands for the first control after it.
    fn find_control(
        &self,
        look: &Look,
        target: &Target,
        to: &str,
    ) -> Result<(Part, Element), Refusal> {
        let chosen = |p: &Part| is_a_switch(&p.role) || p.role == "PopUpButton";
        let can =
            |p: &Part| words::takes_text(p) || is_a_number(&p.role) || is_a_date(p) || chosen(p);
        let found = match self.find(look, target, can) {
            Ok(found) => found,
            Err(Refusal::Ambiguous { ids }) => {
                // The label and the words in it: the last one is nearest.
                let last = ids.last().copied().ok_or(Refusal::NoSuchPart)?;
                self.find(look, &Target::Id(last), can)?
            }
            Err(refusal) => return Err(refusal),
        };
        if can(&found.0) {
            return Ok(found);
        }
        // A button is no label: what comes after it is something else.
        if found.0.pressable && found.0.role != "StaticText" {
            return Err(Refusal::CannotWrite);
        }
        let at = look.parts.iter().position(|p| p.id == found.0.id);
        let after = look.parts.iter().skip(at.unwrap_or_default() + 1);
        match after.take(MOST_PARTS_TO_CONTROL).find(|p| can(p)) {
            // Who says "off" means a box; the app may hide it, and the next
            // field is not it.
            Some(control) if matches!(to, "on" | "off") && !chosen(control) => {
                Err(Refusal::CannotWrite)
            }
            Some(control) if control.name.is_empty() || control.name == found.0.name => {
                self.find(look, &Target::Id(control.id), can)
            }
            _ => Err(Refusal::CannotWrite),
        }
    }

    fn set(
        &mut self,
        before: &Look,
        part: &Part,
        element: &Element,
        to: &str,
    ) -> Result<(), Refusal> {
        if part.doubtful {
            return Err(Refusal::Doubtful);
        }
        if part.value.as_deref() == Some(to) {
            return Ok(());
        }
        if is_a_switch(&part.role) {
            if !matches!(to, "on" | "off") {
                return Err(Refusal::only(vec!["on".into(), "off".into()]));
            }
            return self.press(part, element);
        }
        if part.role == "PopUpButton" {
            return self.choose(before, part, element, to);
        }
        if self.is_shut_list(before, part.id) {
            return self.choose_drawn(part, element, to);
        }
        if is_a_date(part) {
            return self.set_date(element, to);
        }
        if is_a_number(&part.role) {
            return self.set_number(part, element, to);
        }
        self.write(part, element, to)
    }

    /// Some fields of a page drop a text while the page is not the active one.
    fn write(&mut self, part: &Part, element: &Element, text: &str) -> Result<(), Refusal> {
        let not_taken = |r: &Result<(), Refusal>| matches!(r, Err(Refusal::NotTaken { .. }));
        // A page takes a text in its own time; other apps answer at once.
        let page = self.needs_sight || self.shows_a_page;
        let within = if page { QUIET_FOR } else { ANSWERS_AT_ONCE };
        self.last_word()?;
        let written = words::write(part, element, text, within);
        if !not_taken(&written) {
            return written;
        }
        self.awake(|hand| {
            let written = words::write(part, element, text, within);
            if !not_taken(&written) {
                return written;
            }
            if hand.last_word().is_err() {
                return written;
            }
            words::write_by_keys(hand.pid, element, text)
        })
    }

    /// Presses the part, or what it lies in: a person clicks the words on a
    /// button and the text in a row.
    pub(super) fn press_here(&mut self, part: &Part, element: &Element) -> Result<(), Refusal> {
        if part.role == "Group" && ax::is_an_entry_of_qt(element) {
            return self.click_on(element);
        }
        let mut here = element.clone();
        for step in 0..=MOST_STEPS_OUT {
            let actions = ax::actions(&here);
            // A text in a web page says it can be pressed; what it lies in does it.
            let only_text = step == 0 && part.role == "StaticText";
            if !only_text {
                if actions.iter().any(|a| a == "AXScrollToVisible") {
                    let _ = ax::perform(&here, "AXScrollToVisible", ANSWER_WITHIN);
                }
                for action in ["AXPress", "AXPick", "AXConfirm"] {
                    if actions.iter().any(|a| a == action) {
                        self.send(&here, action)?;
                        // The system lights the entry up, closes the menu and
                        // only then runs the command.
                        // An entry that a page draws may as well stay.
                        if part.role == "MenuItem" && actions.iter().any(|a| a == "AXPick") {
                            self.wait_until_gone(part.id);
                        }
                        return Ok(());
                    }
                }
                // A row of a native list is not pressed but selected.
                if is_a_row(&ax::role(&here)) && ax::settable(&here, "AXSelected") {
                    self.last_word()?;
                    return self.sent(ax::select(&here));
                }
            }
            match ax::around(&here) {
                Some((outer, role)) if !is_a_frame(&role) => here = outer,
                _ => break,
            }
        }
        // Nothing around it takes a press, so the text's own word counts.
        if part.role == "StaticText" && ax::actions(element).iter().any(|a| a == "AXPress") {
            return self.send(element, "AXPress");
        }
        // Drawn by the app for a pointer alone.
        self.click_on(element)
    }

    fn click_on(&mut self, element: &Element) -> Result<(), Refusal> {
        if ax::is_gone(element) {
            return Err(Refusal::NoSuchPart);
        }
        let (x, y, w, h) = ax::frame(element).ok_or(Refusal::CannotPress)?;
        let middle = (x + w / 2.0, y + h / 2.0);
        // Something else of the app may lie over it by now and would take the click.
        let there = ax::lies_at(&self.app, middle).ok_or(Refusal::CannotPress)?;
        // An app that makes its parts anew at each question hands over another one in its place.
        let same = |a: &Element, b: &Element| {
            ax::is_an_entry_of_qt(a) && ax::is_an_entry_of_qt(b) && ax::frame(a) == ax::frame(b)
        };
        if !lies_in(&there, element) && !lies_in(element, &there) && !same(&there, element) {
            return Err(Refusal::CannotPress);
        }
        self.click(middle, 1)
    }

    /// Clicks a point of the screen in the app's own window that lies there,
    /// whatever other windows cover it.
    fn click(&mut self, at: (f64, f64), times: isize) -> Result<(), Refusal> {
        let windows = peek::windows().into_iter();
        let window = windows
            .filter(|w| w.owner == self.pid)
            .find(|w| w.frame.holds(at));
        let window = window.ok_or(Refusal::CannotPress)?;
        let at = (at.0 - window.frame.x, at.1 - window.frame.y);
        self.last_word()?;
        self.awake(|hand| awake::click(hand.pid, window.number as isize, at, times));
        Ok(())
    }

    pub(super) fn press(&mut self, part: &Part, element: &Element) -> Result<(), Refusal> {
        // Only the system's own menus have entries that can be picked.
        let of_a_menu =
            part.role == "MenuItem" && ax::actions(element).iter().any(|a| a == "AXPick");
        // Waking the app now would shut the menu.
        if of_a_menu && self.may_borrow_the_front && keys::hands_are_off() {
            return self.with_the_front(|hand| hand.press_here(part, element));
        }
        self.press_here(part, element)
    }

    /// One that no text can be written into. A page has lists of its own kind.
    fn is_shut_list(&self, look: &Look, id: u32) -> bool {
        let settable = |e: &Element| ax::settable(e, "AXValue");
        !self.shows_a_page
            && look
                .parts
                .iter()
                .any(|p| p.id == id && p.role == "ComboBox")
            && (!choices(look, id).is_empty() || !peek::opened_by(self.pid).is_empty())
            && !self.parts.get(&id).is_none_or(settable)
    }

    /// A list as Qt makes it: it tells entries while it is shut, not always all of them, and
    /// answers "done" to a press on one without doing it. It opens as a small window above all
    /// others, and there an entry is picked by the pointer. What it then shows tells whether
    /// it was.
    fn choose_drawn(
        &mut self,
        part: &Part,
        element: &Element,
        option: &str,
    ) -> Result<(), Refusal> {
        let look = self.see()?;
        let told = choices(&look, part.id).into_iter();
        let told: Vec<String> = told.map(|p| p.name.clone()).collect();
        if told.iter().filter(|name| *name == option).count() > 1 {
            // Which of them is meant only the person knows.
            return Err(Refusal::CannotPress);
        }
        if peek::opened_by(self.pid).is_empty() {
            self.send(element, "AXPress")?;
        }
        let picked = self.pick_in_opened(option, told);
        // Left open it would lie over the person's windows.
        if picked.is_err() && !peek::opened_by(self.pid).is_empty() {
            let _ = keys::press(self.pid, Key::Escape);
        }
        picked?;
        self.shows_choice(part, option)
    }

    fn pick_in_opened(&mut self, option: &str, told: Vec<String>) -> Result<(), Refusal> {
        let started = Instant::now();
        let mut last = None;
        while started.elapsed() < MENU_OPENS_WITHIN {
            sleep(BETWEEN_LOOKS);
            let opened = peek::opened_by(self.pid);
            let [window] = &opened[..] else { continue };
            // It may still be growing.
            if last.replace(window.frame) != Some(window.frame) {
                continue;
            }
            let at = if told.iter().any(|name| name == option) {
                let look = self.see()?;
                let called = |p: &&Part| p.role == "StaticText" && p.name == option;
                let entries = look.parts.iter().filter(called);
                let middles = entries.filter_map(|p| {
                    let (x, y, w, h) = ax::frame(self.parts.get(&p.id)?)?;
                    Some((x + w / 2.0, y + h / 2.0))
                });
                only_one(middles.filter(|at| window.frame.holds(*at)))
            } else {
                Some(read_entry(window, option, &told)?)
            };
            let Some(at) = at else { continue };
            return self.click_opened(window, at);
        }
        Err(Refusal::CannotPress)
    }

    fn click_opened(&self, window: &peek::Window, at: (f64, f64)) -> Result<(), Refusal> {
        self.last_word()?;
        let at = (at.0 - window.frame.x, at.1 - window.frame.y);
        awake::click(self.pid, window.number as isize, at, 1);
        Ok(())
    }

    /// The small window that an entry lies in, once its list is open.
    fn opened_around(&self, part: &Part, element: &Element) -> Option<(peek::Window, (f64, f64))> {
        if self.shows_a_page || part.role != "StaticText" {
            return None;
        }
        let (x, y, w, h) = ax::frame(element)?;
        let at = (x + w / 2.0, y + h / 2.0);
        let mut opened = peek::opened_by(self.pid).into_iter();
        Some((opened.find(|window| window.frame.holds(at))?, at))
    }

    fn shows_choice(&mut self, part: &Part, option: &str) -> Result<(), Refusal> {
        let started = Instant::now();
        loop {
            sleep(BETWEEN_LOOKS);
            let look = self.see()?;
            let now = look.parts.iter().find(|p| p.id == part.id);
            // A page made for the choice may have taken the place of the list.
            let Some(now) = now else { return Ok(()) };
            let now = now.value.clone().unwrap_or_default();
            if now == option {
                return Ok(());
            }
            if started.elapsed() > QUIET_FOR {
                return Err(Refusal::NotTaken { now });
            }
        }
    }

    fn offer(&self, element: &Element, name: &str) -> Result<(), Refusal> {
        let actions = ax::actions(element);
        let Some(action) = actions.iter().find(|a| ax::spoken(a) == Some(name)) else {
            return Err(Refusal::only(ax::offered(&actions)));
        };
        self.send(element, action)
    }

    /// Enter in a native field has a call of its own; anything else is a key
    /// that goes to this app and no other.
    fn key(&self, key: Key) -> Result<(), Refusal> {
        if key == Key::Enter
            && let Some(field) = ax::value(&self.app, "AXFocusedUIElement")
                .ok()
                .and_then(|f| ax::element(&f))
            && ax::actions(&field).iter().any(|a| a == "AXConfirm")
        {
            // Only a field that does not know it gets the key: another one may have sent already.
            match self.send(&field, "AXConfirm") {
                Err(Refusal::CannotPress) => {}
                told => return told,
            }
        }
        self.last_word()?;
        keys::press(self.pid, key)
    }

    pub(super) fn wait_until_gone(&mut self, id: u32) {
        let started = Instant::now();
        while started.elapsed() < MENU_OPENS_WITHIN
            && self.see().is_ok_and(|l| l.parts.iter().any(|p| p.id == id))
        {
            sleep(BETWEEN_LOOKS);
        }
    }

    /// Looks until the app has stopped changing, and hands over the last look.
    fn settle(&mut self, before: &Look) -> (Report, Option<Look>) {
        let started = Instant::now();
        let mut last: Option<(Look, Instant)> = None;
        loop {
            sleep(BETWEEN_LOOKS);
            let waited = started.elapsed();
            let Ok(now) = self.see() else {
                if waited < LONGEST_WAIT {
                    continue;
                }
                return (report(Outcome::Unknown, Default::default(), true), None);
            };
            let change = difference(before, &now);
            let since = match &last {
                Some((look, since)) if difference(look, &now).is_empty() => *since,
                _ => Instant::now(),
            };
            // The old page has left and the new one is not there yet.
            let between = change.new.is_empty() && change.gone.len() > 3 && waited < QUIET_FOR;
            let settled = since.elapsed() >= SETTLED_FOR;
            if !change.is_empty() && !between && (settled || waited >= POINTER_STAYS) {
                self.led_to.set(None);
                self.set_out(&now);
            }
            if !change.is_empty() && !between && settled {
                return (report(Outcome::Changed, change, false), Some(now));
            }
            if change.is_empty() && waited > QUIET_FOR {
                return (report(Outcome::NothingChanged, change, false), Some(now));
            }
            if waited > LONGEST_WAIT {
                return (report(Outcome::Changed, change, true), Some(now));
            }
            last = Some((now, since));
        }
    }
}

impl Aim {
    fn whole(part: Part, end: &str) -> Self {
        Self {
            part,
            end: end.into(),
            behind: false,
        }
    }

    fn pressed_in_vain(&self, look: &Look) -> bool {
        is_a_switch(&self.part.role)
            && self.part.value.as_ref() != Some(&self.end)
            && look
                .parts
                .iter()
                .any(|p| p.id == self.part.id && p.value == self.part.value)
    }

    /// Reads the part in the last look. A page that drew itself anew has it
    /// under another number, but then its name must be its own.
    fn met_by(&self, look: &Look) -> Asked {
        let same = |p: &&Part| p.role == self.part.role && p.name == self.part.name;
        let mut alike = look.parts.iter().filter(same);
        let found = match look.parts.iter().find(|p| p.id == self.part.id) {
            None if self.part.name.is_empty() => None,
            None => alike.next().filter(|_| alike.next().is_none()),
            found => found,
        };
        let Some(now) = found.filter(|p| !p.doubtful).and_then(|p| p.value.as_ref()) else {
            return Asked::Unknown;
        };
        let (is, end) = (now.trim_end(), self.end.trim_end());
        let same = is_a_number(&self.part.role) && same_number(is, end)
            || is_a_date(&self.part) && dates::holds(is, end);
        if same || is == end || self.behind && is.ends_with(end) {
            Asked::So
        } else {
            Asked::NotSo { now: now.clone() }
        }
    }
}

fn report(outcome: Outcome, change: crate::Change, still_changing: bool) -> Report {
    Report {
        outcome,
        asked: Asked::NoEnd,
        change,
        focus: None,
        still_changing,
        came_forward: false,
        took_ms: 0,
    }
}

/// Whether `inner` is `outer` or somewhere in it.
fn lies_in(inner: &Element, outer: &Element) -> bool {
    let mut here = Some(inner.clone());
    for _ in 0..DEEPEST {
        match here {
            Some(one) if one == *outer => return true,
            Some(one) => here = ax::around(&one).map(|(outer, _)| outer),
            None => return false,
        }
    }
    false
}

/// None in a sheet, which takes the commands itself.
fn window_around(part: &Element) -> Option<Element> {
    let mut here = part.clone();
    loop {
        match ax::role(&here).as_str() {
            "Window" => return Some(here),
            "Sheet" | "Application" | "" => return None,
            _ => here = ax::around(&here)?.0,
        }
    }
}

fn only_one<T>(mut of: impl Iterator<Item = T>) -> Option<T> {
    of.next().filter(|_| of.next().is_none())
}

/// Where an entry stands that the app shows and does not tell.
fn read_entry(window: &peek::Window, option: &str, told: &[String]) -> Result<(f64, f64), Refusal> {
    if !picture::may_see_the_screen() {
        let why = format!(
            "there is no permission to record the screen. The app tells only {told:?} of this list, and may show more"
        );
        return Err(Refusal::CannotRead { why });
    }
    let lines = picture::read_window(window, LIST_READ_WITHIN)?;
    let meant = lines.iter().filter(|l| l.text.trim() == option);
    let middle = |l: &picture::Written| {
        let (x, y) = (l.x + l.w / 2.0, l.y + l.h / 2.0);
        (window.frame.x + x, window.frame.y + y)
    };
    only_one(meant).map(middle).ok_or_else(|| {
        let mut all = told.to_vec();
        let read = lines.iter().map(|l| l.text.trim().to_owned());
        all.extend(read.filter(|l| !told.contains(l)));
        Refusal::only(all)
    })
}

/// The entries that a list tells while it is shut.
fn choices(look: &Look, id: u32) -> Vec<&Part> {
    let mut parts = look.parts.iter().skip_while(|p| p.id != id);
    let Some(list) = parts.next().filter(|p| p.role == "ComboBox") else {
        return Vec::new();
    };
    let inner = parts.take_while(|p| p.depth > list.depth);
    inner
        .filter(|p| p.role == "StaticText" && !p.name.is_empty())
        .collect()
}

/// The list that this is an entry of.
fn way_in(look: &Look, id: u32) -> Option<&Part> {
    let lists = look.parts.iter().filter(|p| p.role == "ComboBox");
    { lists }.find(|list| choices(look, list.id).iter().any(|p| p.id == id))
}

/// A list of Qt gives what is chosen as its name, and a name is for what never changes. It
/// need not be among the entries, for not all of them are told.
fn tell_what_is_chosen(look: &mut Look) {
    // The lists of a page have names of their own.
    if look.parts.iter().any(|p| p.role == "WebArea") {
        return;
    }
    // While it is open its entries lie in no window.
    let is_open = |name: &str| {
        let mut parts = look.parts.iter();
        parts.any(|p| p.depth == 0 && p.role == "StaticText" && p.name == name)
    };
    let chosen = |p: &&Part| {
        p.role == "ComboBox"
            && p.value.is_none()
            && (!choices(look, p.id).is_empty() || is_open(&p.name))
    };
    let chosen: Vec<u32> = look.parts.iter().filter(chosen).map(|p| p.id).collect();
    for part in look.parts.iter_mut().filter(|p| chosen.contains(&p.id)) {
        part.value = Some(std::mem::take(&mut part.name));
    }
}

/// Looks once for nobody, so that the app has its page ready when it is needed.
/// Chromium takes about two seconds for that, once, and begins with the first look.
/// No window is moved.
pub fn wake(pid: i32) {
    if let Ok(mut hand) = Hand::on(pid) {
        hand.may_move_the_window = false;
        let _ = hand.look();
    }
}

fn ask_for_the_page(app: &Element) -> Result<(), AXError> {
    ax::set_true(app, "AXManualAccessibility")
}

fn is_a_date(part: &Part) -> bool {
    part.role == "DateTimeArea"
}

fn is_a_row(role: &str) -> bool {
    matches!(role, "Row" | "Cell")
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

/// Windows that show nothing but their own frame.
fn bare_windows(look: &Look) -> Vec<u32> {
    let mut bare = Vec::new();
    let mut title = "";
    for part in &look.parts {
        if part.role == "Window" {
            title = &part.name;
            bare.push(part.id);
        } else if part.role == "StaticText" && part.value.as_deref() == Some(title) {
            // The title in the frame.
        } else if !matches!(
            part.role.as_str(),
            "Button" | "Group" | "ScrollArea" | "SplitGroup"
        ) {
            bare.pop();
        }
    }
    bare
}

/// Pressing a text must not press the page or the window it lies in.
fn is_a_frame(role: &str) -> bool {
    matches!(
        role,
        "Window"
            | "WebArea"
            | "Application"
            | "Sheet"
            | "Dialog"
            | "Table"
            | "Outline"
            | "List"
            | "TextArea"
            | "TextField"
    )
}

fn can_be_pressed(part: &Part) -> bool {
    part.pressable || part.selectable
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(parts: &[(u32, u16, &str, &str)]) -> Look {
        let part = |&(id, depth, role, name): &(u32, u16, &str, &str)| Part {
            id,
            depth,
            role: role.into(),
            name: name.into(),
            ..Part::default()
        };
        Look {
            parts: parts.iter().map(part).collect(),
            ..Look::default()
        }
    }

    fn told(mut look: Look) -> (String, Option<String>) {
        tell_what_is_chosen(&mut look);
        let list = look.parts.into_iter().find(|p| p.role == "ComboBox");
        list.map(|p| (p.name, p.value)).unwrap()
    }

    #[test]
    fn what_a_list_shows_is_its_value_and_no_name() {
        let shut = [
            (1, 0, "Window", "Shop"),
            (2, 1, "ComboBox", "stock"),
            (3, 2, "List", ""),
            (4, 3, "StaticText", "orders"),
            (5, 1, "StaticText", "Total"),
        ];
        let names = |look: &Look| choices(look, 2).iter().map(|p| p.id).collect::<Vec<_>>();
        assert_eq!(names(&look(&shut)), [4]);
        // Also when it is none of the entries that the app tells.
        assert_eq!(told(look(&shut)), (String::new(), Some("stock".into())));
        let open = [
            (6, 0, "StaticText", "stock"),
            (1, 0, "Window", "Shop"),
            (2, 1, "ComboBox", "stock"),
        ];
        assert_eq!(told(look(&open)), (String::new(), Some("stock".into())));
        // One without entries is a field with a name, and so is each on a page.
        assert_eq!(told(look(&open[1..])), ("stock".into(), None));
        let mut page = shut.to_vec();
        page.push((9, 0, "WebArea", ""));
        assert_eq!(told(look(&page)), ("stock".into(), None));
    }
}
