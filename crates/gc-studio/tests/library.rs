//! The studio's library (library/, phase 23): its scene templates build into games with its
//! sprites, and their walls stop the player where the pictures show walls; the dungeon's rooms
//! join up, door to door. Runs under the console's BIOS when its dumps are found, otherwise
//! the open BIOS (common::launch).

mod common;

use std::path::{Path, PathBuf};

use gc_core::button;
use gc_studio::{Build, MemFiles, build};

const PLAYER: u16 = 0xE100;
const X: u16 = PLAYER + 2;
const Y: u16 = PLAYER + 4;

fn library() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library")
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The scene templates' names (their folders under library/scenes).
fn templates() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(library().join("scenes"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Copy a library asset's files into `f` where its asset.json puts them.
fn add(f: &mut MemFiles, asset: &str) {
    let dir = library().join(asset);
    let a: serde_json::Value = serde_json::from_slice(&read(&dir.join("asset.json"))).unwrap();
    for (file, to) in a["files"].as_object().unwrap() {
        f.0.insert(to.as_str().unwrap().to_owned(), read(&dir.join(file)));
    }
    for need in a["needs"].as_array().into_iter().flatten() {
        add(f, need.as_str().unwrap());
    }
}

fn template(name: &str) -> serde_json::Value {
    serde_json::from_slice(&read(&library().join(format!("scenes/{name}/{name}.json")))).unwrap()
}

/// The scene changes in a scene's triggers: (trigger id, its rectangle, the scene, x, y).
fn doors(scene: &serde_json::Value) -> Vec<(String, [i64; 4], String, i64, i64)> {
    let mut out = vec![];
    for (id, t) in scene["triggers"].as_object().into_iter().flatten() {
        let r = &t["rect"];
        let rect = ["x", "y", "w", "h"].map(|k| r[k].as_i64().unwrap());
        for e in t["scripts"]["enter"].as_array().into_iter().flatten() {
            if e["type"] == "scene.change" {
                let to = e["scene"].as_str().unwrap().to_owned();
                out.push((id.clone(), rect, to, e["x"].as_i64().unwrap(), e["y"].as_i64().unwrap()));
            }
        }
    }
    out
}

/// A game of one library scene template and the templates its doors go to, its player the
/// library's hero (the platformer's in a platformer), arriving at x, y.
fn game(name: &str, x: i32, y: i32) -> MemFiles {
    let mut f = MemFiles::default();
    let mut todo = vec![name.to_owned()];
    let mut seen = vec![];
    while let Some(n) = todo.pop() {
        if seen.contains(&n) {
            continue;
        }
        add(&mut f, &format!("scenes/{n}"));
        todo.extend(doors(&template(&n)).into_iter().map(|d| d.2.trim_start_matches("sc_").to_owned()));
        seen.push(n);
    }
    let scene: serde_json::Value = serde_json::from_slice(&f.0[&format!("scenes/{name}.json")]).unwrap();
    let hero = match scene["type"].as_str().unwrap() {
        "platformer" => "hero__platformer",
        "shmup" => "raider",
        _ => "hero",
    };
    let category = if hero == "raider" { "enemies" } else { "characters" };
    add(&mut f, &format!("sprites/{category}/{hero}"));
    let project = format!(
        r#"{{ "format": "gcs-project", "version": 1,
  "cart": {{ "name": "LIBRARY", "programId": "0000" }},
  "start": {{ "scene": "sc_{name}", "x": {x}, "y": {y} }},
  "player": {{ "sprite": "sp_{hero}", "speed": 1 }} }}"#
    );
    f.0.insert("project.json".into(), project.into_bytes());
    f
}

fn compiled(f: &MemFiles) -> Build {
    build(f).unwrap_or_else(|e| panic!("{}", e.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

/// An open cell's middle, for a start the walls don't hold.
fn open_spot(name: &str) -> (i32, i32) {
    let path = library().join(format!("scenes/{name}/{name}.json"));
    let s: serde_json::Value = serde_json::from_slice(&read(&path)).unwrap();
    let rows: Vec<&str> = s["collision"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
    for (y, row) in rows.iter().enumerate().skip(1) {
        for (x, c) in row.bytes().enumerate().skip(1) {
            let open = |dx: usize, dy: usize| rows.get(y - dy).and_then(|r| r.as_bytes().get(x - dx)).is_some_and(|c| *c == b'.');
            if c == b'.' && open(1, 0) && open(0, 1) && open(1, 1) {
                return (x as i32 * 8, y as i32 * 8 + 7);
            }
        }
    }
    panic!("{name} has no open spot");
}

#[test]
fn every_scene_template_builds_with_the_library_hero() {
    let names = templates();
    assert!(names.len() >= 8, "found only {} scene templates", names.len());
    for name in &names {
        let (x, y) = open_spot(name);
        compiled(&game(name, x, y));
    }
}

#[test]
fn the_house_walls_stop_the_hero() {
    // From the floor left of the table, up: the wall's bottom is y 40 (row 5 is the first
    // open row), and the hero's hitbox (6 pixels tall, its top 6 above the feet) stops there.
    let b = compiled(&game("house_inside", 60, 120));
    let mut sys = common::launch(&b.rom, |_| {});
    for _ in 0..30 {
        sys.run_frame();
    }
    let start = sys.peek(Y);
    sys.input_mut().buttons = button::UP;
    for _ in 0..200 {
        sys.run_frame();
    }
    sys.input_mut().buttons = 0;
    assert!(start > 100, "the hero starts low in the room (hitbox top {start})");
    assert_eq!(sys.peek(Y), 40, "the hero walks up to the wall and stops");
    // And left, along the floor, to the left wall (column 0 is wall, so x 8).
    sys.input_mut().buttons = button::LEFT;
    for _ in 0..200 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(X), 8, "the hero walks left to the wall and stops");
}

#[test]
fn the_table_in_the_house_is_a_wall() {
    // Under the table (columns 10-14, rows 9-10), up: it stops at the table's front, y 88.
    let b = compiled(&game("house_inside", 100, 120));
    let mut sys = common::launch(&b.rom, |_| {});
    sys.input_mut().buttons = button::UP;
    for _ in 0..200 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(Y), 88, "the hero stops at the table");
}

#[test]
fn the_cave_hero_lands_on_the_rock() {
    // Dropped above columns 2-3, clear of the plank at row 7: the rock under it is row 11
    // (y 88), so its hitbox (6 tall) comes to rest with its top at y 82, and stays.
    let b = compiled(&game("cave", 24, 40));
    let mut sys = common::launch(&b.rom, |_| {});
    for _ in 0..150 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(Y), 82, "the hero stands on the rock");
    for _ in 0..30 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(Y), 82, "and stays there");
}

