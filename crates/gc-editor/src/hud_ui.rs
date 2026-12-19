//! The HUD view (phase 27, milestone 4): the game's HUD, or a scene's own, on the console's
//! screen over a scene that shows it, its elements dragged into place; beside it, the HUD's
//! place, band and scene types, its elements (with **+ Score**, **+ Lives as hearts** and
//! **+ Health bar** as starting points) and a property for each of the selected one's
//! settings; under it, values to try, a slider for each variable it shows, so a bar and
//! hearts can be seen full and empty. Pictures come from the game's sprites or the library's
//! (added on the way). The model is `hud.rs`.

use std::collections::HashMap;

use egui::{Color32, ComboBox, DragValue, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui, pos2, vec2};
use serde_json::{Value, json};

use crate::history::History;
use crate::hud::{self, Which};
use crate::images::Images;
use crate::model;
use crate::project::Project;
use crate::script_ui::ScriptUi;

pub struct HudUi {
    pub which: Which,
    /// The element selected, by id.
    pub sel: Option<String>,
    /// Values to try: a variable's value by id (its initial value when not set).
    pub values: HashMap<String, i64>,
    /// The scene drawn behind it, by id (the first that shows it when None).
    pub behind: Option<String>,
    /// An element being dragged: its id, where it was, and the pointer's travel so far.
    drag: Option<(String, (i64, i64), egui::Vec2)>,
    /// Where the screen was last drawn, on screen, and its zoom (for tests).
    pub canvas: Option<(Rect, f32)>,
    /// What went wrong last (a picture the library couldn't add).
    pub problem: Option<String>,
}

impl HudUi {
    pub fn new(which: Which) -> Self {
        HudUi { which, sel: None, values: HashMap::new(), behind: None, drag: None, canvas: None, problem: None }
    }
}

/// What the view asks the app to do.
pub enum Action {
    /// Open a scene (from "a scene's own HUD").
    Scene(String),
}

pub fn show(ui: &mut Ui, h: &mut History, images: &mut Images, st: &mut HudUi, su: &mut ScriptUi) -> Option<Action> {
    let p = h.present.clone();
    let which = st.which.clone();
    if let Which::Scene(s) = &which
        && model::scene_by_id(&p, s).is_none()
    {
        ui.label("This scene is missing.");
        return None;
    }
    let hv = hud::get(&p, &which);
    let pv = hud::preview(&p, &which, &hv);
    if st.sel.as_ref().is_some_and(|s| hud::element(&hv, s).is_none()) {
        st.sel = None;
    }
    let mut action = None;
    let wide = (ui.available_width() * 0.4).clamp(280.0, 440.0);
    let panel = egui::Panel::right("hud-inspector").resizable(true).default_size(crate::panel_sizes::size(ui, "hud-inspector", wide));
    let shown = panel.min_size(280.0).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            action = inspector(ui, h, &p, &which, &hv, &pv, st, su);
        });
    });
    crate::panel_sizes::note(ui, "hud-inspector", wide, &shown.response, false);
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| screen_view(ui, h, images, &p, &which, &hv, &pv, st));
    });
    action
}

/// The scene behind the HUD: the one chosen, else the start scene if it shows it, else the
/// first that does.
fn behind(p: &Project, which: &Which, st: &HudUi) -> Option<model::SceneFile> {
    let showing = hud::scenes_showing(p, which);
    let start = model::project_json(p)["start"]["scene"].as_str().unwrap_or("").to_owned();
    let at = st.behind.as_ref().and_then(|b| showing.iter().position(|s| s.id() == b)).or_else(|| showing.iter().position(|s| s.id() == start)).unwrap_or(0);
    showing.into_iter().nth(at)
}

