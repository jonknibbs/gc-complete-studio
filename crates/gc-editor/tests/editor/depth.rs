//! Depth (phase 30, milestone 1): the scene's canvas draws the player, the actors and the
//! objects in the order the engine does (`gc_editor::depth::order`). The adventure's Home,
//! with villagers added round the player behind, in front and by their feet, is built and
//! played under the open BIOS, and the engine's own list (`d_key`) is read from its RAM.

use std::path::Path;

use gc_editor::depth::{Drawn, order};
use gc_editor::project::{Project, read_folder};
use serde_json::{Value, json};

fn home() -> (Project, Value) {
    let p = read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/adventure")).unwrap();
    let path = "scenes/home.json";
    let mut s = p.read_json(path).unwrap();
    // Round the player's start (100, 128): one behind at its feet, one in front above it,
    // one by its feet below it, and one by its feet above it.
    let more = [("v_behind", 104, 132, "behind"), ("v_front", 96, 116, "front"), ("v_below", 108, 140, "feet"), ("v_above", 92, 110, "feet")];
    for (id, x, y, depth) in more {
        s["actors"][id] = json!({ "name": id, "sprite": "sp_villager", "x": x, "y": y, "solid": false, "depth": depth });
    }
    (p.with_json(path, &s), s)
}

/// The engine's drawing order in the start scene: each drawn actor's world x and y (its
/// hitbox's top-left), in the order of `d_key`.
fn engine_order(p: &Project) -> Vec<(i64, i64)> {
    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>()));
    let img = gc_studio::bios::images();
    let mut sys = gc_core::System::new(gc_core::Bios::from_bytes(&img.internal, &img.kernel).unwrap());
    sys.insert_cart(0, gc_core::Cart::from_bytes(&b.rom).unwrap());
    for _ in 0..90 {
        sys.run_frame();
    }
    let (keys, n) = (b.label("d_key").unwrap(), sys.peek(b.label("d_n").unwrap()));
    (0..n as u16)
        .map(|i| {
            let slot = (sys.peek(keys + 2 * i + 1) & 15) as u16;
            let a = 0xE100 + 32 * slot;
            let word = |lo: u16, hi: u16| ((sys.peek(a + hi) as i64) << 8) | sys.peek(a + lo) as i64;
            (word(2, 0x800 + 25), word(4, 0x800 + 26))
        })
        .collect()
}

#[test]
fn the_canvas_draws_actors_in_the_engines_order() {
    let (p, s) = home();
    let pj = p.read_json("project.json").unwrap();
    let sprites = gc_editor::model::sprites(&p);
    let hitbox = |sprite: &str| {
        let h = &sprites.iter().find(|v| v["id"] == sprite).unwrap()["hitbox"];
        (h["x"].as_i64().unwrap(), h["y"].as_i64().unwrap())
    };
    // The editor's order, as each one's hitbox's top-left in the world.
    let editor: Vec<(i64, i64)> = order(&p, "sc_home", &s, true)
        .into_iter()
        .map(|d| {
            let (sprite, x, y) = match &d {
                Drawn::Start => (pj["player"]["sprite"].as_str().unwrap().to_owned(), pj["start"]["x"].as_i64().unwrap(), pj["start"]["y"].as_i64().unwrap()),
                Drawn::Actor(id) => {
                    let a = &s["actors"][id];
                    (a["sprite"].as_str().unwrap().to_owned(), a["x"].as_i64().unwrap(), a["y"].as_i64().unwrap())
                }
                Drawn::Object(id) => {
                    let o = &pj["objects"][id];
                    (o["sprite"].as_str().unwrap().to_owned(), o["x"].as_i64().unwrap(), o["y"].as_i64().unwrap())
                }
                Drawn::Collectable(id) => {
                    let c = &s["collectables"][id];
                    let sprite = pj["collectables"][c["kind"].as_str().unwrap()]["sprite"].as_str().unwrap().to_owned();
                    (sprite, c["x"].as_i64().unwrap(), c["y"].as_i64().unwrap())
                }
            };
            let (hx, hy) = hitbox(&sprite);
            (x + hx, y + hy)
        })
        .collect();
    assert_eq!(editor.len(), 7, "the player, Grandpa, the potion and the four villagers: {editor:?}");
    assert_eq!(engine_order(&p), editor, "the engine draws them in the canvas's order");
    // And the order is the one asked for: behind first, then by feet, the one in front last.
    let names: Vec<Drawn> = order(&p, "sc_home", &s, true);
    assert_eq!(names.first(), Some(&Drawn::Actor("v_behind".into())));
    assert_eq!(names.last(), Some(&Drawn::Actor("v_front".into())));
    let at = |d: Drawn| names.iter().position(|n| *n == d).unwrap();
    assert!(at(Drawn::Actor("v_above".into())) < at(Drawn::Start) && at(Drawn::Start) < at(Drawn::Actor("v_below".into())));
}
