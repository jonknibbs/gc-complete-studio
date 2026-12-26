//! The docs site's tutorials (`site/src/tutorials/`), step by step in the real window with the
//! mouse and keyboard, then played in the emulator: if a tutorial's steps stop working, this
//! fails. Its screenshots are the tutorials' pictures: with `GCS_SITE_SHOTS=1` they are written
//! to `site/src/images/`, otherwise to the temp folder (`gcstudio-tut-*.png`).

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_core::button;
use gc_editor::app::App;
use gc_editor::model::{project_json, scene_by_id, scenes};
use gc_editor::play::{BiosChoice, Console};
use serde_json::Value;

fn shot_path(name: &str) -> std::path::PathBuf {
    if std::env::var_os("GCS_SITE_SHOTS").is_some() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/src/images");
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(format!("{name}.png"))
    } else {
        std::env::temp_dir().join(format!("gcstudio-tut-{name}.png"))
    }
}

/// The window as it is now, once the game is built (so the status bar says the same in every
/// run, not "Building..." in some).
fn shot(h: &mut Harness<App>, name: &str) {
    for _ in 0..300 {
        if h.state().console().is_some() || h.state().up_to_date() {
            break;
        }
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.step();
    if let Ok(img) = h.render() {
        img.save(shot_path(name)).unwrap();
    }
}

/// The game's screen, three times its size.
fn game_shot(c: &Console, name: &str) {
    let rgba = c.sys.framebuffer_rgba();
    let (w, h, s) = (200usize, 160usize, 3usize);
    let mut big = vec![0u8; w * s * h * s * 4];
    for y in 0..h * s {
        for x in 0..w * s {
            let from = ((y / s) * w + x / s) * 4;
            let to = (y * w * s + x) * 4;
            big[to..to + 4].copy_from_slice(&rgba[from..from + 4]);
        }
    }
    std::fs::write(shot_path(name), gc_host::png::encode_rgba(w * s, h * s, &big)).unwrap();
}

fn on_canvas(h: &Harness<App>, x: f32, y: f32) -> Pos2 {
    let (r, z) = h.state().scene_ui().and_then(|s| s.canvas).expect("the canvas is showing");
    r.min + egui::vec2((x + 0.5) * z, (y + 0.5) * z)
}

fn mouse(h: &mut Harness<App>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
}

fn drag(h: &mut Harness<App>, from: (f32, f32), to: (f32, f32)) {
    let a = on_canvas(h, from.0, from.1);
    h.event(Event::PointerMoved(a));
    mouse(h, a, true);
    h.run();
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = on_canvas(h, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        h.event(Event::PointerMoved(p));
        h.run();
    }
    mouse(h, on_canvas(h, to.0, to.1), false);
    h.run();
}

fn click(h: &mut Harness<App>, x: f32, y: f32) {
    let p = on_canvas(h, x, y);
    h.event(Event::PointerMoved(p));
    mouse(h, p, true);
    mouse(h, p, false);
    h.run();
}

/// Click into a field, select what's there and type over it.
fn retype(h: &mut Harness<App>, label: &str, text: &str) {
    h.get_all_by_label(label).last().unwrap().focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_all_by_label(label).last().unwrap().type_text(text);
    h.run();
}

/// Click the `n`th widget from the end labelled `label` (0: the last), scrolled into view.
fn click_label(h: &mut Harness<App>, label: &str, from_end: usize) {
    let all: Vec<_> = h.get_all_by_label(label).collect();
    let w = &all[all.len() - 1 - from_end];
    w.scroll_to_me();
    h.run();
    let all: Vec<_> = h.get_all_by_label(label).collect();
    all[all.len() - 1 - from_end].click();
    h.run();
}

/// Name the variable or flag just made with "+ New variable" or "+ New flag": its name field
/// has the focus, with the name the editor gave it selected, so typing replaces it.
fn name_it(h: &mut Harness<App>, name: &str) {
    h.get_by_label("Its name").type_text(name);
    h.run();
    assert!(gc_editor::model::project_json(h.state().project()).to_string().contains(&format!("\"name\":\"{name}\"")), "named {name}");
}

/// `+ Event` (the `n`th from the end), then a group, then an event.
fn add_event(h: &mut Harness<App>, from_end: usize, group: &str, event: &str) {
    click_label(h, "+ Event", from_end);
    click_label(h, group, 0); // the menu's, after any nav entry of the same name
    click_label(h, event, 0);
}

fn harness() -> Harness<'static, App> {
    let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(None));
    h.run();
    h
}

/// Tutorial 1, "Your first game": a new game, a second room called Garden, a door to it, and
/// someone there who talks. Returns the garden's scene id.
fn first_game(h: &mut Harness<App>, shots: bool) -> String {
    let shot = |h: &mut Harness<App>, name: &str| {
        if shots {
            shot(h, name);
        }
    };
    // The editor starts at the start screen.
    assert!(h.state().is_home());
    h.get_by_label("New game...").click();
    h.run();
    retype(h, "What's your game called?", "Key Quest");
    shot(h, "first-01-new");
    h.get_by_label("Create").click();
    h.run();
    assert_eq!(scenes(h.state().project()).len(), 1);
    shot(h, "first-02-start");

    h.get_by_label("+ Scene").click();
    h.run();
    retype(h, "Its name:", "Garden");
    h.get_by_label("Create").click();
    h.run();
    let garden = scenes(h.state().project()).iter().find(|s| s.name() == "Garden").expect("the garden").id().to_owned();
    shot(h, "first-03-garden");

    h.get_by_label("Start").click();
    h.run();
    h.get_by_label("Door / trigger").click();
    h.run();
    drag(h, (192.0, 72.0), (199.0, 87.0));
    h.get_by_label("Leads to").click();
    h.run();
    shot(h, "first-04-leads-to");
    h.get_all_by_label("Garden").last().unwrap().click(); // the menu's
    h.run();
    shot(h, "first-05-door");

    h.get_all_by_label("Garden").next().unwrap().click(); // the scenes list's
    h.run();
    let arrival = &gc_editor::model::arrivals(h.state().project(), &garden)[0];
    assert_eq!((arrival.x, arrival.y), (32, 86), "inside the garden's doorway, as the tutorial says");
    shot(h, "first-06-arrival");

    h.get_by_label("New actor").click();
    h.run();
    let room = scene_by_id(h.state().project(), &garden).unwrap().scene;
    let (id, a) = room["actors"].as_object().unwrap().iter().next().map(|(k, v)| (k.clone(), v.clone())).unwrap();
    let says = "When the player talks to it (A), it says:";
    h.get_by_label(says).focus();
    h.run();
    h.get_by_label(says).type_text("What a lovely garden!");
    h.run();
    drag(h, (a["x"].as_f64().unwrap() as f32, a["y"].as_f64().unwrap() as f32 - 6.0), (70.0, 78.0));
    let room = scene_by_id(h.state().project(), &garden).unwrap().scene;
    assert_eq!((room["actors"][&id]["x"].as_i64(), room["actors"][&id]["y"].as_i64()), (Some(70), Some(84)));
    shot(h, "first-07-actor");
    garden
}

/// A console running the project as it is in the editor (under whichever BIOS is found).
fn console(h: &Harness<App>) -> (Console, gc_studio::Build) {
    let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let mut c = Console::new(&BiosChoice::dumps_if_found(), &b.rom).unwrap();
    while !c.launched() {
        c.launch_step();
    }
    (c, b)
}

fn hold(c: &mut Console, buttons: u16, frames: u32) {
    c.sys.input_mut().buttons = buttons;
    for _ in 0..frames {
        c.frame();
    }
    c.sys.input_mut().buttons = 0;
    for _ in 0..4 {
        c.frame();
    }
}

/// The player's hitbox, top left.
fn player(c: &Console) -> (i32, i32) {
    (c.sys.peek(0xE102) as i32, c.sys.peek(0xE104) as i32)
}

/// Walk until the player's hitbox top is at `y` (within a pixel or two).
fn walk_to_y(c: &mut Console, y: i32) {
    for _ in 0..300 {
        let d = y - player(c).1;
        if d.abs() <= 1 {
            return;
        }
        c.sys.input_mut().buttons = if d > 0 { button::DOWN } else { button::UP };
        c.frame();
    }
    c.sys.input_mut().buttons = 0;
}

