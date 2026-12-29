//! The few accessibility calls the hand needs, with their errors named.

use std::{
    ptr::{NonNull, null},
    thread::sleep,
    time::{Duration, Instant},
};

use objc2_app_kit::NSRunningApplication;
use objc2_application_services::{
    AXCopyMultipleAttributeOptions, AXError, AXIsProcessTrustedWithOptions, AXUIElement, AXValue,
    AXValueType,
};
use objc2_core_foundation::{
    CFArray, CFAttributedString, CFBoolean, CFDate, CFDictionary, CFNumber, CFRange, CFRetained,
    CFString, CFType, CFURL, CGPoint, CGSize, Type,
};

use objc2_core_graphics::{CGWindowListCopyWindowInfo, CGWindowListOption};

use crate::Refusal;

const KNOWN_WITHIN: Duration = Duration::from_secs(1);

pub type Element = CFRetained<AXUIElement>;

pub fn refusal(error: AXError) -> Refusal {
    match error {
        AXError::APIDisabled => Refusal::NotAllowed,
        AXError::CannotComplete => Refusal::Stuck,
        AXError::InvalidUIElement => Refusal::NoSuchPart,
        AXError::ActionUnsupported => Refusal::CannotPress,
        _ => Refusal::CannotWrite,
    }
}

/// Why nothing was done, where the error tells that for certain. Any other can come from
/// an app that has done it and failed afterwards, or was gone with it.
pub fn never_sent(error: AXError) -> Option<Refusal> {
    let certain = matches!(
        error,
        AXError::APIDisabled
            | AXError::ActionUnsupported
            | AXError::AttributeUnsupported
            | AXError::IllegalArgument
            | AXError::NotImplemented
    );
    certain.then(|| refusal(error))
}

pub fn app(pid: i32) -> Element {
    unsafe { AXUIElement::new_application(pid) }
}

/// The app the person is in, unless it is `but`: of those with a window, the one
/// in front. The list of windows is asked for its owners only, not their titles.
pub fn in_front_beside(but: i32) -> Option<Element> {
    let windows = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0)?;
    let windows: CFRetained<CFArray<CFDictionary<CFString, CFType>>> =
        unsafe { CFRetained::cast_unchecked(windows) };
    let owner = CFString::from_static_str("kCGWindowOwnerPID");
    let mut asked = vec![but];
    windows.iter().find_map(|window| {
        let pid = window.get(&owner)?.downcast_ref::<CFNumber>()?.as_i32()?;
        if asked.contains(&pid) {
            return None;
        }
        asked.push(pid);
        in_front(pid).then(|| app(pid))
    })
}

/// Whether macOS has this app in front. The app itself is not asked: it can take
/// itself for the active one. An object made earlier would tell what was then.
pub fn in_front(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid).is_some_and(|a| a.isActive())
}

pub fn runs(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid).is_some()
}

/// macOS may not know an app yet that has only just been started.
pub fn bundle_id(pid: i32) -> Option<String> {
    let started = Instant::now();
    loop {
        if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
            return Some(app.bundleIdentifier()?.to_string());
        }
        if started.elapsed() > KNOWN_WITHIN {
            return None;
        }
        sleep(Duration::from_millis(25));
    }
}

/// Whether the app takes itself for the active one.
pub fn feels_active(app: &AXUIElement) -> bool {
    let front = value(app, "AXFrontmost").ok();
    front.and_then(|v| flag(&v)) == Some(true)
}

/// The longest wait for one answer, for every part this process asks.
pub fn answer_within(seconds: f32) {
    unsafe {
        let _ = AXUIElement::new_system_wide().set_messaging_timeout(seconds);
    }
}

/// The names of attributes, made once: making them for each part would cost
/// more than the question itself.
pub struct Names(CFRetained<CFArray<CFString>>);

