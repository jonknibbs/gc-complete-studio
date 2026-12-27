//! The headless mode's operations (phase 32, milestone 2; `docs/headless.md`): every change an
//! agent or the command line makes to a project, as a table. Each operation has a name, its
//! arguments (with a JSON schema made from them), and a function that calls the same code the
//! editor runs. `apply` runs it through `History::apply`, so the shelf and layered
//! backgrounds settle as they do in the window, and the result is what a person would have
//! made. `gcs project do` and (later) `gcs mcp` read this table; neither adds an operation of
//! its own.
//!
//! Scenes, actors, triggers, sprites, backgrounds, variables and scripts may be named by id
//! or by name (case ignored); a sprite or background may also be a library key
//! (`sprites/enemies/slime`, `mine:sprites/frog`), added on the way as the editor adds it.

use serde_json::{Map, Value, json};

use crate::expr::{self, Place, Scope};
use crate::history::History;
use crate::model::{self, SceneFile};
use crate::project::Project;

/// One argument of an operation.
#[derive(Clone, Copy)]
pub struct Arg {
    pub name: &'static str,
    /// `string`, `integer`, `boolean`, `array`, `object` or `any`.
    pub ty: &'static str,
    pub about: &'static str,
    pub required: bool,
    /// The values a string may take (empty: any).
    pub choices: &'static [&'static str],
}

const fn req(name: &'static str, ty: &'static str, about: &'static str) -> Arg {
    Arg { name, ty, about, required: true, choices: &[] }
}

const fn opt(name: &'static str, ty: &'static str, about: &'static str) -> Arg {
    Arg { name, ty, about, required: false, choices: &[] }
}

const fn one_of(name: &'static str, required: bool, about: &'static str, choices: &'static [&'static str]) -> Arg {
    Arg { name, ty: "string", about, required, choices }
}

/// What an operation gives back: the new project, and what it made (ids by what they are).
pub type Done = Result<(Project, Value), String>;

/// An operation.
pub struct Op {
    pub name: &'static str,
    /// One line on what it does, for `gcs project ops`, MCP's tool list and the guide.
    pub about: &'static str,
    pub args: &'static [Arg],
    run: fn(&Project, &Args) -> Done,
}

impl Op {
    /// The arguments as a JSON schema (an object's), for MCP and the guide.
    pub fn schema(&self) -> Value {
        let mut props = Map::new();
        for a in self.args {
            let mut s = if a.ty == "any" { json!({}) } else { json!({ "type": a.ty }) };
            s["description"] = a.about.into();
            if !a.choices.is_empty() {
                s["enum"] = json!(a.choices);
            }
            props.insert(a.name.into(), s);
        }
        let required: Vec<&str> = self.args.iter().filter(|a| a.required).map(|a| a.name).collect();
        json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
    }
}

const SCENE_KINDS: &[&str] = &["topdown", "platformer", "shmup", "pointclick"];
const MOVEMENTS: &[&str] = &["static", "wander", "follow", "flee", "patrol", "path", "fly", "zigzag", "platform"];
const DIRECTIONS: &[&str] = &["down", "up", "left", "right"];
const SLOTS: &[&str] = &["init", "update", "touch", "release", "playerHit", "interact", "hit", "touchPlayer", "stomped", "notice", "enter", "leave", "tap"];
const WALL_KINDS: &[&str] = &["wall", "open", "one-way", "ladder"];
const SHAPES: &[&str] = &["cell", "line", "rect", "outline", "fill"];
const OVER: &[&str] = &["keep", "replace"];
const HUD_KINDS: &[&str] = &["text", "number", "bar", "icons", "picture"];
const VAR_KINDS: &[&str] = &["number", "flag", "constant"];
/// The kits `template::apply_kit` puts in a scene.
pub const KITS: &[&str] = &["Character", "Door", "Pause menu", "Lives", "Energy", "Hazard", "Coin", "Checkpoint", "Sword", "Enemy", "Key", "Locked door", "Heart", "Pit"];

/// The owner of a script: a scene's, an actor's or a trigger's slot, or a custom script.
const OWNER: [Arg; 5] = [
    opt("scene", "string", "The scene (id or name) whose script, or whose actor's or trigger's, this is"),
    opt("actor", "string", "An actor in the scene (id or name): its script"),
    opt("trigger", "string", "A trigger in the scene (id or name): its script"),
    opt("script", "string", "A custom script (id or name) instead of a scene's"),
    one_of("slot", false, "When it runs: a scene's init, update, touch, release or playerHit; an actor's interact, hit, touchPlayer, update, stomped or notice (it notices the player: its notice field); a trigger's enter or leave. Not for a custom script", SLOTS),
];

