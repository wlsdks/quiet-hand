//! The picture itself: a ring of light around the window and a pointer in it. macOS moves
//! them, at the full rate of the display, so nothing here is drawn anew while they move.

use std::{f64::consts::TAU, ptr::null, time::Instant};

use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSFont, NSFontWeightSemibold, NSView, NSWindow,
    NSWindowCollectionBehavior, NSWindowOrderingMode, NSWindowStyleMask,
};
use objc2_core_foundation::{CFRetained, CFType, CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGColor, CGDisplayBounds, CGMainDisplayID, CGMutablePath, CGPath};
use objc2_foundation::{NSArray, NSNumber, NSString, ns_string};
use objc2_quartz_core::{
    CAAnimation, CACurrentMediaTime, CAFrameRateRange, CAGradientLayer, CAKeyframeAnimation,
    CALayer, CAMediaTiming, CAMediaTimingFunction, CAShapeLayer, CASpringAnimation, CATextLayer,
    CATransaction, kCAFillModeBackwards, kCAFillRuleEvenOdd, kCAGradientLayerConic,
    kCALineJoinRound,
};

use super::{ask::in_korean, peek::Frame};

/// Room for the light around the window.
const ROOM: f64 = 48.0;
/// Between the window and the ring, so that it suits windows with other corners too.
const GAP: f64 = 3.5;
const LINE: f64 = 2.5;
/// Of the corners of a window with a plain title bar.
const CORNER: f64 = 16.0;
const GLOW: f64 = 15.0;
const GLOW_AT_REST: f64 = 0.55;

/// The sign on the ring that says in words what the light means.
const SIGN_HIGH: f64 = 24.0;
const SIGN_LETTERS: f64 = 11.5;
const DOT: f64 = 6.0;
/// Between its edge, the dot and the words.
const SIGN_ROOM: f64 = 10.0;
/// A window narrower than this many signs has no place for one.
const SIGNS_ACROSS: f64 = 1.5;

/// How quickly the pointer comes near, without swinging past. The two ways are not alike,
/// so it takes a bend and not a ruler's line.
const STIFF: (f64, f64) = (1100.0, 780.0);
/// When it is as good as there. The app shows what a press did some hundredths of a second
/// after it, so a pointer that comes later than that seems to run behind.
const ARRIVES: f64 = 0.12;
/// How far it leans into a long way, in radians.
const LEANS: f64 = 0.17;
/// How far the light runs around the ring with each act, and how softly.
const RUNS: f64 = 2.6;
const RUNS_STIFF: f64 = 11.0;
const APPEARS: f64 = 0.35;
pub const GOES: f64 = 0.6;

type Rgb = [f64; 3];
const WHITE: Rgb = [1.0; 3];
const SHINE: Rgb = [0.92, 0.74, 1.0];
const LIGHT: Rgb = [0.73, 0.58, 1.0];
const MIDDLE: Rgb = [0.55, 0.33, 1.0];
const DEEP: Rgb = [0.34, 0.12, 0.90];
const NIGHT: Rgb = [0.085, 0.055, 0.17];
const SHADE: Rgb = [0.12, 0.03, 0.36];

pub struct Overlay {
    window: Retained<NSWindow>,
    root: Retained<CALayer>,
    /// Shows of what lies in it only the ring.
    light: Retained<CALayer>,
    sweep: Retained<CAGradientLayer>,
    ring: Retained<CAShapeLayer>,
    glow: Retained<CALayer>,
    /// The glow may not fall into the window.
    outside: Retained<CAShapeLayer>,
    ripple: Retained<CAShapeLayer>,
    pointer: Retained<CALayer>,
    sign: Retained<CALayer>,
    dot: Retained<CAShapeLayer>,
    words: Retained<CATextLayer>,
    /// The person has asked macOS for less motion.
    still: bool,
    turned: f64,
    of: Option<Frame>,
    at: Option<CGPoint>,
    /// When the pointer set out for where it is going.
    left: Instant,
}

