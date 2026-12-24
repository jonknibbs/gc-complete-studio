//! The guide for agents (phase 32, milestone 4; `docs/headless.md`): how to make a game with the
//! headless mode, in Markdown, made from the things it describes so it can't fall behind them.
//! The operations come from `ops::OPS`, the events from `schemas/common.schema.json` (their
//! fields and descriptions) and `events::KINDS` (the editor's names and groups), the expression
//! words from `expr.rs`, the limits from gc-studio's constants, the play steps from
//! `playtest.rs`, and the catalogue from the library. `gcs guide` prints it, and the MCP server
//! offers it as a tool.

use serde_json::Value;

use crate::{events, expr, library, ops};

/// The schema the events are described in, as the build reads them.
const COMMON: &str = include_str!("../../../schemas/common.schema.json");

/// The parts of the guide, by name: what `guide(Some(part))` gives.
pub const PARTS: [&str; 7] = ["start", "operations", "events", "expressions", "limits", "play", "library"];

/// The whole guide, or one part of it.
pub fn guide(part: Option<&str>) -> Result<String, String> {
    let one = |name: &str| -> String {
        match name {
            "start" => start(),
            "operations" => operations(),
            "events" => event_list(),
            "expressions" => expressions(),
            "limits" => limits(),
            "play" => play(),
            _ => catalogue(),
        }
    };
    match part {
        None => Ok(PARTS.iter().map(|p| one(p)).collect::<Vec<_>>().join("\n")),
        Some(p) if PARTS.contains(&p) => Ok(one(p)),
        Some(p) => Err(format!("the guide has no part \"{p}\": {}", PARTS.join(", "))),
    }
}

fn start() -> String {
    "# Making a Game.com game with GC COMplete Studio, headless

You make and change a studio game with operations, check it builds, and play it in the
emulator to see that it works. A person can open the same folder in the editor (`gcstudio`)
and carry on. Everything here is also an MCP tool when the studio runs as `gcs mcp`.

## How to work

1. `gcs project new DIR --starter room|top-down|platformer|shmup|point-click`. A starter
   brings a scene, a player and the library's pieces for that kind of game. Shelved assets
   are in the project, ready to use, but they cost nothing until something uses them.
2. `gcs project show DIR --json`: the scenes, actors, triggers, doors, sprites, variables
   and scripts, by id and name. Read it before you change things, and again after.
3. `gcs project do DIR OPERATION NAME=VALUE ...` changes the game the way the editor would.
   Use operations rather than editing the JSON: they keep ids, the shelf, doors' ways back
   and the library's needs right. Several at once: `--ops FILE`, a JSON list run as one step.
4. Every `do` says whether the game still builds. `gcs check DIR --json` gives the errors
   and warnings, each with its file, its path in the file and, for the common ones, a fix,
   plus the budget.
5. `gcs play DIR --input STEPS --json` plays it headless. Use it to check what you made:
   that a door leads where it should, a character talks, a counter counts. Take a `shot`
   and look at it.

## Things worth knowing

- Positions are pixels from the scene's top left. The screen is 200x160. Walls are 8-pixel
  cells, `[column, row]`, so a 200x160 scene is 25x20 cells. An actor's x, y is where its
  feet are.
- Name scenes, actors, triggers, sprites, backgrounds, variables and scripts by id or by
  name, with case ignored. A sprite or background can also be a library key
  (`sprites/enemies/slime`), added on the way. If a name isn't found, the error lists what
  there is.
- Script events are JSON (the events part, below). Leave out their ids, which are made for
  you. An event's `var` and `scene` can be names too. Write an expression as `{\"$expr\": \"coins >= 5 and not door_open\"}` in the editor's
  syntax.
- To talk to a character in play, walk into it until you stop, so you're against it and
  facing it, then press A (B in a platformer). A character a few pixels away doesn't
  answer.
- `add-door` puts the door over a free opening in a wall and adds a door back. Arriving
  through a door, the player stands just inside the other scene's door back.
- A scene holds at most 16 actors, the player included. Draw scenery into the background
  with `add-prop`: props cost no actor slot.

## Working beside a person

- Each change is a numbered step, kept with a snapshot. `gcs project log DIR` lists them,
  `gcs project undo DIR` takes the latest back, and `gcs project restore DIR N` goes back to
  before step N. Undo your own mistakes this way rather than by hand.
- If the person has the game open in the editor, it shows each of your changes as you make
  them, and its Undo takes one back. If they have unsaved changes there, your change is
  refused: ask them to save. `--force` (MCP: `force`) writes anyway, and their Undo brings
  their own work back, but ask before using it.
"
    .into()
}

fn operations() -> String {
    let mut t = String::from("\n# Operations\n\n`gcs project do DIR NAME ARG=VALUE ...`. A VALUE that reads as JSON is JSON; anything else is text. `?` marks an argument you can leave out.\n");
    for o in ops::OPS {
        t += &format!("\n## {}\n\n{}.\n\n", o.name, o.about);
        for a in o.args {
            let choices = if a.choices.is_empty() { String::new() } else { format!(" One of: {}.", a.choices.join(", ")) };
            t += &format!("- `{}{}` ({}): {}.{choices}\n", a.name, if a.required { "" } else { "?" }, a.ty, a.about.trim_end_matches('.'));
        }
    }
    t
}

