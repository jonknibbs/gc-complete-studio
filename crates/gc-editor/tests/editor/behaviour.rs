//! Phase 33, actors' behaviour, in the window: a patrol between two points, its far point
//! dragged on the scene; running away; noticing the player, with its script slot; a path, its
//! points dragged; giving up; a Set movement event. Screenshots
//! go to the OS temp folder (gcstudio-behaviour-*.png); the checks are on the project.

use std::path::Path;

use egui::{Event, Modifiers, PointerButton};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::model::scene_by_id;
use gc_editor::scene::Sel;
use serde_json::json;

use crate::RENDER;

fn harness() -> Harness<'static, App> {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    Harness::builder().with_size((1200.0, 900.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(demo)))
}

fn shot(h: &mut Harness<App>, name: &str) {
    let _one = RENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-behaviour-{name}.png")));
    }
}

fn at(h: &Harness<App>, x: f32, y: f32) -> egui::Pos2 {
    let (r, z) = h.state().scene_ui().and_then(|s| s.canvas).expect("the canvas is showing");
    r.min + egui::vec2((x + 0.5) * z, (y + 0.5) * z)
}

fn button(h: &mut Harness<App>, x: f32, y: f32, pressed: bool) {
    let pos = at(h, x, y);
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.run();
}

#[test]
fn a_guard_patrols_between_two_points_and_runs_from_the_player() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    // The old man: origin (146, 66), his 16x16 frame drawn at (138, 50), facing down.
    let pos = at(&h, 146.0, 60.0);
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Actor("a_old_man".into())));
    let man = |h: &Harness<App>| scene_by_id(h.state().project(), "sc_room").unwrap().scene["actors"]["a_old_man"].clone();

    h.get_by_label("Moves").click();
    h.run();
    h.get_by_label("Patrols: walks, turns back at walls").click();
    h.run();
    h.get_by_label("Between two points").click();
    h.run();
    assert_eq!(man(&h)["movement"], json!({ "type": "patrol", "speed": 0.5, "range": 32 }), "32 pixels down, the way he faces");
    shot(&mut h, "1-between");

    // The far point's handle is in the middle of his frame drawn 32 pixels lower (146, 90):
    // drag it 40 pixels left of his own middle (146, 58), in small steps.
    button(&mut h, 146.0, 90.0, true);
    for i in 1..=10 {
        let (x, y) = (146.0 - 4.0 * i as f32, 90.0 - 3.2 * i as f32);
        let pos = at(&h, x, y);
        h.event(Event::PointerMoved(pos));
        h.run();
    }
    button(&mut h, 106.0, 58.0, false);
    let m = man(&h);
    assert_eq!((m["direction"].clone(), m["movement"]["range"].clone()), (json!("left"), json!(40)), "left, 40 pixels");
    assert_eq!(m["x"], 146, "he stays where he is");
    shot(&mut h, "2-dragged");

    // He notices the player within 32 pixels, ahead of him only, and runs away.
    assert!(h.query_by_label("When it notices the player").is_none(), "no slot until he notices");
    h.get_by_label("It notices the player when they come close").click();
    h.run();
    assert_eq!(man(&h)["notice"], json!({ "distance": 32, "movement": "follow" }));
    h.get_by_label("Then it").click();
    h.run();
    h.get_by_label("Runs away from the player").click();
    h.run();
    h.get_by_label("Only sees what's in front of it").click();
    h.run();
    assert_eq!(man(&h)["notice"], json!({ "distance": 32, "movement": "flee", "ahead": true }));
    assert!(h.query_by_label("When it notices the player").is_some(), "his script slot");
    shot(&mut h, "3-notices");

    // It builds: his patrol's range and his noticing.
    let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    // The bytes and words after an opcode, whatever lines they are on.
    let after = |op: &str, n: usize| {
        let i = b.source.find(op).unwrap_or_else(|| panic!("no {op}"));
        let s = b.source[i..].replace(".db", " ").replace(".dw", " ").replace("w:", "");
        s.split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).take(n).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(after("OP_AMOVET", 5), "OP_AMOVET 1 3 $0080 40", "a patrol, 40 pixels");
    assert_eq!(after("OP_ASENSE", 7), "OP_ASENSE 1 32 3 8 0 0", "ahead and gives up; flee; never tires; no script yet");

    // Unticked, noticing goes, and its script slot with it.
    h.get_by_label("It notices the player when they come close").click();
    h.run();
    assert!(man(&h).get("notice").is_none());
}