fn color([r, g, b]: Rgb, alpha: f64) -> CFRetained<CGColor> {
    CGColor::new_srgb(r, g, b, alpha)
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> CGRect {
    CGRect::new(CGPoint::new(x, y), CGSize::new(w, h))
}

fn rounded(rect: CGRect, corner: f64) -> CFRetained<CGPath> {
    // macOS ends the program over a corner larger than half the side.
    let most = rect.size.width.min(rect.size.height) / 2.0;
    let corner = corner.min(most).max(0.0);
    // SAFETY: no transform is given.
    unsafe { CGPath::with_rounded_rect(rect, corner, corner, null()) }
}

/// A closed shape. Each corner says how far before it the side begins to bend.
fn shape(corners: &[(f64, f64, f64)]) -> CFRetained<CGMutablePath> {
    let path = CGMutablePath::new();
    let whole = Some(&*path);
    for (n, &(x, y, bend)) in corners.iter().enumerate() {
        let toward = |to: usize| {
            let to = corners[to % corners.len()];
            let part = (bend / (to.0 - x).hypot(to.1 - y)).min(0.49);
            (x + (to.0 - x) * part, y + (to.1 - y) * part)
        };
        let (from, to) = (toward(n + corners.len() - 1), toward(n + 1));
        // SAFETY: no transform is given.
        unsafe {
            if n == 0 {
                CGMutablePath::move_to_point(whole, null(), from.0, from.1);
            } else {
                CGMutablePath::add_line_to_point(whole, null(), from.0, from.1);
            }
            CGMutablePath::add_quad_curve_to_point(whole, null(), x, y, to.0, to.1);
        }
    }
    CGMutablePath::close_subpath(whole);
    path
}

fn gradient(stops: &[(f64, Rgb)]) -> Retained<CAGradientLayer> {
    let layer = CAGradientLayer::new();
    let colors: Vec<_> = stops.iter().map(|(_, c)| color(*c, 1.0)).collect();
    let colors: Vec<&AnyObject> = colors.iter().map(|c| (**c).as_ref()).collect();
    // SAFETY: the layer wants CGColors.
    unsafe { layer.setColors(Some(&NSArray::from_slice(&colors))) };
    let places: Vec<_> = stops.iter().map(|(at, _)| NSNumber::new_f64(*at)).collect();
    layer.setLocations(Some(&NSArray::from_retained_slice(&places)));
    layer.setStartPoint(CGPoint::new(0.0, 0.0));
    layer.setEndPoint(CGPoint::new(1.0, 1.0));
    layer
}

fn filled(path: &CGPath, fill: &CGColor) -> Retained<CAShapeLayer> {
    let layer = CAShapeLayer::new();
    layer.setPath(Some(path));
    layer.setFillColor(Some(fill));
    layer
}

/// The pointer, with its tip at the origin of the layer. Upright on the left and hollow
/// below, like the one of the Mac, but in the colour of the ring.
fn pointer() -> Retained<CALayer> {
    let whole = CALayer::new();
    let white = color(WHITE, 1.0);
    let arrow = shape(&[
        (0.0, 0.0, 2.1),
        (18.6, 17.8, 4.5),
        (8.1, 18.8, 3.2),
        (0.0, 25.2, 4.3),
    ]);
    let edge = filled(&arrow, &white);
    edge.setStrokeColor(Some(&white));
    edge.setLineWidth(3.0);
    // SAFETY: a constant of the system.
    edge.setLineJoin(unsafe { kCALineJoinRound });
    edge.setShadowColor(Some(&color(SHADE, 1.0)));
    edge.setShadowOpacity(0.42);
    edge.setShadowRadius(4.5);
    edge.setShadowOffset(CGSize::new(0.0, 2.5));
    whole.addSublayer(&edge);

    let fill = gradient(&[(0.0, LIGHT), (0.45, MIDDLE), (1.0, DEEP)]);
    fill.setFrame(rect(0.0, 0.0, 20.0, 26.0));
    // SAFETY: the mask is in no other tree of layers.
    unsafe { fill.setMask(Some(&filled(&arrow, &white))) };
    whole.addSublayer(&fill);
    whole.setOpacity(0.0);
    whole
}

/// `● AI at work`, in a shape like the ring's. Its size stays, only its place changes.
fn sign() -> (
    Retained<CALayer>,
    Retained<CAShapeLayer>,
    Retained<CATextLayer>,
) {
    let words = CATextLayer::new();
    let text = if in_korean() {
        "AI 사용 중"
    } else {
        "AI at work"
    };
    // SAFETY: a constant of the system, and the layer takes a string and a font.
    unsafe {
        let font = NSFont::systemFontOfSize_weight(SIGN_LETTERS, NSFontWeightSemibold);
        words.setString(Some(&NSString::from_str(text)));
        // A font of AppKit is one of Core Text by another name, and that is what is wanted.
        words.setFont(Some(&*Retained::as_ptr(&font).cast::<CFType>()));
    }
    words.setFontSize(SIGN_LETTERS);
    words.setForegroundColor(Some(&color(WHITE, 1.0)));
    let size = words.preferredFrameSize();
    let (w, h) = (size.width.ceil(), size.height.ceil());
    let before = SIGN_ROOM + DOT + SIGN_ROOM * 0.6;
    words.setFrame(rect(before, ((SIGN_HIGH - h) / 2.0).round(), w, h));

    let whole = CALayer::new();
    let all = rect(0.0, 0.0, before + w + SIGN_ROOM * 1.2, SIGN_HIGH);
    whole.setBounds(all);
    let shape = rounded(all, SIGN_HIGH / 2.0);
    // Dark glass with a thin edge of light, so that it reads on any window.
    let ground = filled(&shape, &color(NIGHT, 0.94));
    ground.setShadowColor(Some(&color(DEEP, 1.0)));
    ground.setShadowOpacity(0.55);
    ground.setShadowRadius(7.0);
    ground.setShadowOffset(CGSize::new(0.0, 2.0));
    whole.addSublayer(&ground);
    let edge = gradient(&[(0.0, SHINE), (0.35, MIDDLE), (0.7, DEEP), (1.0, LIGHT)]);
    edge.setFrame(all);
    let inner = rect(0.5, 0.5, all.size.width - 1.0, SIGN_HIGH - 1.0);
    let line = CAShapeLayer::new();
    line.setPath(Some(&rounded(inner, SIGN_HIGH / 2.0)));
    line.setFillColor(None);
    line.setStrokeColor(Some(&color(WHITE, 1.0)));
    line.setLineWidth(1.0);
    // SAFETY: the mask is in no other tree of layers.
    unsafe { edge.setMask(Some(&line)) };
    whole.addSublayer(&edge);
    let round = rounded(rect(0.0, 0.0, DOT, DOT), DOT / 2.0);
    let dot = filled(&round, &color(SHINE, 1.0));
    dot.setFrame(rect(SIGN_ROOM, (SIGN_HIGH - DOT) / 2.0, DOT, DOT));
    dot.setShadowColor(Some(&color(LIGHT, 1.0)));
    dot.setShadowOpacity(1.0);
    dot.setShadowRadius(4.0);
    dot.setShadowOffset(CGSize::ZERO);
    whole.addSublayer(&dot);
    whole.addSublayer(&words);
    (whole, dot, words)
}

fn window(mtm: MainThreadMarker, ground: &CALayer) -> Retained<NSWindow> {
    let nowhere = rect(0.0, 0.0, 10.0, 10.0);
    // SAFETY: the window is not released when closed, so `Retained` alone owns it.
    let window = unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            nowhere,
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        );
        window.setReleasedWhenClosed(false);
        window
    };
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setIgnoresMouseEvents(true);
    window.setHasShadow(false);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::IgnoresCycle | NSWindowCollectionBehavior::Transient,
    );
    let view = NSView::initWithFrame(NSView::alloc(mtm), nowhere);
    view.setLayer(Some(ground));
    view.setWantsLayer(true);
    window.setContentView(Some(&view));
    window
}

