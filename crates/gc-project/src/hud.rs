//! The HUD in the editor (phase 27, milestone 4): the game's HUD (project.json's `hud`) and a
//! scene's own (its `hud`), their elements, and the preview drawn by the compiler's own code
//! (`gc_studio::hud::records` and `gc_studio::engine::hud_onto`), so what the HUD view and the
//! scene canvas show is what the engine draws. The format is in `docs/studio.md`, HUD.

use std::collections::HashMap;

use gc_studio::hud::{Hud, Place, Record};
use gc_studio::image::Pens;
use serde_json::{Value, json};

use crate::model;
use crate::project::Project;

/// Whose HUD: the game's, or a scene's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Which {
    Game,
    Scene(String),
}

/// What a scene shows, as its `hud` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Game,
    None,
    Own,
}

/// The library's HUD pictures the starting points use.
pub const HEART: &str = "sprites/hud/hud_heart";

/// The HUD's JSON (Null when there is none).
pub fn get(p: &Project, w: &Which) -> Value {
    match w {
        Which::Game => model::project_json(p)["hud"].clone(),
        Which::Scene(s) => model::scene_by_id(p, s).map(|s| s.scene["hud"].clone()).filter(Value::is_object).unwrap_or(Value::Null),
    }
}

/// The HUD changed by `f` (made, a top band, if there is none).
pub fn update(p: &Project, w: &Which, f: impl FnOnce(&mut Value)) -> Project {
    let fix = |h: &mut Value| {
        if !h.is_object() {
            *h = json!({ "place": "top", "height": 16, "elements": [] });
        }
        f(h);
    };
    match w {
        Which::Game => model::update_project_json(p, |j| fix(&mut j["hud"])),
        Which::Scene(s) => model::update_scene(p, s, |sc| fix(&mut sc["hud"])),
    }
}

/// The game's HUD taken away.
pub fn remove_game_hud(p: &Project) -> Project {
    model::update_project_json(p, |j| {
        j.as_object_mut().map(|o| o.remove("hud"));
    })
}

/// What a scene's `hud` says.
pub fn choice(scene: &Value) -> Choice {
    match &scene["hud"] {
        Value::String(s) if s == "none" => Choice::None,
        Value::Object(_) => Choice::Own,
        _ => Choice::Game,
    }
}

/// The scene set to show the game's HUD, none, or its own (a copy of the game's, without its
/// scene types, or a new top band).
pub fn set_choice(p: &Project, scene: &str, c: Choice) -> Project {
    let game = get(p, &Which::Game);
    model::update_scene(p, scene, |s| match c {
        Choice::Game => {
            s.as_object_mut().map(|o| o.remove("hud"));
        }
        Choice::None => s["hud"] = "none".into(),
        Choice::Own => {
            let mut h = if game.is_object() { game.clone() } else { json!({ "place": "top", "height": 16, "elements": [] }) };
            h.as_object_mut().map(|o| o.remove("scenes"));
            s["hud"] = h;
        }
    })
}

/// The HUD a scene shows: its own, the game's when the scene's type shows it, or none.
pub fn of_scene(p: &Project, scene: &Value) -> Option<(Which, Value)> {
    match choice(scene) {
        Choice::None => None,
        Choice::Own => Some((Which::Scene(scene["id"].as_str().unwrap_or("").to_owned()), scene["hud"].clone())),
        Choice::Game => {
            let g = get(p, &Which::Game);
            let kinds = g["scenes"].as_array();
            let ty = scene["type"].as_str().unwrap_or("topdown");
            (g.is_object() && kinds.is_none_or(|k| k.is_empty() || k.iter().any(|x| x == ty))).then_some((Which::Game, g))
        }
    }
}

/// The scenes that show this HUD.
pub fn scenes_showing(p: &Project, w: &Which) -> Vec<model::SceneFile> {
    model::scenes(p).into_iter().filter(|s| of_scene(p, &s.scene).is_some_and(|(x, _)| &x == w)).collect()
}

/// A HUD's elements.
pub fn elements(h: &Value) -> Vec<Value> {
    h["elements"].as_array().cloned().unwrap_or_default()
}

