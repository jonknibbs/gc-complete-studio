//! The HUD in the editor (phase 27, milestones 3 and 4): Show the HUD and Hide the HUD, named
//! in a script's list, offering the elements of the game's HUD and the scenes' own, and
//! built; the status bar's HUD meter, there only when the game has a HUD; the starting points
//! (+ Score, + Lives as hearts with the library's hearts, + Health bar), the preview as the
//! build lays it out, a scene's choice of HUD and an element renamed in the events that name
//! it; and the HUD view in the window: opened from the sidebar and from a scene, a starting
//! point added, an element dragged, values tried, and the band drawn with the scene canvas.
//! Screenshots go to the temp folder as `gcstudio-hud-*.png`.

use std::path::{Path, PathBuf};

use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::events::{insert, new_event, summary};
use gc_editor::expr::{Place, Scope};
use gc_editor::model::{hud_elements, update_project_json};
use gc_editor::project::{Project, read_folder};
use serde_json::{Value, json};

fn demo() -> Project {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")).unwrap()
}

/// The demo with a HUD at the top: the talks, and a bar of them.
fn with_hud(p: &Project) -> Project {
    update_project_json(p, |j| {
        j["hud"] = json!({ "place": "top", "height": 16, "elements": [
            { "id": "talks", "kind": "number", "var": "v_talks", "digits": 2, "x": 4, "y": 4 },
            { "id": "meter", "kind": "bar", "var": "v_talks", "max": 5, "length": 40, "x": 40, "y": 5 }
        ] });
    })
}

#[test]
fn hud_events_are_named_offer_the_elements_and_build() {
    let mut p = with_hud(&demo());
    // The garden has a HUD of its own, with an element of the same id and one more.
    let mut garden: Value = p.read_json("scenes/garden.json").unwrap();
    garden["hud"] = json!({ "place": "bottom", "height": 8, "elements": [
        { "id": "talks", "kind": "number", "var": "v_talks", "digits": 2, "x": 4, "y": 0 },
        { "id": "visits", "kind": "number", "var": "v_visits", "digits": 2, "x": 40, "y": 0 }
    ] });
    p = p.with_json("scenes/garden.json", &garden);
    assert_eq!(hud_elements(&p), ["talks", "meter", "visits"]);

    let at = Place::default();
    let scope = Scope::new(&p, &at);
    let mut hide = new_event(&p, "hud.hide", &scope);
    hide["element"] = "meter".into();
    assert_eq!(summary(&hide, &scope, &p), "Hide the HUD's meter");
    p = insert(&p, "scenes/room.json", "/scripts/init", None, hide);
    let show = new_event(&p, "hud.show", &scope);
    assert_eq!(summary(&show, &scope, &p), "Show the HUD");
    p = insert(&p, "scenes/room.json", "/scripts/init", None, show);
    gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    // An element no HUD has is a problem.
    let mut gone = new_event(&p, "hud.hide", &scope);
    gone["element"] = "nope".into();
    let q = insert(&p, "scenes/room.json", "/scripts/init", None, gone);
    let f = gc_studio::build(&q.mem_files()).err().expect("an error");
    assert!(f.errors.iter().any(|e| e.to_string().contains("no HUD has an element \"nope\"")), "{:?}", f.errors);
}

/// A copy of `p` in the temp folder, removed when dropped.
struct Copy(PathBuf);

