//! GC COMplete Studio's editor (egui): projects, the world and scene editors, events and
//! variables, sprites and backgrounds, music and sound effects (with Preview), Play (with
//! live watch), Export and the budget bar.
//! The binary is `gcstudio` (main.rs). Progress: docs/editor.md.

// The project and its edits, without the window: gc-project's, re-exported so the editor's
// paths (`crate::model::...`) stay as they were.
pub use gc_project::{
    areas, assets, cart_icon, depth, duplicate, events, expr, guess, history, hud, layers, library, model, music, mylib, particles, problems, project, props, shelf,
    sprites, stamps, starter, template,
};

pub mod app;
pub mod assets_ui;
pub mod audio;
pub mod code_ui;
pub mod collectables;
pub mod config;
pub mod front;
pub mod guess_ui;
pub mod hud_ui;
pub mod icons;
pub mod images;
pub mod instance;
pub mod keys;
pub mod library_ui;
pub mod import_ui;
pub mod midi;
pub mod midi_in;
pub mod music_ui;
pub mod objects;
pub mod outside;
pub mod pads;
pub mod paint;
pub mod paint_ui;
pub mod panel_sizes;
pub mod particles_ui;
pub mod picker;
pub mod play;
pub mod preview;
pub mod props_ui;
pub mod recovery;
pub mod roll;
pub mod scene;
pub mod score;
pub mod score_ui;
pub mod script_ui;
pub mod settings;
pub mod synth;
pub mod theme;
pub mod update;
pub mod variables;
pub mod walk;
pub mod walls;
pub mod world;