/// The element `id` of the HUD.
pub fn element(h: &Value, id: &str) -> Option<Value> {
    elements(h).into_iter().find(|e| e["id"] == id)
}

/// The element changed by `f`.
pub fn update_element(p: &Project, w: &Which, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    update(p, w, |h| {
        if let Some(e) = h["elements"].as_array_mut().and_then(|a| a.iter_mut().find(|e| e["id"] == id)) {
            f(e);
        }
    })
}

/// The element moved to (x, y), kept on the screen.
pub fn move_element(p: &Project, w: &Which, id: &str, (x, y): (i64, i64)) -> Project {
    update_element(p, w, id, |e| {
        e["x"] = x.clamp(0, 199).into();
        e["y"] = y.clamp(0, 159).into();
    })
}

pub fn remove_element(p: &Project, w: &Which, id: &str) -> Project {
    update(p, w, |h| {
        if let Some(a) = h["elements"].as_array_mut() {
            a.retain(|e| e["id"] != id);
        }
    })
}

/// An element moved up (earlier) or down the list.
pub fn reorder(p: &Project, w: &Which, id: &str, by: i64) -> Project {
    update(p, w, |h| {
        let Some(a) = h["elements"].as_array_mut() else { return };
        let Some(i) = a.iter().position(|e| e["id"] == id) else { return };
        let j = i as i64 + by;
        if (0..a.len() as i64).contains(&j) {
            a.swap(i, j as usize);
        }
    })
}

/// `base`, or `base_2`, `base_3`, ...: the first id no element of any HUD has (an id names an
/// element in Show the HUD and Hide the HUD, across the game's HUDs).
pub fn new_id(p: &Project, base: &str) -> String {
    let taken = model::hud_elements(p);
    if !taken.iter().any(|t| t == base) {
        return base.to_owned();
    }
    (2..).map(|n| format!("{base}_{n}")).find(|c| !taken.contains(c)).unwrap()
}

/// The element added to the HUD (its id made free), at the first free place for a `w` x `h`
/// box. Returns its id.
pub fn add_element(p: &Project, w: &Which, mut el: Value, size: (i64, i64)) -> (Project, String) {
    let id = new_id(p, el["id"].as_str().unwrap_or("element"));
    el["id"] = id.clone().into();
    let h = get(p, w);
    let (x, y) = free_spot(p, w, &h, size);
    el["x"] = x.into();
    el["y"] = y.into();
    let q = update(p, w, |h| {
        if !h["elements"].is_array() {
            h["elements"] = json!([]);
        }
        h["elements"].as_array_mut().unwrap().push(el);
    });
    (q, id)
}

/// The first place, left to right in rows 8 pixels apart, where a `w` x `h` box is clear of
/// the HUD's elements by `GAP` pixels and fits (in the band, or on the screen); the top left
/// if none is.
fn free_spot(p: &Project, which: &Which, h: &Value, (w, ht): (i64, i64)) -> (i64, i64) {
    let pv = preview(p, which, h);
    let y0 = pv.hud.as_ref().map_or(0, |h| gc_studio::hud::band_y0(h) as i64);
    let bottom = match pv.hud.as_ref().map(|h| (h.place, h.height)) {
        Some((Place::Over, _)) | None => 160,
        Some((_, ht)) => ht as i64,
    };
    const GAP: i64 = 4;
    let clear = |x: i64, y: i64| {
        pv.boxes.iter().all(|(_, b)| {
            let (bx, by, bw, bh) = (b.0 as i64, b.1 as i64 - y0, b.2 as i64, b.3 as i64);
            x + w + GAP <= bx || bx + bw + GAP <= x || y + ht <= by || by + bh <= y
        })
    };
    let mut y = 2.min(bottom - ht).max(0);
    while y + ht <= bottom {
        let mut x = 4;
        while x + w <= 200 {
            if clear(x, y) {
                return (x, y);
            }
            x += 2;
        }
        y += 8;
    }
    (0, 0)
}