impl Names {
    pub fn new(names: &[&'static str]) -> Self {
        let strings: Vec<_> = names.iter().map(|n| CFString::from_static_str(n)).collect();
        Self(CFArray::from_retained_objects(&strings))
    }
}

/// Several attributes in one question. One that the part lacks is `None`.
pub fn values(element: &AXUIElement, names: &Names) -> Result<Vec<CFRetained<CFType>>, AXError> {
    let mut out: *const CFArray = null();
    let error = unsafe {
        element.copy_multiple_attribute_values(
            names.0.as_opaque(),
            AXCopyMultipleAttributeOptions(0),
            NonNull::from(&mut out),
        )
    };
    let array = NonNull::new(out.cast_mut()).map(|p| unsafe {
        CFRetained::cast_unchecked::<CFArray<CFType>>(CFRetained::<CFArray>::from_raw(p))
    });
    match (error, array) {
        (AXError::Success, Some(array)) => Ok(array.iter().collect()),
        (AXError::Success, None) => Err(AXError::Failure),
        (error, _) => Err(error),
    }
}

pub fn value(element: &AXUIElement, name: &'static str) -> Result<CFRetained<CFType>, AXError> {
    let mut out: *const CFType = null();
    let error = unsafe {
        element.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out))
    };
    match (error, NonNull::new(out.cast_mut())) {
        (AXError::Success, Some(p)) => Ok(unsafe { CFRetained::from_raw(p) }),
        (AXError::Success, None) => Err(AXError::NoValue),
        (error, _) => Err(error),
    }
}

pub fn set(element: &AXUIElement, name: &'static str, value: &CFType) -> Result<(), AXError> {
    match unsafe { element.set_attribute_value(&CFString::from_static_str(name), value) } {
        AXError::Success => Ok(()),
        error => Err(error),
    }
}

/// What the app says lies there, whatever covers its windows.
pub fn lies_at(app: &AXUIElement, at: (f64, f64)) -> Option<Element> {
    let mut found: *const AXUIElement = null();
    let error = unsafe {
        app.copy_element_at_position(at.0 as f32, at.1 as f32, NonNull::from(&mut found))
    };
    let found = NonNull::new(found.cast_mut())?;
    (error == AXError::Success).then(|| unsafe { CFRetained::from_raw(found) })
}

/// Whether the app has done away with this part.
pub fn is_gone(element: &AXUIElement) -> bool {
    matches!(value(element, "AXRole"), Err(AXError::InvalidUIElement))
}

/// An entry of a list in an app made with Qt. It says it can be pressed, answers "done" and
/// does nothing; only the pointer picks it. Told from other groups by what Qt alone gives a
/// group: the line its caret is in.
pub fn is_an_entry_of_qt(element: &AXUIElement) -> bool {
    role(element) == "Group"
        && value(element, "AXInsertionPointLineNumber").is_ok()
        && value(element, "AXChildren").map_or(true, |c| elements(&c).is_empty())
}

/// The words that are marked.
pub fn marked(element: &AXUIElement) -> Option<String> {
    value(element, "AXSelectedText").ok().and_then(|v| text(&v))
}

/// Marks a stretch of a text; one without length is the caret.
pub fn mark(element: &AXUIElement, at: isize, length: isize) -> Result<(), AXError> {
    let range = CFRange {
        location: at,
        length,
    };
    let made = unsafe { AXValue::new(AXValueType::CFRange, NonNull::from(&range).cast()) };
    let made = made.ok_or(AXError::Failure)?;
    set(element, "AXSelectedTextRange", &made)
}

pub fn position(window: &AXUIElement) -> Option<(f64, f64)> {
    let at = value(window, "AXPosition").ok()?;
    let mut point = CGPoint::ZERO;
    let at = at.downcast_ref::<AXValue>()?;
    let read = unsafe { at.value(AXValueType::CGPoint, NonNull::from(&mut point).cast()) };
    read.then_some((point.x, point.y))
}