impl Copy {
    fn new(name: &str, p: &Project) -> Copy {
        let dir = std::env::temp_dir().join(format!("gcstudio-hud-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        gc_editor::project::save_to_folder(&dir, p, None).unwrap();
        Copy(dir)
    }

    /// The editor on it, once its first build is in.
    fn built(&self) -> Harness<'static, App> {
        let dir = self.0.clone();
        let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).build_eframe(move |_| {
            let mut a = App::new(Some(dir));
            a.without_speakers();
            a
        });
        for _ in 0..300 {
            h.step();
            if !h.state().building() && h.state().usage().is_some() {
                h.run();
                return h;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("never built");
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_status_bar_has_a_hud_meter_when_the_game_has_a_hud() {
    let none = Copy::new("none", &demo());
    let h = none.built();
    assert!(h.query_by_label("Save data").is_some());
    // The sidebar's HUD only: no HUD, no meter.
    let without = h.query_all_by_label("HUD").count();
    drop(h);
    let with = Copy::new("with", &with_hud(&demo()));
    let h = with.built();
    let u = h.state().usage().unwrap().clone();
    // Two elements of 16; the bar's 13 bytes of 144.
    assert_eq!((u.hud_elements, u.hud_bytes), (2, 13));
    assert_eq!(h.query_all_by_label("HUD").count(), without + 1, "the HUD meter");
    assert!(h.query_all_by_label("13%").next().is_some(), "13% beside it (2 of 16 elements, the fuller)");
}

use gc_editor::hud::{self, Choice, Which};

/// The pens of the preview's screen: the HUD alone, a variable at `values`.
fn drawn(p: &Project, w: &Which, values: &[(&str, i64)]) -> gc_studio::image::Pens {
    let pv = hud::preview(p, w, &hud::get(p, w));
    assert_eq!(pv.problem, None);
    let mut s = gc_studio::image::Pens::new(200, 160);
    let v = values.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    hud::draw(p, w, &pv, &mut s, &v);
    s
}

#[test]
fn starting_points_make_a_hud_that_builds() {
    let p = demo();
    let w = Which::Game;
    let (p, score) = hud::add_score(&p, &w);
    let (p, hearts) = hud::add_hearts(&p, &w).unwrap();
    let (p, health) = hud::add_health(&p, &w);
    let hv = hud::get(&p, &w);
    assert_eq!(hv["place"], "top", "a band at the top, made with the first element");
    let ids: Vec<_> = hud::elements(&hv).iter().map(|e| e["id"].as_str().unwrap().to_owned()).collect();
    assert_eq!(ids, ["score_label", score.as_str(), hearts.as_str(), health.as_str()]);
    // Their variables, made; the library's heart, added once, its empty one an animation.
    let names: Vec<String> = hud::variables(&p, &w).into_iter().map(|v| v.1).collect();
    for n in ["score", "lives", "health"] {
        assert!(names.iter().any(|x| x == n), "{n} in {names:?}");
    }
    let heart = gc_editor::model::sprites(&p).into_iter().find(|s| s["name"] == "HUD heart").expect("the library's heart");
    assert_eq!(hud::element(&hv, &hearts).unwrap()["empty"], json!({ "sprite": heart["id"], "animation": "empty" }));
    let (q, _) = hud::add_hearts(&p, &w).unwrap();
    assert_eq!(gc_editor::model::sprites(&q).iter().filter(|s| s["name"] == "HUD heart").count(), 1, "the heart isn't added twice");
    // Laid out apart, the score's number beside its label, and built.
    let pv = hud::preview(&p, &w, &hv);
    assert_eq!(pv.problem, None);
    assert_eq!(pv.boxes.len(), 4);
    let b = |id: &str| pv.boxes.iter().find(|b| b.0 == id).unwrap().1;
    assert_eq!(b(&score).1, b("score_label").1, "on one row");
    assert!(b(&score).0 >= b("score_label").0 + b("score_label").2);
    let f = gc_studio::build(&p.mem_files());
    let built = f.unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert_eq!(built.usage.hud_elements, 4);
    // Values to try: hearts full and empty draw differently, as the engine would.
    let lives = hud::variables(&p, &w).into_iter().find(|v| v.1 == "lives").unwrap().0;
    let full = drawn(&p, &w, &[(&lives, 3)]);
    let none = drawn(&p, &w, &[(&lives, 0)]);
    let (x, y, ..) = b(&hearts);
    let at = |s: &gc_studio::image::Pens| (0..8).map(|dy| s.at(x as usize + 3, y as usize + 2 + dy)).collect::<Vec<_>>();
    assert_ne!(at(&full), at(&none));
}

#[test]
fn the_preview_shows_what_is_right_and_says_what_isnt() {
    let p = with_hud(&demo());
    // The meter dragged over the number: a problem, both still drawn.
    let q = hud::move_element(&p, &Which::Game, "meter", (6, 4));
    let pv = hud::preview(&q, &Which::Game, &hud::get(&q, &Which::Game));
    assert_eq!(pv.problem.as_deref(), Some("elements \"talks\" and \"meter\" are over each other"));
    assert_eq!(pv.boxes.len(), 2);
    // A variable that isn't there: the other still drawn.
    let q = hud::update_element(&p, &Which::Game, "meter", |e| e["var"] = "nope".into());
    let pv = hud::preview(&q, &Which::Game, &hud::get(&q, &Which::Game));
    assert!(pv.problem.as_deref().unwrap().contains("there is no global variable \"nope\""), "{:?}", pv.problem);
    assert_eq!(pv.boxes.len(), 1);
}

#[test]
fn a_scene_shows_the_games_hud_none_or_its_own() {
    let p = with_hud(&demo());
    let room = gc_editor::model::scene_by_id(&p, "sc_room").unwrap().scene;
    assert_eq!(hud::of_scene(&p, &room).map(|x| x.0), Some(Which::Game));
    // The game's limited to platformers: not on the room (walk around).
    let q = hud::update(&p, &Which::Game, |h| h["scenes"] = json!(["platformer"]));
    assert_eq!(hud::of_scene(&q, &room), None);
    let q = hud::set_choice(&p, "sc_room", Choice::None);
    assert_eq!(hud::of_scene(&q, &gc_editor::model::scene_by_id(&q, "sc_room").unwrap().scene), None);
    // Its own starts as a copy of the game's, without the scene types.
    let q = hud::update(&p, &Which::Game, |h| h["scenes"] = json!(["topdown"]));
    let q = hud::set_choice(&q, "sc_room", Choice::Own);
    let own = hud::get(&q, &Which::Scene("sc_room".into()));
    assert_eq!(hud::elements(&own).len(), 2);
    assert!(own.get("scenes").is_none());
    gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let q = hud::set_choice(&q, "sc_room", Choice::Game);
    assert!(gc_editor::model::scene_by_id(&q, "sc_room").unwrap().scene.get("hud").is_none());
}

#[test]
fn a_renamed_element_is_renamed_in_its_events() {
    let p = with_hud(&demo());
    let scope = Scope::new(&p, &Place::default());
    let mut hide = new_event(&p, "hud.hide", &scope);
    hide["element"] = "meter".into();
    let p = insert(&p, "scenes/room.json", "/scripts/init", None, hide);
    let q = gc_editor::events::rename_hud_element(&p, "meter", "bar");
    let q = hud::update_element(&q, &Which::Game, "meter", |e| e["id"] = "bar".into());
    assert!(q.read_json("scenes/room.json").unwrap().to_string().contains("\"element\":\"bar\""));
    gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert_eq!(hud::new_id(&q, "bar"), "bar_2");
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-hud-{name}.png")));
    }
}

/// Screen pixel x, y of the HUD view's screen.
fn on(h: &Harness<App>, x: i32, y: i32) -> Pos2 {
    let (r, z) = h.state().hud_ui().unwrap().canvas.expect("the screen is showing");
    r.min + vec2((x as f32 + 0.5) * z, (y as f32 + 0.5) * z)
}

fn drag(h: &mut Harness<App>, a: (i32, i32), b: (i32, i32)) {
    let pa = on(h, a.0, a.1);
    h.event(Event::PointerMoved(pa));
    h.event(Event::PointerButton { pos: pa, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    for k in 1..=4 {
        let p = on(h, a.0, a.1).lerp(on(h, b.0, b.1), k as f32 / 4.0);
        h.event(Event::PointerMoved(p));
        h.run();
    }
    let pb = on(h, b.0, b.1);
    h.event(Event::PointerButton { pos: pb, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

fn window() -> Harness<'static, App> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    Harness::builder().with_size((1400.0, 900.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir)))
}

#[test]
fn the_hud_view_makes_places_and_tries_a_hud() {
    let mut h = window();
    h.run();
    h.get_by_label("HUD").click();
    h.run();
    assert_eq!(h.state().view(), "hud");
    assert!(h.query_by_label_contains("The game has no HUD yet").is_some());
    h.get_by_label("+ Lives as hearts").click();
    h.run();
    h.get_by_label("+ Score").click();
    h.run();
    let p = h.state().project().clone();
    let hv = hud::get(&p, &Which::Game);
    assert_eq!(hud::elements(&hv).len(), 3);
    assert_eq!(h.state().hud_ui().unwrap().sel.as_deref(), Some("score"), "the last added is selected");
    assert!(h.query_by_label("Values to try").is_some());
    shot(&mut h, "view");
    // The hearts dragged 20 pixels right and 4 down, a pixel at a time, one undo step.
    let e = hud::element(&hv, "hearts").unwrap();
    let (x, y) = (e["x"].as_i64().unwrap() as i32, e["y"].as_i64().unwrap() as i32);
    drag(&mut h, (x + 2, y + 2), (x + 22, y + 6));
    let moved = hud::element(&hud::get(h.state().project(), &Which::Game), "hearts").unwrap();
    assert_eq!((moved["x"].as_i64().unwrap(), moved["y"].as_i64().unwrap()), (x as i64 + 20, y as i64 + 4));
    assert_eq!(h.state().hud_ui().unwrap().sel.as_deref(), Some("hearts"));
    assert!(h.query_by_label("At most").is_some(), "the hearts' properties");
    h.get_by_label("Undo").click();
    h.run();
    let back = hud::element(&hud::get(h.state().project(), &Which::Game), "hearts").unwrap();
    assert_eq!((back["x"].as_i64().unwrap(), back["y"].as_i64().unwrap()), (x as i64, y as i64), "the drag is one step");
}

#[test]
fn a_scene_draws_its_hud_and_opens_it() {
    let mut h = window();
    h.run();
    let p = with_hud(h.state().project());
    h.state_mut().apply(p);
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    assert_eq!(h.state().view(), "scene:sc_room");
    // The band above the scene canvas.
    let band = h.get_by_label("The HUD's band").rect();
    let (canvas, _) = h.state().scene_ui().unwrap().canvas.unwrap();
    assert!(band.bottom() <= canvas.top() + 0.5 && (canvas.top() - band.bottom()).abs() < 2.0, "{band:?} over {canvas:?}");
    shot(&mut h, "scene");
    h.get_by_label("Edit the HUD").click();
    h.run();
    assert_eq!(h.state().view(), "hud");
    // A scene of its own HUD: Its own, then Edit the HUD opens it.
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    let q = hud::set_choice(h.state().project(), "sc_room", Choice::Own);
    h.state_mut().apply(q);
    h.run();
    h.get_by_label("Edit the HUD").click();
    h.run();
    assert_eq!(h.state().view(), "hud:sc_room");
    assert!(h.query_by_label_contains("own HUD").is_some());
}

/// The demo with an effect in its first scene's start script.
#[test]
fn the_status_bar_has_a_particles_meter_when_the_game_has_particles() {
    let fx = r#"{ "format": "gcs-particles", "version": 1, "id": "fx_a", "name": "A", "shape": { "frames": [{ "shade": 3, "size": 2 }] }, "burst": 4 }"#;
    let p = demo().with_file("particles/a.json", Some(fx.as_bytes().to_vec()));
    let ev = json!({ "id": "e_fx", "type": "particles.burst", "effect": "fx_a", "x": 9, "y": 9 });
    let p = insert(&p, "scenes/room.json", "/scripts/init", None, ev);
    let with = Copy::new("particles", &p);
    let h = with.built();
    let u = h.state().usage().unwrap().clone();
    assert_eq!((u.particles, u.particle_limit, u.emitters), (4, 16, 0));
    assert_eq!(h.query_all_by_label("Particles").count(), 1, "the Particles meter");
    assert!(h.query_all_by_label("25%").next().is_some(), "25% beside it");
    drop(h);
    let without = Copy::new("no-particles", &demo());
    assert_eq!(without.built().query_all_by_label("Particles").count(), 0);
}
