//! A build's problems, said for people: where each is by the names the editor shows (never an
//! id, or a place in a list), what is wrong, and what to open to see it. The build itself
//! names things as the files do (`actors.a_1.sprite: "sp_2" doesn't exist`), which is what an
//! agent editing them needs (`report.rs`).

use std::collections::BTreeMap;

use gc_studio::Diag;
use serde_json::Value;

use crate::events::{self, Located};
use crate::model;
use crate::project::Project;

/// The kinds of thing placed in a scene, as scene files key them.
const PLACED: [&str; 6] = ["actors", "triggers", "touchRegions", "animatedAreas", "collectables", "props"];

/// The folders of assets, and what one is called.
const ASSETS: [(&str, &str); 7] = [
    ("sprites", "Sprite"),
    ("backgrounds", "Background"),
    ("music", "Music"),
    ("sounds", "Sound"),
    ("particles", "Particle effect"),
    ("scripts", "Script"),
    ("scenes", "Scene"),
];

/// What ids start with (`model::new_id`), and what they are the ids of.
const KINDS: [(&str, &str); 14] = [
    ("a", "actor"),
    ("aa", "animated area"),
    ("bg", "background"),
    ("fx", "particle effect"),
    ("k", "kind of collectable"),
    ("mu", "music"),
    ("o", "object"),
    ("pr", "prop"),
    ("sc", "scene"),
    ("scr", "script"),
    ("sf", "sound effect"),
    ("sp", "sprite"),
    ("tr", "trigger"),
    ("v", "variable"),
];

/// The labels the compiler gives scripts (`g_talk_a_1`), and when each runs.
const LABELS: [(&str, &str); 17] = [
    ("scr", ""),
    ("talk", "when talked to"),
    ("ai", "at the start"),
    ("au", "every tick"),
    ("ae", "when an animation ends"),
    ("hit", "when hit"),
    ("stomp", "when stomped on"),
    ("notice", "when it notices the player"),
    ("pick", "when picked up"),
    ("te", "on entering"),
    ("tl", "on leaving"),
    ("tap", "when tapped"),
    ("tlg", "when the stylus is let go"),
    ("si", "on entering the scene"),
    ("su", "every tick"),
    ("ph", "when the player is hit"),
    ("hw", "its HUD's conditions"),
];

pub type Names = BTreeMap<String, String>;

/// Every id in the project with a name, and the name. A placed thing without a name of its
/// own goes by its sprite's (or its kind's).
pub fn names(p: &Project) -> Names {
    fn walk(v: &Value, key: Option<&str>, named: &mut Names, unnamed: &mut Vec<(String, String)>) {
        match v {
            Value::Object(o) => {
                if let Some(id) = o.get("id").and_then(Value::as_str).or(key) {
                    if let Some(n) = o.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()) {
                        named.insert(id.to_owned(), n.to_owned());
                    } else if let Some(like) = o.get("sprite").or(o.get("kind")).and_then(Value::as_str) {
                        unnamed.push((id.to_owned(), like.to_owned()));
                    }
                }
                for (k, x) in o {
                    walk(x, Some(k), named, unnamed);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, None, named, unnamed)),
            _ => {}
        }
    }
    let (mut named, mut unnamed) = (Names::new(), vec![]);
    for f in p.files.keys().filter(|f| *f == "project.json" || ASSETS.iter().any(|(d, _)| f.strip_prefix(d).is_some_and(|r| r.starts_with('/') && r.ends_with(".json")))) {
        if let Some(v) = p.read_json(f) {
            walk(&v, None, &mut named, &mut unnamed);
        }
    }
    for (id, like) in unnamed {
        if let Some(n) = named.get(&like).cloned() {
            named.entry(id).or_insert(n);
        }
    }
    named
}

/// A problem for people: every place, name and link the panel shows comes from here.
pub fn explain(p: &Project, names: &Names, d: &Diag) -> Located {
    let mut l = events::locate(p, &d.file, &d.message).unwrap_or_else(|| elsewhere(p, names, d));
    l.file = d.file.clone();
    // Something the message names is what to select, when the path didn't say.
    if l.owner.is_none() && l.slot.is_none() && l.custom.is_none() {
        for id in ids_in(&d.message) {
            if let Some((scene, owner)) = owner_of(p, &d.file, id) {
                (l.scene, l.owner) = (Some(scene), Some(owner));
                break;
            }
        }
    }
    l.scene = l.scene.filter(|s| model::scene_by_id(p, s).is_some());
    l.message = say(&l.message, names);
    l
}

