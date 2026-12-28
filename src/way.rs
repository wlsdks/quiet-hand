//! A way that led to the goal once, kept so that it can be gone again without a
//! model. It names parts by what a person reads, never by a number or a place,
//! and stops at the first thing that is not as it was.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Act, Change, Look, Part, Target, model::is_a_switch};

/// Around a part. More words than these are a page, not the part's surroundings.
const MOST_WORDS: usize = 12;
/// What a press opens is compared word by word up to this many new parts.
const MOST_NEW: usize = 14;
const OPEN: &str = "{{";
const CLOSE: &str = "}}";

/// How a part is known again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    pub role: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// What a plain text reads.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The words in the same row, or in the smallest frame that holds others.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<String>,
    /// The text before a part without a name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// Where it stands, if it has no name and nothing above tells it from others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap: Option<Gap>,
}

/// The place of a nameless part between two that can be read. One more or one less
/// of its kind there, and it is no longer known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gap {
    pub before: String,
    pub behind: String,
    pub nth: usize,
    pub of: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub act: Act,
    /// The part the act means. The act's own target is only for people.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Mark>,
    /// The rows that were selected, for an act that works on them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<Vec<Vec<String>>>,
    /// The part was selected afterwards.
    #[serde(default)]
    pub selects: bool,
    /// Something was seen to change.
    #[serde(default)]
    pub changes: bool,
    /// The app showed the part as asked.
    #[serde(default)]
    pub as_asked: bool,
    /// What a dialog or another small thing that came up says.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opens: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Way {
    pub version: u32,
    /// The bundle identifier of the app.
    pub app: String,
    pub goal: String,
    pub blanks: Vec<String>,
    pub steps: Vec<Step>,
    /// What the app shows once the goal is reached.
    pub proof: Vec<Proof>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proof {
    #[serde(flatten)]
    pub part: Mark,
    /// The value of a field or a switch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// It is the proof that this is no longer there.
    #[serde(default)]
    pub gone: bool,
}

/// What to keep of what was done.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Keep {
    pub goal: String,
    /// The step the job began with. What was done before it was something else.
    #[serde(default)]
    pub from: Option<usize>,
    /// Blanks whose value is meant wherever it was typed. Otherwise a value that was
    /// typed in two steps is refused: "2" can be an amount and a rank.
    #[serde(default)]
    pub everywhere: Vec<String>,
    /// The steps that were needed, in their order. None named means all.
    #[serde(default)]
    pub steps: Vec<usize>,
    /// Parts that prove the goal, as the app shows them now.
    pub shows: Vec<Target>,
    /// Texts that are no longer there.
    #[serde(default)]
    pub gone: Vec<String>,
    /// The values that will be others next time, by a name for each.
    #[serde(default)]
    pub blanks: BTreeMap<String, String>,
}

/// Why a way cannot be kept, or was not gone to its end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Stop {
    NoSuchStep {
        step: usize,
    },
    /// A point of a picture says nothing about what lies there next time.
    OnlyAPoint {
        step: usize,
    },
    /// Nothing that can be read tells the part from others like it.
    NotTellable {
        step: usize,
    },
    /// Its part was only there because of steps that were left out.
    LeftOut {
        step: usize,
    },
    /// The app did not tell whether this step did what was asked.
    NotSure {
        step: usize,
    },
    NoProof,
    /// It was there before the first step and proves nothing.
    ProofNotNew,
    ProofNotThere {
        proof: Box<Mark>,
    },
    /// A value for a blank does not occur in the way, or a blank has no value.
    Blank {
        name: String,
    },
    AnotherApp {
        app: String,
    },
    Unreadable,
    PartNotThere {
        step: usize,
        part: Box<Mark>,
    },
    SeveralParts {
        step: usize,
        part: Box<Mark>,
    },
    AnotherSelection {
        step: usize,
        now: Vec<Vec<String>>,
    },
    /// The first steps are no longer known, so nobody can say that these are all.
    Forgotten {
        known: usize,
    },
    /// The value of this blank was typed in several steps.
    TypedTwice {
        name: String,
        steps: Vec<usize>,
    },
    /// Somebody called it off.
    Halted {
        step: usize,
    },
    /// The app's own focus is elsewhere, so a key would go there.
    AnotherFocus {
        step: usize,
    },
    NothingChanged {
        step: usize,
    },
    NotAsAsked {
        step: usize,
    },
    /// Something else came up than the first time.
    Unexpected {
        step: usize,
        now: Vec<String>,
    },
    Refused {
        step: usize,
        told: String,
    },
}

