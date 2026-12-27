//! The sidebar: the game's views and everything in it as one tree
//! with an icon for each kind. Each kind folds, and its + sits at the same place on its
//! header. A double-click (or Rename in its right-click menu) renames an item where it is;
//! the menu also opens, duplicates (`duplicate.rs`), deletes (with Undo) and shows the item's
//! file. A filter box comes
//! once a game has many things.
//!
//! Shelved things stay in their lists, marked, with Add to game in their menu. The
//! libraries are offered by each kind's +: its New dialog has their cards under its form
//! (`carousel::grid`), and the Actors heading's + places one of the libraries' actors in the
//! scene open (Actors has no list of its own). Collectables lists each kind (a click opens its
//! settings, shared by every one placed), with the scene open's ones under it.

use std::path::Path;

use super::*;
use crate::icons;
use crate::theme;

/// What the sidebar keeps between frames: the filter typed, and the item being renamed (its
/// view and the name as typed).
#[derive(Default)]
pub struct Sidebar {
    filter: String,
    renaming: Option<(Thing, String)>,
    /// The rename field is new: give it the keyboard, the name selected.
    focus: bool,
    pub(super) picker: crate::picker::Picker,
}

/// Things in a game before the filter box shows.
const FILTER_FROM: usize = 16;

/// What a row of the tree is.
#[derive(Clone, PartialEq)]
enum Thing {
    /// Something with a view of its own.
    View(View),
    /// An actor: its scene, its id.
    Actor(String, String),
    /// An object: the scene to show it in, its id.
    Object(String, String),
    /// A kind of collectable.
    Kind(String),
    /// A collectable placed: its scene, its id.
    Collectable(String, String),
}

/// A row of the tree.
struct Item {
    view: View,
    name: String,
    /// Its file, for Show in Explorer.
    path: String,
    /// A mark at the row's end: its icon and what it says.
    mark: Option<(&'static str, &'static str)>,
    /// A scene's collectables: how many, and what they are ("3 Gems, 1 Coin").
    count: Option<(usize, String)>,
}

/// One kind: its title, icon, its + (accessible name, tooltip) and its rows.
struct Kind_ {
    title: &'static str,
    glyph: &'static str,
    add: Option<(&'static str, &'static str)>,
    /// Empty for Actors, which has no list of its own.
    items: Vec<Item>,
    /// The kind's folder.
    folder: &'static str,
}

/// What a click in the sidebar asked for.
enum Ask {
    Go(View),
    New(&'static str),
    /// Show it: its view, its scene with it selected, or Game settings at it.
    Open(Thing),
    Rename(Thing, String),
    StartRename(Thing, String),
    Duplicate(Thing),
    Delete(Thing),
    Show(String),
    TakeOut(String),
    AddToGame(String),
    SaveToMyLibrary(String),
    Update(String),
    /// An actor of a scene, kept in My library.
    SaveActor(String, String),
    /// A new kind of collectable, then Game settings opened at it to name it.
    NewKind(crate::collectables::NewKind),
}

impl App {
    fn kinds(&self) -> Vec<Kind_> {
        let p = self.project();
        let start = model::project_json(p)["start"]["scene"].as_str().unwrap_or("").to_owned();
        let playing = self.playing_scene();
        let shelf = crate::shelf::list(p);
        let shelved = |id: &str| shelf.iter().any(|s| s == id);
        const ON_SHELF: (&str, &str) = (icons::SHELF, "On the shelf: not in the game. Right-click to add it");
        const NEWER: (&str, &str) = (icons::RESTART, "Its library has a newer copy: right-click to update it");
        let newer = |v: &serde_json::Value| crate::mylib::newer(v).is_some();
        let mut scenes: Vec<Item> = model::scenes(p)
            .into_iter()
            .map(|s| {
                let mark = if self.console.is_some() && playing.as_deref() == Some(s.id()) {
                    Some((icons::PLAY, "The game is in this scene. Click to edit it."))
                } else if s.id() == start {
                    Some((icons::FLAG, "The game starts in this scene"))
                } else if shelved(s.id()) {
                    Some(ON_SHELF)
                } else {
                    None
                };
                let n = crate::collectables::placed(&s.scene).len();
                let count = crate::collectables::count_line(p, &s.scene).map(|line| (n, line));
                Item { view: View::Scene(s.id().into()), name: s.name().into(), path: s.path.clone(), mark, count }
            })
            .collect();
        scenes.sort_by_key(|s| !matches!(&s.view, View::Scene(id) if *id == start)); // the start first
        let scripts = model::custom_scripts(p)
            .into_iter()
            .map(|s| Item { view: View::Script(s.id().into()), name: s.name().into(), path: s.path.clone(), mark: shelved(s.id()).then_some(ON_SHELF), count: None })
            .collect();
        let code = gc_project::code::files(p)
            .into_iter()
            .map(|path| Item { view: View::Code(path.clone()), name: gc_project::code::stem(&path).into(), path, mark: None, count: None })
            .collect();
        let mark = |id: &str, v: &serde_json::Value| if shelved(id) { Some(ON_SHELF) } else { newer(v).then_some(NEWER) };
        let sounds = |music: bool| {
            music::all(p, music)
                .into_iter()
                .map(|s| Item { view: View::Music(s.id().into()), name: s.name().into(), path: s.path.clone(), mark: mark(s.id(), &s.value), count: None })
                .collect::<Vec<_>>()
        };
        let pictures = |kind: Kind| {
            assets::all(p, kind)
                .into_iter()
                .filter(|a| !crate::areas::is_area(&a.v)) // animated areas are listed under their background
                .map(|a| Item {
                    view: if kind == Kind::Sprite { View::Sprite(a.id().into()) } else { View::Background(a.id().into()) },
                    name: a.name().into(),
                    path: a.path.clone(),
                    mark: mark(a.id(), &a.v),
                    count: None,
                })
                .collect::<Vec<_>>()
        };
        let effects = crate::particles::all(p)
            .into_iter()
            .map(|a| Item { view: View::Particles(a.id().into()), name: a.name().into(), path: a.path.clone(), mark: mark(a.id(), &a.v), count: None })
            .collect();
        vec![
            Kind_ { title: "Scenes", glyph: icons::SCENE, add: Some(("New scene", "A new room, title card, intermission card or menu screen")), items: scenes, folder: "scenes" },
            Kind_ { title: "Actors", glyph: icons::PERSON, add: Some(("Place an actor", "A character, an enemy, a key and more, ready-made or from the library: placed in the scene open")), items: vec![], folder: "actors" },
            Kind_ {
                title: "Objects",
                glyph: icons::OBJECT,
                add: Some(("New object", "A thing the player can pick up, carry and use, that stays where it's left: placed in the scene open")),
                items: vec![],
                folder: "objects",
            },
            Kind_ {
                title: "Collectables",
                glyph: icons::COIN,
                add: Some(("New collectable", "A coin, a gem or a star to collect, counted across the world: placed in the scene open")),
                items: vec![],
                folder: "collectables",
            },
            Kind_ { title: "Scripts", glyph: icons::SCRIPT, add: Some(("New script", "A script any other script can call")), items: scripts, folder: "scripts" },
            Kind_ { title: "Code", glyph: icons::CPU, add: Some(("New code file", "Assembly of your own: routines that scripts call, or the engine every tick")), items: code, folder: "asm" },
            Kind_ { title: "Music", glyph: icons::MUSIC, add: Some(("New music", "A tune: rows of notes on up to three channels")), items: sounds(true), folder: "music" },
            Kind_ { title: "Sounds", glyph: icons::SPEAKER, add: Some(("New sound", "A sound effect: notes on one channel, or a recording")), items: sounds(false), folder: "sounds" },
            Kind_ {
                title: "Sprites",
                glyph: icons::SPRITE,
                add: Some(("New sprite", "A new sprite to draw, or import a PNG sheet or an Aseprite file")),
                items: pictures(Kind::Sprite),
                folder: "sprites",
            },
            Kind_ {
                title: "Particles",
                glyph: icons::PARTICLES,
                add: Some(("New particle effect", "Sparks, smoke, dust or weather: from the library, or made from nothing")),
                items: effects,
                folder: "particles",
            },
            Kind_ { title: "Backgrounds", glyph: icons::IMAGE, add: Some(("New background", "A new background to draw, or import a picture")), items: pictures(Kind::Background), folder: "backgrounds" },
        ]
    }