/// Every operation.
pub const OPS: &[Op] = &[
    Op {
        name: "add-scene",
        about: "Add a scene: from a library scene template (its background and walls), on a background, or a bare walled room",
        args: &[
            req("name", "string", "The scene's name"),
            opt("template", "string", "A library scene template's key (scenes/...): its background, walls and kind"),
            opt("background", "string", "A background (id, name or library key) for the scene, sized to it"),
            one_of("kind", false, "The kind of scene", SCENE_KINDS),
        ],
        run: add_scene,
    },
    Op {
        name: "set-scene",
        about: "Change a scene: its name, kind or background",
        args: &[
            req("scene", "string", "The scene (id or name)"),
            opt("name", "string", "A new name"),
            one_of("kind", false, "A new kind (one-way and ladder cells open up outside platformers)", SCENE_KINDS),
            opt("background", "string", "A background (id, name or library key)"),
        ],
        run: set_scene,
    },
    Op { name: "remove-scene", about: "Remove a scene (refused while a door or script leads to it)", args: &[req("scene", "string", "The scene (id or name)")], run: remove_scene },
    Op {
        name: "add-actor",
        about: "Put an actor in a scene, on free floor unless x and y are given",
        args: &[
            req("scene", "string", "The scene (id or name)"),
            req("sprite", "string", "Its sprite: id, name, or a library key (sprites/...), added on the way"),
            opt("name", "string", "Its name (the sprite's when left out)"),
            opt("x", "integer", "Where its feet are, in pixels from the scene's left"),
            opt("y", "integer", "Where its feet are, in pixels from the scene's top"),
            opt("speech", "string", "What it says when talked to (A next to it): pages split by blank lines"),
            one_of("movement", false, "How it moves itself", MOVEMENTS),
            one_of("direction", false, "Which way it faces", DIRECTIONS),
        ],
        run: add_actor,
    },
    Op {
        name: "set-actor",
        about: "Change an actor: its name, place, sprite, speech, movement or facing",
        args: &[
            req("scene", "string", "The scene (id or name)"),
            req("actor", "string", "The actor (id or name)"),
            opt("name", "string", "A new name"),
            opt("x", "integer", "Its feet's x"),
            opt("y", "integer", "Its feet's y"),
            opt("sprite", "string", "A sprite (id, name or library key)"),
            opt("speech", "string", "What it says when talked to"),
            one_of("movement", false, "How it moves itself", MOVEMENTS),
            one_of("direction", false, "Which way it faces", DIRECTIONS),
        ],
        run: set_actor,
    },
    Op { name: "remove-actor", about: "Take an actor out of a scene", args: &[req("scene", "string", "The scene (id or name)"), req("actor", "string", "The actor (id or name)")], run: remove_actor },
    Op {
        name: "add-trigger",
        about: "Add a trigger, a rectangle whose enter and leave scripts run as the player walks in and out",
        args: &[
            req("scene", "string", "The scene (id or name)"),
            req("x", "integer", "Its left, in pixels"),
            req("y", "integer", "Its top, in pixels"),
            req("w", "integer", "Its width, in pixels"),
            req("h", "integer", "Its height, in pixels"),
            opt("name", "string", "Its name"),
        ],
        run: add_trigger,
    },
    Op { name: "remove-trigger", about: "Take a trigger out of a scene", args: &[req("scene", "string", "The scene (id or name)"), req("trigger", "string", "The trigger (id or name)")], run: remove_trigger },
    Op {
        name: "add-door",
        about: "Add a door from one scene to another: over a free opening in a wall unless x and y are given, with a door back unless back is false",
        args: &[
            req("scene", "string", "The scene the door is in (id or name)"),
            req("to", "string", "The scene it leads to (id or name)"),
            opt("x", "integer", "Its left, in pixels (with y: a 16x24 door there)"),
            opt("y", "integer", "Its top, in pixels"),
            opt("arrive_x", "integer", "Where the player arrives in the other scene (worked out when left out)"),
            opt("arrive_y", "integer", "Where the player arrives in the other scene"),
            opt("back", "boolean", "Also a door back, in the other scene (default true; not when it has one already)"),
        ],
        run: add_door,
    },
    Op {
        name: "add-kit",
        about: "Put one of the editor's kits in a scene: a character, door, pause menu, lives, energy, hazard, coin, checkpoint, sword, enemy, key, locked door, heart or pit",
        args: &[req("scene", "string", "The scene (id or name)"), one_of("kit", true, "The kit", KITS)],
        run: add_kit,
    },
    Op {
        name: "set-script",
        about: "Set the events of a script slot (replacing what's there; an empty list clears it). Events are JSON as schemas/script.schema.json has them; ids are given; {\"$expr\": \"coins >= 5\"} anywhere is an expression written as the editor's text",
        args: &[OWNER[0], OWNER[1], OWNER[2], OWNER[3], OWNER[4], req("events", "array", "The events, in order")],
        run: set_script,
    },
    Op {
        name: "add-event",
        about: "Add one event to a script slot, at the end or at index",
        args: &[OWNER[0], OWNER[1], OWNER[2], OWNER[3], OWNER[4], req("event", "object", "The event (its id is given)"), opt("index", "integer", "Where in the list (default: the end)")],
        run: add_event,
    },
    Op {
        name: "add-script",
        about: "Add a custom script, callable from any other with the Call event",
        args: &[req("name", "string", "Its name"), opt("events", "array", "Its events")],
        run: add_script,
    },
    Op {
        name: "add-variable",
        about: "Add a game variable (a number), a flag or a constant",
        args: &[
            req("name", "string", "Its name, as expressions use it"),
            one_of("kind", false, "number (default), flag or constant", VAR_KINDS),
            opt("initial", "integer", "Its starting value (a constant's value)"),
            opt("saved", "boolean", "Kept in the save (numbers and flags)"),
        ],
        run: add_variable,
    },
    Op {
        name: "add-from-library",
        about: "Add an asset from the studio's library or My library (a sprite, background, scene, song, sound or stamp set), with what it needs",
        args: &[req("key", "string", "The asset's key, from `gcs library list`")],
        run: add_from_library,
    },
    Op { name: "add-to-game", about: "Take an asset off the shelf into the game", args: &[req("id", "string", "The asset's id")], run: add_to_game },
    Op { name: "take-out-of-game", about: "Put an asset the game doesn't use back on the shelf (its files kept, its cost gone)", args: &[req("id", "string", "The asset's id")], run: take_out },
    Op {
        name: "add-hud-element",
        about: "Add an element to the game's HUD, or to a scene's own: text, a number, a bar, icons (hearts for lives) or a picture",
        args: &[
            one_of("kind", true, "What it shows", HUD_KINDS),
            opt("scene", "string", "A scene (id or name) to give its own HUD, instead of the game's"),
            opt("var", "string", "The variable it shows (id or name; a number, bar or icons)"),
            opt("text", "string", "A text's words; {$name} prints a variable"),
            opt("sprite", "string", "The picture for icons or a picture (id, name or library key; default the library's heart)"),
            opt("fields", "object", "Any of the element's other fields, as schemas/project.schema.json has them (max, digits, length...)"),
        ],
        run: add_hud_element,
    },
    Op {
        name: "paint-walls",
        about: "Paint a scene's walls in 8-pixel cells: a cell, a line, a rectangle (filled or outlined) or a fill",
        args: &[
            req("scene", "string", "The scene (id or name)"),
            one_of("kind", true, "What to paint: wall, open (rubbing out), one-way or ladder (platformers)", WALL_KINDS),
            one_of("shape", false, "cell (default), line, rect, outline or fill", SHAPES),
            req("from", "array", "The first cell, [column, row]"),
            opt("to", "array", "The other end, [column, row] (line, rect, outline)"),
        ],
        run: paint_walls,
    },
    Op {
        name: "set-walls",
        about: "Set a scene's walls as rows of cells, one string a row of 8-pixel cells: . open, # wall, - one-way, H ladder",
        args: &[req("scene", "string", "The scene (id or name)"), req("rows", "array", "The rows, as many as the scene is tall in cells, each as long as it is wide")],
        run: set_walls,
    },
    Op {
        name: "guess-walls",
        about: "Guess a scene's walls from its background's picture, about 19 cells in 20 right on the library's; look at the rows it answers with and fix the rest with paint-walls",
        args: &[
            req("scene", "string", "The scene (id or name)"),
            opt("eagerness", "integer", "0 to 100: how little of a cell needs to be dark for a wall (default 50)"),
            one_of("over", false, "Cells already painted: keep them (default) or replace them", OVER),
            opt("from", "array", "Guess only a rectangle of cells: one corner, [column, row]"),
            opt("to", "array", "The rectangle's other corner, [column, row]"),
        ],
        run: guess_walls,
    },
    Op {
        name: "import-sprite",
        about: "Import a sprite from a PNG sheet (cut into frames) or an Aseprite file (its tags become animations)",
        args: &[
            req("file", "string", "The picture's path"),
            opt("name", "string", "Its name (the file's when left out)"),
            opt("frame_w", "integer", "A PNG frame's width (guessed when left out)"),
            opt("frame_h", "integer", "A PNG frame's height"),
        ],
        run: import_sprite,
    },
    Op {
        name: "import-background",
        about: "Import a background from a PNG or JPEG, converted to the console's four shades",
        args: &[req("file", "string", "The picture's path"), opt("name", "string", "Its name (the file's when left out)")],
        run: import_background,
    },
    Op {
        name: "add-prop",
        about: "Draw a picture into a scene's background (a tree, a bush, a rock): costs no actor slot",
        args: &[
            req("scene", "string", "The scene (id or name)"),
            req("sprite", "string", "Its sprite (id, name or library key)"),
            req("x", "integer", "Where, in pixels"),
            req("y", "integer", "Where, in pixels"),
        ],
        run: add_prop,
    },
    Op {
        name: "set-start",
        about: "Where the game starts: the scene, and the player's place in it",
        args: &[req("scene", "string", "The scene (id or name)"), opt("x", "integer", "The player's x (the scene's free floor when left out)"), opt("y", "integer", "The player's y"), one_of("direction", false, "Which way the player faces", DIRECTIONS)],
        run: set_start,
    },
    Op { name: "set-player", about: "The player's sprite", args: &[req("sprite", "string", "The sprite (id, name or library key)")], run: set_player },
];

/// The operation called `name`.
pub fn find(name: &str) -> Option<&'static Op> {
    OPS.iter().find(|o| o.name == name)
}

/// Run operation `name` with `args` (a JSON object) on `p`: the new project, settled as an
/// editor step is, and what it made.
pub fn apply(p: &Project, name: &str, args: &Value) -> Done {
    let op = find(name).ok_or_else(|| format!("there's no operation \"{name}\" (`gcs project ops` lists them)"))?;
    let empty = Map::new();
    let map = match args {
        Value::Object(m) => m,
        Value::Null => &empty,
        _ => return Err(format!("{name}: its arguments are a JSON object")),
    };
    check_args(op, map)?;
    let (q, made) = (op.run)(p, &Args(map)).map_err(|e| format!("{name}: {e}"))?;
    let mut h = History::new(p.clone());
    h.apply(q, None);
    Ok((h.present, made))
}