fn end_of(look: &Look, at: usize) -> usize {
    let depth = look.parts[at].depth;
    let inner = look.parts[at + 1..].iter();
    at + 1 + inner.take_while(|p| p.depth > depth).count()
}

fn around(look: &Look, at: usize) -> Option<usize> {
    let depth = look.parts[at].depth;
    (0..at).rev().find(|&i| look.parts[i].depth < depth)
}

/// What a person reads on the part itself. What stands in a field or on a switch
/// is left out: it changes while the part stays the same.
fn word(part: &Part) -> Option<&str> {
    let text = match part.role.as_str() {
        "StaticText" => part.value.as_deref().or(Some(&part.name)),
        _ => Some(part.name.as_str()),
    };
    text.map(str::trim).filter(|t| !t.is_empty())
}

/// What an act puts into the app.
fn typed(act: &Act) -> Option<&str> {
    match act {
        Act::Write { text, .. } | Act::Append { text, .. } | Act::Set { to: text, .. } => {
            Some(text)
        }
        Act::Choose { option, .. } => Some(option),
        _ => None,
    }
}

pub(crate) fn texts_of(parts: &[Part]) -> Vec<String> {
    let texts = parts.iter().filter_map(word);
    texts.take(MOST_WORDS).map(Into::into).collect()
}

fn words(look: &Look, from: usize, to: usize) -> Vec<String> {
    let mut words: Vec<&str> = look.parts[from..to].iter().filter_map(word).collect();
    words.dedup();
    words.into_iter().map(Into::into).collect()
}

/// Texts, not the names of other controls: which of those are there changes with what
/// can be done at the moment. Neither what a list holds.
fn texts_beside(look: &Look, from: usize, to: usize) -> Vec<String> {
    let mut texts = Vec::new();
    let mut at = from;
    while at < to {
        if at > from && is_a_row(&look.parts[at]) {
            at = end_of(look, at);
            continue;
        }
        texts.extend(word(&look.parts[at]).filter(|_| is_a_text(&look.parts[at])));
        at += 1;
    }
    texts.dedup();
    texts.into_iter().map(Into::into).collect()
}

fn is_a_text(part: &Part) -> bool {
    matches!(part.role.as_str(), "StaticText" | "Heading")
}

fn is_a_row(part: &Part) -> bool {
    matches!(part.role.as_str(), "Row" | "Cell")
}

fn surroundings(look: &Look, at: usize) -> Vec<String> {
    let mut here = at;
    let own = texts_beside(look, at, end_of(look, at));
    // A row and what it holds are one thing for the person.
    let mut row = None;
    while let Some(outer) = around(look, here) {
        let role = look.parts[outer].role.as_str();
        if matches!(role, "Window" | "WebArea" | "Table" | "Outline" | "List") {
            break;
        }
        if is_a_row(&look.parts[outer]) {
            row = Some(outer);
        }
        here = outer;
    }
    if is_a_row(&look.parts[at]) || row.is_some() {
        let row = row.unwrap_or(at);
        return words(look, row, end_of(look, row));
    }
    here = at;
    while let Some(outer) = around(look, here) {
        if matches!(look.parts[outer].role.as_str(), "Window" | "WebArea") {
            break;
        }
        let to = end_of(look, outer);
        if words(look, outer, to).len() > MOST_WORDS {
            break;
        }
        let around = texts_beside(look, outer, to);
        if around.len() > own.len() {
            return around;
        }
        here = outer;
    }
    own
}

pub(crate) fn mark(look: &Look, id: u32) -> Option<Mark> {
    let at = look.parts.iter().position(|p| p.id == id)?;
    let mut mark = mark_at(look, at);
    if word(&look.parts[at]).is_none() && marked(look, &mark).len() > 1 {
        mark.gap = Some(gap_at(look, at));
    }
    Some(mark)
}

fn mark_at(look: &Look, at: usize) -> Mark {
    let part = &look.parts[at];
    let before = look.parts[..at].iter().rev().take(4);
    let label = before.filter(|p| p.role == "StaticText").find_map(word);
    Mark {
        role: part.role.clone(),
        name: part.name.clone(),
        text: part.value.clone().filter(|_| part.role == "StaticText"),
        words: surroundings(look, at),
        after: label
            .filter(|_| part.name.is_empty() && part.role != "StaticText" && !is_a_row(part))
            .map(Into::into),
        gap: None,
    }
}