/// Walk until the player's hitbox left is at `x` (within a pixel or two), or it is stopped.
fn walk_to_x(c: &mut Console, x: i32) {
    for _ in 0..300 {
        let d = x - player(c).0;
        if d.abs() <= 1 {
            break;
        }
        c.sys.input_mut().buttons = if d > 0 { button::RIGHT } else { button::LEFT };
        c.frame();
    }
    c.sys.input_mut().buttons = 0;
}

/// Walk right until the player arrives in another scene (it jumps back left), or give up.
fn through_the_door(c: &mut Console) -> bool {
    for _ in 0..300 {
        let before = player(c).0;
        hold(c, button::RIGHT, 1);
        if player(c).0 + 50 < before {
            return true;
        }
    }
    false
}

fn text_open(c: &Console, b: &gc_studio::Build) -> bool {
    c.sys.peek(b.label("text_open").unwrap()) != 0
}

#[test]
fn tutorial_1_your_first_game() {
    let mut h = harness();
    let garden = first_game(&mut h, true);
    assert_eq!(project_json(h.state().project())["start"]["scene"], "sc_start");

    h.get_by_label("Play").click();
    for _ in 0..10 {
        h.step();
    }
    assert!(h.state().console().unwrap().launched());
    shot(&mut h, "first-08-playing");

    // As the tutorial says: up to the doorway, right through it, right into the gardener, A.
    let (mut c, b) = console(&h);
    walk_to_y(&mut c, 76);
    assert!(through_the_door(&mut c), "through the door");
    assert!(player(&c).0 < 40, "in the garden, by the left wall");
    hold(&mut c, button::RIGHT, 40);
    hold(&mut c, button::A, 2);
    assert!(text_open(&c, &b), "the gardener talks");
    game_shot(&c, "first-10-talking");
    let _ = garden;
}

#[test]
fn tutorial_2_a_locked_door() {
    let mut h = harness();
    first_game(&mut h, false);

    // A keeper in the first room, who asks a question.
    h.get_by_label("Start").click();
    h.run();
    h.get_by_label("New actor").click();
    h.run();
    let room = scene_by_id(h.state().project(), "sc_start").unwrap().scene;
    let keeper_id = room["actors"].as_object().unwrap().keys().next().unwrap().clone();
    retype(&mut h, "Name", "Keeper");
    add_event(&mut h, 0, "Text", "Ask a question");
    retype(&mut h, "Question", "Want the key to the garden?");
    retype(&mut h, "Answer 1", "Yes, please");
    retype(&mut h, "Answer 2", "No, thanks");
    click_label(&mut h, "The answer goes in (0 for the first, 1 for the second, and so on)", 0);
    click_label(&mut h, "+ New variable", 0);
    name_it(&mut h, "answer");
    shot(&mut h, "locked-01-question");

    // If they said yes: the flag has_key, and a word from the keeper.
    add_event(&mut h, 0, "Control", "If");
    retype(&mut h, "Condition (0 is false, anything else true)", "answer == 0");
    add_event(&mut h, 1, "Variables", "Set a flag"); // the If's own + Event, before the list's
    click_label(&mut h, "Flag", 0);
    click_label(&mut h, "+ New flag", 0);
    name_it(&mut h, "has_key");
    add_event(&mut h, 1, "Text", "Show text");
    retype(&mut h, "Text (a blank line starts a new box)", "Here you are. It opens the door on the right.");
    shot(&mut h, "locked-02-if");
    let talk = &scene_by_id(h.state().project(), "sc_start").unwrap().scene["actors"][&keeper_id]["scripts"]["interact"];
    let types: Vec<&str> = talk.as_array().unwrap().iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(types, ["text.choice", "control.if"], "{talk}");
    let then: Vec<&str> = talk[1]["then"].as_array().unwrap().iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(then, ["flag.set", "text.show"]);

    // The door: without the key, a message and no further.
    h.get_by_label("Select").click();
    h.run();
    click(&mut h, 196.0, 80.0);
    add_event(&mut h, 0, "Control", "If");
    retype(&mut h, "Condition (0 is false, anything else true)", "not has_key");
    add_event(&mut h, 1, "Text", "Show text");
    retype(&mut h, "Text (a blank line starts a new box)", "The door is locked.");
    add_event(&mut h, 1, "Control", "Stop this script");
    click_label(&mut h, "Event menu", 2); // the If's: Go to, If, Show text, Stop
    click_label(&mut h, "Move up", 0);
    shot(&mut h, "locked-03-door");
    let room = scene_by_id(h.state().project(), "sc_start").unwrap().scene;
    let door: &Value = room["triggers"].as_object().unwrap().values().next().unwrap();
    let types: Vec<&str> = door["scripts"]["enter"].as_array().unwrap().iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(types, ["control.if", "scene.change"], "{door}");

    // Play: the door is locked; the keeper gives the key; the door opens.
    let (mut c, b) = console(&h);
    walk_to_y(&mut c, 76);
    hold(&mut c, button::RIGHT, 150);
    assert!(text_open(&c, &b), "the door is locked");
    assert!(player(&c).0 > 150, "still in the first room");
    game_shot(&c, "locked-04-locked");
    hold(&mut c, button::A, 2);
    hold(&mut c, 0, 10);
    assert!(!text_open(&c, &b));

    // To the keeper: level with them, then left into them, and A.
    let k = &room["actors"][&keeper_id];
    let (kx, ky) = (k["x"].as_i64().unwrap() as i32, k["y"].as_i64().unwrap() as i32);
    walk_to_y(&mut c, ky - 8);
    let toward = if kx < player(&c).0 { button::LEFT } else { button::RIGHT };
    hold(&mut c, toward, 120);
    hold(&mut c, button::A, 2);
    assert!(text_open(&c, &b), "the keeper asks");
    game_shot(&c, "locked-05-question");
    hold(&mut c, button::A, 2); // Yes, please
    hold(&mut c, 0, 10);
    assert!(text_open(&c, &b), "and hands over the key");
    hold(&mut c, button::A, 2);
    hold(&mut c, 0, 10);
    assert!(!text_open(&c, &b));

    walk_to_y(&mut c, 76);
    assert!(through_the_door(&mut c), "the door opens with the key");
}

/// The printed text on a row of the game's screen (pt_cells).
fn printed_row(c: &Console, b: &gc_studio::Build, row: u16) -> String {
    let a = b.label("pt_cells").unwrap() + row * 33;
    (0..33).map(|i| c.sys.peek(a + i) & 0x7F).map(|ch| if ch == 0 { ' ' } else { ch as char }).collect::<String>().trim().to_owned()
}

fn in_scene(c: &Console, b: &gc_studio::Build, id: &str) -> bool {
    let a = b.label("cur_scene").unwrap();
    u16::from_be_bytes([c.sys.peek(a), c.sys.peek(a + 1)]) == b.label(&format!("g_sc_{id}")).unwrap()
}

