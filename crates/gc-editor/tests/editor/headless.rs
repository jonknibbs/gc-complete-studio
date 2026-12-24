//! The headless mode beside the editor (phase 32, milestones 5 and 6; `docs/headless.md`):
//! an agent's change, made while the project is open in the real window (egui_kittest),
//! reloads as one step Undo takes back, new files and removed ones too; the window tells
//! `gcs` when it has unsaved work. Screenshots go to the temp folder as
//! `gcstudio-headless-*.png`.

use std::path::{Path, PathBuf};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::model;
use gc_project::{journal, ops, project};
use serde_json::json;

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-headless-{name}.png")));
    }
}

/// Step until `done`, at most 5 seconds (the watching thread looks twice a second).
fn until(h: &mut Harness<App>, done: impl Fn(&App) -> bool) {
    for _ in 0..50 {
        if done(h.state()) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        h.step();
    }
    assert!(done(h.state()), "it didn't happen: {}", h.state().note());
}

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gcstudio-headless-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// What `gcs project do` does: the operations on the project as it is on disk, written as
/// one journalled step.
fn agent(dir: &Path, list: serde_json::Value, note: &str) {
    let p = project::read_folder(dir).unwrap();
    let (q, _) = ops::apply_all(&p, list.as_array().unwrap()).unwrap();
    journal::write(dir, &p, &q, "ops", list, note).unwrap().unwrap();
}

fn scene_names(a: &App) -> Vec<String> {
    model::scenes(a.project()).iter().map(|s| s.name().to_owned()).collect()
}

#[test]
fn an_agents_change_reloads_as_one_undo_step() {
    let _render = crate::RENDER.lock();
    let dir = folder("follow");
    let p = gc_project::starter::new_game("Quest", gc_project::starter::Starter::Room);
    std::fs::create_dir_all(&dir).unwrap();
    project::save_to_folder(&dir, &p, None).unwrap();
    journal::wrote_new(&dir, &p, "made the game Quest").unwrap();
    let d2 = dir.clone();
    let mut h = Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(move |_| App::new(Some(d2)));
    h.run();
    let first = scene_names(h.state());
    assert!(!h.state().unsaved_work());

    // The journal's old line (the new game) isn't replayed; a new one is followed, its new
    // scene file and its door in the old one together.
    agent(&dir, json!([{ "op": "add-scene", "name": "Garden" }, { "op": "add-door", "scene": first[0], "to": "Garden" }]), "add-scene, add-door made scene sc_2");
    until(&mut h, |a| scene_names(a).contains(&"Garden".to_owned()));
    assert!(h.state().note().contains("An agent changed the project: add-scene, add-door"), "{}", h.state().note());
    assert!(!h.state().unsaved_work(), "still saved: the files are the agent's on disk");
    shot(&mut h, "followed");
    let doors = |a: &App| model::scenes(a.project()).iter().map(|s| s.scene["triggers"].as_object().map_or(0, |t| t.len())).sum::<usize>();
    let with_doors = doors(h.state());
    assert!(with_doors >= 2, "a door each way");

    // Undo takes the whole change back in one step.
    h.get_by_label("Undo").click();
    h.run();
    assert_eq!(scene_names(h.state()), first);
    assert!(doors(h.state()) < with_doors);
    // And the agent's own undo, from the command line, comes back the same way: the scene's
    // file removed.
    h.get_by_label("Redo").click();
    h.run();
    journal::undo(&dir, false).unwrap();
    until(&mut h, |a| !scene_names(a).contains(&"Garden".to_owned()));
    assert!(h.state().note().contains("undid step 2"), "{}", h.state().note());
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_window_tells_gcs_about_unsaved_work() {
    let _render = crate::RENDER.lock();
    let dir = folder("unsaved");
    let root = folder("unsaved-instances");
    let p = gc_project::starter::new_game("Quest", gc_project::starter::Starter::Room);
    std::fs::create_dir_all(&dir).unwrap();
    project::save_to_folder(&dir, &p, None).unwrap();
    let d2 = dir.clone();
    let mut h = Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(move |_| App::new(Some(d2)));
    h.state_mut().enable_instance(&root, 31, None);
    h.run();
    assert_eq!(journal::unsaved_in_window(&root, &dir), None, "saved");
    let (q, _) = ops::apply(h.state().project(), "add-variable", &json!({ "name": "coins" })).unwrap();
    h.state_mut().apply(q);
    h.run();
    assert_eq!(journal::unsaved_in_window(&root, &dir), Some(31), "an edit not saved");
    h.state_mut().save();
    h.run();
    assert_eq!(journal::unsaved_in_window(&root, &dir), None, "saved again");
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&root);
}

/// The editor's way: a change applied as a window applies it (`History::apply`).
fn editor_step(p: &gc_project::project::Project, q: gc_project::project::Project) -> gc_project::project::Project {
    let mut h = gc_project::history::History::new(p.clone());
    h.apply(q, None);
    h.present
}