fn gap_at(look: &Look, at: usize) -> Gap {
    let role = &look.parts[at].role;
    let (before, behind) = (look.parts[..at].iter().rev(), look.parts[at + 1..].iter());
    let like = |p: &&Part| p.role == *role && word(p).is_none();
    // "Notes*" has something to save and is the same tab.
    let name = |p| word(p).map(|w| w.trim_end_matches('*'));
    let nth = before.clone().take_while(|p| word(p).is_none());
    let nth = nth.filter(like).count() + 1;
    let later = behind.clone().take_while(|p| word(p).is_none());
    Gap {
        before: before.clone().find_map(name).unwrap_or_default().into(),
        behind: behind.clone().find_map(name).unwrap_or_default().into(),
        nth,
        of: nth + later.filter(like).count(),
    }
}

/// The parts that are known by this mark: one, or the way must stop.
pub(crate) fn marked(look: &Look, mark: &Mark) -> Vec<u32> {
    let alike = |p: &Part| p.role == mark.role && p.name == mark.name;
    let candidates = look.parts.iter().enumerate().filter(|(_, p)| alike(p));
    let same = candidates.filter(|(at, _)| {
        let gap = mark.gap.as_ref();
        let mut found = mark_at(look, *at);
        found.gap = gap.map(|_| gap_at(look, *at));
        found == *mark
    });
    same.map(|(_, p)| p.id).collect()
}

pub(crate) fn selected_rows(look: &Look) -> Vec<Vec<String>> {
    let rows = look.parts.iter().enumerate();
    let chosen = rows.filter(|(_, p)| p.selected && p.role == "Row");
    chosen
        .map(|(at, _)| words(look, at, end_of(look, at)))
        .filter(|w| !w.is_empty())
        .collect()
}

/// A button, a key or a command works on what is selected; a row, a field or a
/// switch is meant by itself.
pub(crate) fn works_on_the_selection(act: &Act, part: Option<&Part>) -> bool {
    match act {
        Act::Menu { .. } | Act::Key { .. } => true,
        Act::Press { .. } => {
            part.is_some_and(|p| matches!(p.role.as_str(), "Button" | "MenuItem" | "MenuButton"))
        }
        _ => false,
    }
}

/// What came up, if it is small enough to be a question and not a page.
pub(crate) fn opened(change: &Change) -> Vec<String> {
    let new: Vec<&Part> = change.new.iter().filter(|p| word(p).is_some()).collect();
    let window = |p: &&&Part| matches!(p.role.as_str(), "Window" | "Sheet" | "Dialog");
    // Controls alone are another page of the app, not a question.
    let asks = new.iter().any(|p| is_a_text(p) || window(&p))
        && new.iter().any(|p| p.pressable && !is_a_switch(&p.role));
    if new.len() <= MOST_NEW && asks {
        new.iter().filter_map(|p| word(p)).map(Into::into).collect()
    } else {
        // Of a large window its name alone.
        let windows = new.iter().filter(window);
        windows.filter_map(|p| word(p)).map(Into::into).collect()
    }
}

/// The names of the windows that came up. One without a name counts too.
pub(crate) fn new_windows(change: &Change) -> Vec<String> {
    let new = change.new.iter();
    let windows = new.filter(|p| matches!(p.role.as_str(), "Window" | "Sheet" | "Dialog"));
    windows
        .map(|p| word(p).unwrap_or_default().to_owned())
        .collect()
}

/// Whether the app shows these in this order. Two buttons that have changed places
/// are another question.
pub(crate) fn reads(look: &Look, texts: &[String]) -> bool {
    let mut shown = look.parts.iter().filter_map(word);
    texts.iter().all(|t| shown.any(|w| w == t))
}

/// The one part a proof names: by its number, its name, or what it reads.
pub(crate) fn meant<'a>(look: &'a Look, target: &Target) -> Option<&'a Part> {
    let target = &target.settled(look).ok()?;
    let mut found = look.parts.iter().filter(|p| match target {
        Target::Id(id) => p.id == *id,
        Target::Named { name, role } => {
            word(p) == Some(name.trim()) && role.as_ref().is_none_or(|r| p.role == *r)
        }
    });
    let first = found.next()?;
    // A cell, the text in it and a button with its label read the same.
    let deepest = found.try_fold(first, |a, b| (b.depth > a.depth).then_some(b));
    deepest.or_else(|| matches!(target, Target::Id(_)).then_some(first))
}

pub(crate) fn named(target: &Target) -> Mark {
    match target {
        Target::Id(id) => Mark {
            name: format!("part {id}"),
            ..Mark::default()
        },
        Target::Named { name, .. } => Mark {
            name: name.clone(),
            ..Mark::default()
        },
    }
}

/// An act that was done, as the hand remembers it.
#[derive(Clone, Debug)]
pub(crate) struct Done {
    pub step: Step,
    /// The mark fits this part alone.
    pub tellable: bool,
    pub sure: bool,
    /// What the app showed before it.
    pub before: Look,
}