#[test]
fn tutorial_3_a_title_screen_and_levels() {
    let mut h = harness();
    let garden = first_game(&mut h, false);

    // 1. A title card, where the game starts, with the game's name on it.
    h.get_by_label("World").click();
    h.run();
    h.get_by_label("+ Scene").click();
    h.run();
    h.get_by_label("Title card").click();
    h.run();
    shot(&mut h, "levels-01-title-card");
    h.get_by_label("Create").click();
    h.run();
    let title = scenes(h.state().project()).iter().find(|s| s.name() == "Title").expect("the title").id().to_owned();
    assert_eq!(project_json(h.state().project())["start"]["scene"], title.as_str());
    // It prints the game's name; the tutorial adds a line under it.
    let init = scene_by_id(h.state().project(), &title).unwrap().scene["scripts"]["init"].clone();
    assert_eq!(init[0]["text"], "KEY QUEST");
    click_label(&mut h, "Print \"KEY QUEST\" at the middle of row 3", 0);
    retype(&mut h, "Text (one line; {$name} shows a variable's value, {$engine.level} the level)", "THE KEY QUEST");
    let init = scene_by_id(h.state().project(), &title).unwrap().scene["scripts"]["init"].clone();
    assert_eq!(init[0]["text"], "THE KEY QUEST", "{init}");
    shot(&mut h, "levels-02-title");

    // 2. The levels: the start room, then the garden.
    h.get_by_label("Game settings").click();
    h.run();
    for (n, scene) in [(1, "Start"), (2, "Garden")] {
        click_label(&mut h, "+ Level", 0);
        click_label(&mut h, &format!("Level {n}"), 0);
        click_label(&mut h, scene, 0); // the menu's
    }
    let levels: Vec<String> = gc_editor::model::levels(h.state().project()).iter().map(|l| l["scene"].as_str().unwrap().to_owned()).collect();
    assert_eq!(levels, ["sc_start".to_owned(), garden.clone()]);
    shot(&mut h, "levels-03-list");

    // 3. An intermission card, and the door leading to it.
    h.get_by_label("World").click();
    h.run();
    h.get_by_label("+ Scene").click();
    h.run();
    h.get_by_label("Intermission card").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    let card = scenes(h.state().project()).iter().find(|s| s.name() == "Intermission").expect("the card").id().to_owned();
    h.get_by_label("Start").click();
    h.run();
    click(&mut h, 196.0, 80.0);
    h.get_by_label("Leads to").click();
    h.run();
    click_label(&mut h, "Intermission", 0);
    let room = scene_by_id(h.state().project(), "sc_start").unwrap().scene;
    let door = room["triggers"].as_object().unwrap().values().next().unwrap().clone();
    assert_eq!(door["scripts"]["enter"][0]["scene"], card.as_str(), "{door}");
    shot(&mut h, "levels-05-door");

    // 4. Where level 2 begins: dragged from the garden's middle to inside its doorway.
    h.get_all_by_label("Garden").next().unwrap().click(); // the scenes list's
    h.run();
    drag(&mut h, (100.0, 77.0), (32.0, 83.0));
    let l2 = &gc_editor::model::levels(h.state().project())[1];
    assert_eq!((l2["x"].as_i64(), l2["y"].as_i64()), (Some(32), Some(86)), "{l2}");
    shot(&mut h, "levels-04-garden");

    // 5. Play: the title, A, level 1; the door, LEVEL 2, the garden.
    let (mut c, b) = console(&h);
    for _ in 0..30 {
        c.frame();
    }
    assert!(in_scene(&c, &b, &title));
    assert_eq!(printed_row(&c, &b, 3), "THE KEY QUEST");
    while printed_row(&c, &b, 10) != "PRESS A" {
        c.frame();
    }
    c.frame(); // drawn on both pages
    c.frame();
    game_shot(&c, "levels-06-playing-title");
    hold(&mut c, button::A, 3);
    hold(&mut c, 0, 40);
    assert!(in_scene(&c, &b, "sc_start"), "A: level 1");
    walk_to_y(&mut c, 76);
    for _ in 0..300 {
        hold(&mut c, button::RIGHT, 1);
        if in_scene(&c, &b, &card) {
            break;
        }
    }
    hold(&mut c, 0, 30);
    assert_eq!(printed_row(&c, &b, 5), "LEVEL 2");
    game_shot(&c, "levels-07-playing-card");
    hold(&mut c, 0, 150);
    assert!(in_scene(&c, &b, &garden), "on to level 2");
    assert!(player(&c).0 < 40, "by the garden's doorway");
}

/// Click a library card in the dialog open (the last of its name), then its Add if a dialog
/// asks about variables.
fn library_card(h: &mut Harness<App>, label: &str) {
    click_label(h, label, 0);
    if let Some(add) = h.query_all_by_label("Add").last() {
        add.click();
        h.run();
    }
}

/// The scene with `name`.
fn scene_named(h: &Harness<App>, name: &str) -> String {
    scenes(h.state().project()).iter().find(|s| s.name() == name).unwrap_or_else(|| panic!("no scene {name}")).id().to_owned()
}

/// Tutorial 4, "A game from the library": the Top-down starter, the library's Village as a
/// second scene with a door to it, the shopkeeper placed there, props, and a dirt path
/// painted with the terrain brush; played to the shopkeeper's words.
#[test]
fn tutorial_4_a_game_from_the_library() {
    let mut h = harness();
    h.get_by_label("New game...").click();
    h.run();
    retype(&mut h, "What's your game called?", "Village Tale");
    h.get_by_label("Top-down").click();
    h.run();
    shot(&mut h, "library-01-new");
    h.get_by_label("Create").click();
    h.run();
    let field = project_json(h.state().project())["start"]["scene"].as_str().unwrap().to_owned();
    assert_eq!(scene_by_id(h.state().project(), &field).unwrap().name(), "Grass field");

    // 2. The village: already in the game's folder, on the shelf.
    let village = scene_named(&h, "Village");
    assert!(gc_editor::shelf::on_shelf(h.state().project(), &village), "the starter shelved the rest");
    h.get_all_by_label("Village").next().unwrap().click(); // the scenes list's
    h.run();
    assert_eq!(h.state().view(), format!("scene:{village}"));
    shot(&mut h, "library-02-village");

    // 3. A door to it, at the field's right edge.
    h.get_all_by_label("Grass field").next().unwrap().click(); // the scenes list's
    h.run();
    h.get_by_label("Door / trigger").click();
    h.run();
    drag(&mut h, (192.0, 64.0), (199.0, 95.0));
    h.get_by_label("Leads to").click();
    h.run();
    // The menu's, last of the game's many scenes: scrolled to first.
    h.get_all_by_label("Village").last().unwrap().scroll_to_me();
    h.run();
    h.get_all_by_label("Village").last().unwrap().click();
    h.run();
    // Said before the shot: a passing notice lasts seconds, and a shot can take a while.
    assert!(h.state().notices().iter().any(|(_, t)| *t == "Village came off the shelf: it's in the game now."), "and says so: {:?}", h.state().notices());
    shot(&mut h, "library-03-door");
    assert!(!gc_editor::shelf::on_shelf(h.state().project(), &village), "a door to it takes it off the shelf");
    let arrival = &gc_editor::model::arrivals(h.state().project(), &village)[0];
    assert!(arrival.x < 40, "arriving at the village's left edge: {}, {}", arrival.x, arrival.y);

    // 4. The shopkeeper, placed in the village.
    h.get_all_by_label("Village").next().unwrap().click();
    h.run();
    h.get_by_label("Place an actor").click();
    h.run();
    shot(&mut h, "library-04-place-actor");
    library_card(&mut h, "Shopkeeper, in the library");
    let sc = scene_by_id(h.state().project(), &village).unwrap().scene;
    let (id, keeper) = sc["actors"].as_object().unwrap().iter().find(|(_, a)| a["from"]["asset"] == "actors/shopkeeper").map(|(k, v)| (k.clone(), v.clone())).expect("placed");
    drag(&mut h, (keeper["x"].as_f64().unwrap() as f32, keeper["y"].as_f64().unwrap() as f32 - 6.0), (70.0, 78.0));
    let sc = scene_by_id(h.state().project(), &village).unwrap().scene;
    assert_eq!((sc["actors"][&id]["x"].as_i64(), sc["actors"][&id]["y"].as_i64()), (Some(70), Some(84)));
    shot(&mut h, "library-05-shopkeeper");

    // 5. Props: crates stacked by the right-hand house.
    click(&mut h, 150.0, 120.0); // nothing there: the shopkeeper no longer selected
    h.get_by_label("Props").click();
    h.run();
    click_label(&mut h, "Crate, in the library", 0);
    click(&mut h, 176.0, 104.0);
    click(&mut h, 188.0, 104.0);
    let props = scene_by_id(h.state().project(), &village).unwrap().scene["props"].as_array().map_or(0, |a| a.len());
    assert_eq!(props, 2, "two crates");
    shot(&mut h, "library-06-props");

    // 6. A dirt path across the field, with the terrain brush.
    click_label(&mut h, "Grass field", 0); // the background's row, under Backgrounds
    assert!(h.state().view().starts_with("background:"), "{}", h.state().view());
    // On the field's path layer, over the grass and under the trees.
    h.get_by_label("Layer Path and pond").click();
    h.run();
    h.get_by_label("Terrain brush").click();
    h.run();
    click_label(&mut h, "Dirt path, in the library", 0);
    let bg = h.state().view().strip_prefix("background:").unwrap().to_owned();
    let pens = |h: &Harness<App>| {
        let a = gc_editor::assets::find(h.state().project(), gc_editor::assets::Kind::Background, &bg).unwrap();
        gc_editor::images::convert_pens(h.state().project(), &a.v).unwrap()
    };
    let before = pens(&h);
    let on = |h: &Harness<App>, x: i64, y: i64| {
        let (r, z, (ax, ay)) = h.state().background_ui().unwrap().paint.canvas.expect("the canvas");
        r.min + egui::vec2(((x - ax) as f32 + 0.5) * z, ((y - ay) as f32 + 0.5) * z)
    };
    // Two strokes side by side, from the road down to the bottom edge.
    for x in [96, 104] {
        let (a, b) = (on(&h, x, 92), on(&h, x, 159));
        h.event(Event::PointerMoved(a));
        mouse(&mut h, a, true);
        h.run();
        for i in 1..=12 {
            h.event(Event::PointerMoved(a.lerp(b, i as f32 / 12.0)));
            h.run();
        }
        mouse(&mut h, b, false);
        h.run();
    }
    assert_ne!(pens(&h), before, "the path painted");
    assert!(h.state().project().files.contains_key("stamps/dirt_path.png"), "the terrain came into the game");
    shot(&mut h, "library-07-path");

    // 7. A tree moved on its layer, the grass whole where it stood: the tree at the
    // bottom right (150, 112, 32 by 32) selected and dragged 30 pixels left.
    let layer = |h: &Harness<App>, name: &str| {
        let a = gc_editor::assets::find(h.state().project(), gc_editor::assets::Kind::Background, &bg).unwrap();
        let l = gc_editor::layers::list(&a.v).into_iter().find(|l| l.name == name).unwrap();
        gc_editor::layers::layer_pens(h.state().project(), &l, 200, 160).unwrap()
    };
    let grass = layer(&h, "Grass");
    h.get_by_label("Layer Trees and rocks").click();
    h.run();
    h.get_by_label("Select").click();
    h.run();
    let press_drag = |h: &mut Harness<App>, a: (i64, i64), b: (i64, i64)| {
        let (pa, pb) = (on(h, a.0, a.1), on(h, b.0, b.1));
        h.event(Event::PointerMoved(pa));
        mouse(h, pa, true);
        h.run();
        for i in 1..=8 {
            h.event(Event::PointerMoved(pa.lerp(pb, i as f32 / 8.0)));
            h.run();
        }
        mouse(h, pb, false);
        h.run();
    };
    press_drag(&mut h, (150, 112), (181, 143));
    press_drag(&mut h, (166, 128), (136, 128));
    h.key_press(egui::Key::Escape);
    h.run();
    let now = pens(&h);
    assert_eq!(layer(&h, "Grass"), grass, "the grass layer untouched");
    for y in 112..144 {
        for x in 152..182 {
            assert_eq!(now.at(x, y), grass.at(x, y), "the grass where the tree stood ({x},{y})");
        }
    }
    shot(&mut h, "library-08-tree");

    // 8. Walk behind the tree: in Play, down by the moved tree (x 120-151, y 112-143) and up behind its left edge, the layer in
    // front of characters (phase 30): its pixels over the hero are as they were.
    let trees = layer(&h, "Trees and rocks");
    let (mut c, _) = console(&h);
    let before = c.sys.framebuffer().to_vec();
    walk_to_x(&mut c, 120);
    walk_to_y(&mut c, 150);
    walk_to_y(&mut c, 124);
    hold(&mut c, 0, 2);
    let (px, py) = player(&c);
    assert!((py - 124).abs() <= 2 && (px - 120).abs() <= 2, "behind the tree: {:?}", (px, py));
    let after = c.sys.framebuffer().to_vec();
    let (mut hidden, mut seen) = (0, 0);
    // The hero's 16x16 frame: its hitbox (10x6) is 3 pixels in and 10 down.
    for y in py - 10..py + 6 {
        for x in px - 3..px + 13 {
            let i = (y * 200 + x) as usize;
            if trees.at(x as usize, y as usize) != gc_editor::layers::CLEAR {
                assert_eq!(after[i], before[i], "the tree over the hero at ({x},{y})");
                hidden += 1;
            } else {
                seen += usize::from(after[i] != before[i]);
            }
        }
    }
    game_shot(&c, "library-10-behind-the-tree");
    assert!(hidden > 60 && seen > 20, "the hero behind the tree: {hidden} pixels hidden, {seen} showing");

    // 9. Play: up to the path, right along it through the door, along to the shopkeeper,
    // up to face him, A.
    let (mut c, b) = console(&h);
    walk_to_y(&mut c, 76);
    assert!(through_the_door(&mut c), "through the door");
    let arrived = player(&c);
    hold(&mut c, button::RIGHT, 40);
    hold(&mut c, button::UP, 4);
    hold(&mut c, button::A, 2);
    assert!(text_open(&c, &b), "the shopkeeper talks: arrived at {arrived:?}, now {:?}", player(&c));
    game_shot(&c, "library-09-talking");
}

