//! Objects (phase 16): things that stay where they were left, across scenes and in the save
//! (project.json `objects`; docs/engine.md, Objects). Each starts in a scene, where its
//! canvas shows it and its inspector edits it: its name, sprite, place, whether the player
//! picks it up, and its Use table, what using it does on an actor, in a trigger or anywhere.
//! One that starts nowhere (`NOWHERE`) is out of the world until something gives it, as a
//! character hands something over: it is edited from whichever scene is open.

use egui::{ComboBox, DragValue, TextEdit, Ui};
use serde_json::{Value, json};

use crate::expr::Place;
use crate::history::History;
use crate::model;
use crate::script_ui::{self, ScriptUi};
pub use gc_project::objects::*;

/// The inspector of object `id`.
pub fn inspector(ui: &mut Ui, h: &mut History, su: &mut ScriptUi, id: &str) -> Option<Asked> {
    let p = h.present.clone();
    let o = get(&p, id)?;
    let mut asked = None;
    let set = |h: &mut History, field: &str, f: &dyn Fn(&mut Value)| h.apply(update(&p, id, |o| f(o)), Some(&format!("object:{id}:{field}")));
    ui.horizontal(|ui| {
        ui.heading("Object");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let used = uses(&p, id);
            if crate::variables::delete_button(ui, su, id, &used) {
                h.apply(remove(&p, id), None);
                asked = Some(Asked::Deleted);
            }
        });
    });
    if asked.is_some() {
        return asked;
    }
    ui.weak("It stays where it was left, in every scene and in the save. It is an actor here while its scene plays.");
    crate::theme::section(ui, "Object", true, |ui| {
        let mut name = o["name"].as_str().unwrap_or("").to_owned();
        let nr = crate::theme::row(ui, "Name", |ui| ui.add(TextEdit::singleline(&mut name).char_limit(15).desired_width(f32::INFINITY)));
        crate::keys::rename_target(&nr, 1);
        if nr.changed() {
            set(h, "name", &|o| o["name"] = name.clone().into());
        }
        let sprites: Vec<Value> = model::sprites(&p).into_iter().filter(|s| !crate::areas::is_area(s)).collect();
        let cur = o["sprite"].as_str().unwrap_or("").to_owned();
        let shown = sprites.iter().find(|s| s["id"] == cur.as_str()).and_then(|s| s["name"].as_str()).unwrap_or(&cur).to_owned();
        crate::theme::row(ui, "Sprite", |ui| {
            ComboBox::from_id_salt("object-sprite").selected_text(shown).show_ui(ui, |ui| {
                for s in &sprites {
                    let sid = s["id"].as_str().unwrap_or("").to_owned();
                    if ui.selectable_label(sid == cur, s["name"].as_str().unwrap_or(&sid)).clicked() {
                        set(h, "sprite", &|o| o["sprite"] = sid.clone().into());
                    }
                }
            }).response
        });
        let scenes = model::scenes(&p);
        let home = o["scene"].as_str().unwrap_or("").to_owned();
        let nowhere = home == NOWHERE;
        let home_name = if nowhere { NOWHERE_LABEL.to_owned() } else { scenes.iter().find(|s| s.id() == home).map_or(format!("?{home}"), |s| s.name().to_owned()) };
        crate::theme::row(ui, "Starts in", |ui| {
            ComboBox::from_id_salt("object-scene").selected_text(home_name).show_ui(ui, |ui| {
                if ui.selectable_label(nowhere, NOWHERE_LABEL).on_hover_text("Out of the world until something gives it: a character's script (Give the player an object), or a use that swaps another object for it.").clicked() && !nowhere {
                    set(h, "scene", &|o| o["scene"] = NOWHERE.into());
                }
                for s in &scenes {
                    if ui.selectable_label(s.id() == home, s.name()).clicked() && s.id() != home {
                        let to = s.id().to_owned();
                        // From nowhere, it lands somewhere free in the scene.
                        let at = nowhere.then(|| model::free_spot(&p, &to));
                        set(h, "scene", &|o| {
                            o["scene"] = to.clone().into();
                            if let Some((x, y)) = at {
                                o["x"] = x.into();
                                o["y"] = y.into();
                            }
                        });
                        asked = Some(Asked::MovedTo(to));
                    }
                }
            }).response
        });
        if nowhere {
            ui.weak("Nothing shows it until something gives it to the player.");
        }
        if !nowhere {
            ui.horizontal(|ui| {
                ui.add_space(crate::theme::LABEL_WIDTH + ui.spacing().item_spacing.x);
                for k in ["x", "y"] {
                    let mut v = o[k].as_i64().unwrap_or(0);
                    let l = ui.label(k).id;
                    if ui.add(DragValue::new(&mut v).range(-64..=4095)).labelled_by(l).changed() {
                        set(h, k, &|o| o[k] = v.into());
                    }
                }
            });
        }
        let mut carry = o["carry"].as_bool().unwrap_or(true);
        if ui
            .checkbox(&mut carry, "The player picks it up")
            .on_hover_text("With the talk button (A; B in a platformer), facing it, or a tap on it with the adventure's tap. It then shows in the inventory.")
            .changed()
        {
            set(h, "carry", &|o| o["carry"] = carry.into());
        }
        let mut solid = o["solid"] == true;
        if ui.checkbox(&mut solid, "Solid: the player can't walk through it").changed() {
            set(h, "solid", &|o| o["solid"] = solid.into());
        }
        let mut kept = saved(&o);
        if ui.checkbox(&mut kept, "Its place is kept in the save").changed() {
            h.apply(set_saved(&p, id, kept), None);
        }
    });
    crate::theme::section(ui, "Using it", true, |ui| use_table(ui, h, su, id, &o));
    asked
}