impl Done {
    pub fn told(&self) -> String {
        let act = serde_json::to_value(&self.step.act).unwrap_or_default();
        let what = act["act"].as_str().unwrap_or_default().to_owned();
        let part = self.step.part.as_ref().map(|m| {
            let name = m.text.as_ref().unwrap_or(&m.name);
            format!(" {} {name:?}", m.role)
        });
        let mut rest = act.as_object().cloned().unwrap_or_default();
        rest.remove("act");
        rest.remove("part");
        let rest: Vec<String> = rest.iter().map(|(k, v)| format!(" {k} {v}")).collect();
        format!("{what}{}{}", part.unwrap_or_default(), rest.concat())
    }
}

/// Makes a way of the steps to keep, all if none are named. The first one still known
/// comes after `earlier` others that do not count.
pub(crate) fn keep(
    app: String,
    keep: &Keep,
    done: &[&Done],
    earlier: usize,
    proof: Vec<Proof>,
) -> Result<Way, Stop> {
    // That something is gone is also true on any other page.
    if proof.iter().all(|p| p.gone) {
        return Err(Stop::NoProof);
    }
    let all: Vec<usize> = (1..=done.len()).map(|n| n + earlier).collect();
    let mut kept = Vec::new();
    let mut next = 0;
    for &step in if keep.steps.is_empty() {
        &all
    } else {
        &keep.steps
    } {
        let at = step.checked_sub(earlier + 1);
        let (at, one) = at
            .and_then(|at| Some((at, done.get(at)?)))
            .ok_or(Stop::NoSuchStep { step })?;
        if matches!(one.step.act, Act::PressAt { .. } | Act::DragAt { .. }) {
            return Err(Stop::OnlyAPoint { step });
        }
        if !one.tellable {
            return Err(Stop::NotTellable { step });
        }
        if !one.sure {
            return Err(Stop::NotSure { step });
        }
        if kept.is_empty() && proof.iter().all(|p| proven(&one.before, p)) {
            return Err(Stop::ProofNotNew);
        }
        // What the app showed when this step would come next.
        let then = done.get(next).filter(|_| next < at);
        if let (Some(then), Some(mark)) = (then, &one.step.part)
            && marked(&then.before, mark).is_empty()
        {
            return Err(Stop::LeftOut { step });
        }
        next = at + 1;
        kept.push(one.step.clone());
    }
    if kept.is_empty() {
        return Err(Stop::NoSuchStep { step: 1 });
    }
    let way = Way {
        version: 1,
        app,
        goal: keep.goal.clone(),
        blanks: Vec::new(),
        steps: kept,
        proof,
    };
    way.with_blanks(&keep.blanks, &keep.everywhere)
}

impl Way {
    /// Puts a named blank wherever one of the values stands.
    fn with_blanks(
        self,
        blanks: &BTreeMap<String, String>,
        everywhere: &[String],
    ) -> Result<Self, Stop> {
        for (name, value) in blanks.iter().filter(|(n, _)| !everywhere.contains(n)) {
            let holds = |t: &str| t == value || put_inside(t, value, OPEN) != t;
            let steps = self.steps.iter().enumerate();
            let typed = steps.filter(|(_, s)| typed(&s.act).is_some_and(holds));
            let steps: Vec<usize> = typed.map(|(n, _)| n + 1).collect();
            if steps.len() > 1 {
                let name = name.clone();
                return Err(Stop::TypedTwice { name, steps });
            }
        }
        let mut way = serde_json::to_value((&self.steps, &self.proof)).map_err(unreadable)?;
        if texts(&way).any(|t| t.contains(OPEN) || t.contains(CLOSE)) {
            return Err(Stop::Unreadable);
        }
        // The longest first: one value can lie inside another.
        let mut order: Vec<(&String, &String)> = blanks.iter().collect();
        order.sort_by_key(|(_, value)| std::cmp::Reverse(value.len()));
        for (name, value) in order {
            let blank = format!("{OPEN}{name}{CLOSE}");
            let mut found = false;
            change_texts(&mut way, &mut |text| {
                let new = if text == value {
                    blank.clone()
                } else {
                    outside_blanks(text, |t| put_inside(t, value, &blank))
                };
                found |= new != *text;
                *text = new;
            });
            if !found || name.is_empty() || name.contains(['{', '}']) {
                return Err(Stop::Blank { name: name.clone() });
            }
        }
        let (steps, proof) = serde_json::from_value(way).map_err(unreadable)?;
        Ok(Self {
            blanks: blanks.keys().cloned().collect(),
            steps,
            proof,
            ..self
        })
    }