    /// The sidebar.
    pub(super) fn nav(&mut self, ui: &mut Ui) {
        let pal = theme::palette(ui);
        let mut ask = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let lib = self.is_my_library();
            for (v, name, glyph) in [(View::Settings, "Game settings", icons::SLIDERS), (View::World, "World", icons::MAP), (View::Variables, "Variables", icons::VARIABLES), (View::Hud(None), "HUD", icons::HEART), (View::Library, "Library", icons::BOOKS)] {
                // A My library window has no game to set up: only the library.
                if lib && v != View::Library {
                    continue;
                }
                let on = self.view == v && self.console.is_none();
                let r = row(ui, glyph, name, name, on, None);
                if r.clicked() {
                    ask = Some(Ask::Go(v.clone()));
                }
                r.context_menu(|ui| {
                    if ui.button("Open").clicked() {
                        ask = Some(Ask::Go(v.clone()));
                    }
                    // (The libraries aren't in the game's folder.)
                    if v != View::Library {
                        show_item(ui, self.dir.is_some(), "project.json", &mut ask);
                    }
                });
            }
            let mut kinds = self.kinds();
            if lib {
                // Its sprites, backgrounds, effects, songs and sounds, not the scratch game's own.
                kinds.retain(|k| matches!(k.folder, "sprites" | "backgrounds" | "particles" | "music" | "sounds"));
                for k in &mut kinds {
                    k.items.retain(|i| view_id(&i.view).is_none_or(|id| self.my_library_shows(id)));
                }
            }
            let total: usize = kinds.iter().map(|k| k.items.len()).sum();
            // The box stays while a filter is typed, so it can always be cleared.
            if total >= FILTER_FROM || !self.sidebar.filter.is_empty() {
                ui.add_space(theme::space::S);
                ui.horizontal(|ui| {
                    ui.label(theme::icon(icons::FUNNEL).color(pal.weak));
                    let r = ui.add(egui::TextEdit::singleline(&mut self.sidebar.filter).hint_text("Filter").desired_width(f32::INFINITY));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SearchInput, true, "Filter the list"));
                });
            }
            let filter = self.sidebar.filter.trim().to_lowercase();
            // The Actors heading lists the scene open's: (scene id, its name, its actors).
            let open = self.scene_ui.as_ref().and_then(|st| model::scene_by_id(self.project(), &st.scene).map(|s| (st.scene.clone(), s.name().to_owned(), st.sel.clone(), s.scene)));
            for k in kinds {
                ui.add_space(theme::space::S);
                let items: Vec<&Item> = k.items.iter().filter(|i| filter.is_empty() || i.name.to_lowercase().contains(&filter)).collect();
                let actors = k.folder == "actors"; // no list of its own
                // Objects list themselves: each opens its scene, selected there.
                let objects: Vec<(String, String, String, String)> = if k.folder == "objects" {
                    let p = self.project();
                    crate::objects::all(p)
                        .into_iter()
                        .map(|(id, o)| {
                            let sc = o["scene"].as_str().unwrap_or("").to_owned();
                            // Starting nowhere: edited from the scene open, else the start.
                            if crate::objects::starts_nowhere(&o) {
                                let open = self.scene_ui.as_ref().map(|s| s.scene.clone()).filter(|_| matches!(self.view, View::Scene(_)));
                                let at = open.or_else(|| model::project_json(p)["start"]["scene"].as_str().map(str::to_owned)).unwrap_or_default();
                                return (id.clone(), o["name"].as_str().unwrap_or(&id).to_owned(), at, "nowhere (something gives it)".to_owned());
                            }
                            let scene_name = model::scene_by_id(p, &sc).map_or(format!("?{sc}"), |s| s.name().to_owned());
                            (id.clone(), o["name"].as_str().unwrap_or(&id).to_owned(), sc, scene_name)
                        })
                        .filter(|o| filter.is_empty() || o.1.to_lowercase().contains(&filter))
                        .collect()
                } else {
                    vec![]
                };
                let listed = k.folder == "objects";
                // Collectables list their kinds: (id, name, how many placed).
                let coll = k.folder == "collectables";
                let kinds_: Vec<(String, String, usize)> = if coll {
                    let p = self.project();
                    crate::collectables::kinds(p)
                        .into_iter()
                        .map(|(id, v)| {
                            let n = crate::collectables::total(p, &id);
                            (id.clone(), v["name"].as_str().unwrap_or(&id).to_owned(), n)
                        })
                        .filter(|c| filter.is_empty() || c.1.to_lowercase().contains(&filter))
                        .collect()
                } else {
                    vec![]
                };
                if !filter.is_empty() && ((items.is_empty() && !listed && !coll) || actors || (listed && objects.is_empty()) || (coll && kinds_.is_empty())) {
                    continue;
                }
                let id = ui.make_persistent_id(("sidebar", k.title));
                let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
                let (_, _, body) = state
                    .show_header(ui, |ui| {
                        // Under the heading's words, so a right-click anywhere on it has its menu.
                        ui.style_mut().interaction.selectable_labels = false;
                        let whole = ui.interact(ui.max_rect(), id.with("menu"), egui::Sense::CLICK);
                        if let Some(add) = k.add {
                            whole.context_menu(|ui| {
                                if theme::menu_item(ui, add.0, "", true).on_hover_text(add.1).clicked() {
                                    ask = Some(Ask::New(add.0));
                                }
                            });
                        }
                        ui.label(theme::icon(k.glyph).color(pal.weak));
                        theme::group_label(ui, k.title);
                        if let Some(add) = k.add {
                            if !actors {
                                let n = if listed {
                                    objects.len()
                                } else if coll {
                                    kinds_.iter().map(|c| c.2).sum()
                                } else {
                                    k.items.len()
                                };
                                ui.label(RichText::new(n.to_string()).size(theme::size::SMALL).color(pal.weak));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::icon_button_tip(ui, icons::PLUS, add.0, add.1).clicked() {
                                    ask = Some(Ask::New(add.0));
                                }
                            });
                        }
                    })
                    .body(|ui| {
                        if actors {
                            let Some((sid, name, sel, scene)) = &open else {
                                ui.label(RichText::new("Open a scene: its actors are listed here, and + puts one in it.").size(theme::size::SMALL).color(pal.weak));
                                return;
                            };
                            let list: Vec<(String, String)> = scene["actors"].as_object().into_iter().flatten().map(|(id, a)| (id.clone(), a["name"].as_str().unwrap_or(id).to_owned())).collect();
                            if list.is_empty() {
                                ui.label(RichText::new(format!("None in {name} yet: + puts one in it.")).size(theme::size::SMALL).color(pal.weak));
                            } else {
                                ui.label(RichText::new(format!("In {name}:")).size(theme::size::SMALL).color(pal.weak));
                            }
                            for (id, actor) in list {
                                let on = matches!(sel, Some(crate::scene::Sel::Actor(a)) if *a == id);
                                let path = model::scene_by_id(self.project(), sid).map(|s| s.path).unwrap_or_default();
                                let r = Row { thing: Thing::Actor(sid.clone(), id), glyph: k.glyph, shown: actor.clone(), label: format!("{actor}, in {name}"), name: actor, on, path, tip: None };
                                self.thing(ui, r, &mut ask);
                            }
                            return;
                        }
                        if coll {
                            if kinds_.is_empty() {
                                ui.label(RichText::new("None yet: + puts one in the scene open.").size(theme::size::SMALL).color(pal.weak));
                            }
                            let p = &self.project().clone();
                            let sel = open.as_ref().and_then(|o| o.2.clone()).filter(|_| matches!(self.view, View::Scene(_)) && self.console.is_none());
                            for (id, name, n) in &kinds_ {
                                // The kind: a click opens its settings, shared by every one.
                                let label = format!("Every {name}");
                                let tip = format!("Every {name}: {}. Click to change what they all look like and do.", crate::collectables::where_line(p, id));
                                let r = Row { thing: Thing::Kind(id.clone()), glyph: k.glyph, name: name.clone(), label: format!("{label}, {n} placed"), shown: label, on: false, path: "project.json".into(), tip: Some(tip) };
                                if let Some(rect) = self.thing(ui, r, &mut ask) {
                                    let end = rect.right_center() - egui::vec2(theme::space::S, 0.0);
                                    ui.painter().text(end, egui::Align2::RIGHT_CENTER, n.to_string(), egui::FontId::proportional(theme::size::SMALL), pal.weak);
                                }
                                // Under it, the scene open's ones, each selected on the canvas.
                                if let Some((sid, scene_name, _, scene)) = &open {
                                    let here: Vec<(String, serde_json::Value)> = crate::collectables::placed(scene).into_iter().filter(|(_, c)| c["kind"] == id.as_str()).collect();
                                    ui.indent(("coll-here", id), |ui| {
                                        for (i, (cid, c)) in here.iter().enumerate() {
                                            let on = matches!(&sel, Some(crate::scene::Sel::Collectable(a)) if a == cid);
                                            let one = format!("{name} {}", i + 1);
                                            let at = format!("{one}, in {scene_name} at {}, {}", c["x"].as_i64().unwrap_or(0), c["y"].as_i64().unwrap_or(0));
                                            let path = model::scene_by_id(p, sid).map(|s| s.path).unwrap_or_default();
                                            let tip = Some(format!("In {scene_name}: click to select this one only"));
                                            let r = Row { thing: Thing::Collectable(sid.clone(), cid.clone()), glyph: icons::CIRCLE, name: one.clone(), shown: one, label: at, on, path, tip };
                                            self.thing(ui, r, &mut ask);
                                        }
                                    });
                                }
                            }
                            // A new kind: the library's, or one of the game's sprites.
                            let m = ui.menu_button(RichText::new("+ New kind").size(theme::size::SMALL), |ui| {
                                if let Some(from) = crate::collectables::new_kind_menu(ui, p) {
                                    ask = Some(Ask::NewKind(from));
                                }
                            });
                            m.response.on_hover_text("A new kind of collectable, such as a feather or a key fragment: from the library's, or with one of your own sprites");
                            return;
                        }
                        if listed {
                            if objects.is_empty() {
                                ui.label(RichText::new("None yet: + puts one in the scene open.").size(theme::size::SMALL).color(pal.weak));
                            }
                            let sel = open.as_ref().and_then(|o| o.2.clone());
                            for (id, name, sc, scene_name) in &objects {
                                let on = matches!(&sel, Some(crate::scene::Sel::Object(a)) if a == id);
                                let label = format!("{name}, starts in {scene_name}");
                                let tip = Some(format!("Starts in {scene_name}"));
                                let r = Row { thing: Thing::Object(sc.clone(), id.clone()), glyph: k.glyph, name: name.clone(), shown: name.clone(), label, on, path: "project.json".into(), tip };
                                self.thing(ui, r, &mut ask);
                            }
                            return;
                        }
                        if items.is_empty() {
                            ui.label(RichText::new("None yet").size(theme::size::SMALL).color(pal.weak));
                        }
                        for it in items {
                            if let Some(a) = self.item(ui, k.glyph, it) {
                                ask = Some(a);
                            }
                        }
                    });
                let _ = body;
            }
            ui.add_space(theme::space::S);
            ui.collapsing(RichText::new("Files").size(theme::size::SMALL).color(pal.weak), |ui| {
                for f in self.project().files.keys() {
                    let r = ui.add(egui::Label::new(RichText::new(f).small().weak()).sense(egui::Sense::CLICK));
                    r.context_menu(|ui| show_item(ui, self.dir.is_some(), f, &mut ask));
                }
            });
        });
        match ask {
            Some(Ask::Go(v)) => self.go(v),
            Some(Ask::Open(t)) => self.open_thing(ui.ctx(), t),
            Some(Ask::SaveActor(sc, id)) => self.save_actor_to_my_library(&sc, &id),
            Some(Ask::NewKind(from)) => {
                let (q, id) = crate::collectables::make_kind(self.project(), &from);
                self.history.apply(q, None);
                crate::collectables::focus_kind(ui.ctx(), &id);
                self.go(View::Settings);
            }
            Some(Ask::New("New object")) => self.new_object(),
            Some(Ask::New("New collectable")) => self.new_collectable(),
            Some(Ask::New(what)) => self.new_thing(what),
            Some(Ask::StartRename(v, name)) => {
                self.sidebar.renaming = Some((v, name));
                self.sidebar.focus = true;
            }
            Some(Ask::Rename(v, name)) => self.rename_thing(&v, &name),
            Some(Ask::Duplicate(t)) => self.duplicate_thing(ui.ctx(), &t),
            Some(Ask::Delete(v)) => self.delete_thing(&v),
            Some(Ask::TakeOut(id)) => self.take_out_of_game(&id),
            Some(Ask::AddToGame(id)) => self.add_to_game(&id),
            Some(Ask::SaveToMyLibrary(id)) => self.save_to_my_library(&id),
            Some(Ask::Update(id)) => self.update_from_library(&id),
            Some(Ask::Show(path)) => {
                if let Some(d) = &self.dir {
                    let folder = d.join(&path).parent().map(Path::to_path_buf).unwrap_or_else(|| d.clone());
                    if let Err(e) = (self.launcher)(&crate::outside::Launch { program: None, file: folder }) {
                        self.say_error(format!("Couldn't show the folder: {e}"));
                    }
                }
            }
            None => {}
        }
    }

    /// The rename field, in place of the row of `t` (called `name`), while it's being renamed.
    /// False when it isn't.
    fn rename_field(&mut self, ui: &mut Ui, t: &Thing, name: &str, ask: &mut Option<Ask>) -> bool {
        if let Some((v, text)) = &mut self.sidebar.renaming
            && v == t
        {
            let most = if matches!(t, Thing::Object(..)) { crate::objects::NAME_MAX } else { usize::MAX };
            let r = ui.add(egui::TextEdit::singleline(text).char_limit(most).desired_width(f32::INFINITY));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "New name"));
            if std::mem::take(&mut self.sidebar.focus) {
                r.request_focus();
                let mut s = egui::text_edit::TextEditState::load(ui.ctx(), r.id).unwrap_or_default();
                s.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()))));
                s.store(ui.ctx(), r.id);
            }
            // Taken, so the view behind doesn't see them too (Escape closes forms there).
            let (enter, escape) = ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::Enter), i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)));
            if escape {
                self.sidebar.renaming = None;
            } else if r.lost_focus() || enter {
                let new = text.trim().to_owned();
                self.sidebar.renaming = None;
                if !new.is_empty() && new != name {
                    *ask = Some(Ask::Rename(t.clone(), new));
                }
            }
            return true;
        }
        false
    }

    /// The row of an actor, an object or a collectable (or its rename field), with a right-click
    /// menu like the other items'. Its rectangle, unless it's being renamed.
    fn thing(&mut self, ui: &mut Ui, it: Row, ask: &mut Option<Ask>) -> Option<egui::Rect> {
        if self.rename_field(ui, &it.thing, &it.name, ask) {
            return None;
        }
        // A collectable placed has no name of its own: its kind has.
        let named = !matches!(it.thing, Thing::Collectable(..));
        let r = row(ui, it.glyph, &it.shown, &it.label, it.on, None);
        let rect = r.rect;
        let r = if let Some(tip) = it.tip { r.on_hover_text(tip) } else { r };
        let r = theme::hint(r, if named { "Click to open; double-click to rename; right-click for more" } else { "Click to select; right-click for more" });
        if named && r.double_clicked() {
            *ask = Some(Ask::StartRename(it.thing.clone(), it.name.clone()));
        } else if r.clicked() {
            *ask = Some(Ask::Open(it.thing.clone()));
        }
        r.context_menu(|ui| {
            if ui.button("Open").clicked() {
                *ask = Some(Ask::Open(it.thing.clone()));
            }
            if named && theme::menu_item(ui, "Rename", "", true).clicked() {
                *ask = Some(Ask::StartRename(it.thing.clone(), it.name.clone()));
            }
            let tip = match it.thing {
                Thing::Kind(_) => "A new kind like it, with a name of its own: none of it is placed yet",
                Thing::Collectable(..) => "Another of the same, beside it",
                _ => "A copy with a name of its own, beside it",
            };
            if theme::menu_item(ui, "Duplicate", "", true).on_hover_text(tip).clicked() {
                *ask = Some(Ask::Duplicate(it.thing.clone()));
            }
            show_item(ui, self.dir.is_some(), &it.path, ask);
            if let Thing::Actor(sc, id) = &it.thing {
                ui.separator();
                let tip = "Keep a copy in My library, with its sprite and scripts, for every game of yours (in the Library view, and under each +)";
                if theme::menu_item(ui, "Save to My library", "", true).on_hover_text(tip).clicked() {
                    *ask = Some(Ask::SaveActor(sc.clone(), id.clone()));
                }
            }
            ui.separator();
            if theme::danger(ui, "Delete").clicked() {
                *ask = Some(Ask::Delete(it.thing.clone()));
            }
        });
        Some(rect)
    }

    /// An item's row, or its rename field; its right-click menu.
    fn item(&mut self, ui: &mut Ui, glyph: &str, it: &Item) -> Option<Ask> {
        let mut ask = None;
        if self.rename_field(ui, &Thing::View(it.view.clone()), &it.name, &mut ask) {
            return ask;
        }
        let on = self.view == it.view && self.console.is_none();
        let playing = it.mark.is_some_and(|m| m.0 == icons::PLAY);
        let label = if playing { format!("{} (playing)", it.name) } else { it.name.clone() };
        let r = row(ui, glyph, &it.name, &label, on || playing, it.mark);
        // A scene's collectables: the coin and how many, at the row's end.
        let r = match &it.count {
            Some((n, line)) => {
                let pal = theme::palette(ui);
                let end = r.rect.right_center() - egui::vec2(if it.mark.is_some() { 26.0 } else { theme::space::S }, 0.0);
                let small = egui::FontId::proportional(theme::size::SMALL);
                let w = ui.painter().text(end, egui::Align2::RIGHT_CENTER, n.to_string(), small, pal.weak).width();
                let icon = egui::FontId::new(theme::size::SMALL, egui::FontFamily::Name(theme::ICONS.into()));
                ui.painter().text(end - egui::vec2(w + 2.0, 0.0), egui::Align2::RIGHT_CENTER, icons::COIN, icon, pal.weak);
                r.on_hover_text(format!("Collectables: {line}"))
            }
            None => r,
        };
        let r = theme::hint(r, "Click to open; double-click to rename; right-click for more");
        // A sprite dragged onto a scene's canvas is placed there as a prop.
        if let View::Sprite(sid) = &it.view {
            r.interact(egui::Sense::drag()).dnd_set_drag_payload(crate::props_ui::Pick::Game(sid.clone()));
        }
        let id = view_id(&it.view).map(str::to_owned);
        let shelved = id.as_deref().is_some_and(|id| crate::shelf::on_shelf(self.project(), id));
        let thing = Thing::View(it.view.clone());
        if r.double_clicked() {
            ask = Some(Ask::StartRename(thing.clone(), it.name.clone()));
        } else if r.clicked() {
            ask = Some(Ask::Go(it.view.clone()));
        }
        r.context_menu(|ui| {
            if ui.button("Open").clicked() {
                ask = Some(Ask::Go(it.view.clone()));
            }
            if theme::menu_item(ui, "Rename", "", true).clicked() {
                ask = Some(Ask::StartRename(thing.clone(), it.name.clone()));
            }
            if !matches!(it.view, View::Code(_)) && theme::menu_item(ui, "Duplicate", "", true).on_hover_text("A copy with a name of its own, opened").clicked() {
                ask = Some(Ask::Duplicate(thing.clone()));
            }
            show_item(ui, self.dir.is_some(), &it.path, &mut ask);
            // My library: sprites, backgrounds, particle effects, songs, sounds, scripts and scenes.
            if let Some(id) = id.as_ref().filter(|_| matches!(it.view, View::Sprite(_) | View::Background(_) | View::Particles(_) | View::Music(_) | View::Script(_) | View::Scene(_))) {
                ui.separator();
                let tip = if matches!(it.view, View::Script(_) | View::Scene(_)) {
                    "Keep a copy in My library, with what it uses, for every game of yours (in the Library view, and under each +)"
                } else {
                    "Keep a copy in My library, for every game of yours (in the Library view, and under each +)"
                };
                if theme::menu_item(ui, "Save to My library", "", true).on_hover_text(tip).clicked() {
                    ask = Some(Ask::SaveToMyLibrary(id.clone()));
                }
                let updates = matches!(it.view, View::Sprite(_) | View::Background(_) | View::Particles(_) | View::Music(_));
                let from = self.project().read_json(&it.path).filter(|_| updates).and_then(|v| crate::mylib::newer(&v));
                if let Some(a) = from {
                    let what = if a.mine { "Update from My library" } else { "Update from the library" };
                    if theme::menu_item(ui, what, "", true).on_hover_text("Replace it with the library's newer copy, keeping its name and what uses it").clicked() {
                        ask = Some(Ask::Update(id.clone()));
                    }
                }
            }
            if let Some(id) = &id {
                ui.separator();
                if shelved {
                    if theme::menu_item(ui, "Add to game", "", true).on_hover_text("Take it off the shelf into the game").clicked() {
                        ask = Some(Ask::AddToGame(id.clone()));
                    }
                } else if theme::menu_item(ui, "Take out of game", "", true).on_hover_text("Put it on the shelf: its files are kept, and it costs nothing").clicked() {
                    ask = Some(Ask::TakeOut(id.clone()));
                }
            }
            ui.separator();
            if theme::danger(ui, "Delete").clicked() {
                ask = Some(Ask::Delete(thing.clone()));
            }
        });
        ask
    }

    /// Show `t`: its view, its scene with it selected, or Game settings at it.
    fn open_thing(&mut self, ctx: &egui::Context, t: Thing) {
        use crate::scene::Sel;
        let (sc, sel) = match t {
            Thing::View(v) => return self.go(v),
            Thing::Kind(id) => {
                crate::collectables::focus_kind(ctx, &id);
                return self.go(View::Settings);
            }
            Thing::Actor(sc, id) => (sc, Sel::Actor(id)),
            Thing::Object(sc, id) => (sc, Sel::Object(id)),
            Thing::Collectable(sc, id) => (sc, Sel::Collectable(id)),
        };
        self.go(View::Scene(sc));
        if let Some(st) = &mut self.scene_ui {
            st.sel = Some(sel);
        }
    }

    /// The view that edits the project's asset `id`.
    pub(super) fn view_of(&self, id: &str) -> Option<View> {
        let id = id.to_owned();
        crate::shelf::item(self.project(), &id).and_then(|i| match i.folder {
            "sprites" => Some(View::Sprite(id)),
            "backgrounds" => Some(View::Background(id)),
            "particles" => Some(View::Particles(id)),
            "music" | "sounds" => Some(View::Music(id)),
            "scripts" => Some(View::Script(id)),
            "scenes" => Some(View::Scene(id)),
            _ => None,
        })
    }

    /// A card picked in a New dialog's library grid: added to the game and opened (an actor
    /// placed in the scene open), put on the shelf, or heard.
    pub(super) fn picked_in_new(&mut self, a: crate::picker::Action) {
        use crate::picker::Action;
        match a {
            Action::Add(key) if crate::library::asset(&key).is_some_and(|a| a.kind == "actor") => self.add_from_library(&key, None),
            Action::Add(key) => self.library_add(&key, LibThen::Open),
            Action::Shelve(key) => self.shelve_from_library(&key),
            Action::Audition(key) => self.audition_library(&key),
            Action::Stop => self.stop_preview(),
            Action::Kit(name) => self.place_kit(&name),
            Action::Character(key) => self.place_character(&key),
        }
    }

    /// Objects' +: a new object in the scene open (else the start), opened and selected.
    fn new_object(&mut self) {
        let p = self.project().clone();
        let open = self.scene_ui.as_ref().map(|s| s.scene.clone()).filter(|_| matches!(self.view, View::Scene(_)));
        let start = model::project_json(&p)["start"]["scene"].as_str().map(str::to_owned);
        let Some(sc) = open.or(start).or_else(|| model::scenes(&p).first().map(|s| s.id().to_owned())) else {
            self.say_error("Make a scene first: an object starts in one.".to_owned());
            return;
        };
        let (x, y) = model::free_spot(&p, &sc);
        let (q, id) = crate::objects::add(&p, &sc, x, y);
        self.history.apply(q, None);
        self.go(View::Scene(sc));
        if let Some(st) = &mut self.scene_ui {
            st.sel = Some(crate::scene::Sel::Object(id));
        }
    }

    /// Collectables' +: a new one in the scene open (else the start), selected there.
    fn new_collectable(&mut self) {
        let p = self.project().clone();
        let open = self.scene_ui.as_ref().map(|s| s.scene.clone()).filter(|_| matches!(self.view, View::Scene(_)));
        let start = model::project_json(&p)["start"]["scene"].as_str().map(str::to_owned);
        let Some(sc) = open.or(start).or_else(|| model::scenes(&p).first().map(|s| s.id().to_owned())) else {
            self.say_error("Make a scene first: a collectable is placed in one.".to_owned());
            return;
        };
        let (q, id) = crate::collectables::place_new(&p, &sc);
        self.history.apply(q, None);
        self.go(View::Scene(sc));
        if let Some(st) = &mut self.scene_ui {
            st.sel = Some(crate::scene::Sel::Collectable(id));
        }
    }

    /// The + of a kind: its New dialog.
    pub(super) fn new_thing_dialog(&mut self, what: &str) {
        self.new_thing(what);
    }

    fn new_thing(&mut self, what: &str) {
        let p = self.project();
        self.dialog = Some(match what {
            "New scene" => Dialog::NewScene(format!("Scene {}", model::scenes(p).len() + 1), None, template::Card::Room, true),
            "New script" => Dialog::NewScript(format!("Script {}", model::custom_scripts(p).len() + 1)),
            "New code file" => Dialog::NewCode(gc_project::code::free_name(p, "routines")),
            "New music" => Dialog::NewSound(true, format!("Music {}", music::all(p, true).len() + 1), 0),
            "New sound" => Dialog::NewSound(false, format!("Sound {}", music::all(p, false).len() + 1), 0),
            "New particle effect" => Dialog::NewEffect(format!("Effect {}", crate::particles::all(p).iter().filter(|a| self.my_library_shows(a.id())).count() + 1)),
            "New sprite" => {
                // (A My library window counts its own, not its scratch game's.)
                let n = assets::all(p, Kind::Sprite).iter().filter(|a| !crate::areas::is_area(&a.v) && self.my_library_shows(a.id())).count() + 1;
                Dialog::NewSprite(NewSprite::new(&format!("Sprite {n}")))
            }
            "Place an actor" => Dialog::PlaceActor,
            _ => Dialog::NewBackground(format!("Background {}", assets::all(p, Kind::Background).iter().filter(|a| self.my_library_shows(a.id())).count() + 1), 1, 1, 0),
        });
    }

    /// Give `t` the name `name`.
    fn rename_thing(&mut self, t: &Thing, name: &str) {
        let p = self.project();
        let n = name.to_owned();
        let v = match t {
            Thing::View(v) => v,
            Thing::Actor(sc, id) => return self.history.apply(model::update_scene(p, sc, |s| s["actors"][id]["name"] = n.into()), None),
            Thing::Object(_, id) => return self.history.apply(crate::objects::update(p, id, |o| o["name"] = n.into()), None),
            Thing::Kind(id) => return self.history.apply(crate::collectables::update_kind(p, id, |k| k["name"] = n.into()), None),
            Thing::Collectable(..) => return,
        };
        let q = match v {
            View::Scene(id) => model::update_scene(p, id, |s| s["name"] = n.into()),
            View::Script(id) => model::update_custom_script(p, id, |s| s["name"] = n.into()),
            View::Music(id) => music::update(p, id, |s| s["name"] = n.into()),
            View::Particles(id) => crate::particles::update(p, id, |s| s["name"] = n.into()),
            View::Sprite(id) => assets::update(p, Kind::Sprite, id, |s| s["name"] = n.into()),
            View::Background(id) => assets::update(p, Kind::Background, id, |s| s["name"] = n.into()),
            View::Code(path) => return self.rename_code(&path.clone(), name),
            _ => return,
        };
        self.history.apply(q, None);
    }

    /// Rename a file of the game's own assembly, its breakpoints and its view with it.
    fn rename_code(&mut self, from: &str, name: &str) {
        if let Some(why) = gc_project::code::bad_name(self.project(), name, Some(from)) {
            return self.say_error(format!("Couldn't rename it: {why}."));
        }
        let to = gc_project::code::path(name);
        let q = gc_project::code::rename(self.project(), from, name);
        self.history.apply(q, None);
        self.breaks = std::mem::take(&mut self.breaks).into_iter().map(|(f, l)| (if f == from { to.clone() } else { f }, l)).collect();
        if self.view == View::Code(from.to_owned()) {
            self.go(View::Code(to));
        }
    }

    /// A copy of `t`, opened.
    fn duplicate_thing(&mut self, ctx: &egui::Context, t: &Thing) {
        let p = self.project();
        let done = match t {
            Thing::View(_) => None,
            Thing::Actor(sc, id) => template::duplicate_actor(p, sc, id).map(|(q, id)| (q, Thing::Actor(sc.clone(), id))),
            Thing::Object(sc, id) => crate::objects::duplicate(p, id).map(|(q, id)| (q, Thing::Object(sc.clone(), id))),
            Thing::Kind(id) => crate::collectables::duplicate_kind(p, id).map(|(q, id)| (q, Thing::Kind(id))),
            Thing::Collectable(sc, id) => crate::collectables::duplicate(p, sc, id).map(|(q, id)| (q, Thing::Collectable(sc.clone(), id))),
        };
        if let Some((q, new)) = done {
            self.history.apply(q, None);
            return self.open_thing(ctx, new);
        }
        let Thing::View(v) = t else { return };
        let done = match v {
            View::Scene(id) => crate::duplicate::scene(p, id).map(|(q, id)| (q, View::Scene(id))),
            View::Script(id) => crate::duplicate::script(p, id).map(|(q, id)| (q, View::Script(id))),
            View::Music(id) => crate::duplicate::sound(p, id).map(|(q, id)| (q, View::Music(id))),
            View::Particles(id) => crate::duplicate::effect(p, id).map(|(q, id)| (q, View::Particles(id))),
            View::Sprite(id) => crate::duplicate::picture(p, Kind::Sprite, id).map(|(q, id)| (q, View::Sprite(id))),
            View::Background(id) => crate::duplicate::picture(p, Kind::Background, id).map(|(q, id)| (q, View::Background(id))),
            _ => return,
        };
        match done {
            Ok((q, new)) => {
                self.history.apply(q, None);
                self.go(new);
            }
            Err(e) => self.say_error(format!("Couldn't duplicate it: {e}")),
        }
    }

    /// Delete an actor, an object or a collectable, saying so with Undo (or why it can't be).
    /// False when `t` is something with a view.
    fn delete_placed(&mut self, t: &Thing) -> bool {
        let p = self.project();
        let name = |v: &serde_json::Value, id: &str| v["name"].as_str().unwrap_or(id).to_owned();
        let kind_name = |k: &serde_json::Value| crate::collectables::kind_name(p, k.as_str().unwrap_or(""));
        let scene = |sc: &str| model::scene_by_id(p, sc).map(|s| s.scene).unwrap_or_default();
        let (q, uses, said) = match t {
            Thing::View(_) => return false,
            Thing::Actor(sc, id) => (model::remove(p, sc, "actors", id), vec![], format!("Deleted the actor {}.", name(&scene(sc)["actors"][id], id))),
            Thing::Object(_, id) => (crate::objects::remove(p, id), crate::objects::uses(p, id), format!("Deleted the object {}.", crate::objects::name(p, id))),
            Thing::Collectable(sc, id) => (crate::collectables::remove(p, sc, id), vec![], format!("Deleted a collectable ({}).", kind_name(&scene(sc)["collectables"][id]["kind"]))),
            Thing::Kind(id) => {
                let n = crate::collectables::total(p, id);
                let placed = if n == 0 { String::new() } else { format!(", and the {n} placed") };
                (crate::collectables::remove_kind(p, id), crate::collectables::uses(p, id), format!("Deleted the collectable {}{placed}.", crate::collectables::kind_name(p, id)))
            }
        };
        if let Some((first, _)) = uses.first() {
            let more = if uses.len() > 1 { format!(" and {} more", model::count(uses.len() - 1, "place", "places")) } else { String::new() };
            self.say_error(format!("Couldn't delete it: it's used in {first}{more}. The Delete in its settings can delete it anyway."));
            return true;
        }
        self.history.apply(q, None);
        if let Some(st) = &mut self.scene_ui {
            use crate::scene::Sel;
            let gone = match (&st.sel, t) {
                (Some(Sel::Actor(a)), Thing::Actor(sc, id)) | (Some(Sel::Collectable(a)), Thing::Collectable(sc, id)) => a == id && st.scene == *sc,
                (Some(Sel::Object(a)), Thing::Object(_, id)) => a == id,
                (Some(Sel::Collectable(_)), Thing::Kind(_)) => true,
                _ => false,
            };
            if gone {
                st.sel = None;
            }
        }
        let undo = feedback::Act::Undo(self.project().clone());
        self.tell(theme::Tone::Info, said, Some(undo));
        true
    }

    /// Delete `t`, saying so with Undo (or why it can't be).
    fn delete_thing(&mut self, t: &Thing) {
        if self.delete_placed(t) {
            return;
        }
        let Thing::View(v) = t else { return };
        let p = self.project();
        let done = match v {
            View::Scene(id) => model::delete_scene(p, id),
            View::Script(id) => Ok(model::delete_custom_script(p, id)),
            View::Music(id) => music::delete(p, id),
            View::Particles(id) => crate::particles::delete(p, id),
            View::Sprite(id) => assets::delete(p, Kind::Sprite, id),
            View::Background(id) => assets::delete(p, Kind::Background, id),
            View::Code(path) => Ok(p.with_file(path, None)),
            _ => return,
        };
        match done {
            Ok(q) => {
                self.history.apply(q, None);
                self.deleted(v);
            }
            Err(e) => self.say_error(format!("Couldn't delete it: {e}")),
        }
    }
}