/// Tutorial 5, "Items and puzzles": after the first game, a key to find in the first room and
/// a gem that starts nowhere, the key's use on the gardener (swapped for the gem), and the
/// bag on B in every scene; played: the key picked up, the bag opened by the gardener, the
/// key used, the gem in its place.
#[test]
fn tutorial_5_items_and_puzzles() {
    let mut h = harness();
    let garden = first_game(&mut h, false);

    // 1. The key's and the gem's pictures, from the library.
    for name in ["Key", "Gem"] {
        h.get_by_label("New sprite").click();
        h.run();
        if name == "Key" {
            shot(&mut h, "items-01-library");
        }
        library_card(&mut h, &format!("{name}, in the library"));
    }
    let sprite = |h: &Harness<App>, name: &str| gc_editor::model::sprites(h.state().project()).into_iter().find(|s| s["name"] == name).unwrap_or_else(|| panic!("the {name} sprite"))["id"].as_str().unwrap().to_owned();
    let (key_sprite, gem_sprite) = (sprite(&h, "Key"), sprite(&h, "Gem"));

    // 2. The key, in the first room, on the player's way to the door.
    h.get_by_label("Start").click();
    h.run();
    h.get_all_by_label("New object").next().unwrap().click();
    h.run();
    let (key, o) = gc_editor::objects::all(h.state().project()).pop().expect("the key");
    retype(&mut h, "Name", "Key");
    h.get_by_label("Sprite").click();
    h.run();
    click_label(&mut h, "Key", 0); // the menu's
    drag(&mut h, (o["x"].as_f64().unwrap() as f32, o["y"].as_f64().unwrap() as f32 - 2.0), (60.0, 81.0));
    let o = gc_editor::objects::get(h.state().project(), &key).unwrap();
    assert_eq!((o["name"].as_str(), o["sprite"].as_str(), o["scene"].as_str()), (Some("Key"), Some(key_sprite.as_str()), Some("sc_start")));
    assert_eq!((o["x"].as_i64(), o["y"].as_i64()), (Some(60), Some(83)), "level with the player: {o}");
    shot(&mut h, "items-02-key");

    // 3. The gem, which starts nowhere.
    h.get_all_by_label("New object").next().unwrap().click();
    h.run();
    let gem = gc_editor::objects::all(h.state().project()).into_iter().find(|(k, _)| *k != key).expect("the gem").0;
    retype(&mut h, "Name", "Gem");
    h.get_by_label("Sprite").click();
    h.run();
    click_label(&mut h, "Gem", 0);
    h.get_by_label("Starts in").click();
    h.run();
    click_label(&mut h, gc_editor::objects::NOWHERE_LABEL, 0);
    let o = gc_editor::objects::get(h.state().project(), &gem).unwrap();
    assert_eq!((o["name"].as_str(), o["sprite"].as_str(), o["scene"].as_str()), (Some("Gem"), Some(gem_sprite.as_str()), Some("nowhere")));
    shot(&mut h, "items-03-gem");

    // 4. The key's use: on the gardener, swapped for the gem, with a word of thanks.
    h.get_by_label("Key, starts in Start").click();
    h.run();
    click_label(&mut h, "+ Use", 0);
    let (gardener, a) = scene_by_id(h.state().project(), &garden).unwrap().scene["actors"].as_object().unwrap().iter().next().map(|(k, v)| (k.clone(), v.clone())).unwrap();
    click_label(&mut h, "1. Used on", 0);
    click_label(&mut h, &format!("{} (Garden)", a["name"].as_str().unwrap()), 0);
    let o = gc_editor::objects::get(h.state().project(), &key).unwrap();
    assert_eq!(o["uses"][0]["on"]["actor"], gardener.as_str(), "the game's one actor, the gardener");
    click_label(&mut h, "Then", 0);
    click_label(&mut h, "it's swapped for", 0);
    add_event(&mut h, 0, "Text", "Show text");
    retype(&mut h, "Text (a blank line starts a new box)", "My key! Take this gem, with my thanks.");
    let o = gc_editor::objects::get(h.state().project(), &key).unwrap();
    assert_eq!(o["uses"][0]["then"]["swap"], gem.as_str(), "{o}");
    assert_eq!(o["uses"][0]["script"][0]["type"], "text.show");
    shot(&mut h, "items-04-use");

    // 5. The bag: B in every scene.
    h.get_by_label("Game settings").click();
    h.run();
    h.get_by_label("+ Open it with B in every scene").scroll_to_me();
    h.run();
    shot(&mut h, "items-05-bag");
    click_label(&mut h, "+ Open it with B in every scene", 0);
    for s in scenes(h.state().project()) {
        assert!(gc_editor::template::has_bag(h.state().project(), &s.scene), "{}", s.name());
    }
    let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.warnings.is_empty(), "the puzzle can be solved: {:?}", b.warnings);

    // 6. Play: left to the key, A; through the door; right into the gardener, B, A.
    let (mut c, b) = console(&h);
    let carried = |c: &Console| {
        let list = b.label("inv_list").unwrap();
        (0..c.sys.peek(b.label("inv_n").unwrap()) as u16).map(|i| c.sys.peek(list + i)).collect::<Vec<u8>>()
    };
    for _ in 0..200 {
        if player(&c).0 <= 64 {
            break;
        }
        hold(&mut c, button::LEFT, 1);
    }
    hold(&mut c, button::A, 2);
    hold(&mut c, 0, 20);
    assert_eq!(carried(&c).len(), 1, "the key picked up, at {:?}", player(&c));
    game_shot(&c, "items-06-picked");
    walk_to_y(&mut c, 76);
    assert!(through_the_door(&mut c), "through the door");
    hold(&mut c, button::RIGHT, 60);
    hold(&mut c, button::B, 2);
    hold(&mut c, 0, 10);
    assert_ne!(c.sys.peek(b.label("menu_open").unwrap()), 0, "B opens the bag");
    game_shot(&c, "items-07-bag");
    hold(&mut c, button::A, 2);
    hold(&mut c, 0, 10);
    assert!(text_open(&c, &b), "the gardener thanks you: at {:?}", player(&c));
    game_shot(&c, "items-08-thanks");
    hold(&mut c, button::A, 2);
    hold(&mut c, 0, 10);
    assert_eq!(carried(&c).len(), 1, "the gem, for the key");
    assert!(!text_open(&c, &b));
}

