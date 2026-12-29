//! Chromium stops drawing a page whose window is covered whole, and then the
//! parts it tells are old or missing. A few points in sight are enough. Windows
//! have round corners, so a window that lies under such a corner is in sight for
//! the system and as good as hidden for the person.

use std::sync::atomic::{AtomicI32, Ordering};

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::{CGDisplayBounds, CGEvent, CGGetActiveDisplayList};
use objc2_core_graphics::{CGMainDisplayID, CGWindowListCopyWindowInfo, CGWindowListOption};

use super::ax::{self, Element};

/// How far past the corner the window reaches.
const PAST: f64 = 40.0;
/// How near its own corner another window may still have this point.
const ROUND: f64 = 3.0;
/// The system lets no window lie under the menu bar.
const MENU_BAR: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Frame {
    pub fn holds(&self, (x, y): (f64, f64)) -> bool {
        x > self.x && x < self.x + self.w && y > self.y && y < self.y + self.h
    }
    fn shared_with(&self, other: &Self) -> Option<Self> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let w = (self.x + self.w).min(other.x + other.w) - x;
        let h = (self.y + self.h).min(other.y + other.h) - y;
        (w > 0.0 && h > 0.0).then_some(Self { x, y, w, h })
    }
    /// The four corners, a point inside.
    fn corners(&self) -> [(f64, f64); 4] {
        let (l, t) = (self.x + 1.0, self.y + 1.0);
        let (r, b) = (self.x + self.w - 1.0, self.y + self.h - 1.0);
        [(r, b), (l, b), (r, t), (l, t)]
    }
}

/// A window that was moved, and where it stood.
pub struct Moved {
    window: Element,
    from: (f64, f64),
    to: (f64, f64),
}

#[derive(PartialEq)]
pub enum Sight {
    Clear,
    /// In sight only now, so the page needs a moment to catch up.
    JustMoved,
    Covered,
}

/// Puts the foremost window of the app under a corner if it is covered whole.
pub fn into_sight(app: &Element, pid: i32, moved: &mut Vec<Moved>) -> Sight {
    let Some((frame, above)) = foremost(pid) else {
        return Sight::Covered;
    };
    let displays = displays();
    if !covered(frame, &above, &displays) || peeks(frame, &above, &displays) {
        return Sight::Clear;
    }
    let Some(to) = place(frame, &above, &displays) else {
        return Sight::Covered;
    };
    let windows = ax::value(app, "AXWindows").map(|w| ax::elements(&w));
    let window = windows.unwrap_or_default().into_iter().find(|w| {
        ax::position(w).is_some_and(|(x, y)| (x - frame.x).abs() < 1.0 && (y - frame.y).abs() < 1.0)
    });
    let Some(window) = window else {
        return Sight::Covered;
    };
    if ax::move_to(&window, to).is_err() {
        return Sight::Covered;
    }
    match moved.iter_mut().find(|m| m.window == window) {
        Some(known) => known.to = to,
        None => moved.push(Moved {
            window,
            from: (frame.x, frame.y),
            to,
        }),
    }
    Sight::JustMoved
}

pub fn is_covered(pid: i32) -> bool {
    let displays = displays();
    foremost(pid).is_none_or(|(frame, above)| {
        covered(frame, &above, &displays) && !peeks(frame, &above, &displays)
    })
}

/// Puts back what stands where it was put. A window the person has moved since
/// is theirs.
pub fn back(moved: &mut Vec<Moved>) {
    for m in moved.drain(..) {
        let stays = ax::position(&m.window)
            .is_some_and(|(x, y)| (x - m.to.0).abs() < 1.0 && (y - m.to.1).abs() < 1.0);
        if stays {
            let _ = ax::move_to(&m.window, m.from);
        }
    }
}

/// The app's foremost window and all windows before it.
fn foremost(pid: i32) -> Option<(Frame, Vec<Frame>)> {
    let windows = windows();
    let at = windows.iter().position(|w| w.owner == pid && w.seen)?;
    let above = windows[..at].iter().filter(|w| w.seen);
    Some((windows[at].frame, above.map(|w| w.frame).collect()))
}

pub struct Window {
    /// False for one that is there and wholly see-through.
    pub seen: bool,
    pub owner: i32,
    pub number: i32,
    pub frame: Frame,
}

/// The processes that have a window at all, also one that is minimised or on another
/// desktop.
pub fn owners() -> Vec<i32> {
    let list = CGWindowListCopyWindowInfo(CGWindowListOption::OptionAll, 0);
    let Some(list) = list else {
        return Vec::new();
    };
    let list: CFRetained<CFArray<CFDictionary<CFString, CFType>>> =
        unsafe { CFRetained::cast_unchecked(list) };
    let owner = CFString::from_static_str("kCGWindowOwnerPID");
    let owners = list
        .iter()
        .filter_map(|w| w.get(&owner)?.downcast_ref::<CFNumber>()?.as_i32());
    owners.collect()
}

