//! Depth (phase 30): the scene's canvas draws the player, the actors and the objects in the
//! order the engine does (`gc_editor::depth::order`). The adventure's Home, with villagers
//! added round the player behind, in front and by their feet, is built and played under the
//! open BIOS, and the engine's own list (`d_key`) is read from its RAM. Milestone 3: the
//! scenery in front the editor finds (`gc_editor::front`: a prop, a stamp and a picture
//! layer's part, with foot lines set as the canvas sets them) is what the engine puts on the
//! screen (`fr_vis`), and foot lines move with what they belong to.

use std::path::Path;

use gc_editor::assets::{self, Kind};
use gc_editor::depth::{Drawn, order};
use gc_editor::front::{self, Source};
use gc_editor::layers::{self, Front, Placed};
use gc_editor::project::{Project, read_folder};
use gc_studio::image::{Pens, encode_png};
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
                Drawn::Area(_) | Drawn::Prop(_) => panic!("Home has no animated areas"),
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

/// A new game's Start with scenery in front: a still prop (a 16x32 tree in shade 3 at
/// (40, 30)), a stamp (8x8, shade 2, at (120, 100)) on a stamp layer, and a picture layer
/// with a bar (shade 1, x 150-189, y 20-27), each marked to stand in front.
fn with_scenery() -> (Project, String, String, String) {
    let p = gc_editor::template::blank_project("Depth");
    let tree = Pens { w: 16, h: 32, px: vec![3; 16 * 32] };
    let p = p.with_file("sprites/tree.png", Some(encode_png(&tree, true))).with_json(
        "sprites/tree.json",
        &json!({ "format": "gcs-sprite", "version": 1, "id": "sp_tree", "name": "Tree", "source": "sprites/tree.png",
            "hitbox": { "x": 0, "y": 0, "w": 16, "h": 32 },
            "animations": { "idle": { "facings": { "all": [{ "rect": { "x": 0, "y": 0, "w": 16, "h": 32 }, "origin": { "x": 0, "y": 0 }, "duration": 10 }] } } } }),
    );
    let mut sc = p.read_json("scenes/start.json").unwrap();
    sc["props"] = json!([{ "id": "p_tree", "sprite": "sp_tree", "x": 40, "y": 30, "front": true }]);
    let p = p.with_json("scenes/start.json", &sc);
    let bg = "bg_room".to_owned();
    let v = assets::find(&p, Kind::Background, &bg).unwrap().v;
    let (w, h) = layers::size(&p, &v).unwrap();
    let (p, bar) = layers::add(&p, &bg, None, false).unwrap();
    let mut pens = Pens { w, h, px: vec![layers::CLEAR; w * h] };
    for y in 20..28 {
        for x in 150..190 {
            pens.px[y * w + x] = 1;
        }
    }
    let p = layers::save_pens(&p, &bg, &bar, &pens).unwrap();
    let p = front::set_layer_front(&p, &bg, &bar, Front::Feet).unwrap();
    let mut stamp = Pens::new(8, 8);
    stamp.px.fill(2);
    let p = p.with_file("stamps/rock.png", Some(gc_editor::stamps::encode_masked(&stamp, &[true; 64])));
    let (p, st) = layers::add(&p, &bg, None, true).unwrap();
    let p = layers::set_items(&p, &bg, &st, vec![Placed { stamp: "stamps/rock.png".into(), x: 120, y: 100, flip: false, variant: 0, foot_line: None }]).unwrap();
    let p = front::set_layer_front(&p, &bg, &st, Front::Feet).unwrap();
    let p = layers::settle(&Project::default(), &p);
    (p, bg, bar, st)
}

fn start_scene(p: &Project) -> Value {
    gc_editor::model::scene_by_id(p, "sc_start").unwrap().scene
}

