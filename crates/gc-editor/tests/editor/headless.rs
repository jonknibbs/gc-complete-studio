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