/// The name of the program that draws the marks, also those of another server.
const MARKS_BELONG_TO: &str = "quiet-hand";
/// The process that draws them for this one, whatever its name.
pub static MARKS_DRAWN_BY: AtomicI32 = AtomicI32::new(0);

/// The windows on the screen from the front to the back. Only owners, numbers
/// and frames are read, no titles.
pub fn windows() -> Vec<Window> {
    // Ordinary windows, those that float above them and dialogs. The menu bar
    // and the Dock lie higher.
    windows_in(0.0..=8.0)
}

/// The lists and menus that an app has opened above everything else.
pub fn opened_by(pid: i32) -> Vec<Window> {
    let mut windows = windows_in(9.0..=f64::MAX);
    windows.retain(|w| w.owner == pid && w.seen);
    windows
}

fn windows_in(layers: std::ops::RangeInclusive<f64>) -> Vec<Window> {
    let list = CGWindowListCopyWindowInfo(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
        0,
    );
    let Some(list) = list else {
        return Vec::new();
    };
    let list: CFRetained<CFArray<CFDictionary<CFString, CFType>>> =
        unsafe { CFRetained::cast_unchecked(list) };
    let mut found = Vec::new();
    for window in list.iter() {
        let number = |key: &'static str| {
            let value = window.get(&CFString::from_static_str(key))?;
            value.downcast_ref::<CFNumber>()?.as_f64()
        };
        let layer = number("kCGWindowLayer").unwrap_or(-1.0);
        if !layers.contains(&layer) {
            continue;
        }
        let Some(frame) = frame_of(&window) else {
            continue;
        };
        // The frame that shows where the hand works lies above the app and covers nothing.
        let name = window.get(&CFString::from_static_str("kCGWindowOwnerName"));
        let drawn_by = f64::from(MARKS_DRAWN_BY.load(Ordering::Relaxed));
        if name.is_some_and(|n| ax::text(&n).as_deref() == Some(MARKS_BELONG_TO))
            || number("kCGWindowOwnerPID") == Some(drawn_by)
        {
            continue;
        }
        let seen = number("kCGWindowAlpha") != Some(0.0);
        let whole = |key| number(key).map(|n| n as i32);
        if let (Some(owner), Some(number)) = (whole("kCGWindowOwnerPID"), whole("kCGWindowNumber"))
        {
            found.push(Window {
                seen,
                owner,
                number,
                frame,
            });
        }
    }
    found
}

pub fn is_under_the_pointer(pid: i32) -> bool {
    let at = CGEvent::location(CGEvent::new(None).as_deref());
    let there = windows().into_iter().find(|w| w.frame.holds((at.x, at.y)));
    there.is_some_and(|w| w.owner == pid)
}

fn frame_of(window: &CFDictionary<CFString, CFType>) -> Option<Frame> {
    let bounds = window.get(&CFString::from_static_str("kCGWindowBounds"))?;
    let bounds = bounds.downcast_ref::<CFDictionary>()?;
    let bounds: &CFDictionary<CFString, CFType> = unsafe { bounds.cast_unchecked() };
    let side = |key: &'static str| {
        let value = bounds.get(&CFString::from_static_str(key))?;
        value.downcast_ref::<CFNumber>()?.as_f64()
    };
    Some(Frame {
        x: side("X")?,
        y: side("Y")?,
        w: side("Width")?,
        h: side("Height")?,
    })
}

fn displays() -> Vec<Frame> {
    let mut ids = [0u32; 16];
    let mut count = 0;
    unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut count) };
    if count == 0 {
        ids[0] = CGMainDisplayID();
        count = 1;
    }
    let frame = |id: &u32| {
        let b = CGDisplayBounds(*id);
        Frame {
            x: b.origin.x,
            y: b.origin.y,
            w: b.size.width,
            h: b.size.height,
        }
    };
    ids[..count as usize].iter().map(frame).collect()
}

/// Between the edges of all windows a point is covered like its neighbours, so
/// one point of each field tells.
/// What lies beside the displays nobody sees.
fn covered(window: Frame, above: &[Frame], displays: &[Frame]) -> bool {
    let on_display = displays.iter().filter_map(|d| window.shared_with(d));
    on_display
        .into_iter()
        .all(|part| covered_there(part, above))
}

