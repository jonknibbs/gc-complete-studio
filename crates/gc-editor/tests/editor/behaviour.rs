//! Phase 33, actors' behaviour, in the window: a patrol between two points, its far point
//! dragged on the scene; running away; noticing the player, with its script slot. Screenshots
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
    h.get_by_label("Noticing the player").click();
    h.run();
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
    assert_eq!(after("OP_ASENSE", 6), "OP_ASENSE 1 32 3 8 0", "ahead and gives up; flee; no script yet");

    // Unticked, noticing goes, and its script slot with it.
    h.get_by_label("It notices the player when they come close").click();
    h.run();
    assert!(man(&h).get("notice").is_none());
}