fn same(a: &gc_project::project::Project, b: &gc_project::project::Project, what: &str) {
    let diff = project::changed_paths(a, b);
    assert!(diff.is_empty(), "{what}: the operation and the editor differ in {diff:?}");
}

/// Milestone 6: each operation makes what the editor makes for the same steps, file for
/// file, where the editor has the step (its scene list, scene view, kits, variables, the
/// library and the props tool).
#[test]
fn operations_make_what_the_editor_makes() {
    use gc_editor::model::{add_actor, add_global, add_scene, add_trigger, default_arrival, set_door, set_speech, update_project_json, update_var};
    let p = gc_editor::template::blank_project("Same");

    let (by_op, _) = ops::apply(&p, "add-scene", &json!({ "name": "Garden" })).unwrap();
    let (q, garden) = add_scene(&p, "Garden");
    same(&by_op, &editor_step(&p, q.clone()), "add-scene");
    let p = editor_step(&p, q);

    let (by_op, made) = ops::apply(&p, "add-actor", &json!({ "scene": "Garden", "sprite": "sp_hero", "x": 70, "y": 84, "speech": "Hello." })).unwrap();
    let (q, npc) = add_actor(&p, &garden, "sp_hero", 70, 84);
    assert_eq!(made["actor"], npc.as_str());
    same(&by_op, &editor_step(&p, set_speech(&q, &garden, &npc, "Hello.")), "add-actor");

    let (by_op, _) = ops::apply(&p, "add-trigger", &json!({ "scene": "Garden", "x": 40, "y": 40, "w": 24, "h": 8 })).unwrap();
    same(&by_op, &editor_step(&p, add_trigger(&p, &garden, 40, 40, 24, 8).0), "add-trigger");

    // A door both ways, as the editor's doorway steps make it (tests/two_rooms.rs): a
    // trigger over each doorway reaching a cell in, each arrival beside the other door.
    let (by_op, made) = ops::apply(&p, "add-door", &json!({ "scene": "Start", "to": "Garden" })).unwrap();
    let r = gc_editor::scene::reach_in((193, 73, 7, 15));
    let (q, door) = add_trigger(&p, "sc_start", r.0, r.1, r.2, r.3);
    let r = gc_editor::scene::reach_in((0, 73, 7, 15));
    let (q, back) = add_trigger(&q, &garden, r.0, r.1, r.2, r.3);
    let q = set_door(&q, &garden, &back, Some(("sc_start", 0, 0)));
    let (x, y) = default_arrival(&q, "sc_start", &door, &garden);
    let q = set_door(&q, "sc_start", &door, Some((&garden, x, y)));
    let (bx, by) = default_arrival(&q, &garden, &back, "sc_start");
    let by_editor = editor_step(&p, set_door(&q, &garden, &back, Some(("sc_start", bx, by))));
    // The ids are made in another order; the doors are the same.
    let doors = |p: &gc_project::project::Project| -> Vec<serde_json::Value> {
        let mut v: Vec<serde_json::Value> = model::scenes(p).iter().flat_map(|s| s.scene["triggers"].as_object().cloned().unwrap_or_default().into_values().map(|t| json!([s.id(), t["x"], t["y"], t["w"], t["h"], t["scripts"]["enter"][0]["scene"], t["scripts"]["enter"][0]["x"], t["scripts"]["enter"][0]["y"]]))).collect();
        v.sort_by_key(|x| x.to_string());
        v
    };
    assert!(made["back"].is_string());
    assert_eq!(doors(&by_op), doors(&by_editor), "add-door");

    for kit in ["Lives", "Coin", "Character"] {
        let (by_op, _) = ops::apply(&p, "add-kit", &json!({ "scene": "Start", "kit": kit })).unwrap();
        same(&by_op, &editor_step(&p, gc_editor::scene::apply_kit(&p, "sc_start", kit)), kit);
    }

    let (by_op, _) = ops::apply(&p, "add-variable", &json!({ "name": "gems", "kind": "flag", "initial": 1 })).unwrap();
    let (q, id) = add_global(&p, true);
    let q = update_var(&q, &id, |v| {
        v["name"] = "gems".into();
        v["initial"] = 1.into();
    });
    same(&by_op, &editor_step(&p, q), "add-variable");

    let (by_op, _) = ops::apply(&p, "add-from-library", &json!({ "key": "sprites/characters/old_man" })).unwrap();
    same(&by_op, &editor_step(&p, gc_editor::library::add(&p, "sprites/characters/old_man").unwrap().0), "add-from-library");

    let (by_op, _) = ops::apply(&p, "add-prop", &json!({ "scene": "Start", "sprite": "sp_hero", "x": 24, "y": 32 })).unwrap();
    same(&by_op, &editor_step(&p, gc_editor::props::add(&p, "sc_start", "sp_hero", (24, 32)).0), "add-prop");

    let (by_op, _) = ops::apply(&p, "set-start", &json!({ "scene": "Garden", "x": 50, "y": 84 })).unwrap();
    let q = update_project_json(&p, |j| {
        j["start"]["scene"] = garden.clone().into();
        j["start"]["x"] = 50.into();
        j["start"]["y"] = 84.into();
    });
    same(&by_op, &editor_step(&p, q), "set-start");
}