/// The engine's scenery in front on the screen: each picture's screen rectangle (x0, y0,
/// x1, y1) and key, read from `fr_vis` once the scene has started, under the open BIOS.
fn engine_pieces(p: &Project) -> Vec<(i64, i64, i64, i64, u16)> {
    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>()));
    let img = gc_studio::bios::images();
    let mut sys = gc_core::System::new(gc_core::Bios::from_bytes(&img.internal, &img.kernel).unwrap());
    sys.insert_cart(0, gc_core::Cart::from_bytes(&b.rom).unwrap());
    for _ in 0..90 {
        sys.run_frame();
    }
    let (vis, n) = (b.label("fr_vis").unwrap(), sys.peek(b.label("fr_n").unwrap()));
    let mut out: Vec<_> = (0..n as u16)
        .map(|i| {
            let e = |k: u16| sys.peek(vis + 10 * i + k) as i64;
            (e(0), e(2), e(1), e(3), ((e(8) << 8) | e(9)) as u16)
        })
        .collect();
    out.sort();
    out
}

/// The editor's pieces as the engine keeps them, for a scene on one screen: a rectangle and
/// key a picture.
fn editor_pieces(p: &Project) -> Vec<(i64, i64, i64, i64, u16)> {
    let f = front::of_scene(p, &start_scene(p));
    let mut out: Vec<_> = f
        .pieces
        .iter()
        .flat_map(|pc| pc.pictures.iter().map(move |_| (pc.x as i64, pc.y as i64, (pc.x + pc.w as i32) as i64, (pc.y + pc.h as i32) as i64, pc.key)))
        .collect();
    out.sort();
    out
}

#[test]
fn the_scenery_in_front_the_editor_finds_is_what_the_engine_draws() {
    let (p, bg, bar, st) = with_scenery();
    let f = front::of_scene(&p, &start_scene(&p));
    let sources: Vec<&Source> = f.shapes.iter().map(|(s, _)| s).collect();
    assert_eq!(sources, vec![&Source::Prop("p_tree".into()), &Source::Part { layer: bar.clone(), x: 150, y: 20 }, &Source::Stamp { layer: st.clone(), index: 0 }]);
    // Each one's foot line is its bottom, until set.
    let feet: Vec<i32> = f.shapes.iter().map(|(_, s)| f.foot(s)).collect();
    assert_eq!(feet, vec![62, 28, 108]);
    let e = editor_pieces(&p);
    assert_eq!(e.len(), 3);
    assert_eq!(engine_pieces(&p), e, "the engine has the editor's pieces");

    // Foot lines set as the canvas's drag sets them: each is the engine's too.
    let sc = start_scene(&p);
    let p = front::set_foot(&p, "sc_start", &sc, &Source::Prop("p_tree".into()), Some(50)).unwrap();
    let p = front::set_foot(&p, "sc_start", &sc, &Source::Part { layer: bar.clone(), x: 150, y: 20 }, Some(40)).unwrap();
    let p = front::set_foot(&p, "sc_start", &sc, &Source::Stamp { layer: st.clone(), index: 0 }, Some(104)).unwrap();
    let p = layers::settle(&Project::default(), &p);
    let f = front::of_scene(&p, &start_scene(&p));
    assert_eq!(f.shapes.iter().map(|(_, s)| f.foot(s)).collect::<Vec<_>>(), vec![50, 40, 104]);
    let e = editor_pieces(&p);
    assert_eq!(e.iter().map(|x| x.4 >> 4).collect::<std::collections::BTreeSet<_>>(), [40, 50, 104].into());
    assert_eq!(engine_pieces(&p), e);
    // In the files: the prop's footLine, the stamp's, and the layer's `pieces`.
    let v = assets::find(&p, Kind::Background, &bg).unwrap().v;
    let ls = &v["layers"];
    let layer = |id: &str| ls.as_array().unwrap().iter().find(|l| l["id"] == id).unwrap().clone();
    assert_eq!(layer(&bar)["front"], true);
    assert_eq!(layer(&bar)["pieces"], json!([{ "x": 150, "y": 20, "footLine": 40 }]));
    assert_eq!(layer(&st)["stamps"][0]["footLine"], 104);
    assert_eq!(start_scene(&p)["props"][0]["footLine"], 50);
    // Back to its bottom.
    let p = front::set_foot(&p, "sc_start", &start_scene(&p), &Source::Prop("p_tree".into()), None).unwrap();
    assert!(start_scene(&p)["props"][0].get("footLine").is_none());

    // Always in front, and back to the background only.
    let p = front::set_layer_front(&p, &bg, &bar, Front::Always).unwrap();
    let p = layers::settle(&Project::default(), &p);
    let f = front::of_scene(&p, &start_scene(&p));
    let part = f.shapes.iter().find(|(s, _)| matches!(s, Source::Part { .. })).unwrap();
    assert_eq!(f.foot(&part.1), gc_studio::front::FOOT_ALWAYS);
    assert_eq!(engine_pieces(&p), editor_pieces(&p));
    let p = front::set_layer_front(&p, &bg, &bar, Front::No).unwrap();
    let v = assets::find(&p, Kind::Background, &bg).unwrap().v;
    assert!(v["layers"].as_array().unwrap().iter().all(|l| l["id"] != bar.as_str() || (l.get("front").is_none() && l.get("pieces").is_none())));
}