#[test]
fn tutorial_6_score_lives_and_health() {
    let mut h = harness();
    let garden = first_game(&mut h, false);

    // 1. The HUD: the score, lives as hearts and a health bar, in a band at the top.
    h.get_by_label("HUD").click();
    h.run();
    assert!(h.query_by_label_contains("The game has no HUD yet").is_some());
    for start in ["+ Score", "+ Lives as hearts", "+ Health bar"] {
        click_label(&mut h, start, 0);
    }
    let p = h.state().project().clone();
    let hv = gc_editor::hud::get(&p, &gc_editor::hud::Which::Game);
    assert_eq!(hv["place"], "top");
    assert_eq!(gc_editor::hud::elements(&hv).len(), 4, "SCORE, the score, the hearts and the bar");
    let var = |h: &Harness<App>, name: &str| {
        gc_editor::hud::variables(h.state().project(), &gc_editor::hud::Which::Game).into_iter().find(|v| v.1 == name).unwrap_or_else(|| panic!("the {name} variable")).0
    };
    let (score, lives, health) = (var(&h, "score"), var(&h, "lives"), var(&h, "health"));
    shot(&mut h, "hud-01-view");

    // 2. Values to try: lives down to 1, two hearts empty; only in the editor.
    // The slider (then the number beside it).
    h.get_all_by_label("lives").next().unwrap().focus();
    h.run();
    for _ in 0..2 {
        h.key_press(Key::ArrowLeft);
        h.run();
    }
    assert_eq!(h.state().hud_ui().unwrap().values.get(&lives).copied(), Some(1), "lives tried at 1");
    shot(&mut h, "hud-02-values");
    assert_eq!(project_json(h.state().project())["variables"][&lives]["initial"], 3, "the game still starts with 3");

    // 3. A thorn bush in the garden, between the doorway and the gardener: 25 health a touch.
    h.get_all_by_label("Garden").next().unwrap().click();
    h.run();
    h.get_by_label("Door / trigger").click();
    h.run();
    drag(&mut h, (48.0, 64.0), (55.0, 103.0));
    retype(&mut h, "Name", "Thorns");
    add_event(&mut h, 0, "Variables", "Add to a variable");
    click_label(&mut h, "Variable", 0);
    click_label(&mut h, "health", 0); // the menu's
    retype(&mut h, "Add (negative to take away)", "-25");
    let room = scene_by_id(h.state().project(), &garden).unwrap().scene;
    let thorns = room["triggers"].as_object().unwrap().values().find(|t| t["name"] == "Thorns").expect("the thorns").clone();
    let script = thorns["scripts"]["enter"].as_array().expect("its script").clone();
    assert_eq!((script[0]["type"].as_str(), script[0]["var"].as_str()), (Some("var.add"), Some(health.as_str())), "{thorns}");
    shot(&mut h, "hud-03-thorns");

    // 4. The gardener gives 10 points after talking.
    h.get_by_label("Select").click();
    h.run();
    let (gid, g) = room["actors"].as_object().unwrap().iter().next().map(|(k, v)| (k.clone(), v.clone())).unwrap();
    click(&mut h, g["x"].as_f64().unwrap() as f32 + 4.0, g["y"].as_f64().unwrap() as f32 - 4.0);
    add_event(&mut h, 0, "Variables", "Add to a variable");
    click_label(&mut h, "Variable", 0);
    click_label(&mut h, "score", 0);
    retype(&mut h, "Add (negative to take away)", "10");
    let talk = scene_by_id(h.state().project(), &garden).unwrap().scene["actors"][&gid]["scripts"]["interact"].clone();
    let types: Vec<&str> = talk.as_array().unwrap().iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(types, ["text.show", "var.add"], "{talk}");
    assert_eq!(talk[1]["var"], score.as_str());
    shot(&mut h, "hud-04-gardener");

    // 5. Play: through the door, past the thorns to the gardener, and talk.
    let (mut c, b) = console(&h);
    let p = h.state().project().clone();
    c.watch = gc_editor::play::watch_list(&b.map, &p);
    let word = |c: &Console, id: &str| c.read(&c.watch.iter().find(|w| w.id == id).unwrap().clone());
    hold(&mut c, 0, 30);
    assert_eq!((word(&c, &score), word(&c, &lives), word(&c, &health)), (0, 3, 100));
    game_shot(&c, "hud-05-playing");
    walk_to_y(&mut c, 76);
    assert!(through_the_door(&mut c), "through the door");
    hold(&mut c, button::RIGHT, 60);
    assert_eq!(word(&c, &health), 75, "the thorns took 25, at {:?}", player(&c));
    hold(&mut c, button::A, 2);
    hold(&mut c, 0, 10);
    assert!(text_open(&c, &b), "the gardener talks: at {:?}", player(&c));
    hold(&mut c, button::A, 2);
    hold(&mut c, 0, 10);
    assert_eq!(word(&c, &score), 10, "10 points");
    game_shot(&c, "hud-06-scored");
}

/// Two consoles on a cable, as Play two runs them.
struct Two {
    c: [Console; 2],
    link: Option<gc_editor::play::Link>,
    b: gc_studio::Build,
}

impl Two {
    fn new(h: &Harness<App>) -> Two {
        let ((a, b), (c, _)) = (console(h), console(h));
        Two { c: [a, c], link: None, b }
    }

    /// `frames` with each console's buttons held.
    fn hold(&mut self, buttons: [u16; 2], frames: u32) {
        let [a, c] = &mut self.c;
        for _ in 0..frames {
            assert!(gc_editor::play::frame_two(a, c, &mut self.link, buttons[0], buttons[1]));
        }
    }

    /// Console `k` presses `button`, and lets go.
    fn press(&mut self, k: usize, button: u16) {
        let mut b = [0, 0];
        b[k] = button;
        self.hold(b, 4);
        self.hold([0, 0], 20);
    }