/// Where the part stands: x, y, width, height.
pub fn frame(element: &AXUIElement) -> Option<(f64, f64, f64, f64)> {
    let (x, y) = position(element)?;
    let size = value(element, "AXSize").ok()?;
    let mut read = CGSize::ZERO;
    let size = size.downcast_ref::<AXValue>()?;
    let read_it = unsafe { size.value(AXValueType::CGSize, NonNull::from(&mut read).cast()) };
    read_it.then_some((x, y, read.width, read.height))
}

pub fn number(element: &AXUIElement, name: &'static str) -> Option<f64> {
    text(&*value(element, name).ok()?)?.trim().parse().ok()
}

pub fn set_number(element: &AXUIElement, to: f64) -> Result<(), AXError> {
    set(element, "AXValue", &CFNumber::new_f64(to))
}

pub fn move_to(window: &AXUIElement, (x, y): (f64, f64)) -> Result<(), AXError> {
    let point = CGPoint { x, y };
    let made = unsafe { AXValue::new(AXValueType::CGPoint, NonNull::from(&point).cast()) };
    let made = made.ok_or(AXError::Failure)?;
    set(window, "AXPosition", &made)
}

/// Selects these rows of a list and no others.
pub fn select_all(list: &AXUIElement, rows: &[Element]) -> Result<(), AXError> {
    set(
        list,
        "AXSelectedRows",
        &CFArray::from_retained_objects(rows),
    )?;
    let _ = set_true(list, "AXFocused");
    Ok(())
}

pub fn set_date(element: &AXUIElement, to: f64) -> Result<(), AXError> {
    let date = CFDate::new(None, to).ok_or(AXError::Failure)?;
    set(element, "AXValue", &date)
}

/// Selects a row as a click does: the list gets the focus too, for many
/// commands ask which list has it.
pub fn select(row: &AXUIElement) -> Result<(), AXError> {
    set_true(row, "AXSelected")?;
    let mut here = around(row);
    while let Some((outer, role)) = here {
        if matches!(role.as_str(), "Table" | "Outline" | "List") {
            let _ = set_true(&outer, "AXFocused");
            break;
        }
        here = around(&outer).filter(|(_, role)| role != "Window");
    }
    Ok(())
}

pub fn set_true(element: &AXUIElement, name: &'static str) -> Result<(), AXError> {
    set(element, name, CFBoolean::new(true))
}

pub fn settable(element: &AXUIElement, name: &'static str) -> bool {
    let mut out = 0u8;
    let error = unsafe {
        element.is_attribute_settable(&CFString::from_static_str(name), NonNull::from(&mut out))
    };
    error == AXError::Success && out != 0
}

pub fn actions(element: &AXUIElement) -> Vec<String> {
    let mut out: *const CFArray = null();
    let error = unsafe { element.copy_action_names(NonNull::from(&mut out)) };
    strings(error, out)
}

pub fn role(element: &AXUIElement) -> String {
    let role = value(element, "AXRole").ok().and_then(|r| text(&r));
    let role = role.unwrap_or_default();
    role.strip_prefix("AX").unwrap_or(&role).to_owned()
}

/// What the part lies in, and the role of that.
pub fn around(element: &AXUIElement) -> Option<(Element, String)> {
    let outer = self::element(&*value(element, "AXParent").ok()?)?;
    let role = role(&outer);
    Some((outer, role))
}

/// Whether keys and the commands of the menu bar go to this window, if the app tells. A
/// dialog can be the key window and never the main one.
pub fn is_key(app: &AXUIElement, window: &AXUIElement) -> Option<bool> {
    let told = |name| element(&*value(app, name).ok()?);
    let key = told("AXFocusedWindow").or_else(|| told("AXMainWindow"))?;
    Some(&*key == window)
}

/// The words of an action the app made up itself. The system hands it over as
/// `Name:Delete`, a line for its target and one for its selector.
pub fn spoken(action: &str) -> Option<&str> {
    action.strip_prefix("Name:")?.lines().next()
}