/// Changes at once, without the fade macOS gives to every change of a layer.
fn at_once(change: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    change();
    CATransaction::commit();
}

fn add(layer: &CALayer, animation: &CAAnimation, key: Option<&NSString>) {
    animation.setPreferredFrameRateRange(CAFrameRateRange {
        minimum: 60.0,
        maximum: 120.0,
        preferred: 120.0,
    });
    layer.addAnimation_forKey(animation, key);
}

/// Goes through the values in even parts of the time, after a wait.
fn through(layer: &CALayer, path: &NSString, values: &[f64], wait: f64, lasts: f64) {
    let animation = CAKeyframeAnimation::animationWithKeyPath(Some(path));
    let numbers: Vec<_> = values.iter().map(|v| NSNumber::new_f64(*v)).collect();
    let numbers: Vec<&AnyObject> = numbers.iter().map(|v| (**v).as_ref()).collect();
    // SAFETY: each path used here takes numbers.
    unsafe { animation.setValues(Some(&NSArray::from_slice(&numbers))) };
    let soft = CAMediaTimingFunction::functionWithControlPoints(0.33, 0.0, 0.2, 1.0);
    let each = vec![&*soft; values.len() - 1];
    animation.setTimingFunctions(Some(&NSArray::from_slice(&each)));
    animation.setBeginTime(CACurrentMediaTime() + wait);
    animation.setDuration(lasts);
    // SAFETY: a constant of the system.
    animation.setFillMode(unsafe { kCAFillModeBackwards });
    add(layer, &animation, Some(path));
}

