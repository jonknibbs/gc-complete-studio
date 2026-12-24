//! Collectables (phase 16, milestone 8; docs/engine.md, Collectables): kinds of thing to
//! collect (a coin, a gem, a heart: project.json `collectables`), placed in scenes (a scene's
//! `collectables`). Each one placed stays taken once taken, across scenes and in the save,
//! unless its kind comes back each time its scene starts. A kind has a name, a sprite and an
//! On collect script; Game settings lists the kinds, and the canvas places them.

use serde_json::{Value, json};

use crate::model::{self, project_json, update_project_json};
use crate::project::Project;

/// The library's collectables a kind can be made from: (its name, the library's sprite).
pub const LIBRARY: [(&str, &str); 7] = [
    ("Coin", "sprites/collectables/coin"),
    ("Gem", "sprites/collectables/gem"),
    ("Star", "sprites/collectables/star"),
    ("Heart", "sprites/collectables/heart"),
    ("Potion", "sprites/collectables/potion"),
    ("Power-up", "sprites/collectables/power_up"),
    ("Extra life", "sprites/collectables/extra_life"),
];

/// Every kind: (id, its value), by name.
pub fn kinds(p: &Project) -> Vec<(String, Value)> {
    let mut v: Vec<(String, Value)> = project_json(p)["collectables"].as_object().map_or(vec![], |o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    v.sort_by_key(|(id, k)| k["name"].as_str().unwrap_or(id).to_lowercase());
    v
}

pub fn kind(p: &Project, id: &str) -> Option<Value> {
    project_json(p)["collectables"].get(id).cloned()
}

/// A kind's name, or `?id`.
pub fn kind_name(p: &Project, id: &str) -> String {
    kind(p, id).and_then(|k| k["name"].as_str().map(str::to_owned)).unwrap_or_else(|| format!("?{id}"))
}

/// Whether a kind comes back each time its scene starts (and so isn't saved).
pub fn comes_back(k: &Value) -> bool {
    k["comesBack"] == true
}

/// The collectables placed in a scene: (id, its value), by id.
pub fn placed(scene: &Value) -> Vec<(String, Value)> {
    scene["collectables"].as_object().map_or(vec![], |o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
}

pub fn get(scene: &Value, id: &str) -> Option<Value> {
    scene["collectables"].get(id).cloned()
}

/// How many of kind `kind` are placed in the whole world.
pub fn total(p: &Project, kind: &str) -> usize {
    model::scenes(p).iter().map(|s| placed(&s.scene).iter().filter(|(_, c)| c["kind"] == kind).count()).sum()
}

/// What a scene holds, for the scene list and the world view: "3 Gems, 1 Coin", or None.
pub fn count_line(p: &Project, scene: &Value) -> Option<String> {
    let here = placed(scene);
    let parts: Vec<String> = kinds(p)
        .iter()
        .filter_map(|(id, k)| {
            let n = here.iter().filter(|(_, c)| c["kind"] == id.as_str()).count();
            let name = k["name"].as_str().unwrap_or(id);
            (n > 0).then(|| if n == 1 { format!("1 {name}") } else { format!("{n} {}", plural(name)) })
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// "Gem" to "Gems", "Extra life" to "Extra lives".
pub fn plural(name: &str) -> String {
    if let Some(s) = name.strip_suffix("fe") {
        format!("{s}ves")
    } else if name.ends_with('s') || name.ends_with('x') || name.ends_with("ch") || name.ends_with("sh") {
        format!("{name}es")
    } else {
        format!("{name}s")
    }
}

/// A kind changed that the save keeps, or might: a new layout, and a program id to save under.
pub(crate) fn saved_changed(j: &mut Value) {
    model::bump_layout(j);
    model::give_program_id(j);
}

/// A new kind, from the library's collectable `name` (LIBRARY; its sprite is added to the
/// game when it hasn't one of that name): (the project, its id). A kind named the same as one
/// the game has is numbered: Gem 2.
pub fn add_kind(p: &Project, name: &str) -> (Project, String) {
    let path = LIBRARY.iter().find(|l| l.0 == name).map_or(LIBRARY[0].1, |l| l.1);
    let (q, sprite) = crate::library::sprite(p, path, &[]);
    insert_kind(&q, name, &sprite)
}

/// A new kind with one of the game's own sprites (its id), named after the sprite: (the
/// project, its id).
pub fn add_kind_from_sprite(p: &Project, sprite: &str) -> (Project, String) {
    let name = model::sprites(p).into_iter().find(|s| s["id"] == sprite).and_then(|s| s["name"].as_str().map(str::to_owned)).unwrap_or_else(|| "Collectable".to_owned());
    insert_kind(p, &name, sprite)
}

/// Where a new kind comes from: one of the library's collectables (its name in LIBRARY), or
/// one of the game's own sprites (its id).
#[derive(Clone, Debug, PartialEq)]
pub enum NewKind {
    Library(&'static str),
    Sprite(String),
}

/// The choices for a new kind, with their labels: the library's, then the game's sprites.
pub fn new_kind_choices(p: &Project) -> Vec<(String, NewKind)> {
    let mut v: Vec<(String, NewKind)> = LIBRARY.iter().map(|(name, _)| (format!("{name} (the library's)"), NewKind::Library(name))).collect();
    for s in model::sprites(p) {
        if let Some(id) = s["id"].as_str() {
            v.push((format!("{} (your sprite)", s["name"].as_str().unwrap_or(id)), NewKind::Sprite(id.to_owned())));
        }
    }
    v
}

/// The new kind made: (the project, its id).
pub fn make_kind(p: &Project, from: &NewKind) -> (Project, String) {
    match from {
        NewKind::Library(name) => add_kind(p, name),
        NewKind::Sprite(id) => add_kind_from_sprite(p, id),
    }
}

/// A new kind named `name` (numbered when the game has one of that name: Gem 2) with sprite
/// `sprite`: (the project, its id).
fn insert_kind(q: &Project, name: &str, sprite: &str) -> (Project, String) {
    let id = model::new_id(q, "k");
    let taken: Vec<String> = kinds(q).into_iter().filter_map(|(_, k)| k["name"].as_str().map(str::to_owned)).collect();
    let name = std::iter::once(name.to_owned()).chain((2..).map(|n| format!("{name} {n}"))).find(|n| !taken.contains(n)).unwrap();
    let q = update_project_json(q, |j| {
        if !j["collectables"].is_object() {
            j["collectables"] = json!({});
        }
        j["collectables"][&id] = json!({ "name": name, "sprite": sprite });
    });
    (q, id)
}

pub fn update_kind(p: &Project, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    update_project_json(p, |j| f(&mut j["collectables"][id]))
}

/// Tick or untick "comes back": the save changes either way.
pub fn set_comes_back(p: &Project, id: &str, on: bool) -> Project {
    update_project_json(p, |j| {
        if on {
            j["collectables"][id]["comesBack"] = true.into();
        } else {
            j["collectables"][id].as_object_mut().map(|o| o.remove("comesBack"));
        }
        saved_changed(j);
    })
}

/// The project without kind `id`, and without every one of it placed.
pub fn remove_kind(p: &Project, id: &str) -> Project {
    let mut q = p.clone();
    for s in model::scenes(p) {
        for (cid, _) in placed(&s.scene).into_iter().filter(|(_, c)| c["kind"] == id) {
            q = remove(&q, s.id(), &cid);
        }
    }
    update_project_json(&q, |j| {
        if let Some(o) = j["collectables"].as_object_mut() {
            o.remove(id);
            if o.is_empty() {
                j.as_object_mut().unwrap().remove("collectables");
            }
        }
        model::bump_layout(j);
    })
}

/// One of kind `kind` placed in scene `sid` at x, y: (the project, its id).
pub fn place(p: &Project, sid: &str, kind: &str, x: i64, y: i64) -> (Project, String) {
    let id = model::new_id(p, "c");
    let saved = self::kind(p, kind).is_some_and(|k| !comes_back(&k));
    let q = model::update_scene(p, sid, |s| {
        if !s["collectables"].is_object() {
            s["collectables"] = json!({});
        }
        s["collectables"][&id] = json!({ "kind": kind, "x": x, "y": y });
    });
    let q = if saved { update_project_json(&q, saved_changed) } else { q };
    (q, id)
}

/// Another of the same beside collectable `id` of scene `sid`: (the project, its id).
pub fn duplicate(p: &Project, sid: &str, id: &str) -> Option<(Project, String)> {
    let c = get(&model::scene_by_id(p, sid)?.scene, id)?;
    let at = |k: &str| c[k].as_i64().unwrap_or(0);
    let (q, new) = place(p, sid, c["kind"].as_str()?, at("x") + 16, at("y"));
    Some((q, new))
}

/// A copy of kind `id`, with a name of its own and its script's events given fresh ids. None
/// of the copy is placed. (The project, its id.)
pub fn duplicate_kind(p: &Project, id: &str) -> Option<(Project, String)> {
    let mut k = kind(p, id)?;
    let new = model::new_id(p, "k");
    let taken: Vec<String> = kinds(p).into_iter().filter_map(|(_, k)| k["name"].as_str().map(str::to_owned)).collect();
    k["name"] = crate::duplicate::copy_name(k["name"].as_str().unwrap_or("Collectable"), &taken).into();
    if k["script"].is_array() {
        crate::template::fresh_events(p, &mut k["script"]);
    }
    Some((update_project_json(p, |j| j["collectables"][&new] = k), new))
}

/// A new one in scene `sid`, on free floor, for the canvas's New collectable and the sidebar's
/// +: of the kind last placed there, else the game's first, else a new Coin. (The project, its
/// id.)
pub fn place_new(p: &Project, sid: &str) -> (Project, String) {
    let (x, y) = model::free_spot(p, sid);
    let last = model::scene_by_id(p, sid).and_then(|s| placed(&s.scene).last().and_then(|c| c.1["kind"].as_str().map(str::to_owned)));
    let (q, kind) = match last.or(kinds(p).first().map(|k| k.0.clone())) {
        Some(k) => (p.clone(), k),
        None => add_kind(p, "Coin"),
    };
    place(&q, sid, &kind, x, y)
}

/// Each one of kind `kind` placed, by scene: (scene id, scene name, how many), in the scenes'
/// order.
pub fn where_placed(p: &Project, kind: &str) -> Vec<(String, String, usize)> {
    model::scenes(p)
        .iter()
        .filter_map(|s| {
            let n = placed(&s.scene).iter().filter(|(_, c)| c["kind"] == kind).count();
            (n > 0).then(|| (s.id().to_owned(), s.name().to_owned(), n))
        })
        .collect()
}

/// "4 in Village and 6 in Forest", or "none placed yet".
pub fn where_line(p: &Project, kind: &str) -> String {
    let parts: Vec<String> = where_placed(p, kind).into_iter().map(|(_, name, n)| format!("{n} in {name}")).collect();
    match parts.len() {
        0 => "none placed yet".to_owned(),
        1 => parts[0].clone(),
        n => format!("{} and {}", parts[..n - 1].join(", "), parts[n - 1]),
    }
}

pub fn update(p: &Project, sid: &str, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    model::update_scene(p, sid, |s| f(&mut s["collectables"][id]))
}

/// The project without collectable `id` of scene `sid` (and without the scene's
/// `collectables` once it is the last).
pub fn remove(p: &Project, sid: &str, id: &str) -> Project {
    let saved = model::scene_by_id(p, sid).and_then(|s| get(&s.scene, id)).and_then(|c| kind(p, c["kind"].as_str().unwrap_or(""))).is_some_and(|k| !comes_back(&k));
    let q = model::update_scene(p, sid, |s| {
        if let Some(o) = s["collectables"].as_object_mut() {
            o.remove(id);
            if o.is_empty() {
                s.as_object_mut().unwrap().remove("collectables");
            }
        }
    });
    if saved { update_project_json(&q, model::bump_layout) } else { q }
}

/// Where kind `id` is named: events counting it, testing it or resetting it.
pub fn uses(p: &Project, id: &str) -> Vec<(String, String)> {
    crate::events::uses(p, id)
}

/// What the placed inspector asks of the scene view.
pub enum Asked {
    Deleted,
}

/// What a change to kind `id`'s settings reaches: "Changes here change all 10 Coins: 4 in
/// Village and 6 in Forest."
pub fn every_line(p: &Project, id: &str) -> String {
    let name = kind_name(p, id);
    match total(p, id) {
        0 => format!("Changes here change every {name} placed. None is placed yet."),
        1 => format!("Changes here change every {name}, and any placed later. There is one, {}.", where_line(p, id)),
        n => format!("Changes here change all {n} {}, and any placed later: {}.", plural(&name), where_line(p, id)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_added_placed_counted_and_removed() {
        let p = crate::template::blank_project("Gems");
        let sid = model::scenes(&p)[0].id().to_owned();
        let (p, gem) = add_kind(&p, "Gem");
        let (p, gem2) = add_kind(&p, "Gem");
        assert_eq!((kind_name(&p, &gem), kind_name(&p, &gem2)), ("Gem".to_owned(), "Gem 2".to_owned()));
        assert!(model::sprites(&p).iter().filter(|s| s["name"] == "Gem").count() == 1, "one sprite for both");
        let v = |p: &Project| project_json(p)["save"]["layoutVersion"].as_u64();
        let before = v(&p);
        let (p, a) = place(&p, &sid, &gem, 40, 50);
        let (p, _) = place(&p, &sid, &gem, 60, 50);
        assert_ne!(v(&p), before, "a saved one changes the save's layout");
        assert_ne!(project_json(&p)["cart"]["programId"], "0000", "and gives the game a program id");
        let scene = |p: &Project| model::scene_by_id(p, &sid).unwrap().scene;
        assert_eq!(total(&p, &gem), 2);
        assert_eq!(count_line(&p, &scene(&p)).as_deref(), Some("2 Gems"));
        let p = update_kind(&p, &gem2, |k| k["name"] = "Extra life".into());
        let (p, _) = place(&p, &sid, &gem2, 80, 50);
        assert_eq!(count_line(&p, &scene(&p)).as_deref(), Some("1 Extra life, 2 Gems"));
        let q = remove(&p, &sid, &a);
        assert_eq!(total(&q, &gem), 1);
        let q = remove_kind(&p, &gem);
        assert_eq!((total(&q, &gem), placed(&scene(&q)).len()), (0, 1), "its placed ones go with it");
        let q = remove_kind(&q, &gem2);
        assert!(project_json(&q).get("collectables").is_none() && scene(&q).get("collectables").is_none(), "the last takes collectables with it");
        let q = set_comes_back(&p, &gem, true);
        assert!(comes_back(&kind(&q, &gem).unwrap()));
        assert!(!comes_back(&kind(&set_comes_back(&q, &gem, false), &gem).unwrap()));
    }
}