/// The global or scene variables a HUD may use: (id, name, initial).
pub fn variables(p: &Project, w: &Which) -> Vec<(String, String, i64)> {
    let mut out = vec![];
    let mut add = |o: &Value, flags: bool| {
        for (id, v) in o.as_object().into_iter().flatten() {
            if flags || v["kind"] != "flag" {
                out.push((id.clone(), v["name"].as_str().unwrap_or(id).to_owned(), v["initial"].as_i64().unwrap_or(0)));
            }
        }
    };
    if let Which::Scene(s) = w
        && let Some(sc) = model::scene_by_id(p, s)
    {
        add(&sc.scene["variables"], true);
    }
    add(&model::project_json(p)["variables"], false);
    out
}

/// The variables a HUD's elements show (by id, each once, in order).
pub fn used_vars(h: &Value) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut add = |v: &str| {
        if !v.is_empty() && !out.iter().any(|x| x == v) {
            out.push(v.to_owned());
        }
    };
    for e in elements(h) {
        if let Some(v) = e["var"].as_str() {
            add(v);
        }
        if let Some(v) = e["max"].as_str() {
            add(v);
        }
        let mut rest = e["text"].as_str().unwrap_or("");
        while let Some(i) = rest.find("{$") {
            let Some(j) = rest[i..].find('}') else { break };
            add(&rest[i + 2..i + j]);
            rest = &rest[i + j + 1..];
        }
    }
    out
}

/// A HUD as the compiler reads it, its records (the elements that are right, when some
/// aren't), the variables by the index the records use, each element's box on the screen,
/// and the first problem.
#[derive(Default)]
pub struct Preview {
    pub hud: Option<Hud>,
    pub recs: Vec<Record>,
    pub vars: Vec<String>,
    /// Each element's box (x, y, w, h) on the screen, by its id.
    pub boxes: Vec<(String, (i32, i32, i32, i32))>,
    pub problem: Option<String>,
}

/// The HUD read and laid out as the build does it.
pub fn preview(p: &Project, which: &Which, h: &Value) -> Preview {
    let mut out = Preview::default();
    if !h.is_object() {
        return out;
    }
    let text = h.to_string();
    let v = match gc_studio::json::parse(&text) {
        Ok(v) => v,
        Err(e) => {
            out.problem = Some(e.to_string());
            return out;
        }
    };
    let hud = match gc_studio::hud::parse(&gc_studio::project::N::root(&v), *which == Which::Game) {
        Ok(h) => h,
        Err(m) => {
            out.problem = Some(m);
            return out;
        }
    };
    let known = variables(p, which);
    let vars = std::cell::RefCell::new(vec![]);
    let var = |id: &str| -> Result<u8, String> {
        if !known.iter().any(|k| k.0 == id) {
            return Err(format!("there is no {}variable \"{id}\"", if *which == Which::Game { "global " } else { "" }));
        }
        let mut vs = vars.borrow_mut();
        let i = vs.iter().position(|x| x == id).unwrap_or_else(|| {
            vs.push(id.to_owned());
            vs.len() - 1
        });
        Ok(i as u8)
    };
    let pic = |r: &gc_studio::hud::PicRef| picture(p, r);
    match gc_studio::hud::records(&hud, &var, &pic) {
        Ok(r) => out.recs = r,
        Err(m) => {
            // Each element alone, so the ones that are right still show.
            out.problem = Some(m);
            for e in &hud.elements {
                let one = Hud { elements: vec![e.clone()], ..hud.clone() };
                if let Ok(r) = gc_studio::hud::records(&one, &var, &pic) {
                    out.recs.extend(r);
                }
            }
        }
    }
    for r in &out.recs {
        let (w, ht) = r.size();
        match out.boxes.iter_mut().find(|b| b.0 == r.element) {
            Some((_, b)) => {
                let (x1, y1) = ((b.0 + b.2).max(r.x + w), (b.1 + b.3).max(r.y + ht));
                b.0 = b.0.min(r.x);
                b.1 = b.1.min(r.y);
                b.2 = x1 - b.0;
                b.3 = y1 - b.1;
            }
            None => out.boxes.push((r.element.clone(), (r.x, r.y, w, ht))),
        }
    }
    out.vars = vars.into_inner();
    out.hud = Some(hud);
    out
}

