//! Keeping a way that led to the goal, and going it again without a model.

use std::{
    collections::BTreeMap,
    sync::atomic::Ordering,
    thread::sleep,
    time::{Duration, Instant},
};

use serde::Serialize;

use super::{
    ax,
    hand::{BETWEEN_LOOKS, Hand},
};
use crate::{
    Act, Asked, Change, Keep, Look, Mark, Outcome, Proof, Refusal, Report, Step, Stop, Way,
    difference,
    way::{self, Done},
};

/// A part may still be on its way, and so may a dialog or the proof.
const COMES_WITHIN: Duration = Duration::from_secs(3);
/// Each keeps the look before it, so the oldest are dropped.
const MOST_DONE: usize = 60;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "ended", rename_all = "snake_case")]
pub enum Ended {
    /// Every step went as before and the app shows the proof.
    Reached,
    /// The app showed the proof before the first step, so nothing was done.
    AlreadySo,
    /// Every step went as before, but the app does not show the proof.
    NotProven { proof: Box<Mark> },
    /// Something was not as it was. The steps before it are done.
    Stopped(Stop),
}

#[derive(Clone, Debug, Serialize)]
pub struct Went {
    #[serde(flatten)]
    pub ended: Ended,
    pub steps_done: usize,
    pub of: usize,
    pub came_forward: bool,
    pub took_ms: u64,
}

impl Hand {
    pub(super) fn note(
        &mut self,
        act: &Act,
        meant: Option<u32>,
        before: Look,
        report: &Report,
        after: Option<&Look>,
    ) {
        if self.done.len() == MOST_DONE {
            self.done.pop_front();
            self.forgotten += 1;
        }
        let part = meant.and_then(|id| before.parts.iter().find(|p| p.id == id));
        let mark = meant.and_then(|id| way::mark(&before, id));
        let tellable = match &mark {
            Some(mark) => way::marked(&before, mark).len() == 1,
            None => matches!(act, Act::Menu { .. } | Act::Key { .. }),
        };
        let selects = after
            .into_iter()
            .flat_map(|l| &l.parts)
            .any(|p| Some(p.id) == meant && p.selected);
        let step = Step {
            act: act.clone(),
            part: mark,
            selected: way::works_on_the_selection(act, part).then(|| way::selected_rows(&before)),
            selects,
            changes: report.outcome == Outcome::Changed,
            as_asked: report.asked == Asked::So,
            opens: way::opened(&report.change),
        };
        self.done.push_back(Done {
            step,
            tellable,
            sure: report.outcome != Outcome::Unknown
                && !matches!(report.asked, Asked::Unknown | Asked::NotSo { .. }),
            before,
        });
    }

    /// The last acts, in words, each with its number.
    pub fn steps(&self) -> Vec<(usize, String)> {
        let numbers = self.forgotten + 1..;
        numbers.zip(self.done.iter().map(Done::told)).collect()
    }

    /// The part that the last act meant, as `Button "Save"`.
    pub fn last_part(&self) -> Option<String> {
        let mark = self.done.back()?.step.part.as_ref()?;
        let name = mark.text.as_ref().unwrap_or(&mark.name);
        Some(format!("{} {name:?}", mark.role))
    }

    /// Forgets them, so that the next act is step 1.
    pub fn forget_steps(&mut self) {
        self.done.clear();
        self.forgotten = 0;
    }