/// Lets the layer come from this far away to the place it already has. One that is still
/// under way goes on beneath, so a new goal bends the way and never breaks it.
fn approach(layer: &CALayer, path: &NSString, from: f64, stiff: f64) {
    let way = CASpringAnimation::animationWithKeyPath(Some(path));
    // SAFETY: each path used here takes a number.
    unsafe {
        way.setFromValue(Some(&NSNumber::new_f64(from)));
        way.setToValue(Some(&NSNumber::new_f64(0.0)));
    }
    way.setAdditive(true);
    way.setMass(1.0);
    way.setStiffness(stiff);
    way.setDamping(2.0 * stiff.sqrt());
    way.setDuration(way.settlingDuration());
    add(layer, &way, None);
}

impl Overlay {
    pub fn new(mtm: MainThreadMarker, still: bool) -> Self {
        // The view sets up its own layer as it likes, so what is ours lies in one below it.
        let ground = CALayer::new();
        let root = CALayer::new();
        root.setGeometryFlipped(true);
        root.setOpacity(0.0);
        ground.addSublayer(&root);

        let glow = CALayer::new();
        glow.setShadowColor(Some(&color(MIDDLE, 1.0)));
        glow.setShadowRadius(GLOW);
        glow.setShadowOffset(CGSize::ZERO);
        glow.setShadowOpacity(1.0);
        glow.setOpacity(GLOW_AT_REST as f32);
        let outside = CAShapeLayer::new();
        let ring = CAShapeLayer::new();
        ring.setFillColor(None);
        ring.setStrokeColor(Some(&color(WHITE, 1.0)));
        ring.setLineWidth(LINE);
        // One bright place, which runs around the ring.
        let sweep = gradient(&[
            (0.0, DEEP),
            (0.26, MIDDLE),
            (0.40, LIGHT),
            (0.50, SHINE),
            (0.60, LIGHT),
            (0.74, MIDDLE),
            (1.0, DEEP),
        ]);
        sweep.setStartPoint(CGPoint::new(0.5, 0.5));
        sweep.setEndPoint(CGPoint::new(0.5, 0.0));
        let light = CALayer::new();
        light.addSublayer(&sweep);
        // SAFETY: constants of the system, and masks that are in no other tree of layers.
        unsafe {
            outside.setFillRule(kCAFillRuleEvenOdd);
            sweep.setType(kCAGradientLayerConic);
            glow.setMask(Some(&outside));
            light.setMask(Some(&ring));
        }

        let circle = rounded(rect(-16.0, -16.0, 32.0, 32.0), 16.0);
        let ripple = filled(&circle, &color(MIDDLE, 0.20));
        ripple.setStrokeColor(Some(&color(MIDDLE, 0.9)));
        ripple.setLineWidth(1.5);
        ripple.setOpacity(0.0);
        let pointer = pointer();
        let (sign, dot, words) = sign();
        root.addSublayer(&glow);
        root.addSublayer(&light);
        root.addSublayer(&sign);
        root.addSublayer(&ripple);
        root.addSublayer(&pointer);
        Self {
            window: window(mtm, &ground),
            root,
            light,
            sweep,
            ring,
            glow,
            outside,
            ripple,
            pointer,
            sign,
            dot,
            words,
            still,
            turned: 0.0,
            of: None,
            at: None,
            left: Instant::now(),
        }
    }