/// The Use table: each entry what it's used on, its script, and what happens to it then.
fn use_table(ui: &mut Ui, h: &mut History, su: &mut ScriptUi, id: &str, o: &Value) {
    let p = h.present.clone();
    ui.weak("When it's used (Use an object, or a tap with it in hand), the first entry that fits runs: the player facing the actor within reach, standing in the trigger, or anywhere. When none fits, the inventory's \"nothing happens\" line shows (Game settings).");
    let entries = o["uses"].as_array().cloned().unwrap_or_default();
    let targets = targets(&p);
    let others: Vec<(String, String)> = all(&p).into_iter().filter(|(k, _)| k != id).map(|(k, v)| (k, v["name"].as_str().unwrap_or("").to_owned())).collect();
    let n = entries.len();
    for (i, u) in entries.iter().enumerate() {
        ui.push_id(("use", i), |ui| {
            ui.separator();
            let on = if u["on"].is_null() { json!("anywhere") } else { u["on"].clone() };
            ui.horizontal(|ui| {
                crate::theme::row(ui, &format!("{}. Used on", i + 1), |ui| {
                    ComboBox::from_id_salt("use-on").width(220.0).truncate().selected_text(on_label(&p, &on)).show_ui(ui, |ui| {
                        for (v, label) in &targets {
                            if ui.selectable_label(*v == on, label).clicked() {
                                let v = v.clone();
                                h.apply(update(&p, id, |o| o["uses"][i]["on"] = v), None);
                            }
                        }
                    }).response
                });
                if i > 0 && ui.small_button("\u{2191}").on_hover_text("Earlier: tried before the one above").clicked() {
                    h.apply(update(&p, id, |o| o["uses"].as_array_mut().unwrap().swap(i, i - 1)), None);
                }
                if i + 1 < n && ui.small_button("\u{2193}").on_hover_text("Later").clicked() {
                    h.apply(update(&p, id, |o| o["uses"].as_array_mut().unwrap().swap(i, i + 1)), None);
                }
                if ui.small_button("\u{00d7}").on_hover_text("Remove this entry and its script").clicked() {
                    h.apply(update(&p, id, |o| {
                        o["uses"].as_array_mut().unwrap().remove(i);
                        if o["uses"].as_array().is_some_and(|a| a.is_empty()) {
                            o.as_object_mut().unwrap().remove("uses");
                        }
                    }), None);
                }
            });
            let then = &u["then"];
            let (kind, swap) = match (then.as_str(), then["swap"].as_str()) {
                (Some("take"), _) => ("take", None),
                (_, Some(s)) => ("swap", Some(s.to_owned())),
                _ => ("keep", None),
            };
            const THEN: [(&str, &str); 3] = [("keep", "the player keeps it"), ("take", "it's used up"), ("swap", "it's swapped for")];
            ui.horizontal(|ui| {
                crate::theme::row(ui, "Then", |ui| {
                    ComboBox::from_id_salt("use-then").selected_text(THEN.iter().find(|t| t.0 == kind).unwrap().1).show_ui(ui, |ui| {
                        for (k, label) in THEN {
                            if ui.selectable_label(k == kind, label).clicked() && k != kind {
                                let v = match k {
                                    "take" => json!("take"),
                                    "swap" => json!({ "swap": others.first().map_or("", |o| o.0.as_str()) }),
                                    _ => Value::Null,
                                };
                                h.apply(update(&p, id, |o| {
                                    if v.is_null() {
                                        o["uses"][i].as_object_mut().unwrap().remove("then");
                                    } else {
                                        o["uses"][i]["then"] = v;
                                    }
                                }), None);
                            }
                        }
                    }).response
                });
                if let Some(s) = swap {
                    let shown = others.iter().find(|o| o.0 == s).map_or(format!("?{s}"), |o| o.1.clone());
                    let r = ComboBox::from_id_salt("use-swap").selected_text(shown).show_ui(ui, |ui| {
                        for (k, name) in &others {
                            if ui.selectable_label(*k == s, name).clicked() {
                                let k = k.clone();
                                h.apply(update(&p, id, |o| o["uses"][i]["then"] = json!({ "swap": k })), None);
                            }
                        }
                    });
                    r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Swapped for"));
                }
            });
            let at = Place { scene: on_scene(&p, &on), actor: None, custom: None };
            script_ui::editor(ui, h, su, "project.json", &format!("/objects/{id}/uses/{i}/script"), &at);
        });
    }
    ui.add_space(4.0);
    if ui.button("+ Use").on_hover_text("Something using it does: on an actor, in a trigger, or anywhere").clicked() {
        // The home scene's first actor is the likeliest thing to use it on.
        let home = o["scene"].as_str().unwrap_or("");
        let first = model::scene_by_id(&p, home).and_then(|s| s.scene["actors"].as_object().and_then(|a| a.keys().next().cloned()));
        let on = first.map_or(json!("anywhere"), |a| json!({ "actor": a }));
        h.apply(update(&p, id, |o| {
            if !o["uses"].is_array() {
                o["uses"] = json!([]);
            }
            o["uses"].as_array_mut().unwrap().push(json!({ "on": on }));
        }), None);
    }
}