/// The place of a problem `events::locate` has none for: its file by name, then the path in it.
fn elsewhere(p: &Project, names: &Names, d: &Diag) -> Located {
    let root = p.read_json(&d.file);
    let mut places = vec![];
    let mut scene = None;
    if d.file == "project.json" {
        places.push("Game settings".to_owned());
    } else if let Some(v) = &root {
        let name = v["name"].as_str().or(v["id"].as_str()).unwrap_or(&d.file);
        let kind = ASSETS.iter().find(|(f, _)| d.file.strip_prefix(f).is_some_and(|r| r.starts_with('/'))).map(|(_, k)| *k);
        match kind {
            Some("Scene") => {
                scene = v["id"].as_str().map(str::to_owned);
                places.push(name.to_owned());
            }
            Some(k) => places.push(format!("{k} {name}")),
            None => places.push(d.file.clone()),
        }
    } else if !d.file.is_empty() {
        places.push(d.file.clone());
    }
    // The path, and any more behind it (`hud: elements[2].x: ...`).
    let mut message = d.message.as_str();
    let mut node = root.as_ref();
    while let Some(v) = node
        && let Some((path, rest)) = message.split_once(": ")
        && let Some((steps, at)) = follow(v, path, names)
    {
        places.extend(steps);
        (message, node) = (rest, at);
    }
    Located { place: places.join(" › "), message: message.to_owned(), scene, custom: None, owner: None, slot: None, events: vec![], file: String::new() }
}

/// A path (`variables.v_1`, `/weather`) from `v`, as names; None when its start isn't there.
fn follow<'a>(v: &'a Value, path: &str, names: &Names) -> Option<(Vec<String>, Option<&'a Value>)> {
    if path.is_empty() || path.contains([' ', '"']) {
        return None;
    }
    let path = path.trim_start_matches('/').replace('/', ".");
    let (mut at, mut out) = (Some(v), vec![]);
    for (n, t) in path.split(['.', '[']).filter(|t| !t.is_empty()).enumerate() {
        let next = match t.strip_suffix(']').map(str::parse::<usize>) {
            Some(Ok(i)) => {
                let x = at.and_then(|v| v.get(i));
                let id = x.and_then(|x| x["id"].as_str()).and_then(|id| names.get(id));
                out.push(id.cloned().unwrap_or_else(|| format!("number {}", i + 1)));
                x
            }
            Some(Err(_)) => return None,
            None => {
                out.push(names.get(t).cloned().unwrap_or_else(|| field(t)));
                at.and_then(|v| v.get(t))
            }
        };
        if n == 0 && next.is_none() {
            return None;
        }
        at = next;
    }
    (!out.is_empty()).then_some((out, at))
}

/// A field of a file as words: `touchRegions` is "touch regions", `var` "variable".
pub fn field(key: &str) -> String {
    match key {
        "var" => return "variable".into(),
        "sfx" => return "sound effect".into(),
        _ => {}
    }
    let mut out = String::new();
    for c in key.chars() {
        if c.is_ascii_uppercase() {
            out.push(' ');
        }
        out.push(if c == '_' { ' ' } else { c.to_ascii_lowercase() });
    }
    out
}

/// The tag and id in a script's label (`g_talk_a_1`).
fn label(word: &str) -> Option<(&'static str, &str)> {
    let (tag, id) = word.strip_prefix("g_")?.split_once('_')?;
    LABELS.iter().find(|(t, _)| *t == tag).map(|(_, when)| (*when, id))
}

/// What a message names, by id: in quotes, or in a script's label.
fn ids_in(m: &str) -> Vec<&str> {
    m.split('"').skip(1).step_by(2).chain(m.split(' ').filter_map(|w| label(w).map(|l| l.1))).collect()
}

/// A message with names for the ids in it.
fn say(m: &str, names: &Names) -> String {
    // What was named is gone, and its name with it: say what kind of thing to choose again.
    if let Some(id) = m.strip_prefix('"').and_then(|m| m.strip_suffix("\" doesn't exist"))
        && !names.contains_key(id)
        && let Some((_, kind)) = id.split_once('_').and_then(|(k, _)| KINDS.iter().find(|x| x.0 == k))
    {
        return format!("the {kind} it uses (\"{id}\") isn't in the game any more: choose another");
    }
    let quoted: Vec<String> = m
        .split('"')
        .enumerate()
        .map(|(i, s)| if i % 2 == 1 { names.get(s).cloned().unwrap_or_else(|| s.to_owned()) } else { s.to_owned() })
        .collect();
    let words: Vec<String> = quoted
        .join("\"")
        .split(' ')
        .map(|w| match label(w).and_then(|(when, id)| Some((when, names.get(id)?))) {
            Some(("", name)) => format!("\"{name}\""),
            Some((when, name)) => format!("\"{name}\" ({when})"),
            None => w.to_owned(),
        })
        .collect();
    words.join(" ")
}