/// A tool's JSON answer, through the MCP server in process (the same server `gcs mcp` runs).
fn tool(s: &mut gcs::mcp::Server, name: &str, args: serde_json::Value) -> serde_json::Value {
    let r = s.call(name, &args);
    let v: serde_json::Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert!(r["isError"] != true, "{name}: {v}");
    v
}

/// The phase's done-when: an agent with only the headless mode (the MCP server's tools, no
/// window, no hand-written files) makes the two-room game with a character who talks, plays
/// it headless to check the door and the talk under the open BIOS and the console's (when its
/// dumps are found), and a person opens it in the editor, where it builds and plays.
#[test]
fn an_agent_makes_a_game_plays_it_and_the_editor_opens_it() {
    let _render = crate::RENDER.lock();
    let root = folder("agent");
    let dir = root.join("quest");
    let d = dir.to_str().unwrap();
    let mut s = gcs::mcp::Server::default();
    assert!(tool(&mut s, "guide", json!({ "part": "start" }))["guide"].as_str().unwrap().contains("against it"));
    tool(&mut s, "project_new", json!({ "dir": d, "name": "Quest" }));
    tool(&mut s, "add_scene", json!({ "dir": d, "name": "Garden" }));
    let door = tool(&mut s, "add_door", json!({ "dir": d, "scene": "Start", "to": "Garden" }));
    assert_eq!(door["builds"], true, "{door}");
    tool(&mut s, "add_variable", json!({ "dir": d, "name": "talks" }));

    // Where does the door bring the player? Play there and look.
    let through = [json!({ "hold": ["right"], "until": "engine.scene == garden", "within": 400 }), json!({ "wait": 10 }), json!({ "actors": true })];
    let r = tool(&mut s, "play", json!({ "dir": d, "bios": "open", "steps": through }));
    let me = &r["places"][0]["actors"][0];
    let (px, py) = (me["x"].as_i64().unwrap(), me["y"].as_i64().unwrap());
    // The gardener a little way into the room from there, facing the player.
    let (gx, way, face) = if px > 100 { (px - 30, "left", "right") } else { (px + 30, "right", "left") };
    let g = tool(&mut s, "add_actor", json!({ "dir": d, "scene": "Garden", "sprite": "Old man", "name": "Gardener", "x": gx, "y": py, "direction": face }));
    let gid = g["made"]["actor"].as_str().unwrap().to_owned();
    let v = tool(&mut s, "set_script", json!({ "dir": d, "scene": "Garden", "actor": gid, "slot": "interact", "events": [
        { "type": "var.add", "var": "talks", "value": 1 },
        { "type": "text.show", "pages": ["Lovely day."] }
    ]}));
    assert_eq!(v["builds"], true, "{v}");
    assert_eq!(tool(&mut s, "check", json!({ "dir": d }))["ok"], true);

    let mut talk: Vec<serde_json::Value> = through[..1].to_vec();
    talk.extend([json!({ "hold": [way], "frames": 40 }), json!({ "press": "a" }), json!({ "until": "talks >= 1", "within": 60 }), json!({ "shot": "agent-talk.png" })]);
    let open = tool(&mut s, "play", json!({ "dir": d, "bios": "open", "steps": talk }));
    assert_eq!(open["ok"], true, "{open}");
    if let gc_editor::play::BiosChoice::Dumps(_) = gc_editor::play::BiosChoice::dumps_if_found() {
        let dumps = tool(&mut s, "play", json!({ "dir": d, "bios": "dumps", "steps": talk }));
        assert_eq!(dumps["ok"], true, "under the console's BIOS: {dumps}");
    } else {
        eprintln!("note: no BIOS dumps found (GC_ROM_DIR); played under the open BIOS only");
    }

    // A person opens it: the agent's game, as the window reads it, builds and plays.
    let d2 = dir.clone();
    let mut h = Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(move |_| App::new(Some(d2)));
    h.run();
    assert_eq!(scene_names(h.state()).len(), 2);
    assert!(!h.state().unsaved_work());
    shot(&mut h, "agent-world");
    h.get_by_label("Play").click(); // the console repaints every frame: step, don't run
    for _ in 0..30 {
        h.step();
    }
    assert!(h.state().console().is_some(), "playing: {}", h.state().note());
    shot(&mut h, "agent-play");
    drop(h);
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_file(std::env::temp_dir().join("gcs-play").join("agent-talk.png"));
}