    /// Makes a way of what was done.
    pub fn keep_way(&mut self, keep: &Keep) -> Result<Way, Stop> {
        let known = self.forgotten + 1;
        if known > 1 && keep.from.is_none() && keep.steps.is_empty() {
            return Err(Stop::Forgotten { known });
        }
        let from = keep.from.unwrap_or(known);
        let first = from.checked_sub(self.forgotten + 1);
        let first = first.ok_or(Stop::NoSuchStep { step: from })?;
        let look = self.look().map_err(|r| refused(0, &r))?;
        let mut proof = Vec::new();
        for target in &keep.shows {
            let part = way::meant(&look, target).ok_or_else(|| Stop::ProofNotThere {
                proof: way::named(target).into(),
            })?;
            let mark = way::mark(&look, part.id).ok_or(Stop::Unreadable)?;
            proof.push(Proof {
                value: part.value.clone().filter(|_| mark.text.is_none()),
                part: mark,
                gone: false,
            });
        }
        proof.extend(keep.gone.iter().map(|text| Proof {
            part: Mark {
                text: Some(text.clone()),
                ..Mark::default()
            },
            value: None,
            gone: true,
        }));
        if let Some(not) = proof.iter().find(|p| !way::proven(&look, p)) {
            return Err(Stop::ProofNotThere {
                proof: not.part.clone().into(),
            });
        }
        let app = ax::bundle_id(self.pid).unwrap_or_default();
        let done = self.done.range(first.min(self.done.len())..);
        let done: Vec<&Done> = done.collect();
        way::keep(app, keep, &done, from - 1, proof)
    }

    /// Goes a kept way with these values for its blanks. It never tries anything
    /// else: where the app is not as it was, it stops and says where. The steps that
    /// were done are in [`Hand::steps`] then: do the rest and keep the way anew.
    pub fn go(&mut self, way: &Way, with: &BTreeMap<String, String>) -> Went {
        let started = Instant::now();
        let mut went = Went {
            ended: Ended::Reached,
            steps_done: 0,
            of: way.steps.len(),
            came_forward: false,
            took_ms: 0,
        };
        went.ended = match self.go_all(way, with, &mut went) {
            Ok(ended) => ended,
            Err(stop) => Ended::Stopped(stop),
        };
        went.took_ms = started.elapsed().as_millis() as u64;
        went
    }

    fn go_all(
        &mut self,
        way: &Way,
        with: &BTreeMap<String, String>,
        went: &mut Went,
    ) -> Result<Ended, Stop> {
        let way = way.filled(with)?;
        let app = ax::bundle_id(self.pid).unwrap_or_default();
        if way.app != app {
            return Err(Stop::AnotherApp { app: way.app });
        }
        if way.steps.is_empty() || way.proof.iter().all(|p| p.gone) {
            return Err(Stop::NoProof);
        }
        let look = self.patient_look(1)?;
        if way.proof.iter().all(|p| way::proven(&look, p)) {
            return Ok(Ended::AlreadySo);
        }
        // What goes well counts as done from here on. If the way stops, the rest can be
        // found by hand and all of it kept again: so a way learns.
        self.forget_steps();
        for (n, step) in way.steps.iter().enumerate() {
            if self.halt.load(Ordering::Relaxed) {
                return Err(Stop::Halted { step: n + 1 });
            }
            self.go_one(n + 1, step, went)?;
            went.steps_done = n + 1;
        }
        let started = Instant::now();
        loop {
            let look = self.patient_look(way.steps.len())?;
            let Some(open) = way.proof.iter().find(|p| !way::proven(&look, p)) else {
                return Ok(Ended::Reached);
            };
            if started.elapsed() > COMES_WITHIN {
                return Ok(Ended::NotProven {
                    proof: open.part.clone().into(),
                });
            }
            sleep(BETWEEN_LOOKS);
        }
    }

