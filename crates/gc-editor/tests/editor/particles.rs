//! Particle effects in the window (phase 24, milestones 4 and 5): one taken from the library
//! under New particle effect, its settings changed with the preview running, a frame drawn on,
//! a scene's weather and a script's burst chosen (from the library too), and effects on the
//! shelf, copied, renamed and deleted like other assets.

use std::path::Path;

use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::events::{insert, new_event, summary};
use gc_editor::expr::{Place, Scope};
use gc_editor::{model, particles};
use serde_json::json;

fn window() -> Harness<'static, App> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let mut h = Harness::builder().with_size((1400.0, 1000.0)).with_max_steps(16).wgpu().build_eframe(|_| {
        let mut a = App::new(Some(dir));
        a.without_speakers();
        a
    });
    h.run_steps(3);
    h
}

fn shot(h: &mut Harness<App>, name: &str) {
    let _one = crate::RENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-particles-{name}.png")));
    }
}

fn click(h: &mut Harness<App>, label: &str) {
    h.get_all_by_label(label).next().unwrap_or_else(|| panic!("no {label}")).click();
    h.run_steps(3);
}

/// Screen pixel x, y of the preview.
fn on(h: &Harness<App>, x: i32, y: i32) -> Pos2 {
    let (r, z) = h.state().particles_ui().unwrap().canvas.expect("the screen is showing");
    r.min + vec2((x as f32 + 0.5) * z, (y as f32 + 0.5) * z)
}

fn press(h: &mut Harness<App>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
}

#[test]
fn an_effect_from_the_library_plays_and_changes_as_it_plays() {
    let mut h = window();
    click(&mut h, "New particle effect");
    assert!(h.query_by_label("Smoke, in the library").is_some(), "the presets' cards");
    shot(&mut h, "new");
    h.get_by_label("Spark, in the library").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Spark, in the library");
    let id = h.state().view().strip_prefix("particles:").expect("its view").to_owned();
    h.run_steps(4);
    let ui = h.state().particles_ui().unwrap();
    assert!(!ui.emitting, "a burst at a time");
    assert!(ui.pool.alive() > 0 || ui.again, "it bursts by itself");
    shot(&mut h, "view");
    // Where it's clicked, it bursts.
    let at = on(&h, 40, 60);
    press(&mut h, at);
    assert_eq!(h.state().particles_ui().unwrap().at, (40, 60));
    // Emitter keeps it going, and the count under the screen says how many.
    click(&mut h, "Emitter");
    h.run_steps(6);
    assert!(h.state().particles_ui().unwrap().pool.em[0].is_some());
    assert!(h.query_by_label_contains("of 16 particles").is_some());
    // More frames, and one to draw on: a picture of its own, and the pixel editor under it.
    click(&mut h, "+ Frame");
    click(&mut h, "Draw it");
    let v = particles::find(h.state().project(), &id).unwrap().v;
    assert_eq!(particles::frames(&v).len(), 4);
    assert!(particles::is_picture(&particles::frames(&v)[1]), "{v}");
    assert!(h.query_by_label("Drawing frame 2").is_some());
    h.run_steps(3);
    shot(&mut h, "draw");
    gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    // Undo takes the drawing back.
    click(&mut h, "Undo");
    let v = particles::find(h.state().project(), &id).unwrap().v;
    assert!(!particles::frames(&v).iter().any(particles::is_picture));
}

#[test]
fn a_new_effect_is_made_renamed_copied_and_deleted() {
    let mut h = window();
    click(&mut h, "New particle effect");
    click(&mut h, "Create");
    let id = h.state().view().strip_prefix("particles:").expect("its view").to_owned();
    assert_eq!(particles::name(h.state().project(), &id), "Effect 1");
    let row = |h: &mut Harness<App>, item: &str| {
        h.get_all_by_label("Effect 1").next().unwrap().click_secondary();
        h.run_steps(3);
        click(h, item);
    };
    row(&mut h, "Duplicate");
    assert_eq!(particles::all(h.state().project()).len(), 2);
    assert_ne!(h.state().view(), format!("particles:{id}"), "the copy is opened");
    row(&mut h, "Take out of game");
    assert!(gc_editor::shelf::on_shelf(h.state().project(), &id));
    row(&mut h, "Delete");
    assert_eq!(particles::all(h.state().project()).len(), 1);
}

#[test]
fn a_scene_gets_snow_from_the_library() {
    let mut h = window();
    click(&mut h, "Room");
    h.get_by_role_and_label(Role::ComboBox, "Weather").click();
    h.run_steps(3);
    assert!(h.query_by_label("Spark").is_none(), "only what falls from the top");
    click(&mut h, "Snow");
    let scene = model::scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    let fx = scene["weather"].as_str().expect("weather").to_owned();
    assert_eq!(particles::uses(h.state().project(), &fx), ["Room's weather"]);
    gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    shot(&mut h, "weather");
    click(&mut h, "Edit the weather");
    assert_eq!(h.state().view(), format!("particles:{fx}"));
    assert!(h.state().particles_ui().unwrap().emitting, "weather runs on");
    h.run_steps(20);
    assert!(h.state().particles_ui().unwrap().pool.alive() > 0);
    shot(&mut h, "snow");
    h.key_press(Key::Escape);
}

#[test]
fn the_particle_events_are_named_and_built() {
    let p = gc_editor::project::read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")).unwrap();
    let (p, smoke) = particles::library_effect(&p, "particles/smoke").unwrap();
    let scope = Scope::new(&p, &Place::default());
    let burst = new_event(&p, "particles.burst", &scope);
    assert_eq!(burst["effect"], smoke.as_str());
    assert!(summary(&burst, &scope, &p).starts_with("Burst of Smoke at "));
    let at = json!({ "id": "e_a", "type": "particles.emit", "effect": smoke, "x": 10, "y": 20 });
    assert_eq!(summary(&at, &scope, &p), "Start Smoke at 10, 20");
    assert_eq!(summary(&json!({ "type": "particles.stop" }), &scope, &p), "Stop every emitter");
    let q = insert(&p, "scenes/room.json", "/scripts/init", None, at);
    gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
}