/// Each event type and the schema's `$defs` entry describing it.
fn event_defs(schema: &Value) -> Vec<(String, Value)> {
    let defs = &schema["$defs"];
    let mut out = vec![];
    for rule in schema["$defs"]["event"]["allOf"].as_array().into_iter().flatten() {
        let ty = &rule["if"]["properties"]["type"];
        let types: Vec<String> = match (ty["const"].as_str(), ty["enum"].as_array()) {
            (Some(c), _) => vec![c.to_owned()],
            (None, Some(e)) => e.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
            _ => continue,
        };
        let def = rule["then"]["$ref"].as_str().and_then(|r| r.strip_prefix("#/$defs/")).map_or(Value::Null, |n| defs[n].clone());
        for t in types {
            out.push((t, def.clone()));
        }
    }
    // The types with no fields of their own have no rule: listed, with nothing to say.
    for t in schema["$defs"]["event"]["properties"]["type"]["enum"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if !out.iter().any(|(ty, _)| ty == t) {
            out.push((t.to_owned(), Value::Null));
        }
    }
    out
}

/// A field's type, as the schema says it: its `type`, or what it refers to.
fn field_type(f: &Value) -> String {
    if let Some(r) = f["$ref"].as_str() {
        return r.rsplit('/').next().unwrap_or("").replace("ev_", "");
    }
    match (f["type"].as_str(), f["enum"].as_array(), f["items"]["$ref"].as_str()) {
        (_, Some(e), _) => e.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" | "),
        (Some("array"), _, Some(r)) => format!("list of {}", r.rsplit('/').next().unwrap_or("")),
        (Some(t), ..) => t.to_owned(),
        _ => "any".into(),
    }
}