#[allow(clippy::too_many_arguments)]
fn screen_view(ui: &mut Ui, h: &mut History, images: &mut Images, p: &Project, which: &Which, hv: &Value, pv: &hud::Preview, st: &mut HudUi) {
    let back = behind(p, which, st);
    ui.horizontal(|ui| {
        let showing = hud::scenes_showing(p, which);
        let l = ui.label("Behind it").id;
        let shown = back.as_ref().map_or("nothing".to_owned(), |s| s.name().to_owned());
        ComboBox::from_id_salt("hud-behind")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for s in &showing {
                    if ui.selectable_label(back.as_ref().is_some_and(|b| b.id() == s.id()), s.name()).clicked() {
                        st.behind = Some(s.id().to_owned());
                    }
                }
            })
            .response
            .labelled_by(l)
            .on_hover_text("A scene that shows this HUD, drawn behind it from its top left, as the player first sees it");
    });
    ui.add_space(4.0);
    let Some(hud_) = &pv.hud else {
        if !hv.is_object() {
            ui.weak(match which {
                Which::Game => "The game has no HUD yet. Add an element beside, or a starting point, to make one.",
                Which::Scene(_) => "This scene has no HUD of its own.",
            });
        }
        if let Some(m) = &pv.problem {
            crate::theme::message(ui, crate::theme::Tone::Error, format!("The HUD can't be read: {m}"));
        }
        return;
    };
    // Every element is drawn here, those hidden at the start too.
    let mut all = hud::Preview { hud: pv.hud.clone(), recs: pv.recs.clone(), vars: pv.vars.clone(), boxes: vec![], problem: None };
    for r in &mut all.recs {
        r.shown = true;
    }
    let mut pens = hud::screen(p, back.as_ref().map(|s| &s.scene), Some(hud_));
    hud::draw(p, which, &all, &mut pens, &st.values);
    let z = ((ui.available_width() - 8.0) / 200.0).floor().clamp(1.0, 5.0);
    let (area, _) = ui.allocate_exact_size(vec2(200.0 * z, 160.0 * z), Sense::hover());
    let resp = ui.interact(area, egui::Id::unique("hud-screen"), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "The HUD on the screen"));
    st.canvas = Some((area, z));
    let painter = ui.painter_at(area);
    let tex = images.texture(ui.ctx(), "hud-screen", crate::images::hash_pens(&pens), || crate::images::color_image(&pens, (0, 0, 200, 160), false, false));
    painter.image(tex.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    let to = |x: i32, y: i32| area.min + vec2(x as f32 * z, y as f32 * z);
    let rect = |b: (i32, i32, i32, i32)| Rect::from_min_max(to(b.0, b.1), to(b.0 + b.2, b.1 + b.3));
    // The band's edge, and each element's box (the selected one bold).
    if hud_.place != gc_studio::hud::Place::Over {
        let y0 = gc_studio::hud::band_y0(hud_);
        let edge = if y0 == 0 { hud_.height as i32 } else { y0 };
        painter.line_segment([to(0, edge), to(200, edge)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(230, 120, 30, 200)));
    }
    let accent = crate::theme::palette(ui).accent;
    for (id, b) in &pv.boxes {
        let on = st.sel.as_deref() == Some(id.as_str());
        let stroke = if on { Stroke::new(2.0, accent) } else { Stroke::new(1.0, Color32::from_rgba_unmultiplied(120, 120, 255, 140)) };
        painter.rect_stroke(rect((b.0 - 1, b.1 - 1, b.2 + 2, b.3 + 2)), 0.0, stroke, StrokeKind::Inside);
    }
    let hit = |pos: egui::Pos2| {
        let (x, y) = (((pos.x - area.min.x) / z) as i32, ((pos.y - area.min.y) / z) as i32);
        pv.boxes.iter().rev().find(|(_, b)| x >= b.0 && x < b.0 + b.2 && y >= b.1 && y < b.1 + b.3).map(|(id, _)| id.clone())
    };
    if let Some(pos) = resp.hover_pos()
        && (hit(pos).is_some() || st.drag.is_some())
    {
        ui.ctx().set_cursor_icon(if st.drag.is_some() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
    }
    if resp.clicked() {
        st.sel = resp.interact_pointer_pos().and_then(hit);
    }
    if resp.drag_started()
        && let Some(id) = resp.interact_pointer_pos().and_then(hit)
        && let Some(e) = hud::element(hv, &id)
    {
        st.sel = Some(id.clone());
        st.drag = Some((id, (e["x"].as_i64().unwrap_or(0), e["y"].as_i64().unwrap_or(0)), vec2(0.0, 0.0)));
    }
    if let Some((id, from, moved)) = &mut st.drag {
        *moved += resp.drag_delta();
        let to = (from.0 + (moved.x / z).round() as i64, from.1 + (moved.y / z).round() as i64);
        let now = hud::element(hv, id).map(|e| (e["x"].as_i64().unwrap_or(0), e["y"].as_i64().unwrap_or(0)));
        if now != Some(to) {
            h.apply(hud::move_element(p, which, id, to), Some(&format!("hud:drag:{id}")));
        }
        if resp.drag_stopped() || !resp.dragged() {
            st.drag = None;
        }
    }
    crate::theme::hint(resp, "Click an element to select it; drag it to move it, a pixel at a time.");
    if let Some(m) = &pv.problem {
        crate::theme::message(ui, crate::theme::Tone::Error, m.clone());
    }
    if let Some(m) = &st.problem {
        crate::theme::message(ui, crate::theme::Tone::Error, m.clone());
    }
    values(ui, p, which, hv, st);
}

/// Values to try: a slider for each variable the HUD shows.
fn values(ui: &mut Ui, p: &Project, which: &Which, hv: &Value, st: &mut HudUi) {
    let used = hud::used_vars(hv);
    if used.is_empty() {
        return;
    }
    let known = hud::variables(p, which);
    ui.add_space(8.0);
    crate::theme::section(ui, "Values to try", true, |ui| {
        ui.weak("Only here: the game starts each at its own value.");
        for v in &used {
            let Some((_, name, initial)) = known.iter().find(|k| &k.0 == v) else { continue };
            let hi = top_of(hv, v, p);
            let mut x = st.values.get(v).copied().unwrap_or(*initial);
            let r = crate::theme::row(ui, name, |ui| ui.add(egui::Slider::new(&mut x, 0..=hi)));
            if r.changed() {
                st.values.insert(v.clone(), x);
            }
        }
        if !st.values.is_empty() && crate::theme::quiet(ui, "Back to their starting values").clicked() {
            st.values.clear();
        }
    });
}

/// The most a slider for `var` needs: a bar's maximum, icons' count (twice, in halves), a
/// number's digits' worth (at most 9,999).
fn top_of(hv: &Value, var: &str, p: &Project) -> i64 {
    let mut hi = 9;
    for e in hud::elements(hv) {
        if e["max"] == var {
            hi = hi.max(999);
        }
        if e["var"] != var {
            continue;
        }
        let n = match e["kind"].as_str().unwrap_or("") {
            "bar" => e["max"].as_i64().unwrap_or_else(|| model::project_json(p)["variables"][e["max"].as_str().unwrap_or("")]["initial"].as_i64().unwrap_or(100).max(1)),
            "icons" if e["beside"] == true => 99,
            "icons" => e["max"].as_i64().unwrap_or(3) * if e["half"] == true { 2 } else { 1 },
            "number" => 10i64.pow(e["digits"].as_u64().unwrap_or(5).min(4) as u32) - 1,
            _ => 999,
        };
        hi = hi.max(n);
    }
    hi
}

const PLACES: [(&str, &str); 3] = [("top", "A band at the top"), ("bottom", "A band at the bottom"), ("over", "Over the scene")];
const SHADES: [&str; 4] = ["White", "Light", "Dark", "Black"];
const TYPES: [(&str, &str); 4] = [("topdown", "Walk around"), ("platformer", "Platformer"), ("pointclick", "Point and click"), ("shmup", "Shoot-'em-up")];

#[allow(clippy::too_many_arguments)]
fn inspector(ui: &mut Ui, h: &mut History, p: &Project, which: &Which, hv: &Value, pv: &hud::Preview, st: &mut HudUi, su: &mut ScriptUi) -> Option<Action> {
    let mut action = None;
    match which {
        Which::Game => ui.heading("The game's HUD"),
        Which::Scene(s) => ui.heading(format!("{}'s own HUD", model::scene_by_id(p, s).map_or(s.clone(), |s| s.name().to_owned()))),
    };
    ui.weak("What the player sees all the time: a score, lives, a health bar, drawn again by the console whenever what they show changes.");
    ui.add_space(4.0);
    if hv.is_object() {
        crate::theme::section(ui, "Where", true, |ui| place(ui, h, p, which, hv));
    }
    crate::theme::section(ui, "Elements", true, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Score").on_hover_text("SCORE and the score variable in 5 digits (made if the game has none)").clicked() {
                add(Ok(hud::add_score(p, which)), h, st);
            }
            if ui.button("+ Lives as hearts").on_hover_text("The lives variable as hearts, full and empty, from the library (lives made, at 3, if the game has none)").clicked() {
                add(hud::add_hearts(p, which), h, st);
            }
            if ui.button("+ Health bar").on_hover_text("The energy (or a new health variable) as a bar out of 100").clicked() {
                add(Ok(hud::add_health(p, which)), h, st);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (kind, label, tip) in [
                ("text", "+ Text", "Words, with {$name} for a variable's value"),
                ("number", "+ Number", "A variable in digits"),
                ("bar", "+ Bar", "A variable out of a maximum, as a bar"),
                ("icons", "+ Icons", "A variable as a row of pictures: hearts, lives"),
                ("picture", "+ Picture", "A sprite's frame, drawn as it is"),
            ] {
                if ui.button(label).on_hover_text(tip).clicked() {
                    let var = hud::variables(p, which).first().map(|v| v.0.clone());
                    let needs_var = kind != "text" && kind != "picture";
                    let needs_pic = kind == "icons" || kind == "picture";
                    let (q, var) = match var {
                        Some(v) => (p.clone(), v),
                        None if needs_var => crate::template::global_or_new(p, "number", 0, ""),
                        None => (p.clone(), String::new()),
                    };
                    let sprite = if needs_pic { hud::library_sprite(&q, hud::HEART) } else { Ok((q.clone(), String::new())) };
                    add(
                        sprite.map(|(q, s)| {
                            let (el, size) = hud::new_element(kind, &var, &s);
                            hud::add_element(&q, which, el, size)
                        }),
                        h,
                        st,
                    );
                }
            }
        });
        let els = hud::elements(hv);
        if els.is_empty() {
            ui.weak("No elements yet.");
        }
        for e in &els {
            let id = e["id"].as_str().unwrap_or("").to_owned();
            let text = format!("{}  ({id})", hud::describe(p, which, e));
            if ui.selectable_label(st.sel.as_deref() == Some(id.as_str()), text).clicked() {
                st.sel = Some(id);
            }
        }
        let _ = pv;
    });
    if let Some(id) = st.sel.clone()
        && let Some(e) = hud::element(hv, &id)
    {
        crate::theme::section(ui, "Element", true, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            element_form(ui, h, p, which, &e, st, su);
        });
    }
    if let Which::Scene(s) = which {
        ui.add_space(6.0);
        if crate::theme::quiet(ui, "Open the scene").clicked() {
            action = Some(Action::Scene(s.clone()));
        }
    }
    if hv.is_object() && *which == Which::Game {
        ui.separator();
        if crate::theme::danger(ui, "Remove the HUD").on_hover_text("The game shows no HUD; scenes with their own keep theirs").clicked() {
            h.apply(hud::remove_game_hud(p), None);
            st.sel = None;
        }
    }
    action
}