fn covered_there(window: Frame, above: &[Frame]) -> bool {
    let cuts = |from: f64, to: f64, edges: Vec<f64>| {
        let mut cuts: Vec<f64> = edges
            .into_iter()
            .filter(|e| *e > from && *e < to)
            .chain([from, to])
            .collect();
        cuts.sort_by(f64::total_cmp);
        cuts.windows(2)
            .filter(|c| c[1] - c[0] > 1.0)
            .map(|c| (c[0] + c[1]) / 2.0)
            .collect::<Vec<_>>()
    };
    let xs = cuts(
        window.x,
        window.x + window.w,
        above.iter().flat_map(|f| [f.x, f.x + f.w]).collect(),
    );
    let ys = cuts(
        window.y,
        window.y + window.h,
        above.iter().flat_map(|f| [f.y, f.y + f.h]).collect(),
    );
    xs.iter()
        .all(|x| ys.iter().all(|y| above.iter().any(|f| f.holds((*x, *y)))))
}

/// A corner that no other window before ours covers.
fn open(corner: (f64, f64), above: &[Frame]) -> bool {
    above.iter().all(|f| {
        let at_its_corner = f
            .corners()
            .into_iter()
            .any(|(x, y)| (x - corner.0).abs() <= ROUND && (y - corner.1).abs() <= ROUND);
        at_its_corner || !f.holds(corner)
    })
}

fn peeks(window: Frame, above: &[Frame], displays: &[Frame]) -> bool {
    let mut corners = above.iter().flat_map(Frame::corners);
    corners.any(|c| window.holds(c) && open(c, above) && displays.iter().any(|d| d.holds(c)))
}

/// The nearest place where the window lies under an open corner.
fn place(window: Frame, above: &[Frame], displays: &[Frame]) -> Option<(f64, f64)> {
    let mut best: Option<(f64, (f64, f64))> = None;
    for corner in above.iter().flat_map(Frame::corners) {
        let Some(display) = displays.iter().find(|d| d.holds(corner)) else {
            continue;
        };
        let near = |at: f64, size: f64, c: f64| at.clamp(c - size + PAST, c - PAST);
        if window.w <= 2.0 * PAST || window.h <= 2.0 * PAST || !open(corner, above) {
            continue;
        }
        let to = (
            near(window.x, window.w, corner.0),
            near(window.y, window.h, corner.1),
        );
        if to.1 < display.y + MENU_BAR {
            continue;
        }
        let far = (to.0 - window.x).hypot(to.1 - window.y);
        if best.is_none_or(|(least, _)| far < least) {
            best = Some((far, to));
        }
    }
    best.map(|(_, to)| to)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn frame(x: f64, y: f64, w: f64, h: f64) -> Frame {
        Frame { x, y, w, h }
    }
    const SCREEN: Frame = frame(0.0, 0.0, 1728.0, 1117.0);
    const WHOLE: Frame = frame(0.0, 33.0, 1728.0, 1084.0);

    #[test]
    fn two_windows_side_by_side_cover_one_behind_both() {
        let halves = [
            frame(0.0, 0.0, 500.0, 900.0),
            frame(500.0, 0.0, 500.0, 900.0),
        ];
        assert!(covered(
            frame(100.0, 100.0, 700.0, 600.0),
            &halves,
            &[SCREEN]
        ));
        assert!(!covered(
            frame(100.0, 100.0, 950.0, 600.0),
            &halves,
            &[SCREEN]
        ));
        assert!(!covered(frame(100.0, 100.0, 700.0, 600.0), &[], &[SCREEN]));
    }

    #[test]
    fn what_lies_beside_the_display_is_not_in_sight() {
        assert!(covered(
            frame(1725.0, 100.0, 700.0, 600.0),
            &[WHOLE],
            &[SCREEN]
        ));
    }

    #[test]
    fn a_covered_window_goes_under_the_nearest_corner() {
        let window = frame(100.0, 50.0, 1000.0, 700.0);
        assert!(!peeks(window, &[WHOLE], &[SCREEN]));
        let (x, y) = place(window, &[WHOLE], &[SCREEN]).unwrap();
        let there = frame(x, y, window.w, window.h);
        assert!(peeks(there, &[WHOLE], &[SCREEN]));
        assert!(y >= SCREEN.y + MENU_BAR);
        // The left one is nearer than the right one.
        assert!(x < 0.0);
    }

    #[test]
    fn a_corner_under_another_window_is_no_way_out() {
        let small = frame(300.0, 300.0, 400.0, 300.0);
        let window = frame(350.0, 350.0, 200.0, 200.0);
        let (x, y) = place(window, &[small, WHOLE], &[SCREEN]).unwrap();
        assert!(peeks(frame(x, y, 200.0, 200.0), &[small, WHOLE], &[SCREEN]));
        assert!(!small.holds((x + 100.0, y + 100.0)));
    }
}
