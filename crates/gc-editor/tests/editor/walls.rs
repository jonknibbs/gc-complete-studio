//! Drawing walls faster (phase 28), in the window with the mouse and keys: the Walls tool's
//! shapes (a rectangle's edge, a fill of the area it encloses, a line, a brush of 2 cells,
//! rubbing out), each one undo step; cells selected, copied into another scene, flipped,
//! moved and deleted, and cut with the actor standing on them; wall stamps made, put down
//! again and again, and deleted; the background view's grids, its preview of walls from the
//! picture, and the Walls tool over the picture; and walls drawn and stamped, played in the
//! emulator, the cart built by the studio (its engine assembled by gc-asm).

use std::path::Path;

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::model::{OPEN, WALL, scene_by_id};
use gc_editor::walls::{Cells, Shape, clip_text, in_game, take};

fn harness() -> Harness<'static, App> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir)))
}

fn open(h: &mut Harness<App>, scene: &str) {
    h.get_all_by_label(scene).next().unwrap().click();
    h.run();
    h.get_by_label("Walls").click();
    h.run();
}

fn grid(h: &Harness<App>, id: &str) -> Cells {
    Cells::of_scene(&scene_by_id(h.state().project(), id).unwrap().scene, 25, 20)
}

/// The middle of cell `cx`, `cy` on the screen.
fn cell(h: &Harness<App>, cx: i64, cy: i64) -> Pos2 {
    let (r, z) = h.state().scene_ui().and_then(|s| s.canvas).expect("the canvas is showing");
    r.min + egui::vec2((cx as f32 * 8.0 + 4.0) * z, (cy as f32 * 8.0 + 4.0) * z)
}

fn button(h: &mut Harness<App>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.run();
}

fn click(h: &mut Harness<App>, c: (i64, i64)) {
    let pos = cell(h, c.0, c.1);
    h.event(Event::PointerMoved(pos));
    h.run();
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

/// A drag from cell `a` to cell `b` in small steps, as a mouse would.
fn drag(h: &mut Harness<App>, a: (i64, i64), b: (i64, i64)) {
    let (pa, pb) = (cell(h, a.0, a.1), cell(h, b.0, b.1));
    button(h, pa, true);
    for i in 1..=8 {
        h.event(Event::PointerMoved(pa.lerp(pb, i as f32 / 8.0)));
        h.run();
    }
    button(h, pb, false);
}

fn undo(h: &mut Harness<App>) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
}

fn key(h: &mut Harness<App>, k: Key) {
    h.key_press(k);
    h.run();
}

fn shot(h: &mut Harness<App>, name: &str) {
    let _one = crate::RENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-walls-{name}.png")));
    }
}

#[test]
fn walls_are_drawn_in_shapes_each_one_undo_step() {
    let mut h = harness();
    h.run();
    open(&mut h, "Room");
    let start = grid(&h, "sc_room");

    // A rectangle's edge (U twice: filled, then its edge), cells 3-8 across and 3-6 down.
    key(&mut h, Key::U);
    key(&mut h, Key::U);
    assert!(!h.state().scene_ui().unwrap().walls.filled, "U again: its edge");
    drag(&mut h, (3, 3), (8, 6));
    let g = grid(&h, "sc_room");
    for y in 3..=6 {
        for x in 3..=8 {
            let edge = x == 3 || x == 8 || y == 3 || y == 6;
            assert_eq!(g.at(x, y), if edge { WALL } else { OPEN }, "({x}, {y})");
        }
    }
    shot(&mut h, "rectangle");
    undo(&mut h);
    assert_eq!(grid(&h, "sc_room"), start, "one undo step");
    drag(&mut h, (3, 3), (8, 6));

    // A fill inside it: the area it encloses, and nothing outside.
    key(&mut h, Key::G);
    click(&mut h, (5, 4));
    let g = grid(&h, "sc_room");
    assert!((3..=8).all(|x| (3..=6).all(|y| g.at(x, y) == WALL)), "filled");
    assert_eq!(g.at(9, 4), OPEN);
    undo(&mut h);

    // A line, 2 cells wide.
    key(&mut h, Key::L);
    h.get_by_label("Size 2 cells").click();
    h.run();
    let before = grid(&h, "sc_room");
    drag(&mut h, (12, 12), (18, 12));
    let g = grid(&h, "sc_room");
    assert!((12..=18).all(|x| g.at(x, 12) == WALL && g.at(x, 13) == WALL), "{:?}", g.rows());
    assert_eq!(g.at(12, 11), OPEN);
    undo(&mut h);
    assert_eq!(grid(&h, "sc_room"), before);
    drag(&mut h, (12, 12), (18, 12));

    // The brush, 2 cells, where it's clicked; then rubbing out (E) along the line.
    key(&mut h, Key::B);
    click(&mut h, (20, 3));
    let g = grid(&h, "sc_room");
    assert_eq!((g.at(20, 3), g.at(21, 3), g.at(20, 4), g.at(21, 4)), (WALL, WALL, WALL, WALL));
    key(&mut h, Key::E);
    assert_eq!(h.state().scene_ui().unwrap().walls.kind, OPEN);
    drag(&mut h, (12, 12), (18, 12));
    let g = grid(&h, "sc_room");
    assert!((12..=18).all(|x| g.at(x, 12) == OPEN && g.at(x, 13) == OPEN), "rubbed out: {:?}", g.rows());
    shot(&mut h, "shapes");
}