/// An element added (selected), or why it couldn't be.
fn add(q: Result<(Project, String), String>, h: &mut History, st: &mut HudUi) {
    match q {
        Ok((q, id)) => {
            h.apply(q, None);
            st.sel = Some(id);
            st.problem = None;
        }
        Err(m) => st.problem = Some(m),
    }
}

/// Where the HUD goes: its place, the band's height and paper, and (the game's) the scene
/// types that show it.
fn place(ui: &mut Ui, h: &mut History, p: &Project, which: &Which, hv: &Value) {
    let cur = hv["place"].as_str().unwrap_or("top").to_owned();
    crate::theme::row(ui, "Place", |ui| {
        ComboBox::from_id_salt("hud-place")
            .selected_text(PLACES.iter().find(|x| x.0 == cur).map_or(cur.as_str(), |x| x.1))
            .show_ui(ui, |ui| {
                for (k, label) in PLACES {
                    if ui.selectable_label(k == cur, label).clicked() {
                        h.apply(hud::update(p, which, |hv| hv["place"] = k.into()), None);
                    }
                }
            })
            .response
    })
    .on_hover_text("A band is a strip the world isn't drawn in: the HUD draws fast there, whatever the camera does. Over the scene suits a screen that doesn't scroll.");
    if cur == "over" {
        return;
    }
    let height = hv["height"].as_i64().unwrap_or(16);
    crate::theme::row(ui, "Height", |ui| {
        ComboBox::from_id_salt("hud-height")
            .selected_text(format!("{height} pixels"))
            .show_ui(ui, |ui| {
                for v in [8, 16, 24, 32] {
                    if ui.selectable_label(v == height, format!("{v} pixels")).clicked() {
                        h.apply(hud::update(p, which, |hv| hv["height"] = v.into()), None);
                    }
                }
            })
            .response
    });
    let paper = hv["paper"].as_u64().unwrap_or(0).min(3) as usize;
    crate::theme::row(ui, "Paper", |ui| {
        ComboBox::from_id_salt("hud-paper")
            .selected_text(SHADES[paper])
            .show_ui(ui, |ui| {
                for (v, name) in SHADES.iter().enumerate() {
                    if ui.selectable_label(v == paper, *name).clicked() {
                        h.apply(hud::update(p, which, |hv| hv["paper"] = v.into()), None);
                    }
                }
            })
            .response
    });
    if *which != Which::Game {
        return;
    }
    let on: Vec<String> = hv["scenes"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
    ui.label("Shown in scenes of these types (none ticked: all)");
    ui.horizontal_wrapped(|ui| {
        for (k, label) in TYPES {
            let mut t = on.iter().any(|x| x == k);
            if ui.checkbox(&mut t, label).changed() {
                let mut next: Vec<&str> = TYPES.iter().map(|x| x.0).filter(|x| if *x == k { t } else { on.iter().any(|o| o == x) }).collect();
                if next.len() == TYPES.len() {
                    next.clear();
                }
                h.apply(
                    hud::update(p, which, |hv| {
                        if next.is_empty() {
                            hv.as_object_mut().map(|o| o.remove("scenes"));
                        } else {
                            hv["scenes"] = json!(next);
                        }
                    }),
                    None,
                );
            }
        }
    });
}

/// A number field of an element, applied as it changes (a run of changes is one undo).
#[allow(clippy::too_many_arguments)]
fn num(ui: &mut Ui, h: &mut History, p: &Project, which: &Which, e: &Value, key: &str, label: &str, range: std::ops::RangeInclusive<i64>, default: i64) {
    let id = e["id"].as_str().unwrap_or("");
    let mut v = e[key].as_i64().unwrap_or(default);
    let r = crate::theme::row(ui, label, |ui| ui.add(DragValue::new(&mut v).range(range)));
    if r.changed() {
        h.apply(hud::update_element(p, which, id, |e| e[key] = v.into()), Some(&format!("hud:{id}:{key}")));
    }
}

/// A tick box of an element.
#[allow(clippy::too_many_arguments)]
fn flag(ui: &mut Ui, h: &mut History, p: &Project, which: &Which, e: &Value, key: &str, label: &str, default: bool, tip: &str) {
    let id = e["id"].as_str().unwrap_or("");
    let mut v = e[key].as_bool().unwrap_or(default);
    if ui.checkbox(&mut v, label).on_hover_text(tip).changed() {
        h.apply(
            hud::update_element(p, which, id, |e| {
                if v == default {
                    e.as_object_mut().map(|o| o.remove(key));
                } else {
                    e[key] = v.into();
                }
            }),
            None,
        );
    }
}

/// A choice of words for an element's field.
#[allow(clippy::too_many_arguments)]
fn pick(ui: &mut Ui, h: &mut History, p: &Project, which: &Which, e: &Value, key: &str, label: &str, choices: &[(&str, &str)], default: &str) {
    let id = e["id"].as_str().unwrap_or("");
    let cur = e[key].as_str().unwrap_or(default).to_owned();
    crate::theme::row(ui, label, |ui| {
        ComboBox::from_id_salt(("hud-pick", key))
            .selected_text(choices.iter().find(|c| c.0 == cur).map_or(cur.as_str(), |c| c.1))
            .show_ui(ui, |ui| {
                for (k, name) in choices {
                    if ui.selectable_label(*k == cur, *name).clicked() {
                        h.apply(hud::update_element(p, which, id, |e| e[key] = (*k).into()), None);
                    }
                }
            })
            .response
    });
}

/// A shade of an element's field (0 white to 3 black).
#[allow(clippy::too_many_arguments)]
fn shade(ui: &mut Ui, h: &mut History, p: &Project, which: &Which, e: &Value, key: &str, label: &str, default: u64) {
    let id = e["id"].as_str().unwrap_or("");
    let cur = e[key].as_u64().unwrap_or(default).min(3) as usize;
    crate::theme::row(ui, label, |ui| {
        ComboBox::from_id_salt(("hud-shade", key))
            .selected_text(SHADES[cur])
            .show_ui(ui, |ui| {
                for (v, name) in SHADES.iter().enumerate() {
                    if ui.selectable_label(v == cur, *name).clicked() {
                        h.apply(hud::update_element(p, which, id, |e| e[key] = v.into()), None);
                    }
                }
            })
            .response
    });
}

/// The variable an element shows (`key`: `var`, or a bar's maximum).
#[allow(clippy::too_many_arguments)]
fn var_pick(ui: &mut Ui, h: &mut History, p: &Project, which: &Which, e: &Value, key: &str, label: &str, number: Option<i64>) {
    let id = e["id"].as_str().unwrap_or("");
    let vars = hud::variables(p, which);
    let cur = e[key].as_str().unwrap_or("").to_owned();
    let shown = match (&e[key], number) {
        (Value::Number(n), Some(_)) => format!("the number {n}"),
        _ => vars.iter().find(|v| v.0 == cur).map_or(if cur.is_empty() { "none".into() } else { cur.clone() }, |v| v.1.clone()),
    };
    crate::theme::row(ui, label, |ui| {
        ComboBox::from_id_salt(("hud-var", key))
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if let Some(n) = number
                    && ui.selectable_label(e[key].is_number(), "A number").clicked()
                {
                    h.apply(hud::update_element(p, which, id, |e| e[key] = n.into()), None);
                }
                for (vid, name, _) in &vars {
                    if ui.selectable_label(*vid == cur, name).clicked() {
                        h.apply(hud::update_element(p, which, id, |e| e[key] = vid.clone().into()), None);
                    }
                }
            })
            .response
    });
}

