mod apps;
mod awake;
mod ax;
mod hand;
mod keys;
mod marks;
mod menus;
mod overlay;
mod peek;
mod picture;
mod ways;
mod words;

use serde::Serialize;

pub use apps::{App, installed, open, running, running_in_sight};
pub use hand::{Hand, wake};
pub use marks::{Doing, Marks, draw as draw_marks};
pub use picture::{Pictured, picture, pictured};
pub use ways::{Ended, Went};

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