#[test]
fn foot_lines_move_with_what_they_belong_to() {
    let (p, bg, bar, st) = with_scenery();
    let sc = start_scene(&p);
    let p = front::set_foot(&p, "sc_start", &sc, &Source::Prop("p_tree".into()), Some(50)).unwrap();
    let p = front::set_foot(&p, "sc_start", &sc, &Source::Part { layer: bar.clone(), x: 150, y: 20 }, Some(40)).unwrap();
    let p = front::set_foot(&p, "sc_start", &sc, &Source::Stamp { layer: st.clone(), index: 0 }, Some(104)).unwrap();
    // The prop moved down 8 and copied: their foot lines 8 lower.
    let p = gc_editor::props::move_to(&p, "sc_start", "p_tree", (40, 38));
    assert_eq!(start_scene(&p)["props"][0]["footLine"], 58);
    let (p, copy) = gc_editor::props::duplicate(&p, "sc_start", "p_tree").unwrap();
    assert_eq!(gc_editor::props::get(&start_scene(&p), &copy).unwrap()["footLine"], 66);
    // The layers moved: the stamp's foot line, and the part's place and foot line.
    let p = layers::nudge(&p, &bg, &st, 3, 5).unwrap();
    let p = layers::nudge(&p, &bg, &bar, -2, 4).unwrap();
    let p = layers::settle(&Project::default(), &p);
    let v = assets::find(&p, Kind::Background, &bg).unwrap().v;
    let ls = layers::list(&v);
    assert_eq!(ls.iter().find(|l| l.id == st).unwrap().items()[0].foot_line, Some(109));
    assert_eq!(ls.iter().find(|l| l.id == bar).unwrap().pieces, vec![(148, 24, 44)]);
    let f = front::of_scene(&p, &start_scene(&p));
    let feet: Vec<i32> = f.shapes.iter().map(|(_, s)| f.foot(s)).collect();
    assert_eq!(feet, vec![58, 66, 44, 109], "the tree and its copy, the part, the stamp");
    assert_eq!(Placed { stamp: "s".into(), x: 1, y: 2, flip: false, variant: 0, foot_line: Some(9) }.moved(1, 1).foot_line, Some(10));
}

// ---------------------------------------------------------------- in the window

use egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;

fn demo() -> Harness<'static, App> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let mut h = Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(|_| {
        let mut a = App::new(Some(dir));
        a.without_speakers();
        a
    });
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    h
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-depth-{name}.png")));
    }
}