/// The hero's hitbox (10 wide, 6 tall, its feet at y) at x, y: on open cells of `scene`?
fn stands_clear(scene: &serde_json::Value, x: i64, y: i64) -> bool {
    let rows: Vec<&str> = scene["collision"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
    [(x - 5, y - 6), (x + 4, y - 6), (x - 5, y - 1), (x + 4, y - 1)]
        .iter()
        .all(|&(px, py)| rows.get((py / 8) as usize).and_then(|r| r.as_bytes().get((px / 8) as usize)) == Some(&b'.'))
}

fn inside(r: [i64; 4], x: i64, y: i64) -> bool {
    // The hitbox overlapping the rectangle.
    x + 5 > r[0] && x - 5 < r[0] + r[2] && y > r[1] && y - 6 < r[1] + r[3]
}

#[test]
fn the_dungeon_doors_meet() {
    // Every door of every template goes to a library template, lands the hero on open floor
    // clear of that room's doors, and that room has a door back, landing just inside the one gone through.
    let mut rooms = 0;
    for name in templates() {
        let scene = template(&name);
        for (id, rect, to, x, y) in doors(&scene) {
            let there = template(to.trim_start_matches("sc_"));
            assert!(stands_clear(&there, x, y), "{name} {id}: lands on a wall in {to} at {x}, {y}");
            for (back, r, ..) in doors(&there) {
                assert!(!inside(r, x, y), "{name} {id}: lands in {to}'s door {back}");
            }
            let returns: Vec<_> = doors(&there).into_iter().filter(|d| d.2 == scene["id"]).collect();
            assert_eq!(returns.len(), 1, "{name} {id}: {to} has one door back");
            let (_, _, _, bx, by) = &returns[0];
            let (cx, cy) = (rect[0] + rect[2] / 2, rect[1] + rect[3] / 2);
            assert!((bx - cx).abs() <= 40 && (by - cy).abs() <= 40, "{name} {id}: coming back lands at {bx}, {by}, not by the door at {cx}, {cy}");
            assert!(stands_clear(&scene, *bx, *by), "{name} {id}: coming back lands on a wall");
            rooms += 1;
        }
    }
    assert!(rooms >= 10, "found only {rooms} doors");
}

#[test]
fn the_hero_walks_through_the_dungeon() {
    // From the entrance north into the hall, west into the cells, and back east to the hall.
    let b = compiled(&game("dungeon_entrance", 100, 100));
    let mut sys = common::launch(&b.rom, |_| {});
    let cur = b.label("cur_scene").unwrap();
    let scene = |sys: &gc_core::System| u16::from_be_bytes([sys.peek(cur), sys.peek(cur + 1)]);
    let id = |name: &str| b.label(&format!("g_sc_sc_{name}")).unwrap();
    // Hold `buttons` for up to `frames`, letting go as the scene changes; then settle.
    let walk = |sys: &mut gc_core::System, buttons: u16, frames: u32| {
        let was = scene(sys);
        sys.input_mut().buttons = buttons;
        for _ in 0..frames {
            sys.run_frame();
            if scene(sys) != was {
                break;
            }
        }
        sys.input_mut().buttons = 0;
        for _ in 0..40 {
            sys.run_frame();
        }
    };
    for _ in 0..30 {
        sys.run_frame();
    }
    assert_eq!(scene(&sys), id("dungeon_entrance"));
    walk(&mut sys, button::UP, 150);
    assert_eq!(scene(&sys), id("dungeon_hall"), "up through the entrance's north door to the hall");
    // Into the hall at its south door; up to the west door's row, then west.
    let feet = sys.peek(Y) as i32 + 6;
    assert!((140..=150).contains(&feet), "the hero arrives at the hall's south door (feet at {feet})");
    walk(&mut sys, button::UP, (feet - 84) as u32);
    walk(&mut sys, button::LEFT, 150);
    assert_eq!(scene(&sys), id("dungeon_cells"), "west through the hall's door to the cells");
    assert!(sys.peek(X) > 170, "arriving at the cells' east door");
    walk(&mut sys, button::RIGHT, 60);
    assert_eq!(scene(&sys), id("dungeon_hall"), "and back east to the hall");
    assert!(sys.peek(X) < 20, "arriving at the hall's west door");
}
