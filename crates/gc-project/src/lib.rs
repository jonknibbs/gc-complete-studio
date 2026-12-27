//! GC COMplete Studio's projects without a window: a project as a value (`project`), the edits
//! the editor makes to it (scenes, actors, the kits, the library and the shelf, layers,
//! stamps, props, the HUD, walls, music), undo (`history`), New game's starters, and the
//! console the editor plays games in (`play`). The editor (`gc-editor`) re-exports these
//! modules and draws them; `gcs`'s headless mode (phase 32, `docs/headless.md`) runs them from
//! the command line.

pub mod areas;
pub mod assets;
pub mod cart_icon;
pub mod code;
pub mod collectables;
pub mod depth;
pub mod duplicate;
pub mod events;
pub mod expr;
pub mod guess;
pub mod guide;
pub mod history;
pub mod hud;
pub mod images;
pub mod journal;
pub mod layers;
pub mod library;
pub mod model;
pub mod music;
pub mod mylib;
pub mod objects;
pub mod ops;
pub mod paint;
pub mod particles;
pub mod play;
pub mod playtest;
pub mod problems;
pub mod project;
pub mod props;
pub mod report;
pub mod shelf;
pub mod sprites;
pub mod stamps;
pub mod starter;
pub mod template;
pub mod walk;
pub mod walls;

use std::path::PathBuf;

/// The studio's own folder in the user's config folder (`%APPDATA%\gcstudio`): the editor's
/// config, recovery copies and crash reports, and My library's default place.
pub fn studio_dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("gcstudio"))
}
