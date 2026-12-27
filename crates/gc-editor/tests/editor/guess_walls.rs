//! Guessing the walls (phase 31, `docs/editor.md`): the yardstick, the guess scored against
//! the walls painted by hand for every library scene template and example scene, which fails
//! if a change makes it worse; and the guess in the window, shown over the scene, changed,
//! applied and undone.

use std::collections::HashSet;
use std::path::Path;

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::guess::{self, Clues, Score};
use gc_editor::model::{self, OPEN, WALL};
use gc_editor::project::{self, Project};
use gc_editor::template::blank_project;
use gc_editor::walls::{self, Cells};

/// Every picture with walls painted by hand, once each: name, game and scene id.
fn yardstick() -> Vec<(String, Project, String)> {
    let mut out = vec![];
    let mut seen = HashSet::new();
    let mut take = |name: String, p: &Project, id: &str, seen: &mut HashSet<Vec<u8>>| {
        let s = model::scene_by_id(p, id).unwrap();
        if !matches!(s.scene["type"].as_str(), Some("topdown" | "platformer")) || !s.scene["collision"].is_array() {
            return;
        }
        let bg = model::backgrounds(p).into_iter().find(|b| b["id"] == s.scene["background"]).unwrap();
        if seen.insert(p.files[bg["source"].as_str().unwrap()].to_vec()) {
            out.push((name, p.clone(), id.to_owned()));
        }
    };
    for a in gc_editor::library::assets().iter().filter(|a| a.id.starts_with("scenes/")) {
        let (p, id) = gc_editor::library::add(&blank_project("T"), &a.id).unwrap();
        take(a.id.clone(), &p, &id, &mut seen);
    }
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut dirs: Vec<_> = std::fs::read_dir(examples).unwrap().map(|e| e.unwrap().path()).filter(|d| d.join("project.json").is_file()).collect();
    dirs.sort();
    for d in dirs {
        let p = project::read_folder(&d).unwrap();
        for s in model::scenes(&p) {
            take(format!("{}: {}", d.file_name().unwrap().to_string_lossy(), s.name()), &p, s.id(), &mut seen);
        }
    }
    out
}

fn score(set: &[(String, Project, String)], clues: &Clues, show: bool) -> (Score, usize) {
    let (mut all, mut worst) = (Score::default(), 1000);
    for (name, p, id) in set {
        let s = model::scene_by_id(p, id).unwrap();
        let g = guess::guess(p, &s.scene, clues).unwrap();
        let hand = Cells::of_scene(&s.scene, g.w, g.h);
        let one = Score::of(&g, &hand);
        if show {
            println!("{name:<36} {:>5.1}%  missed {:>3}  added {:>3}", one.permille() as f32 / 10.0, one.missed, one.added);
        }
        if show && std::env::var("GUESS_SHOW").is_ok_and(|n| name.contains(&n)) {
            for (a, b) in hand.rows().iter().zip(g.rows()) {
                println!("{a}   {b}");
            }
        }
        worst = worst.min(one.permille());
        all = all.plus(one);
    }
    (all, worst)
}

/// The least the default guess may score: cells right over every picture, and in the worst
/// one, in tenths of a percent. Raise them when the guess gets better.
const LEAST: (usize, usize) = (960, 815);

#[test]
fn the_guess_scores_as_well_as_it_did() {
    let set = yardstick();
    assert!(set.len() >= 26, "{} pictures", set.len());
    let (all, worst) = score(&set, &Clues::default(), true);
    let line = |what: &str, (s, w): (Score, usize)| println!("{what:<36} {:>5.1}%  worst {:.1}%  missed {}  added {}", s.permille() as f32 / 10.0, w as f32 / 10.0, s.missed, s.added);
    line("all", (all, worst));
    // What each clue is worth, for docs/editor.md (`--no-capture` shows them).
    let bare = Clues { marks: false, outlines: false, tops: false, ..Clues::default() };
    let plain = score(&set, &bare, false);
    line("dark cells alone", plain);
    line("with outlines", score(&set, &Clues { outlines: true, ..bare.clone() }, false));
    line("with rugs and tops", score(&set, &Clues { tops: true, ..bare }, false));
    line("with both", score(&set, &Clues { marks: false, ..Clues::default() }, false));
    for eager in [30, 40, 60, 70] {
        line(&format!("eagerness {eager}"), score(&set, &Clues { eager, ..Clues::default() }, false));
    }
    assert!((all.permille(), worst) >= LEAST && worst >= LEAST.1, "{} and {worst}, not {LEAST:?} or better", all.permille());
    assert!(all.right > plain.0.right, "the clues earn their place");
}