    fn both_in(&self, id: &str) -> bool {
        self.c.iter().all(|c| in_scene(c, &self.b, id))
    }

    /// Player `n`'s hitbox, top left: player 1 is actor slot 0, player 2 the last, 15.
    fn at(&self, n: u8) -> (i32, i32) {
        let a = self.b.label("actors").unwrap() + if n == 1 { 0 } else { 15 * 32 };
        (self.c[0].sys.peek(a + 2) as i32, self.c[0].sys.peek(a + 4) as i32)
    }

    /// The console that is player `n` (the consoles settle it as they link).
    fn player(&self, n: u8) -> usize {
        let seat = self.b.label("lk_seat").unwrap();
        self.c.iter().position(|c| c.sys.peek(seat) == n - 1).unwrap()
    }
}

/// Delete an event by its card's menu: the `n`th card from the end.
fn delete_event(h: &mut Harness<App>, from_end: usize) {
    click_label(h, "Event menu", from_end);
    click_label(h, "Delete", 0);
}

/// Duplicate the scene `name` from its right-click menu, and call the copy `new`.
fn duplicate_scene(h: &mut Harness<App>, name: &str, new: &str) -> String {
    h.get_all_by_label(name).next().unwrap().click_secondary(); // the scenes list's
    h.run();
    click_label(h, "Duplicate", 0);
    retype(h, "Name", new);
    scene_named(h, new)
}

/// The types of a scene's On entering events.
fn init_types(h: &Harness<App>, id: &str) -> Vec<String> {
    let s = scene_by_id(h.state().project(), id).unwrap().scene;
    s["scripts"]["init"].as_array().unwrap().iter().map(|e| e["type"].as_str().unwrap().to_owned()).collect()
}

const PRINT: &str = "Text (one line; {$name} shows a variable's value, {$engine.level} the level)";
const PICKED: &str = "The option picked goes in (0 for the first, 1 for the second, and so on)";
const CONDITION: &str = "Condition (0 is false, anything else true)";

/// Tutorial 7, "A game for two players": a title with a menu, a scene that waits for player 2,
/// a race to the gardener, and a winner's screen whose menu is the winner's to answer; played
/// by two consoles on a cable, won by each player in turn.
#[test]
fn tutorial_7_two_players() {
    let mut h = harness();
    let garden = first_game(&mut h, false);

    // 1. Three screens: a title card cut down to its name, and two copies of it.
    h.get_by_label("World").click();
    h.run();
    h.get_by_label("+ Scene").click();
    h.run();
    h.get_by_label("Title card").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    let title = scene_named(&h, "Title");
    assert_eq!(project_json(h.state().project())["start"]["scene"], title.as_str());
    delete_event(&mut h, 4); // Repeat forever, with the four in it after it
    delete_event(&mut h, 1); // When a is pressed, with Go to level 1 in it
    assert_eq!(init_types(&h, &title), ["text.print"]);
    let wait = duplicate_scene(&mut h, "Title", "Two players");
    let winner = duplicate_scene(&mut h, "Title", "Winner");
    assert_eq!(project_json(h.state().project())["start"]["scene"], title.as_str());

    // 2. The title's menu: 1 player goes to Start, 2 players to the wait.
    h.get_all_by_label("Title").next().unwrap().click();
    h.run();
    add_event(&mut h, 0, "Text", "Menu");
    retype(&mut h, "Option 1", "1 player");
    retype(&mut h, "Option 2", "2 players");
    click_label(&mut h, PICKED, 0);
    click_label(&mut h, "+ New variable", 0);
    name_it(&mut h, "choice");
    h.key_press(Key::Enter);
    h.run();
    add_event(&mut h, 0, "Control", "If");
    retype(&mut h, CONDITION, "choice == 1");
    add_event(&mut h, 1, "Scene", "Go to a scene"); // the If's own + Event
    pick(&mut h, "Scene", "Two players");
    add_event(&mut h, 0, "Scene", "Go to a scene");
    pick(&mut h, "Scene", "Start");
    assert_eq!(init_types(&h, &title), ["text.print", "menu", "control.if", "scene.change"]);
    shot(&mut h, "two-01-title");

    // 3. The wait.
    h.get_all_by_label("Two players").next().unwrap().click();
    h.run();
    click_label(&mut h, "Print \"KEY QUEST\" at the middle of row 3", 0);
    retype(&mut h, PRINT, "LINK THE CONSOLES");
    add_event(&mut h, 0, "Text", "Print text");
    retype(&mut h, PRINT, "B: BACK");
    add_event(&mut h, 0, "Link", "Wait for player 2");
    pick(&mut h, "Given up or lost, go to", "Title");
    shot(&mut h, "two-02-wait");
    add_event(&mut h, 0, "Scene", "Go to a scene");
    pick(&mut h, "Scene", "Start");
    assert_eq!(init_types(&h, &wait), ["text.print", "text.print", "link.wait", "scene.change"]);
    let s = scene_by_id(h.state().project(), &wait).unwrap().scene;
    assert_eq!(s["scripts"]["init"][2]["lost"], title.as_str());

    // 4. Play two, in the window: a click on 2 PLAYERS on the left, then on the right.
    h.state_mut().play_two();
    for _ in 0..900 {
        h.step();
        if h.state().console().unwrap().launched() && h.state().console2().unwrap().launched() {
            break;
        }
    }
    let steps = |h: &mut Harness<App>, n: u32| {
        for _ in 0..n {
            h.step();
        }
    };
    steps(&mut h, 60);
    for n in [1, 2] {
        let r = h.get_by_label(&format!("Player {n}'s console's screen (the mouse is the stylus)")).rect();
        let at = r.min + egui::vec2(r.width() / 2.0, r.height() * 102.0 / 160.0); // on 2 PLAYERS
        h.event(Event::PointerMoved(at));
        mouse(&mut h, at, true);
        steps(&mut h, 6);
        mouse(&mut h, at, false);
        steps(&mut h, 20);
    }
    let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    for _ in 0..900 {
        h.step();
        if [h.state().console(), h.state().console2()].into_iter().flatten().all(|c| in_scene(c, &b, "sc_start")) {
            break;
        }
    }
    steps(&mut h, 60);
    let seat = b.label("lk_seat").unwrap();
    for (n, c) in [h.state().console(), h.state().console2()].into_iter().flatten().enumerate() {
        assert!(in_scene(c, &b, "sc_start"), "console {n} is in the first room");
        assert_eq!(c.sys.peek(seat) as usize, n, "the console that waited first is player 1's");
    }
    shot(&mut h, "two-03-playing");
    h.get_by_label("Stop").click();
    h.run();

    // 5. The race: the gardener as far from one player as from the other, and who reached him.
    h.get_all_by_label("Garden").next().unwrap().click();
    h.run();
    let (gid, g) = scene_by_id(h.state().project(), &garden).unwrap().scene["actors"].as_object().unwrap().iter().next().map(|(k, v)| (k.clone(), v.clone())).unwrap();
    drag(&mut h, (g["x"].as_f64().unwrap() as f32, g["y"].as_f64().unwrap() as f32 - 6.0), (40.0, 124.0));
    add_event(&mut h, 0, "Control", "If");
    retype(&mut h, CONDITION, "engine.linked");
    add_event(&mut h, 1, "Variables", "Set a variable");
    click_label(&mut h, "Variable", 0);
    click_label(&mut h, "+ New variable", 0);
    name_it(&mut h, "winner");
    h.key_press(Key::Enter); // done with the name: its field goes, and Becomes moves up
    h.run();
    retype(&mut h, "Becomes", "engine.who");
    add_event(&mut h, 1, "Scene", "Go to a scene");
    pick(&mut h, "Scene", "Winner");
    let a = scene_by_id(h.state().project(), &garden).unwrap().scene["actors"][&gid].clone();
    assert_eq!((a["x"].as_i64(), a["y"].as_i64()), (Some(40), Some(130)), "{a}");
    assert_eq!(a["scripts"]["interact"][1]["then"][0]["value"]["engine"], "who", "{a}");
    shot(&mut h, "two-04-race");

    // 6. The winner's screen: the winner's menu.
    h.get_all_by_label("Winner").next().unwrap().click();
    h.run();
    click_label(&mut h, "Print \"KEY QUEST\" at the middle of row 3", 0);
    retype(&mut h, PRINT, "PLAYER {$winner} WINS!");
    add_event(&mut h, 0, "Control", "If");
    retype(&mut h, CONDITION, "winner == 2");
    add_event(&mut h, 1, "Link", "Whose turn");
    add_event(&mut h, 0, "Text", "Menu");
    retype(&mut h, "Option 1", "Play again");
    retype(&mut h, "Option 2", "Stop");
    pick(&mut h, PICKED, "choice");
    add_event(&mut h, 0, "Control", "If");
    retype(&mut h, CONDITION, "choice == 0");
    add_event(&mut h, 1, "Scene", "Go to a scene");
    pick(&mut h, "Scene", "Start");
    add_event(&mut h, 0, "Link", "Back to one player");
    add_event(&mut h, 0, "Scene", "Go to a scene");
    pick(&mut h, "Scene", "Title");
    assert_eq!(init_types(&h, &winner), ["text.print", "control.if", "menu", "control.if", "link.close", "scene.change"]);
    shot(&mut h, "two-05-winner");
    let build = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(build.warnings.is_empty(), "{:?}", build.warnings);

    // 7. Play two: B gives up the wait; then the race, won by each player in turn.
    let mut t = Two::new(&h);
    t.hold([0, 0], 60);
    assert!(t.both_in(&title));
    t.press(1, button::DOWN);
    t.press(1, button::A);
    t.hold([0, 0], 60);
    assert!(in_scene(&t.c[1], &t.b, &wait));
    t.press(1, button::B);
    t.hold([0, 0], 30);
    assert!(t.both_in(&title), "B: back to the title");
    for k in [0, 1] {
        t.press(k, button::DOWN);
        t.press(k, button::A);
    }
    for _ in 0..900 {
        t.hold([0, 0], 1);
        if t.both_in("sc_start") {
            break;
        }
    }
    t.hold([0, 0], 60);
    assert!(t.both_in("sc_start"), "joined, in the first room");
    assert_eq!(t.player(1), 0, "the first to wait is player 1");
    for n in [1u8, 2] {
        let k = t.player(n);
        let held = |b: u16| if k == 0 { [b, 0] } else { [0, b] };
        // Player `n` through the door: both go.
        t.hold(held(button::UP), 4);
        for _ in 0..300 {
            t.hold(held(button::RIGHT), 1);
            if t.both_in(&garden) {
                break;
            }
        }
        t.hold([0, 0], 60);
        assert!(t.both_in(&garden), "whoever goes through the door takes both");
        if n == 1 {
            game_shot(&t.c[0], "two-06-garden");
        }
        // In line with the gardener, then down to him.
        for _ in 0..60 {
            let d = 35 - t.at(n).0;
            if d.abs() <= 1 {
                break;
            }
            t.hold(held(if d > 0 { button::RIGHT } else { button::LEFT }), 1);
        }
        t.hold(held(button::DOWN), 60);
        t.press(k, button::A);
        assert!(t.c.iter().all(|c| text_open(c, &t.b)), "the gardener's words, on both: player {n} at {:?}", t.at(n));
        t.press(1 - k, button::A);
        assert!(text_open(&t.c[0], &t.b), "the other player can't close them");
        t.press(k, button::A);
        t.hold([0, 0], 30);
        assert!(t.both_in(&winner));
        for c in &t.c {
            assert_eq!(printed_row(c, &t.b, 3), format!("PLAYER {n} WINS!"));
        }
        if n == 2 {
            game_shot(&t.c[1], "two-07-won");
        }
        t.press(1 - k, button::A);
        assert!(t.both_in(&winner), "the menu is the winner's");
        // Player 1 plays again; player 2 stops.
        if n == 2 {
            t.press(k, button::DOWN);
        }
        t.press(k, button::A);
        t.hold([0, 0], 60);
        assert!(t.both_in(if n == 1 { "sc_start" } else { &title }), "after player {n} won");
    }
    // The link is closed: each console is on its own again, and plays alone.
    let state = t.b.label("lk_state").unwrap();
    assert!(t.c.iter().all(|c| c.sys.peek(state) == 0), "one player again");
    t.press(0, button::A);
    t.hold([0, 0], 30);
    assert!(in_scene(&t.c[0], &t.b, "sc_start") && in_scene(&t.c[1], &t.b, &title), "1 player");
}

