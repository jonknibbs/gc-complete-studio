//! Objects (phase 16): things that stay where they were left, across scenes and in the save
//! (project.json `objects`; docs/engine.md, Objects). Each starts in a scene, where its
//! canvas shows it and its inspector edits it: its name, sprite, place, whether the player
//! picks it up, and its Use table, what using it does on an actor, in a trigger or anywhere.
//! One that starts nowhere (`NOWHERE`) is out of the world until something gives it, as a
//! character hands something over: it is edited from whichever scene is open.

use serde_json::{Value, json};

use crate::model::{self, project_json, update_project_json};
use crate::project::Project;

/// Every object: (id, its value), by name.
pub fn all(p: &Project) -> Vec<(String, Value)> {
    let mut v: Vec<(String, Value)> = project_json(p)["objects"].as_object().map_or(vec![], |o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    v.sort_by_key(|(id, o)| o["name"].as_str().unwrap_or(id).to_lowercase());
    v
}

/// An object's home when it starts out of the world.
pub const NOWHERE: &str = "nowhere";

/// Whether object `o` starts out of the world.
pub fn starts_nowhere(o: &Value) -> bool {
    o["scene"] == NOWHERE
}

/// The objects that start in scene `sid`.
pub fn in_scene(p: &Project, sid: &str) -> Vec<(String, Value)> {
    all(p).into_iter().filter(|(_, o)| o["scene"] == sid).collect()
}

pub fn get(p: &Project, id: &str) -> Option<Value> {
    project_json(p)["objects"].get(id).cloned()
}

/// An object's name, or `?id`.
pub fn name(p: &Project, id: &str) -> String {
    get(p, id).and_then(|o| o["name"].as_str().map(str::to_owned)).unwrap_or_else(|| format!("?{id}"))
}

/// A sprite that looks like an object: one drawn the same every way, else any but the
/// player's.
fn sprite_for(p: &Project) -> String {
    let sprites: Vec<Value> = model::sprites(p).into_iter().filter(|s| !crate::areas::is_area(s)).collect();
    let player = project_json(p)["player"]["sprite"].as_str().unwrap_or("").to_owned();
    let still = |s: &&Value| s["animations"].as_object().is_some_and(|a| a.len() == 1) && s["animations"]["idle"]["facings"]["all"].is_array();
    let id = |s: &Value| s["id"].as_str().unwrap_or("").to_owned();
    sprites.iter().find(still).or(sprites.iter().find(|s| s["id"] != player.as_str())).or(sprites.first()).map(id).unwrap_or_default()
}

/// A new object in scene `sid` at x, y: (the project, its id).
pub fn add(p: &Project, sid: &str, x: i64, y: i64) -> (Project, String) {
    let id = model::new_id(p, "o");
    let taken: Vec<String> = all(p).into_iter().filter_map(|(_, o)| o["name"].as_str().map(str::to_owned)).collect();
    let name = (1..).map(|n| format!("Object {n}")).find(|n| !taken.contains(n)).unwrap();
    let sprite = sprite_for(p);
    let q = update_project_json(p, |j| {
        if !j["objects"].is_object() {
            j["objects"] = json!({});
        }
        j["objects"][&id] = json!({ "name": name, "sprite": sprite, "scene": sid, "x": x, "y": y });
        // Its place is saved: a new save layout, and a program id to save under.
        model::bump_layout(j);
        model::give_program_id(j);
    });
    (q, id)
}

pub fn update(p: &Project, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    update_project_json(p, |j| f(&mut j["objects"][id]))
}

/// The longest name an object has: the inventory's menu shows it.
pub const NAME_MAX: usize = 15;

/// A copy of object `id` beside it, its scripts with fresh event ids and a name of its own:
/// (the project, its id).
pub fn duplicate(p: &Project, id: &str) -> Option<(Project, String)> {
    let mut o = get(p, id)?;
    let new = model::new_id(p, "o");
    let taken: Vec<String> = all(p).into_iter().filter_map(|(_, o)| o["name"].as_str().map(str::to_owned)).collect();
    // (Names are at most 15 characters: room is left for the number.)
    let name = o["name"].as_str().unwrap_or("Object").to_owned();
    let mut copy = crate::duplicate::copy_name(&name, &taken);
    if copy.chars().count() > NAME_MAX {
        copy = crate::duplicate::copy_name(name.chars().take(NAME_MAX - 3).collect::<String>().trim_end(), &taken);
    }
    o["name"] = copy.into();
    if let Some(x) = o["x"].as_i64() {
        o["x"] = (x + 16).into();
    }
    if o["scripts"].is_object() {
        crate::template::fresh_events(p, &mut o["scripts"]);
    }
    let q = update_project_json(p, |j| {
        if saved(&o) {
            model::bump_layout(j);
        }
        j["objects"][&new] = o;
    });
    Some((q, new))
}

/// Whether an object's place is kept in the save (`saved`, true when left out).
pub fn saved(o: &Value) -> bool {
    o["saved"].as_bool().unwrap_or(true)
}

/// Tick or untick "kept in the save": a new save layout, and a program id when it starts saving.
pub fn set_saved(p: &Project, id: &str, on: bool) -> Project {
    update_project_json(p, |j| {
        if on {
            j["objects"][id].as_object_mut().map(|o| o.remove("saved"));
            model::give_program_id(j);
        } else {
            j["objects"][id]["saved"] = false.into();
        }
        model::bump_layout(j);
    })
}

/// The project without object `id` (and without `objects` once it is the last).
pub fn remove(p: &Project, id: &str) -> Project {
    update_project_json(p, |j| {
        if j["objects"][id].is_object() && saved(&j["objects"][id]) {
            model::bump_layout(j);
        }
        if let Some(o) = j["objects"].as_object_mut() {
            o.remove(id);
            if o.is_empty() {
                j.as_object_mut().unwrap().remove("objects");
            }
        }
    })
}

/// Where object `id` is named: events, and other objects' Use tables swapping for it.
pub fn uses(p: &Project, id: &str) -> Vec<(String, String)> {
    let mut out = crate::events::uses(p, id);
    for (oid, o) in all(p) {
        for u in o["uses"].as_array().into_iter().flatten() {
            if u["then"]["swap"] == id {
                out.push((format!("{}'s Use table, swapped for it", o["name"].as_str().unwrap_or(&oid)), String::new()));
            }
        }
    }
    out
}

/// What a Use entry can be on: `anywhere`, each scene's actors, then its triggers: (the
/// value, how it reads).
pub fn targets(p: &Project) -> Vec<(Value, String)> {
    let mut out = vec![(json!("anywhere"), "anywhere".to_owned())];
    for s in model::scenes(p) {
        for (id, a) in s.scene["actors"].as_object().into_iter().flatten() {
            out.push((json!({ "actor": id }), format!("{} ({})", a["name"].as_str().unwrap_or(id), s.name())));
        }
    }
    for s in model::scenes(p) {
        for (id, t) in s.scene["triggers"].as_object().into_iter().flatten() {
            out.push((json!({ "trigger": id }), format!("trigger {} ({})", t["name"].as_str().unwrap_or(id), s.name())));
        }
    }
    out
}

/// How a Use entry's `on` reads.
pub fn on_label(p: &Project, on: &Value) -> String {
    targets(p).into_iter().find(|t| &t.0 == on).map_or_else(|| if on.is_null() { "anywhere".into() } else { format!("? {on}") }, |t| t.1)
}

/// The scene a Use entry's actor or trigger is in (None: anywhere).
pub fn on_scene(p: &Project, on: &Value) -> Option<String> {
    let (key, id) = match (on["actor"].as_str(), on["trigger"].as_str()) {
        (Some(a), _) => ("actors", a),
        (_, Some(t)) => ("triggers", t),
        _ => return None,
    };
    model::scenes(p).into_iter().find(|s| s.scene[key].get(id).is_some()).map(|s| s.id().to_owned())
}

/// How Starts in reads for an object that starts nowhere.
pub const NOWHERE_LABEL: &str = "Nowhere: something gives it";

/// What the inspector asks of the scene view.
pub enum Asked {
    /// It moved to another scene: open that one, the object selected.
    MovedTo(String),
    Deleted,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects_are_added_named_and_removed() {
        let p = crate::template::blank_project("Objects");
        let sid = model::scenes(&p)[0].id().to_owned();
        let (p, a) = add(&p, &sid, 40, 50);
        let (p, b) = add(&p, &sid, 60, 50);
        assert_eq!((name(&p, &a), name(&p, &b)), ("Object 1".to_owned(), "Object 2".to_owned()));
        assert_eq!(in_scene(&p, &sid).len(), 2);
        assert_eq!(get(&p, &a).unwrap()["x"], 40);
        let pid = project_json(&p)["cart"]["programId"].clone();
        assert_ne!(pid, "0000", "a saved object gives the game a program id");
        let v = |p: &Project| project_json(p)["save"]["layoutVersion"].as_u64();
        assert_eq!(v(&p), Some(2), "and each one a new save layout");
        let q = set_saved(&p, &a, false);
        assert_eq!((v(&q), get(&q, &a).unwrap()["saved"].clone()), (Some(3), json!(false)));
        assert_eq!(v(&remove(&q, &a)), Some(3), "one not saved changes no layout");
        let p = update(&p, &a, |o| o["uses"] = json!([{ "on": "anywhere", "then": { "swap": b } }]));
        assert_eq!(uses(&p, &b).len(), 1, "swapped for in a's table");
        let (q, cellar) = model::add_scene(&p, "Cellar");
        let q = update(&q, &a, |o| o["scene"] = cellar.clone().into());
        assert!(model::delete_scene(&q, &cellar).unwrap_err().contains("Object 1 starts in this scene"), "an object's home stays");
        let p = remove(&remove(&p, &a), &b);
        assert!(project_json(&p).get("objects").is_none(), "the last one takes objects with it");
    }
}