/// Run a list of operations (`{"op": name, ...args}` each) in order, as one step: the first
/// that fails stops it, and nothing is kept. What each made, in order.
pub fn apply_all(p: &Project, list: &[Value]) -> Done {
    let mut q = p.clone();
    let mut made = vec![];
    for (i, item) in list.iter().enumerate() {
        let mut args = item.clone();
        let name = args.as_object_mut().and_then(|o| o.remove("op")).and_then(|v| v.as_str().map(str::to_owned));
        let name = name.ok_or_else(|| format!("operation {}: no \"op\"", i + 1))?;
        let (next, m) = apply(&q, &name, &args).map_err(|e| format!("operation {} ({e})", i + 1))?;
        q = next;
        made.push(m);
    }
    Ok((q, Value::Array(made)))
}

fn check_args(op: &Op, map: &Map<String, Value>) -> Result<(), String> {
    for (k, v) in map {
        let Some(a) = op.args.iter().find(|a| a.name == k) else {
            let names: Vec<&str> = op.args.iter().map(|a| a.name).collect();
            return Err(format!("{}: there's no argument \"{k}\" (it takes {})", op.name, names.join(", ")));
        };
        let ok = match a.ty {
            "string" => v.is_string(),
            "integer" => v.is_i64(),
            "boolean" => v.is_boolean(),
            "array" => v.is_array(),
            "object" => v.is_object(),
            _ => true,
        };
        if !ok {
            return Err(format!("{}: {k} is a{} {}, not {v}", op.name, if a.ty == "integer" || a.ty == "array" || a.ty == "object" { "n" } else { "" }, a.ty));
        }
        if let Some(s) = v.as_str()
            && !a.choices.is_empty()
            && !a.choices.contains(&s)
        {
            return Err(format!("{}: {k} is one of {}, not \"{s}\"", op.name, a.choices.join(", ")));
        }
    }
    let missing: Vec<&str> = op.args.iter().filter(|a| a.required && !map.contains_key(a.name)).map(|a| a.name).collect();
    if !missing.is_empty() {
        return Err(format!("{}: it needs {}", op.name, missing.join(", ")));
    }
    Ok(())
}

/// An operation's arguments, checked against its table.
pub struct Args<'a>(&'a Map<String, Value>);

impl Args<'_> {
    fn s(&self, k: &str) -> &str {
        self.0.get(k).and_then(Value::as_str).unwrap_or("")
    }
    fn opt_s(&self, k: &str) -> Option<&str> {
        self.0.get(k).and_then(Value::as_str)
    }
    fn i(&self, k: &str) -> Option<i64> {
        self.0.get(k).and_then(Value::as_i64)
    }
    fn b(&self, k: &str) -> Option<bool> {
        self.0.get(k).and_then(Value::as_bool)
    }
    fn v(&self, k: &str) -> Option<&Value> {
        self.0.get(k)
    }
}

// ------------------------------------------------------------------ names

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn listed(items: impl Iterator<Item = (String, String)>) -> String {
    let v: Vec<String> = items.map(|(id, name)| format!("{id} ({name})")).collect();
    if v.is_empty() { "none".into() } else { v.join(", ") }
}

/// The scene `r` names, by id or name.
pub fn scene(p: &Project, r: &str) -> Result<SceneFile, String> {
    let all = model::scenes(p);
    if let Some(i) = all.iter().position(|s| s.id() == r).or_else(|| all.iter().position(|s| same(s.name(), r))) {
        return Ok(all.into_iter().nth(i).unwrap());
    }
    Err(format!("there's no scene \"{r}\"; the scenes are {}", listed(all.iter().map(|s| (s.id().to_owned(), s.name().to_owned())))))
}

/// The id of the actor, trigger or other thing in `list` (`actors`, `triggers`) of a scene.
fn in_scene(s: &SceneFile, list: &str, r: &str) -> Result<String, String> {
    let items: Vec<(String, String)> = s.scene[list].as_object().into_iter().flatten().map(|(id, v)| (id.clone(), v["name"].as_str().unwrap_or("").to_owned())).collect();
    items
        .iter()
        .find(|(id, _)| id == r)
        .or_else(|| items.iter().find(|(_, n)| same(n, r)))
        .map(|(id, _)| id.clone())
        .ok_or_else(|| format!("{} has no {} \"{r}\"; its {list} are {}", s.name(), list.trim_end_matches('s'), listed(items.iter().cloned())))
}

fn is_key(r: &str) -> bool {
    r.contains('/') || r.starts_with(crate::library::MINE)
}

/// The sprite `r` names (id, name or library key, the library's added as the HUD view adds it:
/// the game's copy if it has one).
fn sprite(p: &Project, r: &str) -> Result<(Project, String), String> {
    if is_key(r) {
        return crate::hud::library_sprite(p, r);
    }
    let all = model::sprites(p);
    let id = |s: &Value| s["id"].as_str().unwrap_or("").to_owned();
    all.iter()
        .find(|s| s["id"] == r)
        .or_else(|| all.iter().find(|s| same(s["name"].as_str().unwrap_or(""), r)))
        .map(|s| (p.clone(), id(s)))
        .ok_or_else(|| format!("there's no sprite \"{r}\"; the sprites are {}", listed(all.iter().map(|s| (id(s), s["name"].as_str().unwrap_or("").to_owned())))))
}

fn background(p: &Project, r: &str) -> Result<(Project, String), String> {
    let all = model::backgrounds(p);
    let id = |s: &Value| s["id"].as_str().unwrap_or("").to_owned();
    if is_key(r) {
        return match all.iter().find(|b| crate::library::key_from(b).as_deref() == Some(r)) {
            Some(b) => Ok((crate::shelf::add_to_game(p, &id(b)), id(b))),
            None => crate::library::add(p, r),
        };
    }
    all.iter()
        .find(|b| b["id"] == r)
        .or_else(|| all.iter().find(|b| same(b["name"].as_str().unwrap_or(""), r)))
        .map(|b| (p.clone(), id(b)))
        .ok_or_else(|| format!("there's no background \"{r}\"; the backgrounds are {}", listed(all.iter().map(|b| (id(b), b["name"].as_str().unwrap_or("").to_owned())))))
}

/// A game variable or constant by id or name.
fn variable(p: &Project, r: &str) -> Result<String, String> {
    let pj = model::project_json(p);
    let mut all: Vec<(String, String)> = vec![];
    for key in ["variables", "constants"] {
        for (id, v) in pj[key].as_object().into_iter().flatten() {
            all.push((id.clone(), v["name"].as_str().unwrap_or("").to_owned()));
        }
    }
    all.iter()
        .find(|(id, _)| id == r)
        .or_else(|| all.iter().find(|(_, n)| same(n, r)))
        .map(|(id, _)| id.clone())
        .ok_or_else(|| format!("there's no game variable \"{r}\"; they are {}", listed(all.iter().cloned())))
}

fn custom(p: &Project, r: &str) -> Result<model::ScriptFile, String> {
    let all = model::custom_scripts(p);
    let i = all.iter().position(|s| s.id() == r).or_else(|| all.iter().position(|s| same(s.name(), r)));
    match i {
        Some(i) => Ok(all.into_iter().nth(i).unwrap()),
        None => Err(format!("there's no custom script \"{r}\"; they are {}", listed(all.iter().map(|s| (s.id().to_owned(), s.name().to_owned()))))),
    }
}