#[test]
fn walls_are_copied_into_another_scene_flipped_moved_and_deleted() {
    let mut h = harness();
    h.run();
    open(&mut h, "Garden");
    // The Garden's left tree's walls (cells 6-8 by 4-5) and the open cell to their right,
    // selected (M) and copied.
    key(&mut h, Key::M);
    drag(&mut h, (6, 4), (9, 5));
    assert_eq!(h.state().scene_ui().unwrap().walls.sel, Some((6, 4, 4, 2)));
    h.event(Event::Copy);
    h.run();
    let taken = take(&scene_by_id(h.state().project(), "sc_garden").unwrap().scene, 25, 20, (6, 4, 4, 2), false);
    assert_eq!(taken.cells.rows(), ["###.", "###."]);

    // Into the Room: pasted under the pointer, its middle held, then put down with a click.
    open(&mut h, "Room");
    let before = grid(&h, "sc_room");
    h.event(Event::PointerMoved(cell(&h, 12, 10)));
    h.run();
    h.event(Event::Paste(clip_text(&taken)));
    h.run();
    assert!(h.state().scene_ui().unwrap().walls.float.is_some(), "held");
    h.event(Event::PointerMoved(cell(&h, 13, 10)));
    h.run();
    shot(&mut h, "held");
    assert_eq!(grid(&h, "sc_room"), before, "nothing yet");
    click(&mut h, (13, 10));
    let g = grid(&h, "sc_room");
    assert_eq!(g.crop((11, 9, 4, 2)).rows(), ["###.", "###."], "put down with its top-left at (11, 9)");
    undo(&mut h);
    assert_eq!(grid(&h, "sc_room"), before, "one step");
    h.event(Event::Paste(clip_text(&taken)));
    h.run();
    click(&mut h, (13, 10));
    assert_eq!(h.state().scene_ui().unwrap().walls.sel, Some((11, 9, 4, 2)), "and selected");

    // Flipped across where it is.
    h.get_by_label("Flip across: mirror the cells left to right").click();
    h.run();
    assert_eq!(grid(&h, "sc_room").crop((11, 9, 4, 2)).rows(), [".###", ".###"]);

    // Moved: dragged 5 cells down by a cell of it, in one step.
    let moved = grid(&h, "sc_room");
    drag(&mut h, (12, 9), (12, 14));
    let g = grid(&h, "sc_room");
    assert_eq!(g.crop((11, 9, 4, 2)).rows(), ["....", "...."]);
    assert_eq!(g.crop((11, 14, 4, 2)).rows(), [".###", ".###"]);
    assert_eq!(h.state().scene_ui().unwrap().walls.sel, Some((11, 14, 4, 2)));
    undo(&mut h);
    assert_eq!(grid(&h, "sc_room"), moved, "one step");

    // Selected again and deleted: Del opens them.
    drag(&mut h, (11, 9), (14, 10));
    assert_eq!(h.state().scene_ui().unwrap().walls.sel, Some((11, 9, 4, 2)));
    h.key_press(Key::Delete);
    h.run();
    assert_eq!(grid(&h, "sc_room"), before);
}

