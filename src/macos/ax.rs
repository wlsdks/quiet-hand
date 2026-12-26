//! The few accessibility calls the hand needs, with their errors named.

use std::ptr::{NonNull, null};

use objc2_application_services::{
    AXCopyMultipleAttributeOptions, AXError, AXIsProcessTrustedWithOptions, AXUIElement,
};
use objc2_core_foundation::{
    CFArray, CFAttributedString, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType,
    CFURL, Type,
};

use crate::Refusal;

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

pub fn app(pid: i32) -> Element {
    unsafe { AXUIElement::new_application(pid) }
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