/// The file and list a script slot is, and the place its names are looked up from.
fn slot(p: &Project, a: &Args) -> Result<(String, String, Place), String> {
    if let Some(r) = a.opt_s("script") {
        if a.opt_s("slot").is_some() || a.opt_s("scene").is_some() {
            return Err("a custom script has no scene or slot: give script alone".into());
        }
        let c = custom(p, r)?;
        let place = Place { custom: Some(c.id().to_owned()), ..Default::default() };
        return Ok((c.path, "/script".into(), place));
    }
    let s = scene(p, a.opt_s("scene").ok_or("give a scene (or a custom script)")?)?;
    let slot = a.opt_s("slot").ok_or("give a slot: when the script runs")?;
    let (list, actor, allowed): (String, Option<String>, Vec<&str>) = match (a.opt_s("actor"), a.opt_s("trigger")) {
        (Some(_), Some(_)) => return Err("give an actor or a trigger, not both".into()),
        (Some(r), None) => {
            let id = in_scene(&s, "actors", r)?;
            let allowed = crate::events::ACTOR_SLOTS.iter().map(|x| x.0).chain([crate::events::STOMPED_SLOT.0, crate::events::NOTICE_SLOT.0]).collect();
            (format!("/actors/{id}/scripts/{slot}"), Some(id), allowed)
        }
        (None, Some(r)) => (format!("/triggers/{}/scripts/{slot}", in_scene(&s, "triggers", r)?), None, crate::events::TRIGGER_SLOTS.iter().map(|x| x.0).collect()),
        (None, None) => (format!("/scripts/{slot}"), None, crate::events::SCENE_SLOTS.iter().map(|x| x.0).collect()),
    };
    if !allowed.contains(&slot) {
        return Err(format!("there's no slot \"{slot}\" here; it has {}", allowed.join(", ")));
    }
    Ok((s.path.clone(), list, Place { scene: Some(s.id().to_owned()), actor, custom: None }))
}