/// A picture of a sprite (`key`: `icon`, `empty` or `picture`): the game's sprites, or the
/// library's HUD pictures and collectables (added to the game when picked); then its
/// animation and frame. `optional`: "nothing" may be picked.
#[allow(clippy::too_many_arguments)]
fn picture_pick(ui: &mut Ui, h: &mut History, p: &Project, which: &Which, e: &Value, key: &str, label: &str, optional: bool, st: &mut HudUi) {
    let id = e["id"].as_str().unwrap_or("").to_owned();
    let pic = &e[key];
    let sprite = pic.as_str().or(pic["sprite"].as_str()).unwrap_or("").to_owned();
    let sprites = model::sprites(p);
    let name_of = |s: &str| sprites.iter().find(|x| x["id"] == s).and_then(|x| x["name"].as_str()).unwrap_or(s).to_owned();
    let shown = if sprite.is_empty() { "nothing".to_owned() } else { name_of(&sprite) };
    let set = |h: &mut History, q: Project, v: Option<Value>| {
        h.apply(
            hud::update_element(&q, which, &id, |e| match v {
                Some(v) => e[key] = v,
                None => {
                    e.as_object_mut().map(|o| o.remove(key));
                }
            }),
            None,
        );
    };
    crate::theme::row(ui, label, |ui| {
        ComboBox::from_id_salt(("hud-pic", key))
            .selected_text(shown)
            .height(360.0)
            .show_ui(ui, |ui| {
                if optional && ui.selectable_label(sprite.is_empty(), "nothing").clicked() {
                    set(h, p.clone(), None);
                }
                for s in sprites.iter().filter(|s| !crate::areas::is_area(s)) {
                    let sid = s["id"].as_str().unwrap_or("");
                    if ui.selectable_label(sid == sprite, s["name"].as_str().unwrap_or(sid)).clicked() {
                        set(h, p.clone(), Some(json!({ "sprite": sid })));
                    }
                }
                ui.separator();
                ui.weak("From the library");
                for a in crate::library::assets().into_iter().filter(|a| !a.mine && a.kind == "sprite" && matches!(a.category.as_deref(), Some("hud") | Some("collectable"))) {
                    if crate::library::has_copy(p, &a.id) {
                        continue;
                    }
                    if ui.selectable_label(false, &a.name).clicked() {
                        match hud::library_sprite(p, &a.id) {
                            Ok((q, sid)) => set(h, q, Some(json!({ "sprite": sid }))),
                            Err(m) => st.problem = Some(m),
                        }
                    }
                }
            })
            .response
    });
    // Its animation and frame.
    let Some(s) = sprites.iter().find(|s| s["id"] == sprite.as_str()) else { return };
    let anims: Vec<String> = s["animations"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let cur = pic["animation"].as_str().map(str::to_owned);
    if anims.len() > 1 {
        let shown = cur.clone().unwrap_or_else(|| if anims.iter().any(|a| a == "idle") { "idle".into() } else { anims[0].clone() });
        crate::theme::row(ui, "Animation", |ui| {
            ComboBox::from_id_salt(("hud-anim", key))
                .selected_text(&shown)
                .show_ui(ui, |ui| {
                    for a in &anims {
                        if ui.selectable_label(*a == shown, a).clicked() {
                            let mut v = json!({ "sprite": sprite });
                            if a != "idle" {
                                v["animation"] = a.clone().into();
                            }
                            set(h, p.clone(), Some(v));
                        }
                    }
                })
                .response
        });
    }
    let frames = crate::props::picture(s, &json!({ "animation": cur })).map_or(1, |(.., f)| f.len());
    if frames > 1 {
        let mut f = pic["frame"].as_i64().unwrap_or(0);
        let r = crate::theme::row(ui, "Frame", |ui| ui.add(DragValue::new(&mut f).range(0..=frames as i64 - 1)));
        if r.changed() {
            let mut v = if pic.is_object() { pic.clone() } else { json!({ "sprite": sprite }) };
            v["frame"] = f.into();
            set(h, p.clone(), Some(v));
        }
    }
}

const PADS: [(&str, &str); 3] = [("zero", "Zeros before (007)"), ("space", "Spaces before (  7)"), ("none", "None (7, then spaces)")];

fn element_form(ui: &mut Ui, h: &mut History, p: &Project, which: &Which, e: &Value, st: &mut HudUi, su: &mut ScriptUi) {
    let id = e["id"].as_str().unwrap_or("").to_owned();
    let kind = e["kind"].as_str().unwrap_or("").to_owned();
    // Its id: what Show the HUD and Hide the HUD name it by.
    let key = format!("hud-id:{id}");
    let l = ui.label("Id (what Show the HUD and Hide the HUD call it)").id;
    let (r, changed) = crate::script_ui::buffered(ui, su, &key, &id, |t| TextEdit::singleline(t).desired_width(200.0));
    r.labelled_by(l);
    let typed = su.edits.get(&key).cloned();
    let bad = |t: &str| -> Option<&str> {
        if t.is_empty() || !t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            Some("Letters, digits and _ only")
        } else if t != id && model::hud_elements(p).iter().any(|x| x == t) {
            Some("Another element has that id")
        } else {
            None
        }
    };
    if let Some(t) = changed
        && bad(&t).is_none()
    {
        h.apply(rename(p, which, &id, &t), Some(&key));
        st.sel = Some(t.clone());
        su.edits.remove(&key);
        su.edits.insert(format!("hud-id:{t}"), t);
    }
    if let Some(m) = typed.as_deref().and_then(bad) {
        crate::theme::message(ui, crate::theme::Tone::Error, m);
    }
    ui.horizontal(|ui| {
        for (k, max) in [("x", 199), ("y", 159)] {
            let mut v = e[k].as_i64().unwrap_or(0);
            let l = ui.label(k).id;
            if ui.add(DragValue::new(&mut v).range(0..=max)).labelled_by(l).changed() {
                h.apply(hud::update_element(p, which, &id, |e| e[k] = v.into()), Some(&format!("hud:{id}:{k}")));
            }
        }
        ui.weak(if hud::get(p, which)["place"] == "over" { "on the screen" } else { "in the band" });
    });
    match kind.as_str() {
        "text" => {
            let place = crate::expr::Place { scene: match which {
                Which::Scene(s) => Some(s.clone()),
                Which::Game => None,
            }, actor: None, custom: None };
            let scope = crate::expr::Scope::new(p, &place);
            let shown = crate::expr::text_names(e["text"].as_str().unwrap_or(""), &scope);
            let key = format!("hud-text:{id}");
            let l = ui.label("Text ({$name} shows a variable's value)").id;
            let (r, changed) = crate::script_ui::buffered(ui, su, &key, &shown, |t| TextEdit::singleline(t).desired_width(f32::INFINITY));
            r.labelled_by(l);
            if let Some(t) = changed {
                let v = crate::expr::text_ids(&t, &scope);
                h.apply(hud::update_element(p, which, &id, |e| e["text"] = v.into()), Some(&key));
            }
            ink(ui, h, p, which, e);
        }
        "number" => {
            var_pick(ui, h, p, which, e, "var", "Variable", None);
            num(ui, h, p, which, e, "digits", "Digits", 1..=6, 5);
            pick(ui, h, p, which, e, "pad", "Padding", &PADS, "zero");
            ink(ui, h, p, which, e);
        }
        "bar" => {
            var_pick(ui, h, p, which, e, "var", "Variable", None);
            var_pick(ui, h, p, which, e, "max", "Out of", Some(100));
            if e["max"].is_number() {
                num(ui, h, p, which, e, "max", "Maximum", 1..=32767, 100);
            }
            num(ui, h, p, which, e, "length", "Length", 2..=200, 48);
            num(ui, h, p, which, e, "thickness", "Thickness", 1..=32, 6);
            pick(ui, h, p, which, e, "from", "Fills from", &[("left", "The left"), ("right", "The right"), ("bottom", "The bottom")], "left");
            shade(ui, h, p, which, e, "full", "Full", 3);
            shade(ui, h, p, which, e, "empty", "Empty", 1);
            flag(ui, h, p, which, e, "border", "A border", true, "A black line round the bar");
            num(ui, h, p, which, e, "segments", "Segments (0: none)", 0..=100, 0);
        }
        "icons" => {
            var_pick(ui, h, p, which, e, "var", "Variable", None);
            picture_pick(ui, h, p, which, e, "icon", "Picture", false, st);
            flag(ui, h, p, which, e, "beside", "One picture, the number beside it", false, "A coin and how many: the picture, then the variable as a number");
            if e["beside"] == true {
                num(ui, h, p, which, e, "digits", "Digits", 1..=6, 2);
                pick(ui, h, p, which, e, "pad", "Padding", &PADS, "none");
                ink(ui, h, p, which, e);
            } else {
                num(ui, h, p, which, e, "max", "At most", 1..=100, 3);
                picture_pick(ui, h, p, which, e, "empty", "Empty picture", true, st);
                flag(ui, h, p, which, e, "half", "Counts halves", false, "Each picture is two: 5 is two and a half hearts");
                num(ui, h, p, which, e, "gap", "Gap", 0..=16, 1);
            }
        }
        "picture" => picture_pick(ui, h, p, which, e, "picture", "Picture", false, st),
        _ => {}
    }
    flag(ui, h, p, which, e, "shown", "Shown at the start", true, "Unticked, it shows when an event shows it");
    // Its condition: shown only while it holds.
    let place = crate::expr::Place { scene: match which {
        Which::Scene(s) => Some(s.clone()),
        Which::Game => None,
    }, actor: None, custom: None };
    let scope = crate::expr::Scope::new(p, &place);
    let shown = if e["when"].is_null() { String::new() } else { crate::expr::print(&e["when"], &scope) };
    let key = format!("hud-when:{id}");
    let l = ui.label("Only while (a condition; empty: always)").id;
    let (r, changed) = crate::script_ui::buffered(ui, su, &key, &shown, |t| TextEdit::singleline(t).desired_width(f32::INFINITY).hint_text("lives > 0"));
    r.labelled_by(l).on_hover_text("Shown only while this holds, checked each tick: a key's picture while it's carried.");
    if let Some(t) = changed {
        if t.trim().is_empty() {
            h.apply(hud::update_element(p, which, &id, |e| {
                e.as_object_mut().map(|o| o.remove("when"));
            }), Some(&key));
        } else if let Ok(v) = crate::expr::parse(&t, &scope) {
            h.apply(hud::update_element(p, which, &id, |e| e["when"] = v), Some(&key));
        }
    }
    if let Some(t) = su.edits.get(&key)
        && !t.trim().is_empty()
        && let Err(m) = crate::expr::parse(t, &scope)
    {
        crate::theme::message(ui, crate::theme::Tone::Error, m);
    }
    ui.horizontal(|ui| {
        if ui.button("Up").on_hover_text("Earlier in the list").clicked() {
            h.apply(hud::reorder(p, which, &id, -1), None);
        }
        if ui.button("Down").on_hover_text("Later in the list").clicked() {
            h.apply(hud::reorder(p, which, &id, 1), None);
        }
        if crate::theme::danger(ui, "Delete").clicked() {
            h.apply(hud::remove_element(p, which, &id), None);
            st.sel = None;
        }
    });
}

/// Dark or light ink.
fn ink(ui: &mut Ui, h: &mut History, p: &Project, which: &Which, e: &Value) {
    pick(ui, h, p, which, e, "ink", "Ink", &[("dark", "Dark"), ("light", "Light (on a dark band)")], "dark");
}

/// The element renamed, and the events that show and hide it by its old id.
fn rename(p: &Project, which: &Which, from: &str, to: &str) -> Project {
    let q = hud::update_element(p, which, from, |e| e["id"] = to.into());
    crate::events::rename_hud_element(&q, from, to)
}