#[test]
fn cut_cells_take_the_actor_standing_on_them_when_asked() {
    let mut h = harness();
    h.run();
    open(&mut h, "Room");
    // The old man stands at (146, 60): cell 18 of row 7.
    let room = |h: &Harness<App>| scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    let at = |v: &serde_json::Value| (v["x"].as_i64().unwrap(), v["y"].as_i64().unwrap());
    let was = at(&room(&h)["actors"]["a_old_man"]);
    key(&mut h, Key::M);
    drag(&mut h, (17, 6), (19, 8));
    h.get_by_label("With what's on them").click();
    h.run();
    h.event(Event::Cut);
    h.run();
    assert!(room(&h)["actors"].get("a_old_man").is_none(), "cut with the cells");
    let taken = gc_editor::walls::kept(&h.ctx).expect("kept");
    assert_eq!(taken.things.len(), 1);
    h.event(Event::PointerMoved(cell(&h, 6, 4)));
    h.run();
    h.event(Event::Paste(clip_text(&taken)));
    h.run();
    click(&mut h, (6, 4));
    let actors = room(&h)["actors"].as_object().unwrap().clone();
    let man = actors.values().find(|a| a["name"].as_str().is_some_and(|n| n.starts_with("Old man"))).expect("pasted");
    // Taken from cells 17-19 by 6-8 (at 136, 48), put down from cell 5, 3 (at 40, 24).
    assert_eq!(at(man), (was.0 - 136 + 40, was.1 - 48 + 24));
}

/// A line of walls drawn across the player's way stops it in the cart.
#[test]
fn walls_drawn_stop_the_player_in_the_game() {
    use gc_editor::play::{BiosChoice, Console};
    let mut h = harness();
    h.run();
    open(&mut h, "Room");
    // The player starts at (45, 86), its hitbox from x 40: a wall down column 10, its top
    // half a line, made a wall stamp and put down again below it (the stamp's file in the
    // game, which the build leaves alone).
    key(&mut h, Key::L);
    drag(&mut h, (10, 6), (10, 10));
    key(&mut h, Key::M);
    drag(&mut h, (10, 6), (10, 10));
    h.get_by_label("Make a wall stamp").click();
    h.run();
    h.get_by_label("Wall stamp Wall stamp 1").click();
    h.run();
    click(&mut h, (10, 13));
    key(&mut h, Key::Escape);
    assert_eq!(grid(&h, "sc_room").crop((10, 6, 1, 10)).rows(), ["#"; 10], "rows 6 to 15: the stamp's middle on row 13");
    assert!(h.state().project().files.contains_key("walls/wall_stamp_1.json"));
    let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let mut c = Console::new(&BiosChoice::dumps_if_found(), &b.rom).unwrap();
    while !c.launched() {
        c.launch_step();
    }
    let x = |c: &Console| c.sys.peek(0xE102) as i64;
    let x0 = x(&c);
    c.sys.input_mut().buttons = gc_core::button::RIGHT;
    for _ in 0..120 {
        c.frame();
    }
    assert!(x(&c) > x0 + 10 && x(&c) + 10 <= 80, "walked up to the wall: from {x0} to {}", x(&c));
}

#[test]
fn wall_stamps_are_made_from_cells_and_put_down_again_and_again() {
    let mut h = harness();
    open(&mut h, "Room");
    let before = grid(&h, "sc_room");
    // A line of 3, selected and made a wall stamp of the game's.
    key(&mut h, Key::L);
    drag(&mut h, (3, 13), (5, 13));
    key(&mut h, Key::M);
    drag(&mut h, (3, 13), (5, 13));
    h.get_by_label("Make a wall stamp").click();
    h.run();
    let made = in_game(h.state().project());
    assert_eq!(made.len(), 1);
    assert_eq!((made[0].name.as_str(), made[0].cells.rows()), ("Wall stamp 1", vec!["###".to_owned()]));
    assert_eq!(made[0].path.as_deref(), Some("walls/wall_stamp_1.json"));
    assert_eq!(h.state().scene_ui().unwrap().walls.shape, Shape::Stamp, "ready to put down");

    // Picked from the palette and put down twice, each its own undo step; Esc drops it.
    h.get_by_label("Wall stamp Wall stamp 1").click();
    h.run();
    assert!(h.state().scene_ui().unwrap().walls.float.is_some(), "held");
    let one = grid(&h, "sc_room");
    click(&mut h, (10, 14));
    let two = grid(&h, "sc_room");
    assert_eq!(two.crop((9, 14, 3, 1)).rows(), ["###"], "its middle where it's clicked");
    click(&mut h, (10, 16));
    shot(&mut h, "stamps");
    assert_eq!(grid(&h, "sc_room").crop((9, 16, 3, 1)).rows(), ["###"]);
    undo(&mut h);
    assert_eq!(grid(&h, "sc_room"), two);
    undo(&mut h);
    assert_eq!(grid(&h, "sc_room"), one);
    key(&mut h, Key::Escape);
    click(&mut h, (10, 16));
    assert_eq!(grid(&h, "sc_room"), one, "dropped: nothing is put down");

    // A preset: a platform of 6.
    h.get_by_label("Wall stamp Platform").click();
    h.run();
    click(&mut h, (12, 17));
    assert_eq!(grid(&h, "sc_room").crop((9, 17, 6, 1)).rows(), ["######"]);
    assert!(h.query_by_label("Wall stamp Ladder").is_none(), "a top-down scene has no ladders");
    key(&mut h, Key::Escape);

    // Deleted from its menu (the stamps of the game's have one: rename, save to My library,
    // delete); then every step undone, the stamp's making too.
    h.get_by_label("Wall stamp Wall stamp 1").click_secondary();
    h.run();
    h.get_by_label("Delete").click();
    h.run();
    assert!(in_game(h.state().project()).is_empty());
    assert!(h.query_by_label("Wall stamp Wall stamp 1").is_none());
    for _ in 0..4 {
        undo(&mut h);
    }
    assert_eq!(grid(&h, "sc_room"), before);
    assert!(in_game(h.state().project()).is_empty(), "the stamp's making undone too");
}