fn event_list() -> String {
    let schema: Value = serde_json::from_str(COMMON).expect("common.schema.json reads");
    let defs = event_defs(&schema);
    let mut t = String::from(
        "\n# Events\n\nA script is a list of events, run in order. Each event is `{\"type\": ..., fields}`. An `id` is made for you. `expr` is an expression (`{\"$expr\": \"...\"}`, or the tree), `id` an id from `gcs project show`, `script` a list of events, and `text` a text box's words, where `{$name}` prints a variable.\n",
    );
    let mut groups: Vec<&str> = events::GROUPS.to_vec();
    groups.push("Other");
    for g in events::GROUPS {
        let kinds: Vec<&events::Kind> = events::KINDS.iter().filter(|k| k.group == g).collect();
        if kinds.is_empty() {
            continue;
        }
        t += &format!("\n## {g}\n");
        for k in kinds {
            let def = defs.iter().find(|(ty, _)| ty == k.ty).map(|d| d.1.clone()).unwrap_or_default();
            t += &format!("\n### `{}`: {}\n\n", k.ty, k.label);
            if let Some(d) = def["description"].as_str() {
                t += &format!("{d}\n\n");
            }
            if def["properties"].as_object().is_none_or(|o| o.is_empty()) {
                t += "No fields.\n";
            }
            let required: Vec<&str> = def["required"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            for (name, f) in def["properties"].as_object().into_iter().flatten() {
                let about = f["description"].as_str().map_or(String::new(), |d| format!(": {d}"));
                t += &format!("- `{name}{}` ({}){about}\n", if required.contains(&name.as_str()) { "" } else { "?" }, field_type(f));
            }
        }
    }
    // Any type the schema has that the editor's list doesn't (raw bytecode, for one).
    let listed: Vec<&str> = events::KINDS.iter().map(|k| k.ty).collect();
    let rest: Vec<&str> = defs.iter().map(|d| d.0.as_str()).filter(|ty| !listed.contains(ty)).collect();
    if !rest.is_empty() {
        t += &format!("\nAlso in the schema, not offered by the editor: {}.\n", rest.iter().map(|r| format!("`{r}`")).collect::<Vec<_>>().join(", "));
    }
    t
}

fn expressions() -> String {
    format!(
        "\n# Expressions\n\nWritten as the editor shows them, as `{{\"$expr\": \"...\"}}` in an event or as text to `until`.\n\n\
- Numbers are -32768 to 32767. `true` is 1 and `false` is 0.\n\
- Operators: `+ - * / %`, `== != < <= > >=`, `and`, `or`, `not`, and brackets.\n\
- Functions: `min(a, b)`, `max(a, b)`, `abs(a)`, `rnd(n)` (0 to n-1).\n\
- Variables, flags and constants by name. In a scene's scripts, its own variables. In an actor's, its own too.\n\
- Actors: `player.x`, `self.y`, `name.direction`, where name is the actor's name made one word (`Old man` is `old_man`). They have: {}.\n\
- The engine: `engine.scene == garden` (a scene's name, made one word), and {}.\n\
- Objects: `key.carried` and the rest: {}. `key.near(24)`, `key.in(garden)`.\n\
- Collectables: `coin.taken` and the rest: {}.\n\
- A name can't be one of: {}.\n",
        expr::PROPS.join(", "),
        expr::ENGINE.iter().map(|e| format!("`engine.{e}`")).collect::<Vec<_>>().join(", "),
        expr::OBJECT_PROPS.join(", "),
        expr::KIND_PROPS.join(", "),
        expr::KEYWORDS.join(", "),
    )
}

fn limits() -> String {
    use gc_studio::engine::ram;
    format!(
        "\n# Limits\n\n\
- Actors: {} a scene, the player, animated areas and objects that start there included.\n\
- Game variables: {} numbers, scene variables included (32 a scene, 4 an actor). Flags: {}.\n\
- Saved variables: {} bits in the save.\n\
- Code and tables (sprites, animations, frames, the engine): {} bytes.\n\
- A scene is at most {} pixels across or down, in screens of 200x160.\n\
- A text box shows {} lines of {} characters.\n\
- Scripts: {} run at once.\n\
- Sprites: frames of any size in 8-pixel steps. The console has four shades: pen 0 (lightest, see-through in sprites) to 3 (black).\n\
\n`gcs check DIR --json` gives the budget as numbers: what each part uses, out of what.\n",
        ram::MAX_ACTORS,
        ram::MAX_VARS,
        ram::MAX_FLAGS,
        gc_studio::SAVE_BITS,
        gc_studio::CODE_LIMIT,
        gc_studio::MAX_SCENE,
        gc_studio::engine::TEXT_LINES,
        gc_studio::engine::TEXT_COLS,
        ram::MAX_THREADS,
    )
}

fn play() -> String {
    format!(
        "\n# Playing headless\n\n`gcs play DIR --input STEPS --json`, where STEPS is a JSON list run in order (or a file of one). Frame 0 is the game's first frame. The game runs at about 60 frames a second.\n\n\
| Step | What |\n|---|---|\n\
| `{{\"wait\": 60}}` | run 60 frames |\n\
| `{{\"hold\": [\"right\", \"a\"], \"frames\": 40}}` | hold buttons, then let go |\n\
| `{{\"press\": \"a\"}}` | held {p} frames, let go for {p} |\n\
| `{{\"tap\": [96, 72]}}` | the stylus on a pixel of the screen |\n\
| `{{\"until\": \"talks >= 1\", \"within\": 600}}` | run until it holds, or fail |\n\
| `{{\"hold\": [\"right\"], \"until\": \"engine.scene == garden\", \"within\": 400}}` | hold buttons until it holds, then let go: walking through a door stops just inside |\n\
| `{{\"shot\": \"door.png\"}}` | a screenshot |\n\
| `{{\"watch\": [\"talks\", \"scene\"]}}` | variables now (`[]`: all) |\n\
| `{{\"actors\": true}}` | where the player and the actors are |\n\n\
Buttons: up, down, left, right, a, b, c, d, pause, menu. The answer has the scene playing, every game variable, where the actors are (at their feet, as the project places them), what each step found, and the step that failed. It runs under the studio's open BIOS, which is fast; `--bios dumps` uses the console's own, when its dumps are found.\n\
\nWith MCP, `play_start`, `play_step`, `play_look` and `play_stop` keep one game running between calls.\n",
        p = crate::playtest::PRESS_FRAMES
    )
}

fn catalogue() -> String {
    let mut t = String::from("\n# The library\n\nAdd with `add-from-library key=KEY`, or name a key where a sprite or background goes. `gcs library show KEY --png OUT` shows its picture.\n");
    let mut assets = library::assets();
    assets.sort_by_key(|a| (a.kind.clone(), a.id.clone()));
    let mut kind = String::new();
    for a in assets {
        if a.kind != kind {
            kind = a.kind.clone();
            t += &format!("\n## {kind}\n\n");
        }
        let tags = if a.tags.is_empty() { String::new() } else { format!(" [{}]", a.tags.join(", ")) };
        let about = a.about.as_deref().map_or(String::new(), |x| format!(": {x}"));
        t += &format!("- `{}` {}{tags}{about}\n", a.id, a.name);
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_event_and_operation_is_in_the_guide() {
        let g = guide(None).unwrap();
        for k in events::KINDS {
            assert!(g.contains(&format!("`{}`", k.ty)), "{} is described", k.ty);
        }
        for o in ops::OPS {
            assert!(g.contains(&format!("## {}", o.name)), "{}", o.name);
        }
        assert!(g.contains("### `control.if`: "), "with the editor's name");
        assert!(g.contains("- `condition` (expr)"), "and the schema's fields");
        assert!(g.contains("sprites/enemies/slime"), "the catalogue");
    }

    #[test]
    fn every_event_the_editor_offers_is_described_by_the_schema() {
        let schema: Value = serde_json::from_str(COMMON).unwrap();
        let defs = event_defs(&schema);
        for k in events::KINDS {
            assert!(defs.iter().any(|d| d.0 == k.ty), "{} has a schema entry", k.ty);
        }
    }

    #[test]
    fn a_part_alone() {
        assert!(guide(Some("limits")).unwrap().contains("16 a scene"));
        assert!(guide(Some("nope")).unwrap_err().contains("start, operations"));
    }
}