    /// The way for these values. Each is put in once and never read as a blank.
    pub(crate) fn filled(&self, with: &BTreeMap<String, String>) -> Result<Self, Stop> {
        if self.version != 1 {
            return Err(Stop::Unreadable);
        }
        let odd = with.keys().find(|k| !self.blanks.contains(k));
        let open = self.blanks.iter().find(|b| !with.contains_key(*b));
        if let Some(name) = odd.or(open) {
            return Err(Stop::Blank { name: name.clone() });
        }
        let mut way = serde_json::to_value((&self.steps, &self.proof)).map_err(unreadable)?;
        change_texts(&mut way, &mut |text| *text = fill(text, with));
        let (steps, proof) = serde_json::from_value(way).map_err(unreadable)?;
        Ok(Self {
            steps,
            proof,
            ..self.clone()
        })
    }
}

fn unreadable(_: serde_json::Error) -> Stop {
    Stop::Unreadable
}

fn fill(text: &str, with: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(OPEN) {
        out.push_str(before);
        let Some((name, behind)) = after.split_once(CLOSE) else {
            break;
        };
        out.push_str(with.get(name).map_or("", String::as_str));
        rest = behind;
    }
    out + rest
}

/// Puts the blank where the value stands as a word. "art" is no part of "Start", and a
/// short number stands in "2 of 3" by chance.
fn put_inside(text: &str, value: &str, blank: &str) -> String {
    // Korean, Chinese and Japanese words have no space behind them, and two letters
    // are a word: "톱날을". One letter alone has to stand by itself.
    let dense = |c: char| c >= '\u{1100}';
    let long = value.chars().filter(|c| dense(*c)).count() > 1 || value.chars().count() > 2;
    if !long && !value.chars().any(char::is_alphabetic) {
        return text.into();
    }
    let joined = |inner: Option<char>, outer: Option<char>| {
        let (Some(inner), Some(outer)) = (inner, outer) else {
            return false;
        };
        let letters = inner.is_alphanumeric() && outer.is_alphanumeric();
        letters && !(long && (dense(inner) || dense(outer)))
    };
    let mut out = String::new();
    let mut from = 0;
    for (at, _) in text.match_indices(value) {
        let end = at + value.len();
        let before = joined(value.chars().next(), text[..at].chars().next_back());
        let behind = joined(value.chars().next_back(), text[end..].chars().next());
        if !before && !behind {
            out.push_str(&text[from..at]);
            out.push_str(blank);
            from = end;
        }
    }
    out + &text[from..]
}

/// Changes a text but for the blanks that stand in it already.
fn outside_blanks(text: &str, change: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(OPEN) {
        let Some((name, behind)) = after.split_once(CLOSE) else {
            break;
        };
        out += &change(before);
        out += &format!("{OPEN}{name}{CLOSE}");
        rest = behind;
    }
    out + &change(rest)
}

fn texts(value: &serde_json::Value) -> impl Iterator<Item = String> + use<> {
    let mut found = Vec::new();
    change_texts(&mut value.clone(), &mut |t| found.push(t.clone()));
    found.into_iter()
}

/// Every text of the way that comes from the app or goes into it; not the words
/// of this crate, such as the kind of an act or a role.
fn change_texts(value: &mut serde_json::Value, change: &mut impl FnMut(&mut String)) {
    use serde_json::Value;
    match value {
        Value::String(text) => change(text),
        Value::Array(all) => all.iter_mut().for_each(|v| change_texts(v, change)),
        Value::Object(map) => {
            for (key, v) in map.iter_mut() {
                if !matches!(key.as_str(), "act" | "role" | "key") || v.is_object() {
                    change_texts(v, change);
                }
            }
        }
        _ => {}
    }
}

/// Whether the app shows what proves that the goal is reached.
pub(crate) fn proven(look: &Look, proof: &Proof) -> bool {
    // Of a covered window it may be an old page.
    if look.covered {
        return false;
    }
    if proof.gone {
        // Nothing that reads so, whatever stands around it.
        let reads = proof.part.text.as_ref().unwrap_or(&proof.part.name);
        return !look.cut_short && !look.parts.iter().any(|p| word(p) == Some(reads.trim()));
    }
    let found = marked(look, &proof.part);
    let as_it_was = |p: &Part| !p.doubtful && (proof.value.is_none() || p.value == proof.value);
    let mut parts = look.parts.iter().filter(|p| found.contains(&p.id));
    parts.any(as_it_was)
}