fn on_canvas(h: &Harness<App>, x: f32, y: f32) -> Pos2 {
    let (r, z) = h.state().scene_ui().and_then(|s| s.canvas).expect("the canvas is showing");
    r.min + egui::vec2((x + 0.5) * z, (y + 0.5) * z)
}

/// Drag on the canvas from one scene pixel to another, in small steps.
fn drag(h: &mut Harness<App>, from: (f32, f32), to: (f32, f32)) {
    let a = on_canvas(h, from.0, from.1);
    h.event(Event::PointerMoved(a));
    h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        h.event(Event::PointerMoved(on_canvas(h, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)));
        h.run();
    }
    h.event(Event::PointerButton { pos: on_canvas(h, to.0, to.1), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

fn room(h: &Harness<App>) -> Value {
    gc_editor::model::scene_by_id(h.state().project(), "sc_room").unwrap().scene
}

#[test]
fn depth_is_set_in_the_window() {
    let mut h = demo();
    // A still prop of the old man at (60, 100), selected.
    let (p, id) = gc_editor::props::add(h.state().project(), "sc_room", "sp_old_man", (60, 100));
    let p = gc_editor::props::set_frame(&p, "sc_room", &id, Some(0));
    h.state_mut().apply(p);
    h.state_mut().scene_ui_mut().unwrap().sel = Some(gc_editor::scene::Sel::Prop(id.clone()));
    h.run();
    // Stands in front: its foot line shows on the canvas, at its bottom.
    h.get_by_label("Stands in front of characters").click();
    h.run();
    let prop = gc_editor::props::get(&room(&h), &id).unwrap();
    assert_eq!(prop["front"], true);
    let f = front::of_scene(h.state().project(), &room(&h));
    let (_, shape) = f.shapes.iter().find(|(s, _)| *s == Source::Prop(id.clone())).unwrap().clone();
    let bottom = f.foot(&shape);
    assert_eq!(bottom, shape.bottom());
    shot(&mut h, "foot-line");
    // Dragged up 6 pixels: its footLine, one undo step.
    let mid = shape.x as f32 + shape.w as f32 / 2.0;
    drag(&mut h, (mid, bottom as f32), (mid, bottom as f32 - 6.0));
    assert_eq!(gc_editor::props::get(&room(&h), &id).unwrap()["footLine"], bottom - 6);
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(gc_editor::scene::Sel::Prop(id.clone())), "the prop stays selected");
    assert_eq!(gc_editor::props::at(&gc_editor::props::get(&room(&h), &id).unwrap()), (60, 100), "the prop didn't move");
    // Its bottom again, from the inspector.
    h.get_by_label("Its bottom").click();
    h.run();
    assert!(gc_editor::props::get(&room(&h), &id).unwrap().get("footLine").is_none());
    // Just below the old man, overlapping him: drawn over him (his feet are above its foot
    // line), as the engine draws it.
    let p = gc_editor::props::move_to(h.state().project(), "sc_room", &id, (150, 74));
    h.state_mut().apply(p);
    h.run();
    shot(&mut h, "over");
    // Show depth tints it; the button says it's on.
    h.get_by_label("Show depth").click();
    h.run();
    shot(&mut h, "show-depth");
    let node = h.get_by_label("Show depth");
    assert_eq!(egui_kittest::kittest::NodeT::accesskit_node(&node).toggled(), Some(egui::accesskit::Toggled::True));

    // The old man's Depth: behind everything, then back to by his feet (left out).
    h.state_mut().scene_ui_mut().unwrap().sel = Some(gc_editor::scene::Sel::Actor("a_old_man".into()));
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Depth").click();
    h.run();
    h.get_by_label("Behind everything").click();
    h.run();
    assert_eq!(room(&h)["actors"]["a_old_man"]["depth"], "behind");
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Depth").click();
    h.run();
    h.get_by_label("By its feet").click();
    h.run();
    assert!(room(&h)["actors"]["a_old_man"].get("depth").is_none());
}
