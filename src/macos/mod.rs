mod apps;
mod ask;
mod awake;
mod ax;
mod dates;
mod hand;
mod heard;
mod keys;
mod marks;
mod menus;
mod overlay;
mod peek;
mod picture;
mod reach;
mod ways;
mod words;

use serde::Serialize;

pub use apps::{App, bundle_id_of, installed, open, running, running_in_sight};
pub use ask::{ask, in_korean};
pub use dates::time_told;
pub use hand::{Asks, Hand, wake};
pub use heard::Heard;
pub use marks::{Doing, Marks, draw as draw_marks};
pub use picture::{
    Pictured, Written, get_reader_ready, may_see_the_screen, picture, pictured, written_in,
};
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

/// Whether macOS lets this program reach any app at all. With `ask`, macOS asks the person
/// and puts this program into its list; the question about one app alone does not do that.
pub fn permission_at_all(ask: bool) -> bool {
    ax::trusted(None, ask)
}