/// The row of an actor, an object or a collectable.
struct Row {
    thing: Thing,
    glyph: &'static str,
    name: String,
    /// What the row says: its name, or "Every " and it for a kind.
    shown: String,
    /// Its accessible name.
    label: String,
    on: bool,
    /// The file it's kept in, for Show in Explorer.
    path: String,
    tip: Option<String>,
}

/// A menu's Show in Explorer, for the file at `path` of a game that is `saved` in a folder.
fn show_item(ui: &mut Ui, saved: bool, path: &str, ask: &mut Option<Ask>) {
    let tip = if saved { "Open the folder its file is in" } else { "Save the game first: then it has a folder" };
    if theme::menu_item(ui, "Show in Explorer", "", saved).on_hover_text(tip).on_disabled_hover_text(tip).clicked() {
        *ask = Some(Ask::Show(path.to_owned()));
    }
}

/// The id of what a view shows, for the shelf.
fn view_id(v: &View) -> Option<&str> {
    match v {
        View::Scene(id) | View::Script(id) | View::Music(id) | View::Sprite(id) | View::Background(id) | View::Particles(id) => Some(id),
        _ => None,
    }
}

/// A row: its icon, its name, a mark at its end, chosen or not. `label` is its accessible name.
fn row(ui: &mut Ui, glyph: &str, name: &str, label: &str, on: bool, mark: Option<(&'static str, &'static str)>) -> egui::Response {
    let pal = theme::palette(ui);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    if on {
        ui.painter().rect_filled(rect, theme::RADIUS, pal.selection);
    } else if r.hovered() {
        ui.painter().rect_filled(rect, theme::RADIUS, pal.hover);
    }
    let text = if on { pal.on_selection } else { pal.text };
    let left = rect.left_center() + egui::vec2(theme::space::XS + 2.0, 0.0);
    let icon_font = egui::FontId::new(theme::size::BODY + 1.0, egui::FontFamily::Name(theme::ICONS.into()));
    ui.painter().text(left, egui::Align2::LEFT_CENTER, glyph, icon_font.clone(), if on { text } else { pal.weak });
    let room = rect.width() - 24.0 - if mark.is_some() { 22.0 } else { 6.0 };
    let shown = fit_end(ui, name, room);
    ui.painter().text(left + egui::vec2(20.0, 0.0), egui::Align2::LEFT_CENTER, shown, egui::FontId::proportional(theme::size::BODY), text);
    let mut r = r;
    if let Some((g, tip)) = mark {
        let colour = if g == icons::PLAY { pal.success } else { pal.weak };
        ui.painter().text(rect.right_center() - egui::vec2(theme::space::S, 0.0), egui::Align2::RIGHT_CENTER, g, icon_font, colour);
        r = r.on_hover_text(tip);
    }
    if name.len() > shown_len(ui, name, room) {
        r = r.on_hover_text(name);
    }
    r
}

/// How many bytes of `name` fit in `width` (all of it when it fits).
fn shown_len(ui: &Ui, name: &str, width: f32) -> usize {
    fit_end(ui, name, width).trim_end_matches('…').len()
}

/// `name` cut with "…" to fit in `width` pixels.
fn fit_end(ui: &Ui, name: &str, width: f32) -> String {
    let font = egui::FontId::proportional(theme::size::BODY);
    let w = |t: &str| ui.fonts_mut(|f| f.layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::WHITE).size().x);
    if w(name) <= width {
        return name.to_owned();
    }
    let chars: Vec<char> = name.chars().collect();
    for n in (1..chars.len()).rev() {
        let t: String = chars[..n].iter().chain(['…'].iter()).collect();
        if w(&t) <= width {
            return t;
        }
    }
    "…".into()
}