/// The middle of cell `cx`, `cy` of the background view's picture.
fn bg_cell(h: &Harness<App>, cx: i64, cy: i64) -> Pos2 {
    let (r, z, _) = h.state().background_ui().and_then(|b| b.paint.canvas).expect("the picture is showing");
    r.min + egui::vec2((cx as f32 * 8.0 + 4.0) * z, (cy as f32 * 8.0 + 4.0) * z)
}

#[test]
fn walls_are_drawn_over_the_background_with_its_grids() {
    let mut h = harness();
    // The Room's background (listed after the scene of the same name).
    h.get_all_by_label("Room").last().unwrap().scroll_to_me();
    h.run();
    h.get_all_by_label("Room").last().unwrap().click();
    h.run();
    let paint = |h: &Harness<App>| h.state().background_ui().unwrap().paint.walls_settings();
    // The grids, before any walls are shown.
    h.get_by_label("Wall grid").click();
    h.run();
    h.get_by_label("Touch grid").click();
    h.run();
    assert_eq!(paint(&h).0, 16);
    shot(&mut h, "bg-touch-grid");
    h.get_by_label("Wall grid").click();
    h.run();
    h.get_by_label("Cells (8 pixels)").click();
    h.run();
    assert_eq!(paint(&h).0, 8);

    h.get_by_label("Show the walls of").click();
    h.run();
    h.get_all_by_label("Room").last().unwrap().click();
    h.run();
    let before = grid(&h, "sc_room");

    // Walls from the picture: shown while the pointer's on the button, applied by a click.
    h.get_by_label("Walls from the picture").scroll_to_me();
    h.run();
    h.get_by_label("Walls from the picture").hover();
    h.run();
    shot(&mut h, "bg-preview");
    assert!(paint(&h).1, "the preview");
    shot(&mut h, "bg-preview");
    h.event(Event::PointerMoved(Pos2::new(5.0, 400.0)));
    h.run();
    assert!(!paint(&h).1, "gone when the pointer leaves");
    assert_eq!(grid(&h, "sc_room"), before, "nothing applied");

    // The Walls tool over the picture: a line, then a wall stamp put down twice.
    h.get_by_label("Draw walls").click();
    h.run();
    assert!(paint(&h).2);
    key(&mut h, Key::L);
    let (a, b) = (bg_cell(&h, 4, 15), bg_cell(&h, 8, 15));
    button(&mut h, a, true);
    for i in 1..=8 {
        h.event(Event::PointerMoved(a.lerp(b, i as f32 / 8.0)));
        h.run();
    }
    button(&mut h, b, false);
    assert_eq!(grid(&h, "sc_room").crop((4, 15, 5, 1)).rows(), ["#####"]);
    key(&mut h, Key::K);
    h.get_by_label("Wall stamp Stairs").click();
    h.run();
    for at in [(13, 14), (18, 14)] {
        let pos = bg_cell(&h, at.0, at.1);
        h.event(Event::PointerMoved(pos));
        h.run();
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.run();
    }
    shot(&mut h, "bg-walls-drawn");
    let g = grid(&h, "sc_room");
    assert_eq!(g.crop((11, 12, 4, 4)).rows(), ["...#", "..##", ".###", "####"]);
    assert_eq!(g.crop((16, 12, 4, 4)).rows(), ["...#", "..##", ".###", "####"]);
    for _ in 0..3 {
        undo(&mut h);
    }
    assert_eq!(grid(&h, "sc_room"), before, "each its own undo step");
    h.get_by_label("Done").click();
    h.run();
    assert!(!paint(&h).2, "back to drawing the picture");
}
