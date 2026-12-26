//! What the headless mode reads back (phase 32, milestone 2; `docs/headless.md`): a project
//! as an agent needs it (`show`), and its checks as JSON (`check`): the build's errors and
//! warnings, the same the problems panel lists, each with its file, the path in it and a fix
//! where one is known, and the budget as numbers, the same the budget bar shows.

use serde_json::{Value, json};

use crate::model;
use crate::project::Project;

/// The project: its scenes (with their actors, triggers, doors and size), its assets, its
/// variables and scripts, the HUD, the start and the shelf, by id and name.
pub fn show(p: &Project) -> Value {
    let pj = model::project_json(p);
    let shelf = crate::shelf::list(p);
    let shelved = |id: &str| shelf.iter().any(|s| s == id);
    let scenes: Vec<Value> = model::scenes(p)
        .iter()
        .map(|s| {
            let (w, h) = model::scene_size(p, &s.scene);
            let actors: Vec<Value> = s.scene["actors"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(id, a)| json!({ "id": id, "name": a["name"], "sprite": a["sprite"], "x": a["x"], "y": a["y"], "movement": a["movement"]["type"].as_str().unwrap_or("static"), "scripts": slots(&a["scripts"]) }))
                .collect();
            let triggers: Vec<Value> = s.scene["triggers"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(id, t)| {
                    let door = match model::door_of(t) {
                        model::Door::To { scene, x, y } => json!({ "to": scene, "x": x, "y": y }),
                        _ => Value::Null,
                    };
                    json!({ "id": id, "name": t["name"], "rect": t["rect"], "door": door, "scripts": slots(&t["scripts"]) })
                })
                .collect();
            json!({
                "id": s.id(), "name": s.name(), "file": s.path, "kind": s.scene["type"],
                "size": [w, h], "cells": [w / 8, h / 8], "background": s.scene["background"],
                "actors": actors, "triggers": triggers,
                "props": crate::props::list(&s.scene).len(),
                "collectables": crate::collectables::placed(&s.scene).len(),
                "hud": match crate::hud::choice(&s.scene) { crate::hud::Choice::Game => "game", crate::hud::Choice::None => "none", crate::hud::Choice::Own => "own" },
                "scripts": slots(&s.scene["scripts"]),
                "shelved": shelved(s.id()),
            })
        })
        .collect();
    let asset = |v: &Value| json!({ "id": v["id"], "name": v["name"], "file": v["source"], "shelved": shelved(v["id"].as_str().unwrap_or("")), "library": crate::library::key_from(v) });
    let sprites: Vec<Value> = model::sprites(p)
        .iter()
        .map(|s| {
            let mut a = asset(s);
            a["animations"] = json!(crate::assets::anim_names(s));
            a
        })
        .collect();
    let backgrounds: Vec<Value> = model::backgrounds(p)
        .iter()
        .map(|b| {
            let mut a = asset(b);
            a["size"] = model::background_value_size(p, b).map_or(Value::Null, |(w, h)| json!([w, h]));
            a
        })
        .collect();
    let vars = |key: &str| -> Vec<Value> {
        pj[key].as_object().into_iter().flatten().map(|(id, v)| {
            let mut o = v.clone();
            o["id"] = id.clone().into();
            o
        }).collect()
    };
    let scripts: Vec<Value> = model::custom_scripts(p).iter().map(|c| json!({ "id": c.id(), "name": c.name(), "file": c.path, "events": c.value["script"].as_array().map_or(0, Vec::len) })).collect();
    json!({
        "name": p.cart_name(),
        "start": pj["start"],
        "player": pj["player"],
        "scenes": scenes,
        "sprites": sprites,
        "backgrounds": backgrounds,
        "music": model::music(p).iter().map(asset).collect::<Vec<_>>(),
        "sounds": model::sound_effects(p).iter().map(asset).collect::<Vec<_>>(),
        "variables": vars("variables"),
        "constants": vars("constants"),
        "scripts": scripts,
        "hud": crate::hud::get(p, &crate::hud::Which::Game),
        "objects": crate::objects::all(p).iter().map(|(id, o)| json!({ "id": id, "name": o["name"] })).collect::<Vec<_>>(),
        "collectables": crate::collectables::kinds(p).iter().map(|(id, k)| json!({ "id": id, "name": k["name"] })).collect::<Vec<_>>(),
        "shelf": shelf,
    })
}

/// A `scripts` object's slots and how many events each has.
fn slots(scripts: &Value) -> Value {
    scripts.as_object().map_or(json!({}), |o| o.iter().map(|(k, v)| (k.clone(), json!(v.as_array().map_or(0, Vec::len)))).collect::<serde_json::Map<_, _>>().into())
}