    /// Lies directly above the window with this number, and around it.
    pub fn around(&mut self, of: Frame, number: isize) {
        if self.of != Some(of) {
            at_once(|| self.lay(of));
            self.of = Some(of);
        }
        self.window
            .orderWindow_relativeTo(NSWindowOrderingMode::Above, number);
    }

    fn lay(&self, of: Frame) {
        let (w, h) = (of.w + 2.0 * ROOM, of.h + 2.0 * ROOM);
        // macOS counts from the lower left of the main display here.
        let height = CGDisplayBounds(CGMainDisplayID()).size.height;
        let place = rect(of.x - ROOM, height - (of.y - ROOM) - h, w, h);
        self.window.setFrame_display(place, false);
        let whole = rect(0.0, 0.0, w, h);
        for layer in [&self.root, &self.light, &self.glow] {
            layer.setFrame(whole);
        }
        let across = w.hypot(h);
        self.sweep.setBounds(rect(0.0, 0.0, across, across));
        self.sweep.setPosition(CGPoint::new(w / 2.0, h / 2.0));

        // At the edge of the display the ring moves inside, so that no side is lost.
        let (mut left, mut top) = (ROOM - GAP, ROOM - GAP);
        let (mut right, mut bottom) = (ROOM + of.w + GAP, ROOM + of.h + GAP);
        let mut ceiling = f64::MIN;
        if let Some(screen) = self.window.screen() {
            let (all, free) = (screen.frame(), screen.visibleFrame());
            let x = |x: f64| x - of.x + ROOM;
            let y = |y: f64| height - y - of.y + ROOM;
            left = left.max(x(all.origin.x) + LINE);
            right = right.min(x(all.origin.x + all.size.width) - LINE);
            bottom = bottom.min(y(all.origin.y) - LINE);
            ceiling = y(free.origin.y + free.size.height);
            top = top.max(ceiling + LINE);
        }
        let ring = rect(left, top, (right - left).max(1.0), (bottom - top).max(1.0));
        // It sits on the upper side of the ring, and below the menu bar where that is near.
        let size = self.sign.bounds().size;
        let middle = (left + right) / 2.0;
        let high = top.max(ceiling + SIGN_HIGH / 2.0);
        self.sign
            .setPosition(CGPoint::new(middle.round(), high.round()));
        self.sign
            .setHidden(right - left < size.width * SIGNS_ACROSS);
        let path = rounded(ring, CORNER + GAP);
        self.ring.setPath(Some(&path));
        self.glow.setShadowPath(Some(&path));
        let but_the_window = CGMutablePath::new();
        // SAFETY: no transform is given.
        unsafe {
            CGMutablePath::add_rect(Some(&but_the_window), null(), whole);
            CGMutablePath::add_path(Some(&but_the_window), null(), Some(&path));
        }
        self.outside.setPath(Some(&but_the_window));
        let scale = self.window.backingScaleFactor();
        for layer in [&self.ring, &self.outside, &self.ripple] {
            layer.setContentsScale(scale);
        }
        self.words.setContentsScale(scale);
    }