/// The scene a placed thing is in, and how to select it. Looks in `file` when it's a scene.
fn owner_of(p: &Project, file: &str, id: &str) -> Option<(String, (String, String))> {
    if file == "project.json"
        && let Some(o) = p.read_json(file)?["objects"].get(id)
    {
        return Some((o["scene"].as_str()?.to_owned(), ("objects".into(), id.to_owned())));
    }
    if !file.is_empty() && !file.starts_with("scenes/") {
        return None;
    }
    model::scenes(p).into_iter().filter(|s| file.is_empty() || s.path == file).find_map(|s| {
        let kind = PLACED.iter().find(|k| match &s.scene[**k] {
            Value::Array(a) => a.iter().any(|x| x["id"] == id),
            v => v.get(id).is_some(),
        })?;
        Some((s.id().to_owned(), ((*kind).to_owned(), id.to_owned())))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::example;
    use serde_json::json;

    fn told(p: &Project, file: &str, message: &str) -> Located {
        explain(p, &names(p), &Diag { file: file.into(), message: message.into() })
    }

    fn line(p: &Project, file: &str, message: &str) -> String {
        let l = told(p, file, message);
        format!("{}: {}", l.place, l.message)
    }

    const ROOM: &str = "scenes/room.json";

    #[test]
    fn ids_and_paths_are_said_by_name() {
        let p = example();
        assert_eq!(line(&p, ROOM, "actors.a_old_man.sprite: \"sp_hero\" is on the shelf"), "Room › Old man › sprite: \"Hero\" is on the shelf");
        assert_eq!(line(&p, "project.json", "variables.v_talks.initial: 99999 is outside -32768..32767"), "Game settings › variables › talks › initial: 99999 is outside -32768..32767");
        assert_eq!(line(&p, "project.json", "start: there is no scene \"sc_x\""), "Game settings › start: there is no scene \"sc_x\"");
        assert_eq!(line(&p, "sprites/hero.json", "animation \"idle\": a frame is larger than the screen"), "Sprite Hero: animation \"idle\": a frame is larger than the screen");
        assert_eq!(line(&p, ROOM, "g_talk_a_old_man needs 21 stack entries"), "Room: \"Old man\" (when talked to) needs 21 stack entries");
        assert_eq!(line(&p, "", "the images don't fit in a 2 MiB cart"), ": the images don't fit in a 2 MiB cart");
        // Gone, so without a name: what it was, at least.
        let m = line(&p, ROOM, "actors.a_old_man.scripts.interact[0].var: \"v_9\" doesn't exist");
        assert!(m.starts_with("Room › Old man › when talked to › event 1 (") && m.ends_with(" › variable: the variable it uses (\"v_9\") isn't in the game any more: choose another"), "{m}");
    }

    #[test]
    fn a_message_that_names_something_leads_to_it() {
        let p = example();
        let l = told(&p, ROOM, "actor \"a_old_man\" is off the scene (900, 10)");
        assert_eq!((l.place.as_str(), l.message.as_str()), ("Room", "actor \"Old man\" is off the scene (900, 10)"));
        assert_eq!((l.scene.as_deref(), l.owner), (Some("sc_room"), Some(("actors".into(), "a_old_man".into()))));
        // The build's own whole-cart messages have no file: found in whichever scene it's in.
        let l = told(&p, "", "script g_talk_a_old_man takes 9000 bytes");
        assert_eq!((l.message.as_str(), l.scene.as_deref()), ("script \"Old man\" (when talked to) takes 9000 bytes", Some("sc_room")));
    }

    #[test]
    fn a_thing_without_a_name_goes_by_its_sprites() {
        let p = example();
        let p = model::update_scene(&p, "sc_room", |s| s["props"] = json!([{ "id": "pr_1", "sprite": "sp_hero", "x": 900, "y": 0 }]));
        let l = told(&p, ROOM, "prop \"pr_1\" is off the scene");
        assert_eq!((l.message.as_str(), l.owner), ("prop \"Hero\" is off the scene", Some(("props".into(), "pr_1".into()))));
        assert_eq!(line(&p, ROOM, "props[0].x: expected a whole number, found text"), "Room › Hero › x: expected a whole number, found text");
    }

    /// From the real build: every actor off its scene is named, whichever it is.
    #[test]
    fn the_build_names_the_actor_that_is_off_the_scene() {
        let p = model::update_scene(&example(), "sc_room", |s| s["actors"]["a_old_man"]["x"] = 900.into());
        let f = gc_studio::build(&p).err().expect("it stops the build");
        let l = explain(&p, &names(&p), &f.errors[0]);
        assert!(l.message.starts_with("actor \"Old man\" is off the scene ("), "{}", l.message);
        assert_eq!(l.owner, Some(("actors".into(), "a_old_man".into())));
    }
}