/// The project's checks: `ok` when it builds, its errors and warnings, and the budget (each
/// part's used and limit, and about how busy each scene keeps the CPU, in percent of a frame;
/// null when it doesn't build), with each scene's actor slots.
pub fn check(p: &Project) -> Value {
    let (ok, errors, warnings, usage, summary) = match gc_studio::build(p) {
        Ok(b) => (true, vec![], b.warnings, Some(b.usage), b.summary),
        Err(f) => (false, f.errors, f.warnings, None, String::new()),
    };
    let slots: Vec<Value> = model::scenes(p)
        .iter()
        .map(|s| {
            let n = |k: &str| s.scene[k].as_object().map_or(0, |o| o.len());
            let starting = crate::objects::in_scene(p, s.id()).iter().filter(|o| !crate::objects::starts_nowhere(&o.1)).count();
            json!({ "scene": s.id(), "used": 1 + n("actors") + n("animatedAreas") + starting, "limit": gc_studio::engine::ram::MAX_ACTORS })
        })
        .collect();
    let part = |used: usize, limit: usize| json!({ "used": used, "limit": limit });
    let budget = usage.map(|u| {
        json!({
            "code": part(u.code, u.code_limit),
            "engine": u.engine,
            "image_banks": part(u.image_banks, u.image_bank_limit),
            "variables": part(u.variables, u.variable_limit),
            "flags": part(u.flags, u.flag_limit),
            "save_bits": part(u.save_bits, u.save_bit_limit),
            "hud_elements": part(u.hud_elements, u.hud_element_limit),
            "hud_bytes": part(u.hud_bytes, u.hud_byte_limit),
            "front_pictures": part(u.front_pictures, u.front_picture_limit),
            "particles": part(u.particles, u.particle_limit),
            "particle_emitters": part(u.emitters, u.emitter_limit),
            "cpu_limit": u.cpu_limit,
            "cpu": u.scenes.iter().map(|c| json!({
                "scene": c.scene, "percent": c.percent(), "cycles": c.cycles, "sample": c.sample,
                "parts": c.parts.iter().map(|p| json!({ "what": p.what, "cycles": p.cycles, "percent": gc_studio::cpu::percent(p.cycles) })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "assembly": part(u.asm, u.asm_limit),
            "assembly_ram": part(u.asm_ram, u.asm_ram_limit),
        })
    });
    json!({
        "ok": ok,
        "errors": errors.iter().map(diag).collect::<Vec<_>>(),
        "warnings": warnings.iter().map(diag).collect::<Vec<_>>(),
        "budget": budget,
        "actor_slots": slots,
        "summary": summary,
    })
}

/// A build message as JSON: its file, the path in the file (the message's prefix, as the build
/// writes it: `actors.a_old_man.scripts.interact[2]: ...`), the message, and a fix.
pub fn diag(d: &gc_studio::Diag) -> Value {
    let (path, message) = split_path(&d.message);
    json!({ "file": d.file, "path": path, "message": message, "fix": fix(&d.message) })
}

/// The path at the front of a message, if it has one: a word with no spaces before ": ".
pub fn split_path(m: &str) -> (Option<&str>, &str) {
    match m.split_once(": ") {
        Some((head, rest)) if !head.is_empty() && !head.contains([' ', '"']) && head.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) => (Some(head), rest),
        _ => (None, m),
    }
}

/// What to do about a message, for the ones whose fix is known.
pub fn fix(m: &str) -> Option<&'static str> {
    let has = |s: &str| m.contains(s);
    Some(if has("doesn't exist") || has("there is no ") {
        "Name something the project has: `gcs project show` lists the ids of scenes, actors, triggers, sprites and variables. Or add it first."
    } else if has("of each frame is busy") {
        "Take out some of what it names (remove-actor), spread it over a bigger scene so less is on the screen at once, or let an actor stand instead of walk (set-actor). For particles, a longer time between bursts, a smaller burst or a shorter life. `check` lists what each scene spends its time on under budget.cpu; cpuLimit in project.json moves the limit."
    } else if has("slots") {
        "Take an actor or animated area out of this scene (remove-actor), or draw a still one into the background instead (add-prop)."
    } else if has("is off the scene") {
        "Move it inside the scene (set-actor with x and y, or the trigger's rect)."
    } else if has("bytes") && has("tables") {
        "Use fewer or smaller sprites and animations, and take the ones the game doesn't use out of it (take-out-of-game)."
    } else if has("can never be carried") || has("can never happen") {
        "Put the object, or a way to it, where the player can reach it before the door it opens."
    } else if has("variables plus") || has("flags is more than") {
        "Use fewer variables: a flag for yes or no, a scene's own variables for what one scene needs."
    } else if has("an icon is 64x64") {
        "Give the cart a 64x64 icon."
    } else if has("compiler bug") {
        "This is the studio's fault, not the game's: report it."
    } else {
        return None;
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::blank_project;

    #[test]
    fn show_lists_what_an_agent_names_things_by() {
        let p = crate::project::tests::example();
        let v = show(&p);
        let room = v["scenes"].as_array().unwrap().iter().find(|s| s["id"] == "sc_room").unwrap();
        assert_eq!(room["name"], "Room");
        assert_eq!(room["cells"], json!([25, 20]));
        assert!(room["actors"].as_array().unwrap().iter().any(|a| a["id"] == "a_old_man" && a["scripts"]["interact"].as_u64() > Some(0)));
        let garden = v["scenes"].as_array().unwrap().iter().find(|s| s["id"] == "sc_garden").unwrap();
        assert_eq!(garden["triggers"][0]["door"]["to"], "sc_room");
        assert!(v["variables"].as_array().unwrap().iter().any(|x| x["id"] == "v_talks" && x["name"] == "talks"));
        assert!(v["sprites"].as_array().unwrap().iter().any(|s| s["id"] == "sp_hero"));
        assert_eq!(v["start"]["scene"], "sc_room");
    }

    /// A scene's index is a byte with two values kept back: more scenes than that is said as
    /// a limit, not left to the assembler to trip over.
    #[test]
    fn too_many_scenes_is_a_limit_not_a_compiler_bug() {
        let p = blank_project("T");
        let start = p.read_json("scenes/start.json").unwrap();
        let with = |n: usize| {
            (1..n).fold(p.clone(), |q, i| {
                let mut s = start.clone();
                s["id"] = format!("sc_x{i}").into();
                s["name"] = format!("X{i}").into();
                q.with_json(&format!("scenes/x{i}.json"), &s)
            })
        };
        let v = check(&with(255));
        let errors: Vec<&str> = v["errors"].as_array().unwrap().iter().filter_map(|e| e["message"].as_str()).collect();
        assert!(errors.iter().any(|e| e.contains("255 scenes is more than 254")), "{errors:?}");
        assert!(!errors.iter().any(|e| e.contains("compiler bug")), "{errors:?}");
        let v = check(&with(254));
        assert!(!v["errors"].to_string().contains("scenes is more than"), "{}", v["errors"]);
    }

    #[test]
    fn check_gives_the_budget_or_the_errors_with_their_paths() {
        let p = blank_project("T");
        let v = check(&p);
        assert_eq!(v["ok"], true);
        assert!(v["budget"]["code"]["used"].as_u64().unwrap() > 0);
        let cpu = &v["budget"]["cpu"][0];
        assert_eq!((&cpu["scene"], &v["budget"]["cpu_limit"]), (&json!("sc_start"), &json!(60)));
        assert_eq!(cpu["cycles"].as_u64().unwrap(), cpu["parts"].as_array().unwrap().iter().map(|p| p["cycles"].as_u64().unwrap()).sum::<u64>());
        assert!((5..30).contains(&cpu["percent"].as_u64().unwrap()), "{cpu}");
        assert_eq!(v["actor_slots"][0], json!({ "scene": "sc_start", "used": 1, "limit": 16 }));
        let broken = model::update_project_json(&p, |j| j["player"]["sprite"] = "sp_nowhere".into());
        let v = check(&broken);
        assert_eq!(v["ok"], false);
        assert!(v["budget"].is_null());
        let e = &v["errors"][0];
        assert_eq!(e["file"], "project.json");
        assert_eq!(e["path"], "player");
        assert!(e["message"].as_str().unwrap().contains("sp_nowhere"), "{e}");
        assert!(e["fix"].as_str().unwrap().contains("gcs project show"));
    }

    #[test]
    fn a_path_is_a_word_before_the_colon() {
        assert_eq!(split_path("actors.a_old_man.scripts.interact[2]: \"v_x\" doesn't exist"), (Some("actors.a_old_man.scripts.interact[2]"), "\"v_x\" doesn't exist"));
        assert_eq!(split_path("the player, actors and animated areas take more than 16 slots"), (None, "the player, actors and animated areas take more than 16 slots"));
        assert_eq!(split_path("prop \"p_1\": no sprite"), (None, "prop \"p_1\": no sprite"));
    }
}