/// The same act for the part a look has under this number.
pub(crate) fn aimed(act: &Act, id: Option<u32>) -> Act {
    let mut act = act.clone();
    let part = match &mut act {
        Act::Press { part }
        | Act::Write { part, .. }
        | Act::Set { part, .. }
        | Act::Mark { part, .. }
        | Act::Append { part, .. }
        | Act::MenuOf { part, .. }
        | Act::Offer { part, .. }
        | Act::Scroll { part }
        | Act::Choose { part, .. } => Some(part),
        Act::PressAt { .. }
        | Act::DragAt { .. }
        | Act::Drag { .. }
        | Act::Select { .. }
        | Act::Key { .. }
        | Act::Menu { .. } => None,
    };
    if let (Some(part), Some(id)) = (part, id) {
        *part = Target::Id(id);
    }
    act
}

impl std::fmt::Display for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let called = |m: &Mark| {
            let name = m.text.as_ref().unwrap_or(&m.name);
            match &m.words[..] {
                [] => format!("{} {name:?}", m.role),
                words => format!("{} {name:?} (beside it: {words:?})", m.role),
            }
        };
        match self {
            Self::NoSuchStep { step } => write!(f, "there is no step {step}"),
            Self::OnlyAPoint { step } => write!(
                f,
                "step {step} pressed a point of a picture; what lies there next time cannot be checked"
            ),
            Self::NotTellable { step } => write!(
                f,
                "step {step} means a part that nothing readable tells from others like it"
            ),
            Self::LeftOut { step } => write!(
                f,
                "step {step} works on a part that only a step you left out brought up; keep that one too"
            ),
            Self::NotSure { step } => {
                write!(f, "the app did not tell whether step {step} did what was asked")
            }
            Self::NoProof => f.write_str(
                "name something the app shows once the goal is reached; that something is gone is not enough alone",
            ),
            Self::ProofNotNew => {
                f.write_str("the app showed all of the proof before the first step, so it proves nothing")
            }
            Self::ProofNotThere { proof } => {
                write!(f, "the app does not show the proof: {}", called(proof))
            }
            Self::Blank { name } => write!(
                f,
                "the blank {name:?} has no value, or its value does not occur in the way"
            ),
            Self::AnotherApp { app } => write!(f, "this way belongs to another app, {app}"),
            Self::Unreadable => f.write_str("this is no way this version can read or keep"),
            Self::PartNotThere { step, part } => {
                write!(f, "step {step}: not there as it was: {}", called(part))
            }
            Self::SeveralParts { step, part } => {
                write!(f, "step {step}: there are several of {}", called(part))
            }
            Self::AnotherSelection { step, now } => {
                write!(f, "step {step}: something else is selected: {now:?}")
            }
            Self::Forgotten { known } => write!(
                f,
                "the steps before {known} are no longer known; name the ones that were needed"
            ),
            Self::TypedTwice { name, steps } => write!(
                f,
                "the value of {name:?} was typed in the kept steps {steps:?}; if it is meant in all of them, name the blank in everywhere, otherwise do it with values that differ"
            ),
            Self::Halted { step } => write!(f, "called off before step {step}"),
            Self::AnotherFocus { step } => {
                write!(f, "step {step}: the key would go to another part than before")
            }
            Self::NothingChanged { step } => write!(f, "step {step}: nothing changed this time"),
            Self::NotAsAsked { step } => write!(f, "step {step}: it is not as asked"),
            Self::Unexpected { step, now } => {
                write!(f, "step {step}: something else came up this time: {now:?}")
            }
            Self::Refused { step, told } => write!(f, "step {step}: {told}"),
        }
    }
}