    pub fn appear(&self) {
        self.fade(1.0, APPEARS);
        if !self.still {
            // The ring closes in on the window.
            let scale = ns_string!("transform.scale");
            through(&self.root, scale, &[1.025, 1.0], 0.0, 0.6);
            through(&self.sign, scale, &[0.86, 1.0], 0.0, 0.5);
        }
    }

    pub fn go(&mut self) {
        self.fade(0.0, GOES);
        self.at = None;
    }

    pub fn put_away(&mut self) {
        self.window.orderOut(None);
        at_once(|| {
            self.root.setOpacity(0.0);
            self.pointer.setOpacity(0.0);
        });
        self.of = None;
        self.at = None;
    }

    fn fade(&self, to: f32, lasts: f64) {
        CATransaction::begin();
        CATransaction::setAnimationDuration(lasts);
        self.root.setOpacity(to);
        CATransaction::commit();
    }

    /// Sends the pointer to a point, counted in the window. Nothing is pressed yet.
    pub fn go_to(&mut self, (x, y): (f64, f64)) {
        let to = CGPoint::new(x + ROOM, y + ROOM);
        let before = self.at.replace(to);
        // It set out for there while the act before was still settling.
        if before == Some(to) {
            return;
        }
        self.left = Instant::now();
        at_once(|| {
            self.pointer.setPosition(to);
            self.pointer.setOpacity(1.0);
        });
        if self.still {
            return;
        }
        if before.is_none() {
            let opacity = ns_string!("opacity");
            through(&self.pointer, opacity, &[0.0, 1.0], 0.0, ARRIVES);
        }
        let (x, y) = before.map_or((36.0, 46.0), |from| (from.x - to.x, from.y - to.y));
        approach(&self.pointer, ns_string!("position.x"), x, STIFF.0);
        approach(&self.pointer, ns_string!("position.y"), y, STIFF.1);
        let lean = [0.0, (x / 260.0).clamp(-1.0, 1.0) * LEANS, 0.0];
        let turn = ns_string!("transform.rotation.z");
        through(&self.pointer, turn, &lean, 0.0, 0.24);
    }

    /// The act goes to the app now. Without a point, such as a key, only the ring tells it.
    pub fn press(&mut self) {
        if self.still {
            return;
        }
        self.shine();
        let Some(at) = self.at else {
            return;
        };
        // Not when the pointer sets out: the ripple of the press before still spreads then,
        // and would go along with it.
        at_once(|| self.ripple.setPosition(at));
        let wait = (ARRIVES - self.left.elapsed().as_secs_f64()).max(0.0);
        let scale = ns_string!("transform.scale");
        through(&self.pointer, scale, &[1.0, 0.82, 1.0], wait, 0.26);
        // There at once and then fading, for the next act often follows within a tenth of
        // a second, and one that has to grow first would seem to belong to that.
        let seen = [0.95, 0.0];
        through(&self.ripple, ns_string!("opacity"), &seen, wait, 0.36);
        through(&self.ripple, scale, &[0.45, 1.0], wait, 0.36);
    }

    /// The light runs on around the ring, and the glow swells a little and settles.
    fn shine(&mut self) {
        let glow = [GLOW_AT_REST, 1.0, GLOW_AT_REST];
        through(&self.glow, ns_string!("opacity"), &glow, 0.0, 1.3);
        through(
            &self.dot,
            ns_string!("opacity"),
            &[1.0, 0.25, 1.0],
            0.0,
            1.3,
        );
        self.turned = (self.turned + RUNS) % TAU;
        let (sin, cos) = self.turned.sin_cos();
        let turn = CGAffineTransform {
            a: cos,
            b: sin,
            c: -sin,
            d: cos,
            tx: 0.0,
            ty: 0.0,
        };
        at_once(|| self.sweep.setAffineTransform(turn));
        let turn = ns_string!("transform.rotation.z");
        approach(&self.sweep, turn, -RUNS, RUNS_STIFF);
    }
}
