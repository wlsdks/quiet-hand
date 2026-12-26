//! The picture itself: a ring of light around the window and a pointer in it. macOS moves
//! them, at the full rate of the display, so nothing here is drawn anew while they move.

use std::{f64::consts::TAU, ptr::null};

use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSView, NSWindow, NSWindowCollectionBehavior,
    NSWindowOrderingMode, NSWindowStyleMask,
};
use objc2_core_foundation::{CFRetained, CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGColor, CGDisplayBounds, CGMainDisplayID, CGMutablePath, CGPath};
use objc2_foundation::{NSArray, NSNumber, NSString, ns_string};
use objc2_quartz_core::{
    CAAnimation, CACurrentMediaTime, CAFrameRateRange, CAGradientLayer, CAKeyframeAnimation,
    CALayer, CAMediaTiming, CAMediaTimingFunction, CAShapeLayer, CASpringAnimation, CATransaction,
    kCAFillModeBackwards, kCAFillRuleEvenOdd, kCAGradientLayerConic, kCALineJoinRound,
};

use super::peek::Frame;

/// Room for the light around the window.
const ROOM: f64 = 48.0;
/// Between the window and the ring, so that it suits windows with other corners too.
const GAP: f64 = 3.5;
const LINE: f64 = 2.5;
/// Of the corners of a window with a plain title bar.
const CORNER: f64 = 16.0;
const GLOW: f64 = 15.0;
const GLOW_AT_REST: f64 = 0.55;

/// How quickly the pointer comes near, without swinging past. The two ways are not alike,
/// so it takes a bend and not a ruler's line.
const STIFF: (f64, f64) = (190.0, 115.0);
/// When it is as good as there.
const ARRIVES: f64 = 0.30;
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
    /// The person has asked macOS for less motion.
    still: bool,
    turned: f64,
    of: Option<Frame>,
    at: Option<CGPoint>,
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
        root.addSublayer(&glow);
        root.addSublayer(&light);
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
            still,
            turned: 0.0,
            of: None,
            at: None,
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
        if let Some(screen) = self.window.screen() {
            let (all, free) = (screen.frame(), screen.visibleFrame());
            let x = |x: f64| x - of.x + ROOM;
            let y = |y: f64| height - y - of.y + ROOM;
            left = left.max(x(all.origin.x) + LINE);
            right = right.min(x(all.origin.x + all.size.width) - LINE);
            bottom = bottom.min(y(all.origin.y) - LINE);
            top = top.max(y(free.origin.y + free.size.height) + LINE);
        }
        let ring = rect(left, top, (right - left).max(1.0), (bottom - top).max(1.0));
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
    }

    pub fn appear(&self) {
        self.fade(1.0, APPEARS);
        if !self.still {
            // The ring closes in on the window.
            let scale = ns_string!("transform.scale");
            through(&self.root, scale, &[1.025, 1.0], 0.0, 0.6);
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

    /// The point is counted in the window. None is an act without a place, such as a key.
    pub fn act(&mut self, at: Option<(f64, f64)>) {
        if !self.still {
            self.shine();
        }
        let Some((x, y)) = at else { return };
        let to = CGPoint::new(x + ROOM, y + ROOM);
        let before = self.at.replace(to);
        at_once(|| {
            self.pointer.setPosition(to);
            self.ripple.setPosition(to);
            self.pointer.setOpacity(1.0);
        });
        if self.still {
            return;
        }
        let opacity = ns_string!("opacity");
        if before.is_none() {
            through(&self.pointer, opacity, &[0.0, 1.0], 0.0, 0.25);
        }
        let (x, y) = before.map_or((70.0, 90.0), |from| (from.x - to.x, from.y - to.y));
        approach(&self.pointer, ns_string!("position.x"), x, STIFF.0);
        approach(&self.pointer, ns_string!("position.y"), y, STIFF.1);
        let lean = [0.0, (x / 260.0).clamp(-1.0, 1.0) * LEANS, 0.0];
        let turn = ns_string!("transform.rotation.z");
        through(&self.pointer, turn, &lean, 0.0, 0.5);
        let scale = ns_string!("transform.scale");
        through(&self.pointer, scale, &[1.0, 0.84, 1.0], ARRIVES, 0.38);
        through(&self.ripple, scale, &[0.2, 1.0], ARRIVES + 0.09, 0.65);
        through(
            &self.ripple,
            opacity,
            &[0.0, 0.9, 0.0],
            ARRIVES + 0.09,
            0.65,
        );
    }

    /// The light runs on around the ring, and the glow swells a little and settles.
    fn shine(&mut self) {
        let glow = [GLOW_AT_REST, 1.0, GLOW_AT_REST];
        through(&self.glow, ns_string!("opacity"), &glow, 0.0, 1.3);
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