/// A game's folder, taken away with the test.
struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn harness(p: Project) -> (Harness<'static, App>, Folder) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("gcstudio-guess-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    project::save_to_folder(&dir, &p, None).unwrap();
    let folder = Folder(dir.clone());
    let mut h = Harness::builder().with_size((1400.0, 900.0)).with_max_steps(16).wgpu().build_eframe(move |_| App::new(Some(dir)));
    h.run();
    (h, folder)
}

/// A game with the library's house in it, its walls rubbed out, and the scene's id; and the
/// walls painted by hand.
fn bare_house() -> (Project, String, Cells) {
    let (p, id) = gc_editor::library::add(&blank_project("T"), "scenes/house_inside").unwrap();
    let hand = Cells::of_scene(&model::scene_by_id(&p, &id).unwrap().scene, 25, 20);
    let p = walls::update(&p, &id, 25, 20, |c| *c = Cells::new(25, 20));
    (p, id, hand)
}

fn grid(h: &Harness<App>, id: &str) -> Cells {
    Cells::of_scene(&model::scene_by_id(h.state().project(), id).unwrap().scene, 25, 20)
}

fn click(h: &mut Harness<App>, label: &str) {
    h.get_all_by_label(label).last().unwrap().click();
    h.run();
}

fn cell(h: &Harness<App>, x: i64, y: i64) -> Pos2 {
    let (r, z) = h.state().scene_ui().and_then(|s| s.canvas).expect("the canvas is showing");
    r.min + egui::vec2((x as f32 * 8.0 + 4.0) * z, (y as f32 * 8.0 + 4.0) * z)
}

fn press(h: &mut Harness<App>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.run();
}

fn drag(h: &mut Harness<App>, a: (i64, i64), b: (i64, i64)) {
    let (pa, pb) = (cell(h, a.0, a.1), cell(h, b.0, b.1));
    press(h, pa, true);
    for i in 1..=8 {
        h.event(Event::PointerMoved(pa.lerp(pb, i as f32 / 8.0)));
        h.run();
    }
    press(h, pb, false);
}

fn key(h: &mut Harness<App>, k: Key) {
    h.key_press(k);
    h.run();
}

fn shot(h: &mut Harness<App>, name: &str) {
    let _one = crate::RENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-guess-{name}.png")));
    }
}

/// The book's picture `name` (`site/src/guide/scenes.md`): written to site/src/images with
/// `GCS_SITE_SHOTS=1`, else to the temp folder. The window's title has the game's folder in
/// it, so the picture is the view alone.
fn book_shot(h: &mut Harness<App>, name: &str) {
    let path = if std::env::var_os("GCS_SITE_SHOTS").is_some() {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../site/src/images/{name}.png"))
    } else {
        std::env::temp_dir().join(format!("gcstudio-{name}.png"))
    };
    let _one = crate::RENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(img) = h.render() {
        let (x, y, w, h) = (210, 26, 760, 664);
        let px = (y..y + h).flat_map(|y| (x..x + w).map(move |x| (x, y))).map(|(x, y)| img.get_pixel(x, y).0).collect();
        std::fs::write(path, gc_studio::image::encode_rgba(&gc_studio::image::Rgba { w: w as usize, h: h as usize, px })).unwrap();
    }
}

fn open_walls(h: &mut Harness<App>, scene: &str) {
    h.get_all_by_label(scene).next().unwrap().click();
    h.run();
    click(h, "Walls");
}

#[test]
fn a_guess_is_looked_at_fixed_and_applied_in_one_step() {
    let (p, id, hand) = bare_house();
    let (mut h, _folder) = harness(p);
    open_walls(&mut h, "House inside");
    let bare = grid(&h, &id);

    click(&mut h, "Guess the walls");
    book_shot(&mut h, "guess-01-house");
    assert_eq!(grid(&h, &id), bare, "only shown so far");
    // Esc drops it.
    key(&mut h, Key::Escape);
    assert!(h.query_by_label("Apply").is_none());
    assert_eq!(grid(&h, &id), bare);

    // A floor cell made a wall with a click, and a wall opened by a drag.
    click(&mut h, "Guess the walls");
    let at = cell(&h, 6, 12);
    h.event(Event::PointerMoved(at));
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    }
    h.run();
    drag(&mut h, (3, 0), (6, 0));
    assert_eq!(grid(&h, &id), bare, "still only shown");
    click(&mut h, "Apply");
    let g = grid(&h, &id);
    assert_eq!(g.at(6, 12), WALL);
    assert!((3..=6).all(|x| g.at(x, 0) == OPEN) && g.at(2, 0) == WALL && g.at(7, 0) == WALL, "{:?}", g.rows());
    assert!(Score::of(&g, &hand).permille() >= 930, "{:?}", Score::of(&g, &hand));
    assert!(h.query_by_label("Apply").is_none(), "back to the Walls tool");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(grid(&h, &id), bare, "one undo step");
}

