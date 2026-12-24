//! Collectables (phase 16, milestone 8; docs/engine.md, Collectables): kinds of thing to
//! collect (a coin, a gem, a heart: project.json `collectables`), placed in scenes (a scene's
//! `collectables`). Each one placed stays taken once taken, across scenes and in the save,
//! unless its kind comes back each time its scene starts. A kind has a name, a sprite and an
//! On collect script; Game settings lists the kinds, and the canvas places them.

use egui::{ComboBox, DragValue, TextEdit, Ui};
use serde_json::Value;

use crate::expr::Place;
use crate::history::History;
use crate::model::{self, update_project_json};
use crate::project::Project;
use crate::script_ui::{self, ScriptUi};
pub use gc_project::collectables::*;

/// The new-kind menu's body, for + Kind and the sidebar's + New kind: the library's
/// collectables, then the game's sprites. The one picked, if any.
pub fn new_kind_menu(ui: &mut Ui, p: &Project) -> Option<NewKind> {
    let mut picked = None;
    let choices = new_kind_choices(p);
    let weak = |ui: &mut Ui, t: &str| ui.label(egui::RichText::new(t).size(crate::theme::size::SMALL).weak());
    weak(ui, "From the library");
    for (_, c) in choices.iter().filter(|c| matches!(c.1, NewKind::Library(_))) {
        let NewKind::Library(name) = c else { continue };
        if ui.button(*name).on_hover_text(format!("A new kind with the library's {name} picture")).clicked() {
            picked = Some(c.clone());
        }
    }
    ui.separator();
    weak(ui, "From your sprites");
    let mine: Vec<&(String, NewKind)> = choices.iter().filter(|c| matches!(c.1, NewKind::Sprite(_))).collect();
    if mine.is_empty() {
        weak(ui, "Your game has no sprites yet");
    }
    for (label, c) in mine {
        let name = label.trim_end_matches(" (your sprite)");
        if ui.button(name).on_hover_text(format!("A new kind with your sprite {name}, named after it: rename it after")).clicked() {
            picked = Some(c.clone());
        }
    }
    if picked.is_some() {
        ui.close();
    }
    picked
}

/// The kind Game settings' Collectables opens and scrolls to on its next frame (the
/// sidebar's click on a kind).
fn focus_id() -> egui::Id {
    egui::Id::unique("collectables-focus")
}

/// Ask Game settings to open kind `id`'s settings and scroll to them.
pub fn focus_kind(ctx: &egui::Context, id: &str) {
    ctx.data_mut(|d| d.insert_temp(focus_id(), id.to_owned()));
}

/// The kind Game settings is asked to open, if any (left for `settings` to take).
pub fn focused(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<String>(focus_id()))
}

/// The inspector of collectable `id` in scene `sid`: its kind and place, then the kind's own
/// settings, shared by every one of it.
pub fn inspector(ui: &mut Ui, h: &mut History, su: &mut ScriptUi, sid: &str, id: &str) -> Option<Asked> {
    let p = h.present.clone();
    let c = model::scene_by_id(&p, sid).and_then(|s| get(&s.scene, id))?;
    let kid = c["kind"].as_str().unwrap_or("").to_owned();
    let mut asked = None;
    let kname = kind_name(&p, &kid);
    ui.horizontal(|ui| {
        ui.heading(&kname);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::theme::danger(ui, "Delete").on_hover_text("Delete this one (Delete); its kind stays").clicked() {
                h.apply(remove(&p, sid, id), None);
                asked = Some(Asked::Deleted);
            }
        });
    });
    if asked.is_some() {
        return asked;
    }
    let all = kinds(&p);
    let k = kind(&p, &kid);
    let n = total(&p, &kid);
    let one = if n == 1 { format!("The only {kname} in the game.") } else { format!("A collectable: one of {n} {}.", plural(&kname)) };
    ui.weak(match &k {
        Some(k) if comes_back(k) => format!("{one} Touching it collects it. It is back each time the scene starts."),
        _ => format!("{one} Touching it collects it. It stays taken, in every scene and in the save."),
    });
    crate::theme::section(ui, &format!("This {} only", kname.to_lowercase()), true, |ui| {
        crate::theme::row(ui, "Kind", |ui| {
            ComboBox::from_id_salt("collectable-kind").selected_text(kind_name(&p, &kid)).show_ui(ui, |ui| {
                for (k2, v) in &all {
                    if ui.selectable_label(*k2 == kid, v["name"].as_str().unwrap_or(k2)).clicked() && *k2 != kid {
                        let to = k2.clone();
                        h.apply(update_project_json(&update(&p, sid, id, |c| c["kind"] = to.into()), model::bump_layout), None);
                    }
                }
                ui.separator();
                for (label, from) in new_kind_choices(&p) {
                    if ui.selectable_label(false, format!("New kind: {label}")).clicked() {
                        let (q, k2) = make_kind(&p, &from);
                        let q = update(&q, sid, id, |c| c["kind"] = k2.into());
                        h.apply(update_project_json(&q, model::bump_layout), None);
                    }
                }
            }).response
        });
        ui.horizontal(|ui| {
            ui.add_space(crate::theme::LABEL_WIDTH + ui.spacing().item_spacing.x);
            for f in ["x", "y"] {
                let mut v = c[f].as_i64().unwrap_or(0);
                let l = ui.label(f).id;
                if ui.add(DragValue::new(&mut v).range(-64..=4095)).labelled_by(l).changed() {
                    h.apply(update(&p, sid, id, |c| c[f] = v.into()), Some(&format!("collectable:{id}:{f}")));
                }
            }
        });
    });
    if k.is_some() {
        let title = if n == 1 { format!("Every {kname} (this is the only one)") } else { format!("Every {kname} (all {n} of them)") };
        crate::theme::section(ui, &title, true, |ui| {
            crate::theme::message(ui, crate::theme::Tone::Info, every_line(&p, &kid));
            kind_editor(ui, h, su, &kid)
        });
    }
    asked
}