/// Pick `choice` in the last drop-down labelled `label`.
fn pick(h: &mut Harness<App>, label: &str, choice: &str) {
    click_label(h, label, 0);
    click_label(h, choice, 0);
}

/// Tutorial 8, "Sparks and smoke": the Top-down starter's field with a campfire (a prop) and
/// smoke from it (an emitter started with the scene), thinned where the build warns that it's
/// too much beside the coin's sparkle, and the library's Snowy wood with snow for weather;
/// played: the smoke, the coin, and the snow through the door.
#[test]
fn tutorial_8_sparks_and_smoke() {
    use gc_editor::particles;
    let mut h = harness();
    h.get_by_label("New game...").click();
    h.run();
    retype(&mut h, "What's your game called?", "Winter Camp");
    h.get_by_label("Top-down").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    let field = scene_named(&h, "Grass field");
    h.get_all_by_label("Grass field").next().unwrap().click(); // the scenes list's
    h.run();
    let scene = |h: &Harness<App>, id: &str| scene_by_id(h.state().project(), id).unwrap().scene;
    let warned = |h: &Harness<App>| {
        let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        b.warnings.iter().filter(|w| w.message.contains("particle")).map(|w| w.message.clone()).collect::<Vec<_>>()
    };
    assert_eq!(warned(&h), [""; 0], "the starter's sparkle fits");

    // 2. A campfire, and smoke from it.
    h.get_by_label("Props").click();
    h.run();
    click_label(&mut h, "Campfire, in the library", 0);
    click(&mut h, 60.0, 124.0);
    assert_eq!(scene(&h, &field)["props"].as_array().map_or(0, |a| a.len()), 1);
    h.get_by_label("Select").click();
    h.run();
    click(&mut h, 100.0, 60.0); // nothing there: the scene's own settings
    add_event(&mut h, 0, "Particles", "Start emitter");
    pick(&mut h, "Effect", "Smoke");
    click_label(&mut h, "at a place", 0);
    retype(&mut h, "x", "60");
    retype(&mut h, "y", "116");
    shot(&mut h, "sparks-01-smoke");
    let init = scene(&h, &field)["scripts"]["init"].clone();
    let e = init.as_array().unwrap().iter().find(|e| e["type"] == "particles.emit").expect("the event").clone();
    assert_eq!((e["x"].as_i64(), e["y"].as_i64()), (Some(60), Some(116)));
    let smoke = e["effect"].as_str().unwrap().to_owned();
    assert_eq!(particles::name(h.state().project(), &smoke), "Smoke");

    // 3. Too much beside the coin's sparkle, the build says; thinner, watched over the field.
    assert_eq!(warned(&h).len(), 1, "{:?}", warned(&h));
    click_label(&mut h, "Smoke", 0);
    assert_eq!(h.state().view(), format!("particles:{smoke}"));
    h.run_steps(60);
    retype(&mut h, "A burst every", "24");
    h.key_press(Key::Enter);
    h.run_steps(60);
    assert_eq!(particles::load(h.state().project(), &smoke).unwrap().every, 24);
    assert!(warned(&h).is_empty(), "{:?}", warned(&h));
    shot(&mut h, "sparks-02-thinner");

    // 4. The coin's sparkle: an event of its On collect.
    h.get_all_by_label("Grass field").next().unwrap().scroll_to_me(); // the scenes list's
    h.run();
    h.get_all_by_label("Grass field").next().unwrap().click();
    h.run();
    click(&mut h, 160.0, 96.0);
    assert!(h.query_by_label("Burst of Sparkle at this actor").is_some(), "the coin's script");
    shot(&mut h, "sparks-03-coin");

    // 5. The snowy wood through a door, with snow.
    h.get_by_label("Door / trigger").click();
    h.run();
    drag(&mut h, (192.0, 64.0), (199.0, 95.0));
    h.get_by_label("Leads to").click();
    h.run();
    click_label(&mut h, "Snowy wood", 0);
    let wood = scene_named(&h, "Snowy wood");
    h.get_all_by_label("Snowy wood").next().unwrap().click();
    h.run();
    assert_eq!(h.state().view(), format!("scene:{wood}"));
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Weather").click();
    h.run();
    shot(&mut h, "sparks-04-weather");
    click_label(&mut h, "Snow", 0);
    assert_eq!(particles::name(h.state().project(), scene(&h, &wood)["weather"].as_str().unwrap()), "Snow");
    assert!(warned(&h).is_empty(), "{:?}", warned(&h));

    // 6. Play: the smoke, the coin's sparkle, and the snow through the door.
    let (mut c, b) = console(&h);
    let alive = |c: &Console| c.sys.peek(b.label("pa_alive").unwrap());
    hold(&mut c, 0, 90);
    assert!((1..=2).contains(&alive(&c)), "smoke: {}", alive(&c));
    walk_to_y(&mut c, 94);
    let mut most = 0;
    for _ in 0..90 {
        hold(&mut c, button::RIGHT, 1);
        most = most.max(alive(&c));
        if most >= 5 {
            break;
        }
    }
    game_shot(&c, "sparks-05-playing");
    assert!(most >= 5, "the coin sparkles: {most}, the player at {:?}", player(&c));
    walk_to_y(&mut c, 76);
    assert!(through_the_door(&mut c), "through the door");
    assert!(in_scene(&c, &b, &wood));
    hold(&mut c, 0, 300);
    assert!(alive(&c) >= 4, "snow: {}", alive(&c));
    game_shot(&c, "sparks-06-snow");
}