#[test]
fn a_guess_goes_round_painted_walls_or_replaces_them_and_keeps_to_a_selection() {
    let (p, id, _) = bare_house();
    let p = walls::update(&p, &id, 25, 20, |c| c.clear((11, 15, 3, 1), WALL));
    let (mut h, _folder) = harness(p);
    open_walls(&mut h, "House inside");
    let before = grid(&h, &id);

    click(&mut h, "Guess the walls");
    key(&mut h, Key::Enter);
    assert_eq!(grid(&h, &id).crop((11, 15, 3, 1)).rows(), ["###"], "kept");
    assert_eq!(grid(&h, &id).at(0, 0), WALL);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();

    click(&mut h, "Guess the walls");
    click(&mut h, "Replace");
    click(&mut h, "Apply");
    assert_eq!(grid(&h, &id).crop((11, 15, 3, 1)).rows(), ["..."], "replaced: the rug is open");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(grid(&h, &id), before);

    // Only the cells selected.
    key(&mut h, Key::M);
    drag(&mut h, (0, 0), (9, 2));
    click(&mut h, "Guess the walls");
    shot(&mut h, "selection");
    click(&mut h, "Apply");
    let g = grid(&h, &id);
    assert!((0..=9).all(|x| g.at(x, 0) == WALL) && g.at(10, 0) == OPEN && g.at(0, 3) == OPEN, "{:?}", g.rows());
}

#[test]
fn walls_kept_with_a_picture_start_the_next_scene_on_it() {
    let (p, id, _) = bare_house();
    let bg = model::scene_by_id(&p, &id).unwrap().scene["background"].as_str().unwrap().to_owned();
    let (p, other) = model::add_scene_on(&p, "Upstairs", Some(&bg));
    let (mut h, _folder) = harness(p);
    open_walls(&mut h, "House inside");
    click(&mut h, "Guess the walls");
    click(&mut h, "Keep with the picture");
    click(&mut h, "Apply");
    let g = grid(&h, &id);
    assert_eq!(guess::kept(h.state().project(), &bg), Some(g.clone()));
    // One step: undone, neither is there.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(guess::kept(h.state().project(), &bg), None);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    h.run();
    assert_eq!(guess::kept(h.state().project(), &bg), Some(g.clone()));

    // A scene already on the picture: its guess begins with those kept.
    open_walls(&mut h, "Upstairs");
    click(&mut h, "Guess the walls");
    assert!(h.query_by_label("Use the picture's kept walls").is_some());
    click(&mut h, "Apply");
    assert_eq!(grid(&h, &other), g);
    // The game still builds, and the schemas allow what was kept.
    let p = h.state().project().clone();
    let v = model::backgrounds(&p).into_iter().find(|b| b["id"] == bg.as_str()).unwrap();
    assert_eq!(v["walls"].as_array().unwrap().len(), 20);
    assert!(gc_studio::build(&p).is_ok());
}

#[test]
fn the_background_view_guesses_and_marks_its_layers() {
    let (p, id, _) = bare_house();
    let bg = model::scene_by_id(&p, &id).unwrap().scene["background"].as_str().unwrap().to_owned();
    let (mut h, _folder) = harness(p);
    h.get_all_by_label("House inside").last().unwrap().click();
    h.run();
    // The chosen layer (the top one, Furniture) marked.
    h.get_by_label("Guessing walls").scroll_to_me();
    h.run();
    click(&mut h, "Guessing walls");
    click(&mut h, "Not walls");
    let mark = |h: &Harness<App>| {
        let v = model::backgrounds(h.state().project()).into_iter().find(|b| b["id"] == bg.as_str()).unwrap();
        gc_editor::layers::list(&v).last().unwrap().walls
    };
    assert_eq!(mark(&h), gc_editor::layers::Walls::Open);

    h.get_by_label("Show the walls of").scroll_to_me();
    h.run();
    click(&mut h, "Show the walls of");
    click(&mut h, "House inside");
    h.get_by_label("Guess the walls").scroll_to_me();
    h.run();
    click(&mut h, "Guess the walls");
    shot(&mut h, "background");
    click(&mut h, "Apply");
    let g = grid(&h, &id);
    assert_eq!(g.at(0, 0), WALL);
    assert_eq!(g.at(12, 9), OPEN, "the table is on the layer that isn't walls: {:?}", g.rows());
    h.get_by_label("Keep these walls with the picture").scroll_to_me();
    h.run();
    click(&mut h, "Keep these walls with the picture");
    assert_eq!(guess::kept(h.state().project(), &bg), Some(g));
    click(&mut h, "Forget them");
    assert_eq!(guess::kept(h.state().project(), &bg), None);
}
