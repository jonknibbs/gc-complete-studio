//! The headless mode's commands (phase 32, milestone 2): `gcs project`, `gcs library` and
//! `gcs check` run as a program, as an agent runs them, their JSON read back.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn gcs(args: &[&str]) -> (bool, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_gcs")).args(args).arg("--json").output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let v: Value = serde_json::from_str(text.trim()).unwrap_or_else(|e| panic!("{args:?}: not JSON ({e}): {text}"));
    assert_eq!(out.status.success(), v["ok"] == true, "{args:?}: the exit code says what ok does: {v}");
    (out.status.success(), v)
}

fn ok(args: &[&str]) -> Value {
    let (good, v) = gcs(args);
    assert!(good, "{args:?}: {v}");
    v
}

/// A fresh folder of its own for a test.
fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gcs-headless-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// The phase's done-when, without the emulator yet: a two-room game from commands alone,
/// which builds, with doors both ways and a character who talks, in files the editor reads.
#[test]
fn a_two_room_game_from_the_command_line() {
    let root = folder("two-rooms");
    let dir = root.join("quest");
    let d = s(&dir);
    let made = ok(&["project", "new", d, "--name", "Quest"]);
    assert_eq!(made["builds"], true);
    assert!(made["files"].as_array().unwrap().iter().any(|f| f == "project.json"));
    let v = ok(&["project", "do", d, "add-scene", "name=Garden"]);
    let garden = v["made"]["scene"].as_str().unwrap().to_owned();
    assert!(v["changed"].as_array().unwrap().iter().any(|f| f.as_str().unwrap().starts_with("scenes/")));
    let v = ok(&["project", "do", d, "add-door", "scene=Start", "to=Garden"]);
    assert!(v["made"]["back"].is_string());
    let v = ok(&["project", "do", d, "add-actor", "scene=Garden", "sprite=Old man", "name=Gardener", "speech=Lovely day."]);
    assert_eq!(v["builds"], true, "{v}");
    let shown = ok(&["project", "show", d]);
    let g = shown["scenes"].as_array().unwrap().iter().find(|x| x["id"] == garden.as_str()).unwrap();
    assert_eq!(g["actors"][0]["name"], "Gardener");
    assert_eq!(g["triggers"][0]["door"]["to"], "sc_start");
    let c = ok(&["check", d]);
    assert_eq!(c["ok"], true);
    assert!(c["budget"]["code"]["used"].as_u64().unwrap() < c["budget"]["code"]["limit"].as_u64().unwrap());
    // What the editor opens: the files on disk, as `gcs studio build` reads them.
    let out = Command::new(env!("CARGO_BIN_EXE_gcs")).args(["studio", "build", d, "-o", s(&root.join("quest.tgc"))]).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_list_of_operations_is_one_step() {
    let root = folder("ops-list");
    let dir = root.join("game");
    ok(&["project", "new", s(&dir), "--starter", "platformer"]);
    let list = root.join("ops.json");
    std::fs::write(
        &list,
        r#"[{"op": "add-variable", "name": "gems", "initial": 0},
            {"op": "add-hud-element", "kind": "number", "var": "gems"},
            {"op": "add-kit", "scene": "Cave", "kit": "Checkpoint"}]"#,
    )
    .unwrap();
    let v = ok(&["project", "do", s(&dir), "--ops", s(&list)]);
    assert_eq!(v["made"].as_array().unwrap().len(), 3);
    assert_eq!(v["builds"], true, "{v}");
    // A failing list writes nothing.
    let before = std::fs::read(dir.join("project.json")).unwrap();
    std::fs::write(&list, r#"[{"op": "add-variable", "name": "keys"}, {"op": "add-actor", "scene": "Nowhere", "sprite": "x"}]"#).unwrap();
    let (good, v) = gcs(&["project", "do", s(&dir), "--ops", s(&list)]);
    assert!(!good);
    assert!(v["error"].as_str().unwrap().starts_with("operation 2"), "{v}");
    assert_eq!(std::fs::read(dir.join("project.json")).unwrap(), before, "nothing written");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn mistakes_come_back_as_json_with_what_to_do() {
    let root = folder("mistakes");
    let dir = root.join("game");
    let (good, v) = gcs(&["project", "show", s(&dir)]);
    assert!(!good && v["error"].as_str().unwrap().contains("gcs project new"), "{v}");
    ok(&["project", "new", s(&dir)]);
    let (good, v) = gcs(&["project", "new", s(&dir)]);
    assert!(!good && v["error"].as_str().unwrap().contains("already holds a project"));
    let (_, v) = gcs(&["project", "do", s(&dir), "add-actor", "scene=Start"]);
    assert!(v["error"].as_str().unwrap().contains("it needs sprite"), "{v}");
    let (_, v) = gcs(&["project", "do", s(&dir), "fly"]);
    assert!(v["error"].as_str().unwrap().contains("gcs project ops"));
    // A broken hand edit: check finds it, with its place and a fix.
    let pj = dir.join("project.json");
    let text = std::fs::read_to_string(&pj).unwrap();
    let mut j: Value = serde_json::from_str(&text).unwrap();
    j["player"]["sprite"] = "sp_gone".into();
    std::fs::write(&pj, j.to_string()).unwrap();
    let (good, c) = gcs(&["check", s(&dir)]);
    assert!(!good);
    assert_eq!(c["errors"][0]["file"], "project.json");
    assert_eq!(c["errors"][0]["path"], "player");
    assert!(c["errors"][0]["fix"].is_string());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_library_and_the_operations_are_listed() {
    let v = ok(&["library", "list", "--kind", "scene"]);
    let assets = v["assets"].as_array().unwrap();
    assert!(!assets.is_empty() && assets.iter().all(|a| a["kind"] == "scene"));
    let key = assets[0]["key"].as_str().unwrap();
    let png = folder("library").join("scene.png");
    let one = ok(&["library", "show", key, "--png", s(&png)]);
    assert_eq!(one["key"], key);
    assert!(std::fs::read(&png).unwrap().starts_with(b"\x89PNG"));
    let _ = std::fs::remove_dir_all(png.parent().unwrap());
    let ops = ok(&["project", "ops"]);
    let names: Vec<&str> = ops["ops"].as_array().unwrap().iter().map(|o| o["name"].as_str().unwrap()).collect();
    for n in ["add-scene", "add-actor", "add-door", "set-script", "add-from-library", "add-hud-element", "paint-walls", "import-sprite"] {
        assert!(names.contains(&n), "{n}");
    }
    assert_eq!(ops["ops"][0]["args"]["type"], "object", "each with its arguments' schema");
}

#[test]
fn arguments_read_as_json_or_text() {
    let v = gcs::headless::parse_args(&["x=12", "name=Old man", "back=false", "from=[1,2]", "text=\"5\""]).unwrap();
    assert_eq!(v["x"], 12);
    assert_eq!(v["name"], "Old man");
    assert_eq!(v["back"], false);
    assert_eq!(v["from"], serde_json::json!([1, 2]));
    assert_eq!(v["text"], "\"5\"", "a JSON string stays the text as typed");
    assert!(gcs::headless::parse_args(&["oops"]).is_err());
}

/// Headless play (milestone 3): through the door to the other scene, with a screenshot, and a
/// step that fails saying which. With no `--bios` it's under the open BIOS, even where dumps are
/// found (here, a folder with files of their sizes).
#[test]
fn play_walks_through_the_door() {
    let root = folder("play");
    let dir = root.join("game");
    let d = s(&dir);
    ok(&["project", "new", d]);
    ok(&["project", "do", d, "add-scene", "name=Garden"]);
    ok(&["project", "do", d, "add-door", "scene=Start", "to=Garden"]);
    let shot = root.join("garden.png");
    let dumps = root.join("dumps");
    std::fs::create_dir_all(&dumps).unwrap();
    std::fs::write(dumps.join("internal.bin"), gc_studio::bios::complete::INTERNAL).unwrap();
    std::fs::write(dumps.join("kernel.bin"), gc_studio::bios::complete::KERNEL).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_gcs")).env("GC_ROM_DIR", &dumps).args(["play", d, "--frames", "1", "--json"]).output().unwrap();
    let r: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(r["bios"], "open", "{r}");
    let r = ok(&["play", d, "--input", r#"[{"hold": ["right"], "frames": 240}]"#, "--until", "engine.scene == garden", "--shot", s(&shot)]);
    assert_eq!(r["bios"], "open");
    assert_ne!(r["scene"], "sc_start", "{r}");
    assert_eq!(r["actors"][0]["id"], "$player");
    assert!(std::fs::read(&shot).unwrap().starts_with(b"\x89PNG"));
    let (good, r) = gcs(&["play", d, "--bios", "open", "--until", "engine.scene == garden", "--within", "30"]);
    assert!(!good);
    assert_eq!(r["failed"]["step"], 1);
    let _ = std::fs::remove_dir_all(&root);
}

/// Milestone 5: each change is journalled with a snapshot, undone and restored from the
/// command line; and a project an editor window has open with unsaved work isn't written
/// without `--force`.
#[test]
fn changes_are_journalled_undone_and_kept_from_unsaved_work() {
    let root = folder("journal");
    let dir = root.join("game");
    let d = s(&dir);
    ok(&["project", "new", d]);
    let v = ok(&["project", "do", d, "add-scene", "name=Cave"]);
    assert_eq!(v["step"], 2);
    let v = ok(&["project", "do", d, "add-scene", "name=Lake"]);
    assert_eq!(v["step"], 3);
    let log = ok(&["project", "log", d]);
    let notes: Vec<&str> = log["steps"].as_array().unwrap().iter().map(|e| e["note"].as_str().unwrap()).collect();
    assert!(notes[1].starts_with("add-scene made scene"), "{notes:?}");
    assert_eq!(log["undoable"], serde_json::json!([2, 3]));
    let journal = std::fs::read_to_string(dir.join(".gcstudio/journal.jsonl")).unwrap();
    assert_eq!(journal.lines().count(), 3);

    let u = ok(&["project", "undo", d]);
    assert!(u["undone"]["note"].as_str().unwrap().contains("undid step 3"));
    let shown = ok(&["project", "show", d]);
    let names: Vec<&str> = shown["scenes"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"Cave") && !names.contains(&"Lake"), "{names:?}");
    ok(&["project", "restore", d, "2"]);
    assert_eq!(ok(&["project", "show", d])["scenes"].as_array().unwrap().len(), 1);
    let (good, v) = gcs(&["project", "restore", d, "2"]);
    assert!(!good && v["error"].as_str().unwrap().contains("no snapshots"), "{v}");

    // A window (this test, holding its lock) with the project open and unsaved work.
    let appdata = root.join("appdata");
    let inst = appdata.join("gcstudio").join("instances");
    std::fs::create_dir_all(&inst).unwrap();
    let lock = std::fs::File::create(inst.join("4242.lock")).unwrap();
    lock.lock().unwrap();
    std::fs::write(inst.join("4242.project"), std::fs::canonicalize(&dir).unwrap().to_string_lossy().as_bytes()).unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_gcs")).args(args).arg("--json").env("APPDATA", &appdata).env("XDG_CONFIG_HOME", &appdata).output().unwrap();
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    assert_eq!(run(&["project", "do", d, "add-scene", "name=Moor"])["ok"], true, "saved: it goes ahead");
    std::fs::write(inst.join("4242.unsaved"), "").unwrap();
    let v = run(&["project", "do", d, "add-scene", "name=Fen"]);
    assert_eq!(v["ok"], false);
    assert!(v["error"].as_str().unwrap().contains("unsaved changes"), "{v}");
    assert!(!ok(&["project", "show", d])["scenes"].as_array().unwrap().iter().any(|x| x["name"] == "Fen"), "nothing written");
    assert_eq!(run(&["project", "undo", d])["ok"], false);
    assert_eq!(run(&["project", "do", d, "add-scene", "name=Fen", "--force"])["ok"], true);
    drop(lock);
    let _ = std::fs::remove_dir_all(&root);
}