/// A kind's settings: its name, sprite, whether it comes back, and its On collect script.
pub fn kind_editor(ui: &mut Ui, h: &mut History, su: &mut ScriptUi, id: &str) {
    let p = h.present.clone();
    let Some(k) = kind(&p, id) else { return };
    ui.push_id(("kind", id), |ui| {
        let set = |h: &mut History, field: &str, f: &dyn Fn(&mut Value)| h.apply(update_kind(&p, id, |k| f(k)), Some(&format!("kind:{id}:{field}")));
        let mut name = k["name"].as_str().unwrap_or("").to_owned();
        if crate::theme::row(ui, "Name", |ui| ui.add(TextEdit::singleline(&mut name).char_limit(15).desired_width(f32::INFINITY))).changed() {
            set(h, "name", &|k| k["name"] = name.clone().into());
        }
        let sprites: Vec<Value> = model::sprites(&p).into_iter().filter(|s| !crate::areas::is_area(s)).collect();
        let cur = k["sprite"].as_str().unwrap_or("").to_owned();
        let shown = sprites.iter().find(|s| s["id"] == cur.as_str()).and_then(|s| s["name"].as_str()).unwrap_or(&cur).to_owned();
        crate::theme::row(ui, "Sprite", |ui| {
            ComboBox::from_id_salt("kind-sprite").selected_text(shown).show_ui(ui, |ui| {
                for s in &sprites {
                    let sid = s["id"].as_str().unwrap_or("").to_owned();
                    if ui.selectable_label(sid == cur, s["name"].as_str().unwrap_or(&sid)).clicked() {
                        set(h, "sprite", &|k| k["sprite"] = sid.clone().into());
                    }
                }
            }).response
        });
        let mut back = comes_back(&k);
        if ui
            .checkbox(&mut back, "Comes back each time its scene starts")
            .on_hover_text("Like coins: taken again on every visit, and not kept in the save. Unticked, each one stays taken for good, kept in the save.")
            .changed()
        {
            h.apply(set_comes_back(&p, id, back), None);
        }
        let name = k["name"].as_str().unwrap_or(id);
        ui.weak(format!("Text shows how many with {{${name}}} (taken), {{${name}.total}}, {{${name}.left}} and {{${name}.here}} (left in the scene)."));
        ui.label("On collect");
        script_ui::editor(ui, h, su, "project.json", &format!("/collectables/{id}/script"), &Place::default());
    });
}

/// Game settings' Collectables: each kind, and + Kind from the library's or the game's sprites.
pub fn settings(ui: &mut Ui, h: &mut History, su: &mut ScriptUi) {
    let p = h.present.clone();
    ui.weak("Things to collect across the world. Each kind's settings here are shared by every one placed. Place them in a scene with New collectable on its canvas, or the sidebar's Collectables.");
    // The kind the sidebar asked for: opened and scrolled to, once.
    let focus = ui.ctx().data_mut(|d| d.remove_temp::<String>(focus_id()));
    for (id, k) in kinds(&p) {
        let n = total(&p, &id);
        let title = format!("{} ({n} placed)", k["name"].as_str().unwrap_or(&id));
        let mut header = egui::CollapsingHeader::new(egui::RichText::new(&title).family(egui::FontFamily::Name(crate::theme::SEMIBOLD.into()))).id_salt(egui::Id::unique(("kind-section", &id))).default_open(false);
        let asked = focus.as_deref() == Some(id.as_str());
        if asked {
            header = header.open(Some(true));
        }
        let r = header.show(ui, |ui| {
            crate::theme::message(ui, crate::theme::Tone::Info, every_line(&p, &id));
            kind_editor(ui, h, su, &id);
            ui.add_space(4.0);
            let used = uses(&p, &id);
            if crate::variables::delete_button(ui, su, &id, &used) {
                h.apply(remove_kind(&p, &id), None);
            }
        });
        if asked {
            r.header_response.scroll_to_me(Some(egui::Align::TOP));
        }
    }
    let m = ui.menu_button("+ Kind", |ui| {
        if let Some(from) = new_kind_menu(ui, &p) {
            let (q, id) = make_kind(&p, &from);
            h.apply(q, None);
            focus_kind(ui.ctx(), &id);
        }
    });
    m.response.on_hover_text("A new kind of collectable: from the library's, or with one of your own sprites");
}
