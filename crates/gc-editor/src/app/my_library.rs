//! A window for My library: making and changing My library's sprites, backgrounds, songs and
//! sounds without a game. The Library view's **+ New** and an asset's **Edit in My library**
//! open one (`gcstudio --my-library=...`, a window of its own, so the game in the first window
//! is left as it is). It works on a scratch game that is never saved: Save (Ctrl+S, the
//! banner's button, or Save on closing) writes each sprite, background, song and sound made or
//! changed in it to My library (`mylib::save`), and the first window sees them when it comes
//! to the front (`library::reload_my_library`).

use std::collections::BTreeSet;

use super::*;
use crate::theme;

/// What a My library window starts with: an asset of My library to change (its key,
/// `mine:sprites/frog`), or a new one (the New dialog of `New sprite`, `New background`,
/// `New music` or `New sound`).
#[derive(Clone, Debug, PartialEq)]
pub enum LibEdit {
    Edit(String),
    New(String),
}

/// The argument that opens a My library window.
const ARG: &str = "--my-library=";

/// The New dialogs a My library window can start with, and the word each is shown with.
pub const NEW: [(&str, &str); 4] = [("New sprite", "Sprite"), ("New background", "Background"), ("New music", "Music"), ("New sound", "Sound effect")];

impl LibEdit {
    /// Its command-line argument: `--my-library=edit:mine:sprites/frog`, `--my-library=new:New sprite`.
    pub fn arg(&self) -> String {
        match self {
            LibEdit::Edit(key) => format!("{ARG}edit:{key}"),
            LibEdit::New(what) => format!("{ARG}new:{what}"),
        }
    }

    /// The request in a command-line argument, if it is one.
    pub fn parse(arg: &str) -> Option<LibEdit> {
        let rest = arg.strip_prefix(ARG)?;
        if let Some(key) = rest.strip_prefix("edit:") {
            return key.starts_with(crate::library::MINE).then(|| LibEdit::Edit(key.to_owned()));
        }
        let what = rest.strip_prefix("new:")?;
        NEW.iter().any(|(w, _)| *w == what).then(|| LibEdit::New(what.to_owned()))
    }
}

/// A My library window's own state: the scratch game's assets, which are never saved.
pub struct LibMode {
    base: BTreeSet<String>,
}

impl App {
    /// Make this window a My library window, started with `e`.
    pub fn start_my_library(&mut self, e: LibEdit) {
        let blank = template::blank_project("My library");
        let base: BTreeSet<String> = crate::shelf::items(&blank).into_iter().map(|i| i.id).collect();
        self.load(blank.clone(), None);
        self.my_library = Some(LibMode { base });
        match e {
            LibEdit::Edit(key) => match crate::library::add(&blank, &key) {
                Ok((q, id)) => {
                    self.load(q.clone(), None);
                    if let Some(v) = self.view_of(&id) {
                        self.go(v);
                    }
                }
                Err(err) => self.say_error(format!("Couldn't open it: {err}")),
            },
            LibEdit::New(what) => {
                self.view = View::Library;
                self.new_thing_dialog(&what);
            }
        }
    }

    /// Whether this is a My library window.
    pub fn is_my_library(&self) -> bool {
        self.my_library.is_some()
    }

    /// The scratch game's own sprites, backgrounds, songs and sounds: what Save writes to My
    /// library (the blank game's own are left out).
    pub fn my_library_work(&self) -> Vec<String> {
        let Some(m) = &self.my_library else { return vec![] };
        crate::shelf::items(self.project())
            .into_iter()
            .filter(|i| matches!(i.folder, "sprites" | "backgrounds" | "particles" | "music" | "sounds") && !m.base.contains(&i.id))
            .filter(|i| self.project().read_json(&i.path).is_some_and(|v| !crate::areas::is_area(&v)))
            .map(|i| i.id)
            .collect()
    }

    /// Whether `id` is one of this window's own (shown in its sidebar), in a My library window.
    pub(super) fn my_library_shows(&self, id: &str) -> bool {
        self.my_library.as_ref().is_none_or(|m| !m.base.contains(id))
    }

    /// Save: everything made or changed here written to My library.
    pub(super) fn save_my_library(&mut self) {
        let ids = self.my_library_work();
        if ids.is_empty() {
            self.say("Nothing to save yet: make a sprite, background, song or sound first.");
            return;
        }
        let mut names = vec![];
        for id in ids {
            let name = crate::shelf::item(self.project(), &id).map_or(id.clone(), |i| i.name);
            match crate::mylib::save(self.project(), &id) {
                Ok((q, _)) => {
                    self.history.apply(q, None);
                    names.push(name);
                }
                Err(e) => return self.say_error(format!("Couldn't save {name} to My library. {e}")),
            }
        }
        self.base = Some(self.project().clone());
        self.say_done(format!("Saved {} to My library: every game of yours can use it now.", names.join(", ")));
    }

    /// The banner across a My library window.
    pub(super) fn my_library_banner(&mut self, ui: &mut Ui) {
        let pal = theme::palette(ui);
        ui.horizontal(|ui| {
            ui.label(theme::icon(crate::icons::BOOKS).color(pal.accent));
            ui.label(RichText::new("My library").family(egui::FontFamily::Name(theme::SEMIBOLD.into())));
            ui.label(RichText::new("What you make or change in this window is saved to My library, for every game of yours. No game is changed.").color(pal.weak));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let r = theme::primary_icon(ui, crate::icons::FLOPPY_DISK, "Save to My library");
                if r.on_hover_text("Write what's here to My library (Ctrl+S)").clicked() {
                    self.save_my_library();
                }
                let m = ui.menu_button((theme::icon(crate::icons::PLUS), "New"), |ui| {
                    for (what, word) in NEW {
                        if ui.button(word).clicked() {
                            self.new_thing_dialog(what);
                            ui.close();
                        }
                    }
                });
                m.response.on_hover_text("Make another for My library");
            });
        });
    }

    /// In a My library window: My library's asset `key` added to the work here, and opened.
    pub(super) fn edit_here(&mut self, key: &str) {
        match crate::library::add(self.project(), key) {
            Ok((q, id)) => {
                self.history.apply(q, None);
                if let Some(v) = self.view_of(&id) {
                    self.go(v);
                }
            }
            Err(err) => self.say_error(format!("Couldn't open it: {err}")),
        }
    }

    /// Open a My library window (another gcstudio) started with `e`.
    pub fn open_my_library_window(&mut self, e: LibEdit) {
        if crate::library::my_library_dir().is_none() {
            return self.say_error("Choose My library's folder first (Choose folder... above).");
        }
        let program = match std::env::current_exe() {
            Ok(p) => p,
            Err(err) => return self.say_error(format!("Couldn't open a window for My library: {err}")),
        };
        let l = crate::outside::Launch { program: Some(program), file: PathBuf::from(e.arg()) };
        match (self.launcher)(&l) {
            Ok(()) => self.say("My library opens in a window of its own. Save there, and it's here."),
            Err(err) => self.say_error(format!("Couldn't open a window for My library: {err}")),
        }
    }
}
