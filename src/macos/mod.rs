mod ax;
mod hand;

use serde::Serialize;

pub use hand::Hand;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Allowed,
    /// Other apps may be reached, this one not.
    OtherAppsOnly,
    None,
}

/// Whether macOS lets this program reach the app. It can change at any time,
/// so ask again instead of keeping the answer. `ask` lets macOS ask the person.
pub fn permission(bundle_id: &str, ask: bool) -> Permission {
    if ax::trusted(Some(bundle_id), ask) {
        Permission::Allowed
    } else if ax::trusted(None, false) {
        Permission::OtherAppsOnly
    } else {
        Permission::None
    }
}