#[test]
fn a_guard_walks_a_path_gives_up_and_changes_its_movement() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    let pos = at(&h, 146.0, 60.0);
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
    let man = |h: &Harness<App>| scene_by_id(h.state().project(), "sc_room").unwrap().scene["actors"]["a_old_man"].clone();

    // A path: its first point 32 pixels the way he faces (down), a second round the corner,
    // and round from the last straight back.
    h.get_by_label("Moves").click();
    h.run();
    h.get_by_label("Walks a path: from point to point").click();
    h.run();
    assert_eq!(man(&h)["movement"], json!({ "type": "path", "speed": 0.5, "points": [{ "x": 146, "y": 98 }] }));
    h.get_by_label("Add a point").click();
    h.run();
    h.get_by_label("Round: from the last point straight back to its start").click();
    h.run();
    assert_eq!(man(&h)["movement"]["points"], json!([{ "x": 146, "y": 98 }, { "x": 178, "y": 98 }]));
    assert_eq!(man(&h)["movement"]["loop"], true);
    shot(&mut h, "4-path");

    // Point 2's handle, in the middle of his frame drawn there (178, 90): dragged up 30.
    button(&mut h, 178.0, 90.0, true);
    for i in 1..=6 {
        let pos = at(&h, 178.0, 90.0 - 5.0 * i as f32);
        h.event(Event::PointerMoved(pos));
        h.run();
    }
    button(&mut h, 178.0, 60.0, false);
    assert_eq!(man(&h)["movement"]["points"][1], json!({ "x": 178, "y": 68 }));
    assert_eq!((man(&h)["x"].clone(), man(&h)["y"].clone()), (json!(146), json!(66)), "he stays where he is");

    // He notices the player and chases them, giving up after 5 seconds; on a path he can't
    // wander or patrol then.
    h.get_by_label("It notices the player when they come close").click();
    h.run();
    h.get_by_label("Then it").click();
    h.run();
    assert!(h.query_by_label("Wanders about").is_none() && h.query_by_label("Patrols the way it faces").is_none());
    h.get_by_label("Runs away from the player").click();
    h.run();
    h.get_by_label("Gives up after a while").click();
    h.run();
    assert_eq!(man(&h)["notice"], json!({ "distance": 32, "movement": "flee", "giveUp": 5 }));
    shot(&mut h, "5-gives-up");

    // When he notices the player, he stops walking his path, for good: a Set movement event.
    h.get_by_label("When it notices the player").scroll_to_me();
    h.run();
    h.get_by_label("When it notices the player").click();
    h.run();
    h.get_all_by_label("+ Event").last().unwrap().scroll_to_me();
    h.run();
    h.get_all_by_label("+ Event").last().unwrap().click();
    h.run();
    h.get_by_label("Actors").click();
    h.run();
    h.get_by_label("Set movement").click();
    h.run();
    h.get_by_label("Movement").scroll_to_me();
    h.run();
    h.get_by_label("Movement").click();
    h.run();
    h.get_by_label("Stays put (scripts move it)").click();
    h.run();
    let ev = man(&h)["scripts"]["notice"][0].clone();
    assert_eq!((ev["type"].clone(), ev["movement"].clone()), (json!("actor.set_movement"), json!("static")));
    assert!(h.query_by_label_contains("from now on: stays put").is_some(), "its summary");
    shot(&mut h, "6-set-movement");

    // It builds: his path in the scene's data, the time he gives up after (5 seconds: 19 beats
    // of 16 ticks), and the event.
    let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let toks: Vec<String> = b.source.replace(".db", " ").replace(".dw", " ").split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).map(str::to_owned).collect();
    let after = |start: &str, n: usize| {
        let want: Vec<String> = start.split(' ').map(str::to_owned).collect();
        let i = (0..toks.len()).find(|&i| toks[i..].starts_with(&want)).unwrap_or_else(|| panic!("no {start}"));
        toks[i..i + n].join(" ")
    };
    assert_eq!(after("OP_AMOVET 1 9", 5), "OP_AMOVET 1 9 $0080 0", "a path");
    assert_eq!(after("OP_APATH", 3), "OP_APATH 1 g_path_a_old_man");
    assert_eq!(after("OP_ASENSE", 7), "OP_ASENSE 1 32 2 8 19 g_notice_a_old_man", "returns; flee; 19 beats; his script");
    assert_eq!(after("OP_AMOVET SELF", 5), "OP_AMOVET SELF 0 $0000 0", "the event's: static, at the speed he has");
}

/// The points of a path go from the canvas when the actor moves another way (they are kept,
/// for walking it again), and are drawn again while an event sends it along them.
#[test]
fn a_paths_points_leave_the_canvas_with_it() {
    let mut h = harness();
    // The old man, pressed and let go in one frame: a click.
    let click = |h: &mut Harness<App>| {
        let pos = at(h, 146.0, 60.0);
        h.event(Event::PointerMoved(pos));
        for pressed in [true, false] {
            h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        }
        h.run();
    };
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    click(&mut h);
    let man = |h: &Harness<App>| scene_by_id(h.state().project(), "sc_room").unwrap().scene["actors"]["a_old_man"].clone();
    let moves = |h: &mut Harness<App>, to: &str| {
        h.get_by_label("Moves").click();
        h.run();
        h.get_by_label(to).click();
        h.run();
    };
    // Dragging where point 1's handle is (146, 98 less half his frame) moves it only if it's there.
    let drag = |h: &mut Harness<App>, from: f32, to: f32| {
        button(h, 146.0, from, true);
        for i in 1..=4 {
            let pos = at(h, 146.0, from + (to - from) * i as f32 / 4.0);
            h.event(Event::PointerMoved(pos));
            h.run();
        }
        button(h, 146.0, to, false);
    };
    moves(&mut h, "Walks a path: from point to point");
    drag(&mut h, 90.0, 80.0);
    let moved = man(&h)["movement"]["points"].clone();
    assert_eq!(moved, json!([{ "x": 146, "y": 88 }]), "a point there to drag");
    moves(&mut h, "Wanders about");
    shot(&mut h, "7-no-path");
    drag(&mut h, 80.0, 100.0);
    assert_eq!(man(&h)["movement"]["points"], moved, "nothing there to drag");
    click(&mut h); // (the drag let go of him)
    moves(&mut h, "Walks a path: from point to point");
    assert_eq!(man(&h)["movement"]["points"], moved, "and there again with the path");
}