/// A picture's pens, as the compiler cuts it from its sprite: the frame of the animation
/// (`idle`, else the first) in its first facing set.
fn picture(p: &Project, r: &gc_studio::hud::PicRef) -> Result<Pens, String> {
    let s = model::sprites(p).into_iter().find(|s| s["id"] == r.sprite.as_str()).ok_or_else(|| format!("there is no sprite \"{}\"", r.sprite))?;
    let prop = json!({ "sprite": r.sprite, "animation": r.animation, "frame": r.frame });
    let frame = crate::props::frame_at(&s, &prop, 0).ok_or_else(|| format!("sprite \"{}\" has no such frame", r.sprite))?;
    crate::props::frame_pens(p, &s, &frame).map(|(px, _)| px).ok_or_else(|| format!("sprite \"{}\"'s picture didn't load", r.sprite))
}

/// The HUD drawn onto `screen` (200x160), each variable at its value in `values` (by id;
/// else its initial value).
pub fn draw(p: &Project, which: &Which, pv: &Preview, screen: &mut Pens, values: &HashMap<String, i64>) {
    let Some(h) = &pv.hud else { return };
    let known = variables(p, which);
    let value = |i: u8| -> i16 {
        let Some(id) = pv.vars.get(i as usize) else { return 0 };
        values.get(id).copied().or_else(|| known.iter().find(|k| &k.0 == id).map(|k| k.2)).unwrap_or(0).clamp(-32768, 32767) as i16
    };
    gc_studio::engine::hud_onto(screen, h, &pv.recs, &value);
}

/// The screen as the player first sees it in `scene`: its background (with its still props)
/// from the top left in the view, the band's rows left for the HUD; white with no scene.
pub fn screen(p: &Project, scene: Option<&Value>, h: Option<&Hud>) -> Pens {
    let mut out = Pens::new(200, 160);
    let Some(scene) = scene else { return out };
    let bg = model::backgrounds(p).into_iter().find(|b| b["id"] == scene["background"]);
    let Some(px) = crate::props::baked(p, scene).or_else(|| bg.and_then(|b| crate::images::convert_pens(p, &b).ok())) else { return out };
    let (top, rows) = match h.map(|h| (h.place, h.height as usize)) {
        Some((Place::Top, ht)) => (ht, 160 - ht),
        Some((Place::Bottom, ht)) => (0, 160 - ht),
        _ => (0, 160),
    };
    for y in 0..rows.min(px.h) {
        for x in 0..200.min(px.w) {
            out.px[(top + y) * 200 + x] = px.at(x, y);
        }
    }
    out
}

/// The HUD alone on a clear screen (`layers::CLEAR` where it draws nothing), for drawing over
/// a scene canvas.
pub fn alone(p: &Project, which: &Which, pv: &Preview) -> Pens {
    let mut out = Pens { w: 200, h: 160, px: vec![crate::layers::CLEAR; 200 * 160] };
    draw(p, which, pv, &mut out, &HashMap::new());
    out
}

// ------------------------------------------------------------ starting points

/// The game's global number variable named `name` (made, starting at `initial`, if none).
fn global(p: &Project, name: &str, initial: i64, what: &str) -> (Project, String) {
    crate::template::global_or_new(p, name, initial, what)
}

/// The library's picture `key` in the game: its copy if the game has one (taken off the
/// shelf), else added. Returns the sprite's id.
pub fn library_sprite(p: &Project, key: &str) -> Result<(Project, String), String> {
    match model::sprites(p).into_iter().find(|s| crate::library::key_from(s).as_deref() == Some(key)) {
        Some(s) => {
            let id = s["id"].as_str().unwrap_or("").to_owned();
            Ok((crate::shelf::add_to_game(p, &id), id))
        }
        None => crate::library::add(p, key),
    }
}

/// The Score starting point: SCORE and the `score` variable in 5 digits beside it.
pub fn add_score(p: &Project, w: &Which) -> (Project, String) {
    let (q, v) = global(p, "score", 0, "The score.");
    let ink = ink_for(&q, w);
    let (q, label) = add_element(&q, w, json!({ "id": "score_label", "kind": "text", "text": "SCORE", "ink": ink }), (30 + 4 + 30, 8));
    let at = element(&get(&q, w), &label).map(|e| (e["x"].as_i64().unwrap_or(0), e["y"].as_i64().unwrap_or(0))).unwrap_or((0, 0));
    let (q, id) = add_element(&q, w, json!({ "id": "score", "kind": "number", "var": v, "digits": 5, "pad": "zero", "ink": ink }), (30, 8));
    (move_element(&q, w, &id, (at.0 + 34, at.1)), id)
}