/// The `n`th block of code on a page of the book, so what's typed is what the page says.
fn page_code(page: &str, n: usize) -> String {
    let md = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/src").join(page)).unwrap().replace("\r\n", "\n");
    md.split("```").nth(2 * n + 1).unwrap().trim_start_matches('\n').to_owned()
}

/// A code file made with the + beside Code, `text` typed over what it starts with.
fn code_file(h: &mut Harness<App>, name: &str, text: &str) {
    h.get_by_label("New code file").click();
    h.run();
    retype(h, "Its name:", name);
    h.get_by_label("Create").click();
    h.run();
    h.ctx.memory_mut(|m| m.request_focus(gc_editor::code_ui::CodeUi::field()));
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Paste(text.to_owned()));
    h.run();
    assert_eq!(gc_project::code::text(h.state().project(), &format!("asm/{name}.s")).unwrap(), text);
}

#[test]
fn tutorial_9_your_own_assembly() {
    const PAGE: &str = "tutorials/your-own-assembly.md";
    let mut h = harness();
    let garden = first_game(&mut h, false);

    // 1. The dice.
    code_file(&mut h, "dice", &page_code(PAGE, 0));
    h.state_mut().go_to_line("asm/dice.s", 6);
    h.run();
    shot(&mut h, "asm-01-dice");
    assert!(h.state().build_result().unwrap().is_ok(), "{:?}", h.state().build_result().unwrap().as_ref().err().map(|f| &f.errors));

    // 2. The old man rolls them.
    h.get_all_by_label("Garden").next().unwrap().click();
    h.run();
    click(&mut h, 74.0, 80.0);
    add_event(&mut h, 0, "Other", "Call routine");
    for (n, v) in [("ARG0", "3"), ("ARG1", "6")] {
        click_label(&mut h, "Pass it a number", 0);
        retype(&mut h, n, v);
    }
    click_label(&mut h, "Keep what it returns", 0);
    click_label(&mut h, "In the variable", 0);
    click_label(&mut h, "+ New variable", 0);
    name_it(&mut h, "luck");
    shot(&mut h, "asm-02-call");
    add_event(&mut h, 0, "Text", "Show text");
    retype(&mut h, "Text (a blank line starts a new box)", "You rolled {$luck}.");
    let p = h.state().project().clone();
    let talk = scene_by_id(&p, &garden).unwrap().scene["actors"].as_object().unwrap().values().next().unwrap()["scripts"]["interact"].clone();
    let luck = talk[1]["var"].as_str().expect("luck").to_owned();
    assert_eq!((talk[1]["routine"].as_str(), &talk[1]["args"]), (Some("roll"), &serde_json::json!([3, 6])), "{talk}");
    assert!(talk[2]["pages"][0].as_str().unwrap().contains(&luck), "{talk}");
    let (mut c, b) = console(&h);
    c.watch = gc_editor::play::watch_list(&b.map, &p);
    let word = |c: &Console| c.read(&c.watch.iter().find(|w| w.id == luck).unwrap().clone());
    hold(&mut c, 0, 30);
    walk_to_y(&mut c, 76);
    assert!(through_the_door(&mut c), "through the door");
    hold(&mut c, button::RIGHT, 60);
    let mut rolls = std::collections::BTreeSet::new();
    for n in 0..12 {
        hold(&mut c, button::A, 2);
        hold(&mut c, 0, 10);
        assert!(text_open(&c, &b), "he talks");
        hold(&mut c, button::A, 2);
        hold(&mut c, 0, 12 + n);
        assert!((3..=18).contains(&word(&c)), "three dice: {}", word(&c));
        rolls.insert(word(&c));
        if n == 0 {
            hold(&mut c, 0, 60);
            game_shot(&c, "asm-03-rolled");
        }
        hold(&mut c, button::A, 2);
        hold(&mut c, 0, 10);
        assert!(!text_open(&c, &b), "and stops");
    }
    assert!(rolls.len() >= 4, "not the same each time: {rolls:?}");

    // 3. The echo.
    h.get_all_by_label("Start").next().unwrap().click();
    h.run();
    h.get_by_label("New actor").click();
    h.run();
    retype(&mut h, "Name", "Echo");
    click_label(&mut h, "Solid: the player can't walk through it", 0);
    code_file(&mut h, "echo", &page_code(PAGE, 1));
    h.get_all_by_label("Start").next().unwrap().click();
    h.run();
    h.key_press(Key::Escape);
    h.run();
    click(&mut h, 40.0, 130.0);
    for (hook, routine) in [("Scene starts", "begin"), ("Every tick", "follow")] {
        let all: Vec<_> = h.get_all_by_role_and_label(egui::Role::ComboBox, hook).collect();
        all.last().unwrap().scroll_to_me();
        h.run();
        h.get_by_role_and_label(egui::Role::ComboBox, hook).click();
        h.run();
        click_label(&mut h, routine, 0);
    }
    shot(&mut h, "asm-04-hooks");
    let start = scene_named(&h, "Start");
    assert_eq!(scene_by_id(h.state().project(), &start).unwrap().scene["assembly"], serde_json::json!({ "sceneStart": "begin", "tick": "follow" }));
    let (mut c, _) = console(&h);
    let echo = |c: &Console| (c.sys.peek(0xE122) as i32, c.sys.peek(0xE124) as i32);
    hold(&mut c, 0, 40);
    assert_eq!(echo(&c), player(&c), "both stand still");
    let from = player(&c);
    c.sys.input_mut().buttons = button::RIGHT;
    let mut been = vec![];
    for _ in 0..60 {
        c.frame();
        been.push(player(&c));
    }
    assert!(player(&c).0 > from.0 + 30, "the player walks");
    let late = been.iter().rposition(|p| *p == echo(&c)).expect("where the player has been");
    let ticks = been.len() - 1 - late;
    assert!((28..=32).contains(&ticks), "half a second behind: {ticks}");
    game_shot(&c, "asm-05-echo");

    // 4. A stop.
    h.get_by_label("echo").click();
    h.run();
    let text = page_code(PAGE, 1);
    let line = 1 + text.lines().position(|l| l.starts_with("follow:")).unwrap();
    h.state_mut().go_to_line("asm/echo.s", line);
    h.run();
    h.get_by_label(&format!("Stop at line {line}")).click();
    h.run();
    h.state_mut().without_speakers();
    h.get_by_label("Play").click();
    for _ in 0..400 {
        h.step();
        if h.state().console().is_some_and(|c| c.code.stopped.is_some()) {
            break;
        }
    }
    h.step();
    assert_eq!(h.state().console().unwrap().code.stopped, Some(("asm/echo.s".into(), line)));
    shot(&mut h, "asm-06-stopped");
    if let Some(dir) = std::env::var_os("GCS_SAVE_TUTORIAL") {
        for (f, d) in h.state().project().files.iter() {
            let to = std::path::Path::new(&dir).join(f);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::write(to, d.as_slice()).unwrap();
        }
    }
}
