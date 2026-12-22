//! Link play's events in the editor (phase 26, milestone 1): Wait for player 2 with the scene
//! to go to if it's given up or lost, Back to one player, and `engine.linked` and
//! `engine.link` in expressions. The project they make validates and builds with the link
//! bank (gc-studio's tests/link.rs plays it on two consoles).

use gc_editor::events::{GROUPS, KINDS, insert, new_event, summary};
use gc_editor::expr::{Place, Scope, parse};
use gc_editor::model::add_scene;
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
    assert!(b.label("lk_tick").is_some(), "the build has the link bank");
}