impl std::error::Error for Stop {}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: u32, depth: u16, role: &str, name: &str, value: Option<&str>) -> Part {
        Part {
            id,
            depth,
            role: role.into(),
            name: name.into(),
            value: value.map(Into::into),
            enabled: true,
            pressable: role == "Button",
            ..Part::default()
        }
    }
    /// A window with one row for each tool, each with a button of the same name.
    fn list(tools: &[&str]) -> Look {
        let mut parts = vec![
            part(1, 0, "Window", "Tools", None),
            part(2, 1, "Table", "", None),
        ];
        for (n, tool) in tools.iter().enumerate() {
            let id = 10 * (n as u32 + 1);
            parts.push(part(id, 2, "Row", "", None));
            parts.push(part(id + 1, 3, "StaticText", "", Some(tool)));
            parts.push(part(id + 2, 3, "Button", "Delete", None));
        }
        Look {
            parts,
            ..Look::default()
        }
    }
    fn blanks(all: &[(&str, &str)]) -> BTreeMap<String, String> {
        let own = |(a, b): &(&str, &str)| (a.to_string(), b.to_string());
        all.iter().map(own).collect()
    }
    fn way(tool: &str) -> Way {
        let look = list(&["Drill", tool]);
        let step = Step {
            act: Act::Press {
                part: Target::Id(22),
            },
            part: mark(&look, 22),
            selected: None,
            selects: false,
            changes: true,
            as_asked: false,
            opens: vec![format!("Delete {tool}?"), "OK".into()],
        };
        let look_before = look.clone();
        let done = Done {
            step,
            tellable: true,
            sure: true,
            before: look_before,
        };
        let gone = Proof {
            part: mark(&look, 21).unwrap(),
            value: None,
            gone: true,
        };
        let there = Proof {
            part: mark(&look, 1).unwrap(),
            value: None,
            gone: false,
        };
        let of = blanks(&[("tool", tool)]);
        let keep_all = Keep {
            blanks: of,
            ..Keep::default()
        };
        keep("app".into(), &keep_all, &[&done], 0, vec![gone, there]).unwrap()
    }

    #[test]
    fn a_button_in_a_row_is_known_by_the_row() {
        let look = list(&["Drill", "Saw"]);
        let saw = mark(&look, 22).unwrap();
        assert_eq!(marked(&list(&["Saw", "Level", "Drill"]), &saw), [12]);
    }

    #[test]
    fn the_only_button_left_is_not_taken_for_the_one_that_went() {
        let saw = mark(&list(&["Saw"]), 12).unwrap();
        assert!(marked(&list(&["Drill"]), &saw).is_empty());
    }

    #[test]
    fn two_rows_that_read_alike_are_two() {
        let look = list(&["Saw", "Saw"]);
        assert_eq!(marked(&look, &mark(&look, 12).unwrap()).len(), 2);
    }

    #[test]
    fn a_blank_is_filled_in_the_row_the_dialog_and_the_proof() {
        let level = way("Saw").filled(&blanks(&[("tool", "Level")])).unwrap();
        let look = list(&["Saw", "Level"]);
        assert_eq!(marked(&look, level.steps[0].part.as_ref().unwrap()), [22]);
        assert_eq!(level.steps[0].opens[0], "Delete Level?");
        assert!(!proven(&look, &level.proof[0]));
        assert!(proven(&list(&["Saw"]), &level.proof[0]));
    }

    #[test]
    fn a_blank_without_a_value_or_an_unknown_one_stops() {
        assert!(matches!(
            way("Saw").filled(&blanks(&[])),
            Err(Stop::Blank { .. })
        ));
        let two = blanks(&[("tool", "a"), ("other", "b")]);
        assert!(matches!(way("Saw").filled(&two), Err(Stop::Blank { .. })));
    }

    #[test]
    fn a_value_is_never_read_as_a_blank() {
        let odd = way("Saw").filled(&blanks(&[("tool", "{{tool}}")])).unwrap();
        assert_eq!(odd.steps[0].opens[0], "Delete {{tool}}?");
    }

    #[test]
    fn a_way_without_a_proof_or_with_a_point_is_not_kept() {
        let none = keep(String::new(), &Keep::default(), &[], 0, vec![]);
        assert_eq!(none, Err(Stop::NoProof));
        let look_before = Look::default();
        let mut point = Done {
            step: way("Saw").steps[0].clone(),
            tellable: true,
            sure: true,
            before: look_before,
        };
        point.step.act = Act::PressAt {
            x: 1.0,
            y: 1.0,
            twice: false,
        };
        let proof = way("Saw").proof;
        let kept = keep(String::new(), &Keep::default(), &[&point], 0, proof);
        assert_eq!(kept, Err(Stop::OnlyAPoint { step: 1 }));
    }

    #[test]
    fn what_was_there_before_proves_nothing() {
        let look_before = list(&["Drill", "Saw"]);
        let window = Proof {
            part: mark(&look_before, 1).unwrap(),
            value: None,
            gone: false,
        };
        let done = Done {
            step: way("Saw").steps[0].clone(),
            tellable: true,
            sure: true,
            before: look_before,
        };
        let kept = keep(String::new(), &Keep::default(), &[&done], 0, vec![window]);
        assert_eq!(kept, Err(Stop::ProofNotNew));
    }

    #[test]
    fn a_nameless_button_is_known_by_its_place() {
        let bar = |icons: u32, title: &str| {
            let mut parts = vec![part(1, 0, "Window", "Boards", None)];
            parts.extend((2..2 + icons).map(|id| part(id, 1, "Button", "", None)));
            parts.push(part(90, 1, "Heading", title, None));
            Look {
                parts,
                ..Look::default()
            }
        };
        let gear = mark(&bar(4, "Welcome"), 4).unwrap();
        assert_eq!(marked(&bar(4, "Welcome"), &gear), [4]);
        // One icon more: which one it is cannot be told.
        assert!(marked(&bar(5, "Welcome"), &gear).is_empty());
        assert!(marked(&bar(4, "Settings"), &gear).is_empty());
    }

    #[test]
    fn another_control_beside_it_is_no_other_place_but_another_text_is() {
        let pane = |person: &str, more: bool| {
            let mut parts = vec![
                part(1, 0, "Window", "People", None),
                part(2, 1, "Group", "", None),
                part(3, 2, "Heading", person, None),
                part(4, 2, "Button", "Delete", None),
            ];
            parts.extend(more.then(|| part(5, 2, "Button", "Share", None)));
            Look {
                parts,
                ..Look::default()
            }
        };
        let delete = mark(&pane("Lena", false), 4).unwrap();
        assert_eq!(marked(&pane("Lena", true), &delete), [4]);
        assert!(marked(&pane("Omar", false), &delete).is_empty());
    }

    #[test]
    fn a_step_that_was_needed_cannot_be_left_out() {
        let page = |all: Vec<Part>| Look {
            parts: all,
            ..Look::default()
        };
        let home = page(vec![part(1, 0, "Button", "Settings", None)]);
        let settings = page(vec![part(2, 0, "Button", "Dark", None)]);
        let step = |look: &Look, id| Done {
            step: Step {
                part: mark(look, id),
                opens: vec![],
                ..way("Saw").steps[0].clone()
            },
            tellable: true,
            sure: true,
            before: look.clone(),
        };
        let done = [step(&home, 1), step(&settings, 2)];
        let after = page(vec![part(3, 0, "StaticText", "", Some("Dark is on"))]);
        let proof = || {
            vec![Proof {
                part: mark(&after, 3).unwrap(),
                value: None,
                gone: false,
            }]
        };
        let keep = |first: usize, steps: &[usize]| {
            let some = Keep {
                steps: steps.into(),
                ..Keep::default()
            };
            let done: Vec<&Done> = done[first..].iter().collect();
            keep(String::new(), &some, &done, first, proof())
        };
        assert_eq!(keep(0, &[2]), Err(Stop::LeftOut { step: 2 }));
        assert_eq!(keep(0, &[1, 2]).unwrap().steps.len(), 2);
        // Unless the job began there and the step before was something else.
        assert_eq!(keep(1, &[2]).unwrap().steps.len(), 1);
        assert_eq!(keep(1, &[1]), Err(Stop::NoSuchStep { step: 1 }));
    }

    #[test]
    fn a_way_survives_its_file() {
        let way = way("Saw");
        let file = serde_json::to_string(&way).unwrap();
        assert_eq!(serde_json::from_str::<Way>(&file).unwrap(), way);
    }

    #[test]
    fn a_short_value_is_found_as_a_word() {
        let put = |text, value| put_inside(text, value, "_");
        assert_eq!(put("Remove 톱날", "톱날"), "Remove _");
        assert_eq!(put("톱날을 지울까요?", "톱날"), "_을 지울까요?");
        assert_eq!(put("Remove PC, not PCs", "PC"), "Remove _, not PCs");
        assert_eq!(put("a cat", "a"), "_ cat");
        assert_eq!(put("톱 하나, 톱니", "톱"), "_ 하나, 톱니");
        assert_eq!(put("2 of 3", "2"), "2 of 3");
        assert_eq!(put("Hammers, Hammer", "Hammer"), "Hammers, _");
        assert_eq!(put("Start", "art"), "Start");
        assert_eq!(put("PC방 PC", "PC"), "PC방 _");
    }

    #[test]
    fn a_value_typed_twice_is_not_taken_for_one_blank() {
        let set = |part: &str, to: &str| Step {
            act: Act::Set {
                part: Target::Named {
                    name: part.into(),
                    role: None,
                },
                to: to.into(),
            },
            part: None,
            selected: None,
            selects: false,
            changes: true,
            as_asked: true,
            opens: vec![],
        };
        let way = |other: &str| Way {
            version: 1,
            app: String::new(),
            goal: String::new(),
            blanks: vec![],
            steps: vec![set("Amount", "20"), set("Rank", other)],
            proof: vec![],
        };
        let of = blanks(&[("amount", "20")]);
        let steps = vec![1, 2];
        let name = "amount".to_owned();
        assert_eq!(
            way("20").with_blanks(&of, &[]),
            Err(Stop::TypedTwice {
                name: name.clone(),
                steps
            })
        );
        assert!(way("20").with_blanks(&of, &[name]).is_ok());
        assert!(way("3").with_blanks(&of, &[]).is_ok());
    }
}