/// Events as given, made ready: `{"$expr": text}` parsed as the editor parses what's typed,
/// a placeholder id on each event without one, then every id made fresh.
fn events_in(p: &Project, events: &Value, at: &Place) -> Result<Value, String> {
    fn walk(p: &Project, v: &mut Value, scope: &Scope, in_list: bool) -> Result<(), String> {
        match v {
            Value::Object(o) => {
                if o.len() == 1
                    && let Some(Value::String(t)) = o.get("$expr")
                {
                    *v = expr::parse(t, scope).map_err(|e| format!("\"{t}\": {e}"))?;
                    return Ok(());
                }
                if in_list && o.contains_key("type") {
                    if !o.contains_key("id") {
                        o.insert("id".into(), "e_new".into());
                    }
                    // A game variable or a scene by name, as everywhere else; what isn't
                    // found is left for the checks to name.
                    if let Some(Value::String(r)) = o.get("var")
                        && let Ok(id) = variable(p, r)
                    {
                        o.insert("var".into(), id.into());
                    }
                    if let Some(Value::String(r)) = o.get("scene")
                        && let Ok(s) = scene(p, r)
                    {
                        o.insert("scene".into(), s.id().into());
                    }
                }
                for x in o.values_mut() {
                    walk(p, x, scope, false)?;
                }
            }
            Value::Array(a) => {
                for x in a {
                    walk(p, x, scope, true)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    let mut v = events.clone();
    walk(p, &mut v, &Scope::new(p, at), true)?;
    Ok(crate::events::fresh(p, &v))
}

fn cell_of(v: Option<&Value>, what: &str) -> Result<(i64, i64), String> {
    match v.and_then(Value::as_array).map(|a| a.iter().map(Value::as_i64).collect::<Vec<_>>()) {
        Some(c) if c.len() == 2 && c.iter().all(Option::is_some) => Ok((c[0].unwrap(), c[1].unwrap())),
        _ => Err(format!("{what} is a cell, [column, row]")),
    }
}

// ------------------------------------------------------------------ the operations

fn add_scene(p: &Project, a: &Args) -> Done {
    let (q, id) = match (a.opt_s("template"), a.opt_s("background")) {
        (Some(_), Some(_)) => return Err("give a template or a background, not both".into()),
        (Some(key), None) => {
            let asset = crate::library::asset(key).ok_or_else(|| format!("the library has no {key}"))?;
            if asset.kind != "scene" {
                return Err(format!("{key} is a {}, not a scene template", asset.kind));
            }
            let (q, id) = crate::library::add(p, key)?;
            (model::update_scene(&q, &id, |s| s["name"] = a.s("name").into()), id)
        }
        (None, Some(r)) => {
            let (q, bg) = background(p, r)?;
            model::add_scene_on(&q, a.s("name"), Some(&bg))
        }
        (None, None) => model::add_scene(p, a.s("name")),
    };
    let q = match a.opt_s("kind") {
        Some(k) => model::update_scene(&q, &id, |s| {
            model::set_kind(s, k);
        }),
        None => q,
    };
    Ok((q, json!({ "scene": id })))
}

fn set_scene(p: &Project, a: &Args) -> Done {
    let id = scene(p, a.s("scene"))?.id().to_owned();
    let mut q = p.clone();
    if let Some(r) = a.opt_s("background") {
        let (q2, bg) = background(&q, r)?;
        q = crate::guess::set_background(&q2, &id, &bg);
    }
    q = model::update_scene(&q, &id, |s| {
        if let Some(n) = a.opt_s("name") {
            s["name"] = n.into();
        }
        if let Some(k) = a.opt_s("kind") {
            model::set_kind(s, k);
        }
    });
    Ok((q, json!({ "scene": id })))
}

fn remove_scene(p: &Project, a: &Args) -> Done {
    let id = scene(p, a.s("scene"))?.id().to_owned();
    Ok((model::delete_scene(p, &id)?, json!({})))
}

/// The actor's fields an argument sets, on actor `aid` in scene `sid`.
fn actor_fields(p: &Project, sid: &str, aid: &str, a: &Args) -> Result<Project, String> {
    let mut q = p.clone();
    if let Some(r) = a.opt_s("sprite") {
        let (q2, sp) = sprite(&q, r)?;
        q = model::set_actor_sprite(&q2, sid, aid, &sp);
    }
    if let Some(t) = a.opt_s("speech") {
        q = model::set_speech(&q, sid, aid, t);
    }
    Ok(model::update_scene(&q, sid, |s| {
        let act = &mut s["actors"][aid];
        if let Some(n) = a.opt_s("name") {
            act["name"] = n.into();
        }
        for k in ["x", "y"] {
            if let Some(v) = a.i(k) {
                act[k] = v.into();
            }
        }
        if let Some(d) = a.opt_s("direction") {
            act["direction"] = d.into();
        }
        if let Some(m) = a.opt_s("movement") {
            model::set_movement(act, m);
        }
    }))
}

fn add_actor(p: &Project, a: &Args) -> Done {
    let sid = scene(p, a.s("scene"))?.id().to_owned();
    let (q, sp) = sprite(p, a.s("sprite"))?;
    let (fx, fy) = model::free_spot(&q, &sid);
    let (q, aid) = model::add_actor(&q, &sid, &sp, a.i("x").unwrap_or(fx), a.i("y").unwrap_or(fy));
    let q = actor_fields(&q, &sid, &aid, a)?;
    Ok((q, json!({ "actor": aid, "sprite": sp })))
}

fn set_actor(p: &Project, a: &Args) -> Done {
    let s = scene(p, a.s("scene"))?;
    let aid = in_scene(&s, "actors", a.s("actor"))?;
    Ok((actor_fields(p, s.id(), &aid, a)?, json!({ "actor": aid })))
}

fn remove_actor(p: &Project, a: &Args) -> Done {
    let s = scene(p, a.s("scene"))?;
    let aid = in_scene(&s, "actors", a.s("actor"))?;
    Ok((model::remove(p, s.id(), "actors", &aid), json!({})))
}

fn add_trigger(p: &Project, a: &Args) -> Done {
    let sid = scene(p, a.s("scene"))?.id().to_owned();
    let (w, h) = (a.i("w").unwrap_or(16), a.i("h").unwrap_or(16));
    if w < 1 || h < 1 {
        return Err("a trigger is at least a pixel wide and high".into());
    }
    let (q, tid) = model::add_trigger(p, &sid, a.i("x").unwrap_or(0), a.i("y").unwrap_or(0), w, h);
    let q = match a.opt_s("name") {
        Some(n) => model::update_scene(&q, &sid, |s| s["triggers"][&tid]["name"] = n.into()),
        None => q,
    };
    Ok((q, json!({ "trigger": tid })))
}

fn remove_trigger(p: &Project, a: &Args) -> Done {
    let s = scene(p, a.s("scene"))?;
    let tid = in_scene(&s, "triggers", a.s("trigger"))?;
    Ok((model::remove(p, s.id(), "triggers", &tid), json!({})))
}

/// A door's trigger in `sid`: at x, y (16x24) when given, else over a free opening, else by
/// free floor.
fn door_trigger(p: &Project, sid: &str, at: Option<(i64, i64)>) -> (Project, String) {
    let (x, y, w, h) = match at {
        Some((x, y)) => (x, y, 16, 24),
        None => model::door_spot(p, sid).unwrap_or_else(|| {
            let (x, y) = model::free_spot(p, sid);
            (x - 8, y - 24, 16, 24)
        }),
    };
    model::add_trigger(p, sid, x, y, w, h)
}

fn add_door(p: &Project, a: &Args) -> Done {
    let sid = scene(p, a.s("scene"))?.id().to_owned();
    let to = scene(p, a.s("to"))?.id().to_owned();
    let at = match (a.i("x"), a.i("y")) {
        (Some(x), Some(y)) => Some((x, y)),
        (None, None) => None,
        _ => return Err("give x and y together".into()),
    };
    let arrive = match (a.i("arrive_x"), a.i("arrive_y")) {
        (Some(x), Some(y)) => Some((x, y)),
        (None, None) => None,
        _ => return Err("give arrive_x and arrive_y together".into()),
    };
    let (q, tid) = door_trigger(p, &sid, at);
    // A door back, first, so each door's arrival is worked out beside the other.
    let has_back = model::arrivals(&q, &sid).iter().any(|r| r.from == to);
    let (q, back) = if a.b("back").unwrap_or(true) && to != sid && !has_back {
        let (q, bid) = door_trigger(&q, &to, None);
        let q = model::set_door(&q, &to, &bid, Some((&sid, 0, 0)));
        (q, Some(bid))
    } else {
        (q, None)
    };
    let (ax, ay) = arrive.unwrap_or_else(|| model::default_arrival(&q, &sid, &tid, &to));
    let mut q = model::set_door(&q, &sid, &tid, Some((&to, ax, ay)));
    if let Some(bid) = &back {
        let (bx, by) = model::default_arrival(&q, &to, bid, &sid);
        q = model::set_door(&q, &to, bid, Some((&sid, bx, by)));
    }
    Ok((q, json!({ "trigger": tid, "back": back })))
}

fn add_kit(p: &Project, a: &Args) -> Done {
    let s = scene(p, a.s("scene"))?;
    let kit = a.s("kit");
    if let Some(why) = crate::template::kit_has(p, &s.scene, kit) {
        return Err(format!("the {kit} kit can't go in {}: {why}", s.name()));
    }
    Ok((crate::template::apply_kit(p, s.id(), kit), json!({})))
}

fn set_script(p: &Project, a: &Args) -> Done {
    let (file, list, at) = slot(p, a)?;
    let events = events_in(p, a.v("events").unwrap_or(&json!([])), &at)?;
    let mut root = p.read_json(&file).ok_or_else(|| format!("{file} doesn't read"))?;
    let empty = events.as_array().is_some_and(Vec::is_empty);
    let (parent, key) = list.rsplit_once('/').unwrap();
    if empty {
        if let Some(o) = root.pointer_mut(parent).and_then(Value::as_object_mut) {
            o.remove(key);
        }
    } else {
        let mut cur = &mut root;
        for part in list.split('/').skip(1) {
            cur = &mut cur[part];
        }
        *cur = events;
    }
    Ok((p.with_json(&file, &root), json!({ "file": file, "list": list })))
}

fn add_event(p: &Project, a: &Args) -> Done {
    let (file, list, at) = slot(p, a)?;
    let e = events_in(p, &json!([a.v("event").cloned().unwrap_or(Value::Null)]), &at)?;
    let e = e[0].clone();
    let id = e["id"].as_str().unwrap_or("").to_owned();
    let q = crate::events::insert(p, &file, &list, a.i("index").map(|i| i.max(0) as usize), e);
    Ok((q, json!({ "event": id, "file": file, "list": list })))
}

fn add_script(p: &Project, a: &Args) -> Done {
    let (q, id) = model::add_custom_script(p, a.s("name"));
    let Some(events) = a.v("events") else { return Ok((q, json!({ "script": id }))) };
    let at = Place { custom: Some(id.clone()), ..Default::default() };
    let events = events_in(&q, events, &at)?;
    Ok((model::update_custom_script(&q, &id, |s| s["script"] = events), json!({ "script": id })))
}

fn add_variable(p: &Project, a: &Args) -> Done {
    let name = a.s("name");
    let kind = a.opt_s("kind").unwrap_or("number");
    let (q, id) = match kind {
        "constant" => model::add_constant(p),
        k => model::add_global(p, k == "flag"),
    };
    model::check_name(&q, &id, name)?;
    let q = model::update_var(&q, &id, |v| {
        v["name"] = name.into();
        if let Some(n) = a.i("initial") {
            v[if kind == "constant" { "value" } else { "initial" }] = n.into();
        }
    });
    let q = if a.b("saved") == Some(true) && kind != "constant" { model::set_saved(&q, &id, true) } else { q };
    Ok((q, json!({ "variable": id })))
}

fn add_from_library(p: &Project, a: &Args) -> Done {
    let (q, id) = crate::library::add(p, a.s("key"))?;
    Ok((q, json!({ "id": id })))
}

fn add_to_game(p: &Project, a: &Args) -> Done {
    let id = a.s("id");
    if !crate::shelf::on_shelf(p, id) {
        return Err(format!("{id} isn't on the shelf"));
    }
    Ok((crate::shelf::add_to_game(p, id), json!({ "id": id })))
}

fn take_out(p: &Project, a: &Args) -> Done {
    Ok((crate::shelf::take_out(p, a.s("id"))?, json!({ "id": a.s("id") })))
}

fn add_hud_element(p: &Project, a: &Args) -> Done {
    use crate::hud::{self, Which};
    let kind = a.s("kind");
    let (mut q, which) = match a.opt_s("scene") {
        Some(r) => {
            let s = scene(p, r)?;
            let q = if hud::choice(&s.scene) == hud::Choice::Own { p.clone() } else { hud::set_choice(p, s.id(), hud::Choice::Own) };
            (q, Which::Scene(s.id().to_owned()))
        }
        None => (p.clone(), Which::Game),
    };
    let var = match a.opt_s("var") {
        Some(r) => variable(&q, r)?,
        None if matches!(kind, "number" | "bar" | "icons") => return Err(format!("a {kind} shows a variable: give var")),
        None => String::new(),
    };
    let pic = if matches!(kind, "icons" | "picture") {
        let (q2, s) = sprite(&q, a.opt_s("sprite").unwrap_or(hud::HEART))?;
        q = q2;
        s
    } else {
        String::new()
    };
    let (mut el, size) = hud::new_element(kind, &var, &pic);
    if let Some(t) = a.opt_s("text") {
        el["text"] = t.into();
    }
    for (k, v) in a.v("fields").and_then(Value::as_object).into_iter().flatten() {
        if matches!(k.as_str(), "x" | "y" | "id" | "kind") {
            continue;
        }
        el[k] = v.clone();
    }
    let (q, id) = hud::add_element(&q, &which, el, size);
    // Placed where it fits; x and y in fields move it there.
    let q = match a.v("fields").and_then(|f| Some((f["x"].as_i64()?, f["y"].as_i64()?))) {
        Some(at) => hud::move_element(&q, &which, &id, at),
        None => q,
    };
    Ok((q, json!({ "element": id })))
}

fn paint_walls(p: &Project, a: &Args) -> Done {
    use crate::walls;
    let s = scene(p, a.s("scene"))?;
    let (w, h) = model::scene_size(p, &s.scene);
    let (cols, rows) = (w / 8, h / 8);
    let platformer = s.scene["type"] == "platformer";
    let kind = match a.s("kind") {
        "wall" => model::WALL,
        "open" => model::OPEN,
        "one-way" if platformer => model::ONE_WAY,
        "ladder" if platformer => model::LADDER,
        k => return Err(format!("{k} cells are for platformers")),
    };
    let from = cell_of(a.v("from"), "from")?;
    let shape = a.opt_s("shape").unwrap_or("cell");
    let to = match shape {
        "cell" | "fill" => from,
        _ => cell_of(a.v("to"), "to")?,
    };
    let inside = |(x, y): (i64, i64)| x >= 0 && y >= 0 && (x as usize) < cols && (y as usize) < rows;
    if !inside(from) || !inside(to) {
        return Err(format!("{} is {cols} cells across and {rows} down (from [0, 0] to [{}, {}])", s.name(), cols - 1, rows - 1));
    }
    let g = walls::Cells::of_scene(&s.scene, cols, rows);
    let cells = match shape {
        "cell" => vec![from],
        "line" => walls::line(from, to),
        "rect" => walls::rect(walls::rect_of(from, to), true),
        "outline" => walls::rect(walls::rect_of(from, to), false),
        _ => walls::fill(&g, from),
    };
    let n = cells.len();
    let q = walls::update(p, s.id(), cols, rows, |g| {
        walls::paint(g, &cells, kind);
    });
    Ok((q, json!({ "cells": n })))
}

fn guess_walls(p: &Project, a: &Args) -> Done {
    use crate::{guess, walls};
    let s = scene(p, a.s("scene"))?;
    let eager = match a.v("eagerness").and_then(Value::as_i64) {
        None => guess::Clues::default().eager,
        Some(n) if (0..=100).contains(&n) => n as u8,
        Some(n) => return Err(format!("eagerness is 0 to 100, not {n}")),
    };
    let g = guess::guess(p, &s.scene, &guess::Clues { eager, ..Default::default() })?;
    let area = match (a.v("from"), a.v("to")) {
        (None, None) => None,
        (f, t) => {
            let (f, t) = (cell_of(f, "from")?, cell_of(t, "to")?);
            if !g.inside(f.0, f.1) || !g.inside(t.0, t.1) {
                return Err(format!("{} is {} cells across and {} down (from [0, 0] to [{}, {}])", s.name(), g.w, g.h, g.w - 1, g.h - 1));
            }
            Some(walls::rect_of(f, t))
        }
    };
    let keep = a.opt_s("over") != Some("replace");
    let before = walls::Cells::of_scene(&s.scene, g.w, g.h);
    let after = guess::over(&before, &g, area, keep);
    let changed = before.c.iter().zip(&after.c).filter(|(a, b)| a != b).count();
    let rows = after.rows();
    let q = walls::update(p, s.id(), g.w, g.h, |c| *c = after);
    Ok((q, json!({ "changed": changed, "rows": rows })))
}

fn set_walls(p: &Project, a: &Args) -> Done {
    let s = scene(p, a.s("scene"))?;
    let (w, h) = model::scene_size(p, &s.scene);
    let (cols, rows) = (w / 8, h / 8);
    let given: Vec<&str> = a.v("rows").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
    if given.len() != rows || given.iter().any(|r| r.chars().count() != cols) {
        return Err(format!("{} is {rows} rows of {cols} cells", s.name()));
    }
    let platformer = s.scene["type"] == "platformer";
    if let Some(c) = given.iter().flat_map(|r| r.chars()).find(|c| !matches!(c, '.' | '#') && !(platformer && matches!(c, '-' | 'H'))) {
        return Err(format!("'{c}' isn't a cell here: . open, # wall{}", if platformer { ", - one-way, H ladder" } else { " (one-way and ladders are for platformers)" }));
    }
    let q = model::update_scene(p, s.id(), |sc| sc["collision"] = json!(given));
    Ok((q, json!({})))
}

fn read_file(path: &str) -> Result<(String, Vec<u8>), String> {
    let data = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let name = std::path::Path::new(path).file_name().map_or(path.to_owned(), |n| n.to_string_lossy().into_owned());
    Ok((name, data))
}

fn named(p: Project, kind: crate::assets::Kind, id: &str, name: Option<&str>) -> Project {
    match name {
        Some(n) => crate::assets::update(&p, kind, id, |v| v["name"] = n.into()),
        None => p,
    }
}

fn import_sprite(p: &Project, a: &Args) -> Done {
    let (file, data) = read_file(a.s("file"))?;
    let frame = match (a.i("frame_w"), a.i("frame_h")) {
        (Some(w), Some(h)) if w > 0 && h > 0 => (w as usize, h as usize),
        (None, None) => match model::picture_size(&data) {
            Some((w, h)) => crate::assets::guess_frame(w, h),
            None => (16, 16),
        },
        _ => return Err("give frame_w and frame_h together, above 0".into()),
    };
    let (q, id) = crate::assets::import_sprite(p, &file, &data, frame, &Value::Null)?;
    Ok((named(q, crate::assets::Kind::Sprite, &id, a.opt_s("name")), json!({ "sprite": id })))
}

fn import_background(p: &Project, a: &Args) -> Done {
    let (file, data) = read_file(a.s("file"))?;
    let (q, id) = crate::assets::import_background(p, &file, &data, &Value::Null)?;
    Ok((named(q, crate::assets::Kind::Background, &id, a.opt_s("name")), json!({ "background": id })))
}

fn add_prop(p: &Project, a: &Args) -> Done {
    let sid = scene(p, a.s("scene"))?.id().to_owned();
    let (q, sp) = sprite(p, a.s("sprite"))?;
    let (q, id) = crate::props::add(&q, &sid, &sp, (a.i("x").unwrap_or(0), a.i("y").unwrap_or(0)));
    Ok((q, json!({ "prop": id })))
}

fn set_start(p: &Project, a: &Args) -> Done {
    let sid = scene(p, a.s("scene"))?.id().to_owned();
    let (fx, fy) = model::free_spot(p, &sid);
    let (x, y) = (a.i("x").unwrap_or(fx), a.i("y").unwrap_or(fy));
    let q = model::update_project_json(p, |j| {
        j["start"]["scene"] = sid.clone().into();
        j["start"]["x"] = x.into();
        j["start"]["y"] = y.into();
        if let Some(d) = a.opt_s("direction") {
            j["start"]["direction"] = d.into();
        }
    });
    Ok((q, json!({ "scene": sid, "x": x, "y": y })))
}

fn set_player(p: &Project, a: &Args) -> Done {
    let (q, sp) = sprite(p, a.s("sprite"))?;
    Ok((model::update_project_json(&q, |j| j["player"]["sprite"] = sp.clone().into()), json!({ "sprite": sp })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::blank_project;

    fn built(p: &Project) -> gc_studio::Build {
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors))
    }

    fn run(p: &Project, op: &str, args: Value) -> (Project, Value) {
        apply(p, op, &args).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn every_operation_has_a_schema_its_arguments_match() {
        for op in OPS {
            let s = op.schema();
            assert_eq!(s["properties"].as_object().unwrap().len(), op.args.len(), "{}", op.name);
            assert!(!op.about.is_empty(), "{}", op.name);
            assert!(OPS.iter().filter(|o| o.name == op.name).count() == 1, "{} is listed once", op.name);
        }
    }

    #[test]
    fn arguments_are_checked_before_anything_runs() {
        let p = blank_project("T");
        let e = |op: &str, args: Value| apply(&p, op, &args).unwrap_err();
        assert!(e("no-such", json!({})).contains("gcs project ops"));
        assert!(e("add-scene", json!({})).contains("it needs name"));
        assert!(e("add-scene", json!({ "name": "A", "colour": 1 })).contains("no argument \"colour\""));
        assert!(e("add-actor", json!({ "scene": "Start", "sprite": "hero", "x": "ten" })).contains("x is an integer"));
        assert!(e("add-scene", json!({ "name": "A", "kind": "racing" })).contains("one of topdown"));
        assert!(e("add-actor", json!({ "scene": "Nowhere", "sprite": "hero" })).contains("the scenes are sc_start"));
    }

    /// The two-room game of the phase's done-when, made by operations alone: it builds, the
    /// doors meet, the old man talks, and the files are the formats the editor reads.
    #[test]
    fn a_two_room_game_from_operations() {
        let p = blank_project("T");
        let (p, made) = run(&p, "add-scene", json!({ "name": "Garden" }));
        let garden = made["scene"].as_str().unwrap().to_owned();
        let (p, made) = run(&p, "add-door", json!({ "scene": "Start", "to": "garden" }));
        let back = made["back"].as_str().expect("a door back").to_owned();
        let (p, made) = run(&p, "add-actor", json!({ "scene": "Garden", "sprite": "Old man", "name": "Gardener", "speech": "Lovely day." }));
        let actor = made["actor"].as_str().unwrap().to_owned();
        built(&p);
        let start = model::scene_by_id(&p, "sc_start").unwrap();
        let door = start.scene["triggers"][made_trigger(&start.scene)]["scripts"]["enter"][0].clone();
        assert_eq!(door["scene"], garden.as_str());
        let g = model::scene_by_id(&p, &garden).unwrap();
        assert_eq!(g.scene["triggers"][&back]["scripts"]["enter"][0]["scene"], "sc_start", "the door back");
        assert_eq!(g.scene["actors"][&actor]["name"], "Gardener");
        assert_eq!(g.scene["actors"][&actor]["scripts"]["interact"][0]["pages"][0], "Lovely day.");
        // Each arrives clear of the other's door, inside the scene.
        let (ax, ay) = (door["x"].as_i64().unwrap(), door["y"].as_i64().unwrap());
        assert!((0..200).contains(&ax) && (0..160).contains(&ay), "{ax},{ay}");
    }

    fn made_trigger(scene: &Value) -> String {
        scene["triggers"].as_object().unwrap().keys().next().unwrap().clone()
    }

    #[test]
    fn a_door_goes_over_a_free_opening() {
        // The blank room's doorway is in its right wall.
        let p = blank_project("T");
        let (p, _) = run(&p, "add-scene", json!({ "name": "B" }));
        let (p, made) = run(&p, "add-door", json!({ "scene": "Start", "to": "B", "back": false }));
        let s = model::scene_by_id(&p, "sc_start").unwrap();
        let r = &s.scene["triggers"][made["trigger"].as_str().unwrap()]["rect"];
        assert!(r["x"].as_i64().unwrap() >= 176, "by the right wall: {r}");
        assert!(made["back"].is_null());
        assert_eq!(model::scenes(&p).iter().map(|s| s.scene["triggers"].as_object().map_or(0, |t| t.len())).sum::<usize>(), 1);
    }

    #[test]
    fn scripts_take_events_and_expressions_as_text() {
        let p = blank_project("T");
        let (p, made) = run(&p, "add-variable", json!({ "name": "coins", "initial": 2 }));
        let v = made["variable"].as_str().unwrap().to_owned();
        assert_eq!(model::project_json(&p)["variables"][&v]["initial"], 2);
        let events = json!([
            { "type": "control.if", "condition": { "$expr": "coins >= 5" }, "then": [{ "type": "text.show", "pages": ["Rich!"] }], "else": [] },
            { "type": "var.set", "var": "Coins", "value": { "$expr": "coins + 1" } },
        ]);
        let (p, made) = run(&p, "set-script", json!({ "scene": "Start", "slot": "init", "events": events }));
        assert_eq!(made["list"], "/scripts/init");
        let s = model::scene_by_id(&p, "sc_start").unwrap();
        let init = &s.scene["scripts"]["init"];
        assert_eq!(init[0]["condition"]["op"], ">=");
        assert_eq!(init[1]["var"], v.as_str(), "a variable by its name");
        let ids: Vec<&str> = [&init[0]["id"], &init[0]["then"][0]["id"], &init[1]["id"]].iter().map(|v| v.as_str().unwrap()).collect();
        assert!(ids.iter().all(|i| i.starts_with("e_") && *i != "e_new"), "{ids:?}");
        assert_eq!(ids.iter().collect::<std::collections::HashSet<_>>().len(), 3, "fresh, each its own");
        built(&p);
        let (p, _) = run(&p, "add-event", json!({ "scene": "Start", "slot": "init", "event": { "type": "text.show", "pages": ["Hi"] }, "index": 0 }));
        assert_eq!(model::scene_by_id(&p, "sc_start").unwrap().scene["scripts"]["init"][0]["pages"][0], "Hi");
        let (p, _) = run(&p, "set-script", json!({ "scene": "Start", "slot": "init", "events": [] }));
        assert!(model::scene_by_id(&p, "sc_start").unwrap().scene["scripts"].get("init").is_none(), "cleared");
        let bad = apply(&p, "set-script", &json!({ "scene": "Start", "slot": "init", "events": [{ "type": "control.if", "condition": { "$expr": "gold > 1" } }] })).unwrap_err();
        assert!(bad.contains("gold"), "{bad}");
        assert!(apply(&p, "set-script", &json!({ "scene": "Start", "slot": "interact", "events": [] })).unwrap_err().contains("init, update"));
    }

    #[test]
    fn custom_scripts_and_actor_slots() {
        let p = blank_project("T");
        let (p, made) = run(&p, "add-script", json!({ "name": "Greet", "events": [{ "type": "text.show", "pages": ["Hello"] }] }));
        let id = made["script"].as_str().unwrap().to_owned();
        assert_eq!(model::custom_scripts(&p)[0].value["script"][0]["pages"][0], "Hello");
        let (p, made) = run(&p, "add-actor", json!({ "scene": "Start", "sprite": "old man" }));
        let a = made["actor"].as_str().unwrap().to_owned();
        let (p, _) = run(&p, "set-script", json!({ "scene": "Start", "actor": a, "slot": "interact", "events": [{ "type": "control.call", "script": id }] }));
        built(&p);
        assert!(apply(&p, "add-event", &json!({ "script": "Greet", "slot": "init", "event": {} })).unwrap_err().contains("give script alone"));
    }

    /// The operations' own lists keep up with the editor's movements, and those of phase 33 build.
    #[test]
    fn every_movement_and_the_notice_script() {
        assert_eq!(MOVEMENTS.to_vec(), model::MOVES.iter().map(|m| m.0).collect::<Vec<_>>());
        let (p, made) = run(&blank_project("T"), "add-actor", json!({ "scene": "Start", "sprite": "sprites/enemies/slime", "movement": "flee" }));
        let a = made["actor"].as_str().unwrap().to_owned();
        built(&p);
        let (p, _) = run(&p, "set-actor", json!({ "scene": "Start", "actor": a, "movement": "path" }));
        built(&p);
        let sid = model::scenes(&p)[0].id().to_owned();
        let p = model::update_scene(&p, &sid, |s| s["actors"][&a]["notice"] = json!({ "distance": 24, "movement": "follow" }));
        let (p, _) = run(&p, "set-script", json!({ "scene": "Start", "actor": a, "slot": "notice", "events": [{ "type": "actor.set_movement", "actor": "$self", "movement": "flee" }] }));
        built(&p);
    }

    #[test]
    fn the_library_kits_and_the_shelf() {
        let p = blank_project("T");
        let (p, made) = run(&p, "add-actor", json!({ "scene": "Start", "sprite": "sprites/enemies/slime", "movement": "wander" }));
        let sp = made["sprite"].as_str().unwrap().to_owned();
        let (p, again) = run(&p, "add-actor", json!({ "scene": "Start", "sprite": "sprites/enemies/slime" }));
        assert_eq!(again["sprite"], sp.as_str(), "the game's copy, not a second one");
        let (p, _) = run(&p, "add-kit", json!({ "scene": "Start", "kit": "Lives" }));
        assert!(apply(&p, "add-kit", &json!({ "scene": "Start", "kit": "Lives" })).unwrap_err().contains("has them"));
        let (p, _) = run(&p, "add-kit", json!({ "scene": "Start", "kit": "Coin" }));
        built(&p);
        let (p, made) = run(&p, "add-from-library", json!({ "key": "sprites/objects/barrel" }));
        let song = made["id"].as_str().unwrap().to_owned();
        let (p, _) = run(&p, "take-out-of-game", json!({ "id": song }));
        assert!(crate::shelf::on_shelf(&p, &song));
        let (p, _) = run(&p, "add-to-game", json!({ "id": song }));
        assert!(!crate::shelf::on_shelf(&p, &song));
    }

    #[test]
    fn scenes_from_templates_and_backgrounds() {
        let template = crate::library::assets().into_iter().find(|a| a.kind == "scene" && !a.mine).expect("a scene template");
        let p = blank_project("T");
        let (p, made) = run(&p, "add-scene", json!({ "name": "Cave", "template": template.id, "kind": "platformer" }));
        let s = model::scene_by_id(&p, made["scene"].as_str().unwrap()).unwrap();
        assert_eq!(s.name(), "Cave");
        assert_eq!(s.scene["type"], "platformer");
        let bg = crate::library::assets().into_iter().find(|a| a.kind == "background" && !a.mine).unwrap();
        let (p, made) = run(&p, "add-scene", json!({ "name": "Field", "background": bg.id }));
        let s = model::scene_by_id(&p, made["scene"].as_str().unwrap()).unwrap();
        let (w, h) = model::scene_size(&p, &s.scene);
        assert_eq!(s.scene["collision"].as_array().unwrap().len(), h / 8);
        assert!(w >= 200);
        let (p, _) = run(&p, "set-scene", json!({ "scene": "Field", "name": "Meadow" }));
        assert!(scene(&p, "meadow").is_ok());
        built(&p);
        let (p, _) = run(&p, "remove-scene", json!({ "scene": "Meadow" }));
        assert!(scene(&p, "Meadow").is_err());
    }

    #[test]
    fn walls_are_guessed() {
        let p = blank_project("T");
        let (p, made) = run(&p, "add-scene", json!({ "name": "House", "template": "scenes/house_inside" }));
        let id = made["scene"].as_str().unwrap().to_owned();
        let open: Vec<String> = vec![".".repeat(25); 20];
        let (p, _) = run(&p, "set-walls", json!({ "scene": id, "rows": open }));
        let (q, made) = run(&p, "guess-walls", json!({ "scene": id }));
        assert_eq!(made["rows"].as_array().unwrap().len(), 20);
        assert_eq!(made["rows"][0], "#".repeat(25), "the back wall");
        assert!(made["changed"].as_i64().unwrap() > 100);
        // Again: nothing changes. Only a rectangle: nothing outside it.
        assert_eq!(run(&q, "guess-walls", json!({ "scene": id })).1["changed"], 0);
        let (_, made) = run(&p, "guess-walls", json!({ "scene": id, "from": [0, 0], "to": [4, 1] }));
        assert_eq!(made["changed"], 10);
        assert!(apply(&p, "guess-walls", &json!({ "scene": id, "eagerness": 101 })).unwrap_err().contains("0 to 100"));
        assert!(apply(&p, "guess-walls", &json!({ "scene": id, "from": [0, 0], "to": [40, 1] })).unwrap_err().contains("25 cells across"));
        built(&q);
    }

    #[test]
    fn walls_paint_and_set() {
        let p = blank_project("T");
        let (p, made) = run(&p, "paint-walls", json!({ "scene": "Start", "kind": "wall", "shape": "rect", "from": [5, 5], "to": [7, 6] }));
        assert_eq!(made["cells"], 6);
        let s = model::scene_by_id(&p, "sc_start").unwrap();
        assert!(model::is_solid(&s.scene, 6, 5) && !model::is_solid(&s.scene, 8, 5));
        assert!(apply(&p, "paint-walls", &json!({ "scene": "Start", "kind": "ladder", "from": [3, 3] })).unwrap_err().contains("platformers"));
        assert!(apply(&p, "paint-walls", &json!({ "scene": "Start", "kind": "wall", "from": [25, 3] })).unwrap_err().contains("25 cells across"));
        let rows: Vec<String> = (0..20).map(|y| if y == 0 || y == 19 { "#".repeat(25) } else { format!("#{}#", ".".repeat(23)) }).collect();
        let (p, _) = run(&p, "set-walls", json!({ "scene": "Start", "rows": rows }));
        assert!(!model::is_solid(&model::scene_by_id(&p, "sc_start").unwrap().scene, 6, 5));
        assert!(apply(&p, "set-walls", &json!({ "scene": "Start", "rows": ["#"] })).unwrap_err().contains("20 rows of 25"));
        built(&p);
    }

    #[test]
    fn the_hud_start_player_and_props() {
        let p = blank_project("T");
        let (p, _) = run(&p, "add-variable", json!({ "name": "lives", "initial": 3 }));
        let (p, made) = run(&p, "add-hud-element", json!({ "kind": "icons", "var": "lives", "fields": { "max": 3 } }));
        let id = made["element"].as_str().unwrap();
        let h = crate::hud::get(&p, &crate::hud::Which::Game);
        let el = crate::hud::element(&h, id).unwrap();
        assert_eq!(el["max"], 3);
        assert!(el["icon"]["sprite"].as_str().is_some(), "the library's heart");
        assert!(apply(&p, "add-hud-element", &json!({ "kind": "bar" })).unwrap_err().contains("give var"));
        let (p, _) = run(&p, "add-hud-element", json!({ "kind": "text", "text": "ROOM", "scene": "Start" }));
        assert_eq!(crate::hud::choice(&model::scene_by_id(&p, "sc_start").unwrap().scene), crate::hud::Choice::Own);
        let (p, made) = run(&p, "set-start", json!({ "scene": "Start", "x": 40, "y": 80 }));
        assert_eq!(made["x"], 40);
        let (p, _) = run(&p, "set-player", json!({ "sprite": "old man" }));
        assert_eq!(model::project_json(&p)["player"]["sprite"], model::sprites(&p).iter().find(|s| s["name"] == "Old man").unwrap()["id"]);
        let tree = crate::library::assets().into_iter().find(|a| a.kind == "sprite" && a.category.as_deref() == Some("object")).map(|a| a.id);
        if let Some(tree) = tree {
            let (p2, made) = run(&p, "add-prop", json!({ "scene": "Start", "sprite": tree, "x": 60, "y": 60 }));
            assert!(crate::props::get(&model::scene_by_id(&p2, "sc_start").unwrap().scene, made["prop"].as_str().unwrap()).is_some());
            built(&p2);
        }
        built(&p);
    }

    #[test]
    fn pictures_are_imported_from_files() {
        let dir = std::env::temp_dir().join(format!("gc-ops-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = blank_project("T");
        let hero = p.files.get("sprites/hero.png").unwrap().clone();
        let file = dir.join("knight.png");
        std::fs::write(&file, hero.as_slice()).unwrap();
        let (p, made) = run(&p, "import-sprite", json!({ "file": file.to_string_lossy(), "name": "Knight", "frame_w": 16, "frame_h": 16 }));
        let sp = crate::assets::find(&p, crate::assets::Kind::Sprite, made["sprite"].as_str().unwrap()).unwrap();
        assert_eq!(sp.v["name"], "Knight");
        let bg = p.files.get(p.files.keys().find(|k| k.starts_with("backgrounds/") && k.ends_with(".png")).unwrap()).unwrap().clone();
        let file = dir.join("field.png");
        std::fs::write(&file, bg.as_slice()).unwrap();
        let (p, made) = run(&p, "import-background", json!({ "file": file.to_string_lossy() }));
        assert!(made["background"].as_str().is_some());
        assert!(apply(&p, "import-sprite", &json!({ "file": dir.join("none.png").to_string_lossy() })).is_err());
        built(&p);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_list_is_one_step_and_stops_at_the_first_failure() {
        let p = blank_project("T");
        let list = [json!({ "op": "add-scene", "name": "A" }), json!({ "op": "add-door", "scene": "Start", "to": "A" })];
        let (q, made) = apply_all(&p, &list).unwrap();
        assert_eq!(made.as_array().unwrap().len(), 2);
        assert_eq!(model::scenes(&q).len(), 2);
        let bad = [json!({ "op": "add-scene", "name": "A" }), json!({ "op": "add-door", "scene": "Start", "to": "Nowhere" })];
        let e = apply_all(&p, &bad).unwrap_err();
        assert!(e.starts_with("operation 2 (add-door: there's no scene"), "{e}");
    }
}
