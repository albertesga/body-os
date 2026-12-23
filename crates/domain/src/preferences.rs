//! App preferences that are neither profile nor training data.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AppPreferences {
    /// Offer YouTube tutorials. Nothing is requested until the user plays one, so it is on
    /// by default; off hides every tutorial and stops the local bridge from answering.
    pub online_videos: bool,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            online_videos: true,
        }
    }
}