/// The Lives as hearts starting point: the `lives` variable as hearts, up to what it starts
/// at (3 when it is made), the library's heart full and empty.
pub fn add_hearts(p: &Project, w: &Which) -> Result<(Project, String), String> {
    let (q, v) = global(p, "lives", 3, "Lives left: at none, the game is over.");
    let max = crate::template::lives_var(&q).map_or(3, |l| l.1).clamp(1, 10);
    let (q, heart) = library_sprite(&q, HEART)?;
    let icon = json!({ "sprite": heart });
    let empty = json!({ "sprite": heart, "animation": "empty" });
    let el = json!({ "id": "hearts", "kind": "icons", "var": v, "max": max, "icon": icon, "empty": empty, "gap": 1 });
    Ok(add_element(&q, w, el, (9 * max - 1, 8)))
}

/// The Health bar starting point: the `energy` variable (the Energy kit's) as a bar out of
/// 100, or `health` (made, at 100) in a game without energy.
pub fn add_health(p: &Project, w: &Which) -> (Project, String) {
    let full = crate::template::ENERGY_FULL;
    let (q, v) = match variables(p, &Which::Game).into_iter().find(|x| x.1 == "energy") {
        Some((id, ..)) => (p.clone(), id),
        None => global(p, "health", full, "Health left: at none, the game is over."),
    };
    let el = json!({ "id": "health", "kind": "bar", "var": v, "max": full, "length": 48, "thickness": 6 });
    add_element(&q, w, el, (48, 6))
}

/// Light ink on a dark band, dark ink otherwise.
pub(crate) fn ink_for(p: &Project, w: &Which) -> &'static str {
    let h = get(p, w);
    if h["place"] != "over" && h["paper"].as_i64().unwrap_or(0) >= 2 { "light" } else { "dark" }
}

/// What an element is, in words, for the list.
pub fn describe(p: &Project, w: &Which, e: &Value) -> String {
    let name = |id: &str| variables(p, w).into_iter().find(|v| v.0 == id).map_or(id.to_owned(), |v| v.1);
    let var = name(e["var"].as_str().unwrap_or(""));
    match e["kind"].as_str().unwrap_or("") {
        "text" => format!("Text \"{}\"", e["text"].as_str().unwrap_or("")),
        "number" => format!("Number: {var}"),
        "bar" => format!("Bar: {var}"),
        "icons" if e["beside"] == true => format!("Icon and number: {var}"),
        "icons" => format!("Icons: {var}"),
        "picture" => format!("Picture: {}", e["picture"]["sprite"].as_str().or(e["picture"].as_str()).unwrap_or("")),
        k => k.to_owned(),
    }
}

/// A new element of `kind`, its fields at the build's defaults, using `var` (a number
/// variable of the game's) and `sprite` for pictures.
pub fn new_element(kind: &str, var: &str, sprite: &str) -> (Value, (i64, i64)) {
    match kind {
        "text" => (json!({ "id": "text", "kind": "text", "text": "TEXT" }), (24, 8)),
        "number" => (json!({ "id": "number", "kind": "number", "var": var, "digits": 3, "pad": "zero" }), (18, 8)),
        "bar" => (json!({ "id": "bar", "kind": "bar", "var": var, "max": 100, "length": 48, "thickness": 6 }), (48, 6)),
        "icons" => (json!({ "id": "icons", "kind": "icons", "var": var, "max": 3, "icon": { "sprite": sprite }, "gap": 1 }), (26, 8)),
        _ => (json!({ "id": "picture", "kind": "picture", "picture": { "sprite": sprite } }), (8, 8)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn used_vars_reads_text_and_maxima() {
        let h = json!({ "elements": [
            { "id": "a", "kind": "text", "text": "HI {$v_1} AND {$v_2}" },
            { "id": "b", "kind": "bar", "var": "v_3", "max": "v_1" },
        ]});
        assert_eq!(used_vars(&h), ["v_1", "v_2", "v_3"]);
    }
}