pub fn offered(actions: &[String]) -> Vec<String> {
    let mut offered: Vec<String> = Vec::new();
    for name in actions.iter().filter_map(|a| spoken(a)) {
        if !name.is_empty() && !offered.iter().any(|o| o == name) {
            offered.push(name.to_owned());
        }
    }
    offered
}

/// Whether the part has this attribute, with or without a value.
pub fn offers(element: &AXUIElement, name: &str) -> bool {
    let mut out: *const CFArray = null();
    let error = unsafe { element.copy_attribute_names(NonNull::from(&mut out)) };
    strings(error, out).iter().any(|n| n == name)
}

/// Takes over an array of names that a call handed out.
fn strings(error: AXError, array: *const CFArray) -> Vec<String> {
    let Some(array) = NonNull::new(array.cast_mut()) else {
        return Vec::new();
    };
    let array = unsafe {
        CFRetained::cast_unchecked::<CFArray<CFType>>(CFRetained::<CFArray>::from_raw(array))
    };
    if error == AXError::Success {
        array.iter().filter_map(|n| text(&n)).collect()
    } else {
        Vec::new()
    }
}

/// Sends an action. An app that opens a menu or a dialog answers only once it
/// is closed again, so the wait is short and `CannotComplete` means "sent".
pub fn perform(element: &AXUIElement, action: &str, wait: f32) -> Result<(), AXError> {
    let error = unsafe {
        let _ = element.set_messaging_timeout(wait);
        let error = element.perform_action(&CFString::from_str(action));
        let _ = element.set_messaging_timeout(0.0);
        error
    };
    match error {
        AXError::Success => Ok(()),
        error => Err(error),
    }
}

pub fn text(value: &CFType) -> Option<String> {
    if let Some(s) = value.downcast_ref::<CFString>() {
        Some(s.to_string())
    } else if let Some(s) = value.downcast_ref::<CFAttributedString>() {
        s.string().map(|s| s.to_string())
    } else if let Some(b) = value.downcast_ref::<CFBoolean>() {
        Some(if b.as_bool() { "on" } else { "off" }.into())
    } else if let Some(d) = value.downcast_ref::<CFDate>() {
        super::dates::told(d.absolute_time())
    } else if let Some(n) = value.downcast_ref::<CFNumber>() {
        n.as_f64().map(|n| n.to_string())
    } else {
        value
            .downcast_ref::<CFURL>()
            .map(|u| u.string().to_string())
    }
}

pub fn flag(value: &CFType) -> Option<bool> {
    value.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool)
}

pub fn element(value: &CFType) -> Option<Element> {
    value.downcast_ref::<AXUIElement>().map(|e| e.retain())
}

pub fn elements(value: &CFType) -> Vec<Element> {
    let Some(array) = value.downcast_ref::<CFArray>() else {
        return Vec::new();
    };
    let array: &CFArray<CFType> = unsafe { array.cast_unchecked() };
    array.iter().filter_map(|v| element(&v)).collect()
}

/// Without a bundle id: may this program reach any app at all.
pub fn trusted(bundle_id: Option<&str>, ask: bool) -> bool {
    let mut keys = vec![CFString::from_static_str("AXTrustedCheckOptionPrompt")];
    let mut values: Vec<CFRetained<CFType>> = vec![CFBoolean::new(ask).retain().into()];
    if let Some(id) = bundle_id {
        // Known since macOS 27.3; older systems pass over a key they do not know.
        keys.push(CFString::from_static_str(
            "AXTrustedCheckOptionTargetBundleIdentifier",
        ));
        values.push(CFString::from_str(id).into());
    }
    let keys: Vec<&CFString> = keys.iter().map(|k| &**k).collect();
    let values: Vec<&CFType> = values.iter().map(|v| &**v).collect();
    let options = CFDictionary::from_slices(&keys, &values);
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) }
}
