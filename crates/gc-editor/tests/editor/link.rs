//! Link play in the editor (phase 26): Wait for player 2 with the scene to go to if it's given
//! up or lost, Back to one player, `engine.linked`, `engine.link` and `engine.who` in
//! expressions and player 2's actor (`$player2`). The project they make validates and builds
//! with the link bank, and Play two's pair of consoles links and plays it.

use gc_editor::events::{GROUPS, KINDS, insert, new_event, summary};
use gc_editor::expr::{Place, Scope, parse};
use gc_editor::model::add_scene;
use gc_editor::play::{BiosChoice, Console, FPS, advance_two, symbol};
use gc_editor::template::blank_project;
use serde_json::json;

use crate::schema_check::Schemas;

#[test]
fn wait_for_player_2_and_its_lost_scene_build_with_the_link_bank() {
    let p = blank_project("Two");
    let (p, lost) = add_scene(&p, "Lost");
    let at = Place { scene: Some("sc_start".into()), ..Default::default() };
    let scope = Scope::new(&p, &at);
    for ty in ["link.wait", "link.close"] {
        let k = KINDS.iter().find(|k| k.ty == ty).unwrap_or_else(|| panic!("{ty} is offered"));
        assert_eq!(k.group, "Link");
    }
    assert!(GROUPS.contains(&"Link"));

    let file = "scenes/start.json";
    let mut wait = new_event(&p, "link.wait", &scope);
    assert_eq!(summary(&wait, &scope, &p), "Wait for player 2");
    wait["lost"] = lost.clone().into();
    assert_eq!(summary(&wait, &scope, &p), "Wait for player 2 (given up or lost: go to Lost)");
    let p = insert(&p, file, "/scripts/init", None, wait);

    let linked = parse("engine.linked", &scope).unwrap();
    assert_eq!(linked, json!({ "engine": "linked" }));
    assert_eq!(parse("engine.link == 2", &scope).unwrap()["args"][0], json!({ "engine": "link" }));
    assert!(parse("engine.linking", &scope).is_err());
    let (p, v) = gc_editor::model::add_global(&p, false);
    let scope = Scope::new(&p, &at);
    let mut set = new_event(&p, "var.set", &scope);
    set["var"] = v.into();
    set["value"] = linked;
    let p = insert(&p, file, "/scripts/init", None, set);

    let close = new_event(&p, "link.close", &scope);
    assert_eq!(summary(&close, &scope, &p), "Back to one player (close the link)");
    let p = insert(&p, file, "/scripts/init", None, close);

    let schemas = Schemas::load();
    let doc: serde_json::Value = serde_json::from_slice(&p.mem_files().0[file]).unwrap();
    let errs = schemas.errors(&doc);
    assert!(errs.is_empty(), "{}", errs.join("\n"));
    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.label("lk_gate").is_some(), "the build has the link bank");
}

#[test]
fn player_2_and_who_read_in_expressions() {
    let p = blank_project("Two");
    let scope = Scope::new(&p, &Place { scene: Some("sc_start".into()), ..Default::default() });
    assert_eq!(parse("player2.x", &scope).unwrap(), json!({ "actor": "$player2", "prop": "x" }));
    assert_eq!(parse("engine.who == 2", &scope).unwrap()["args"][0], json!({ "engine": "who" }));
    assert_eq!(scope.actor_label("$player2"), "player 2 (link play)");
}

/// Play two: two consoles on the cable (as the editor runs them) find each other, join, and
/// play in lockstep.
#[test]
fn play_two_links_the_consoles() {
    let p = blank_project("Two");
    let at = Place { scene: Some("sc_start".into()), ..Default::default() };
    let scope = Scope::new(&p, &at);
    let file = "scenes/start.json";
    let p = insert(&p, file, "/scripts/init", None, new_event(&p, "link.wait", &scope));
    let (p, v) = gc_editor::model::add_global(&p, false);
    let scope = Scope::new(&p, &at);
    let mut set = new_event(&p, "var.set", &scope);
    set["var"] = v.clone().into();
    set["value"] = json!({ "engine": "linked" });
    let p = insert(&p, file, "/scripts/init", None, set);
    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let bios = BiosChoice::Open;
    let (mut a, mut c) = (Console::new(&bios, &b.rom).unwrap(), Console::new(&bios, &b.rom).unwrap());
    let mut link = None;
    let state = symbol(&b.sym, "lk_mode").unwrap();
    for _ in 0..600 {
        advance_two(&mut a, &mut c, &mut link, 1.0 / FPS, 0, 0);
        if a.sys.peek(state) == 2 && c.sys.peek(state) == 2 {
            break;
        }
    }
    for (i, k) in [&a, &c].into_iter().enumerate() {
        assert_eq!(k.sys.peek(state), 2, "console {} plays in lockstep", i + 1);
    }
    let seats = symbol(&b.sym, "lk_seat").unwrap();
    assert_ne!(a.sys.peek(seats), c.sys.peek(seats), "one player 1, one player 2");
    for _ in 0..30 {
        advance_two(&mut a, &mut c, &mut link, 1.0 / FPS, 0, 0);
    }
    let w = gc_editor::play::watch_list(&b.map, &p);
    let w = w.iter().find(|w| w.id == v).unwrap();
    assert_eq!((a.read(w), c.read(w)), (1, 1), "engine.linked on both");
}