    fn go_one(&mut self, n: usize, step: &Step, went: &mut Went) -> Result<(), Stop> {
        let id = match &step.part {
            Some(mark) => Some(self.wait_for(n, mark)?),
            None => None,
        };
        let look = self.patient_look(n)?;
        if matches!(step.act, Act::Key { .. })
            && look.parts.iter().rfind(|p| p.focused).map(|p| p.id) != id
        {
            return Err(Stop::AnotherFocus { step: n });
        }
        if let Some(selected) = &step.selected {
            let now = way::selected_rows(&look);
            if now != *selected {
                return Err(Stop::AnotherSelection { step: n, now });
            }
        }
        let report = self
            .act(&way::aimed(&step.act, id))
            .map_err(|r| refused(n, &r))?;
        went.came_forward |= report.came_forward;
        let after = self.patient_look(n)?;
        let selected = after.parts.iter().any(|p| Some(p.id) == id && p.selected);
        if step.as_asked && report.asked != Asked::So || report.asked == Asked::Unknown {
            return Err(Stop::NotAsAsked { step: n });
        }
        let enough = !step.changes || step.as_asked || step.selects && selected;
        let change = match report.outcome {
            Outcome::Changed => report.change,
            _ if enough => report.change,
            _ => self.late_change(n, &look)?,
        };
        self.what_came_up(n, step, &change)
    }

    /// An app that is busy with the step before answers again a little later.
    fn patient_look(&mut self, n: usize) -> Result<Look, Stop> {
        let started = Instant::now();
        loop {
            match self.look() {
                Err(Refusal::Stuck) if started.elapsed() < COMES_WITHIN => sleep(BETWEEN_LOOKS),
                look => return look.map_err(|r| refused(n, &r)),
            }
        }
    }

    /// An app that asks a server first shows nothing for a while.
    fn late_change(&mut self, n: usize, before: &Look) -> Result<Change, Stop> {
        let started = Instant::now();
        while started.elapsed() < COMES_WITHIN {
            sleep(BETWEEN_LOOKS);
            let now = self.patient_look(n)?;
            let change = difference(before, &now);
            if !change.is_empty() {
                return Ok(change);
            }
        }
        Err(Stop::NothingChanged { step: n })
    }

    /// The part this mark fits. Nobody chooses among several.
    fn wait_for(&mut self, n: usize, mark: &Mark) -> Result<u32, Stop> {
        let started = Instant::now();
        loop {
            let look = self.patient_look(n)?;
            match way::marked(&look, mark)[..] {
                [id] if !look.covered => return Ok(id),
                _ if started.elapsed() < COMES_WITHIN => sleep(BETWEEN_LOOKS),
                [] | [_] => {
                    return Err(Stop::PartNotThere {
                        step: n,
                        part: mark.clone().into(),
                    });
                }
                _ => {
                    return Err(Stop::SeveralParts {
                        step: n,
                        part: mark.clone().into(),
                    });
                }
            }
        }
    }

    /// A question that reads differently, or one that was not asked before, is
    /// for somebody who can read.
    fn what_came_up(&mut self, n: usize, step: &Step, change: &Change) -> Result<(), Stop> {
        let windows = way::new_windows(change);
        let other = windows.iter().any(|w| !step.opens.contains(w));
        let started = Instant::now();
        while !other && !step.opens.is_empty() {
            let look = self.patient_look(n)?;
            if way::reads(&look, &step.opens) {
                return Ok(());
            }
            if started.elapsed() > COMES_WITHIN {
                break;
            }
            sleep(BETWEEN_LOOKS);
        }
        if other || !step.opens.is_empty() {
            let now = way::opened(change);
            return Err(Stop::Unexpected { step: n, now });
        }
        Ok(())
    }
}

fn refused(step: usize, refusal: &Refusal) -> Stop {
    if *refusal == Refusal::CalledOff {
        return Stop::Halted { step };
    }
    Stop::Refused {
        step,
        told: refusal.to_string(),
    }
}

impl std::fmt::Display for Went {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { steps_done, of, .. } = self;
        match &self.ended {
            Ended::Reached => write!(f, "all {of} steps done, and the app shows the proof"),
            Ended::AlreadySo => f.write_str("the app shows the proof already; nothing was done"),
            Ended::NotProven { proof } => write!(
                f,
                "all {of} steps done, but the app does not show {:?}; this is not confirmed",
                proof.text.as_ref().unwrap_or(&proof.name)
            ),
            Ended::Stopped(stop) => {
                write!(f, "stopped after {steps_done} of {of} steps: {stop}")
            }
        }
    }
}
