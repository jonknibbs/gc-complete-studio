//! The game's own assembly in the window (phase 15): a file made, typed in, renamed and
//! deleted; its lines' numbers, problems and what they cost; going to a definition and the
//! uses; Call routine and the engine's hooks picked; and Play stopping at a line.

use std::path::{Path, PathBuf};

use egui::{Event, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::code_ui::CodeUi;
use gc_editor::model;
use gc_project::code;

use crate::RENDER;

struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (a, b) = (e.path(), to.join(e.file_name()));
        if a.is_dir() { copy_dir(&a, &b) } else { std::fs::copy(a, b).map(|_| ()).unwrap() }
    }
}

const OWN: &str = "; Gold for the player.
        .data
extra:  .ds 2
        .program

count:  movw rr0, VAR_v_talks
.again: addw rr0, #1
        movw extra, rr0
        ret

twice:  movw rr0, ARG0
        call count
        ret
";

/// The demo with a file of its own assembly, open in the code view.
fn open(name: &str, files: &[(&str, &str)]) -> (Harness<'static, App>, Place) {
    let base = std::env::temp_dir().join(format!("gcstudio-code-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("game");
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo"), &dir);
    if !files.is_empty() {
        std::fs::create_dir_all(dir.join("asm")).unwrap();
    }
    for (f, t) in files {
        std::fs::write(dir.join("asm").join(f), t).unwrap();
    }
    let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(move |_| {
        let mut a = App::new(Some(dir));
        a.without_speakers();
        a
    });
    built(&mut h);
    (h, Place(base))
}

fn built(h: &mut Harness<App>) {
    for _ in 0..600 {
        h.step();
        if h.state().up_to_date() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(h.state().up_to_date(), "built");
    h.run();
}

fn shot(h: &mut Harness<App>, name: &str) {
    let _one = RENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-code-{name}.png")));
    }
}

fn text(h: &Harness<App>, file: &str) -> String {
    code::text(h.state().project(), file).unwrap()
}

fn cursor(h: &Harness<App>) -> (usize, usize) {
    h.state().code_ui().unwrap().cursor
}

fn type_in(h: &mut Harness<App>, t: &str) {
    h.event(Event::Text(t.to_owned()));
    h.run();
}

#[test]
fn a_file_is_made_typed_in_renamed_and_deleted() {
    let (mut h, _p) = open("made", &[]);
    h.get_by_label("New code file").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    assert_eq!(h.state().view(), "code:asm/routines.s");
    built(&mut h);
    assert!(h.state().build_result().unwrap().is_ok(), "the file it starts with builds");
    // Typing goes in the file; the same line's typing is one step of Undo.
    h.state_mut().go_to_line("asm/routines.s", 1);
    h.run();
    type_in(&mut h, "; Mine");
    type_in(&mut h, " now. ");
    assert!(text(&h, "asm/routines.s").starts_with("; Mine now. ; Called by"), "{}", text(&h, "asm/routines.s"));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert!(text(&h, "asm/routines.s").starts_with("; Called by"));
    type_in(&mut h, "x");
    assert!(text(&h, "asm/routines.s").contains('x'), "the text keeps the keyboard after Undo");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    // A name put in from the side.
    h.state_mut().go_to_line("asm/routines.s", 2);
    h.run();
    h.get_by_label("api_random").click();
    h.run();
    assert_eq!(text(&h, "asm/routines.s").lines().nth(1).unwrap(), "api_random;");
    // Deleted, and back.
    h.get_all_by_label("Delete").next().unwrap().click();
    h.run();
    assert!(code::files(h.state().project()).is_empty());
    assert_eq!(h.state().view(), "world");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(code::files(h.state().project()), ["asm/routines.s"]);
}

#[test]
fn a_line_says_what_it_became_and_its_names() {
    let (mut h, _p) = open("line", &[("own.s", OWN)]);
    h.state_mut().go_to_line("asm/own.s", 12);
    built(&mut h);
    assert!(h.state().build_result().unwrap().is_ok(), "{:?}", h.state().build_result().unwrap().as_ref().err().map(|f| &f.errors));
    assert!(h.query_by_label("Line 12").is_some());
    let cost = h.query_all_by_label_contains(" cycles").next().is_some();
    assert!(cost, "what the call costs");
    shot(&mut h, "line");
    // On to the name in the call: its definition and its uses.
    h.key_press(Key::End);
    h.run();
    assert_eq!(cursor(&h), (11, 18));
    h.key_press_modifiers(Modifiers::SHIFT, Key::F12);
    h.run();
    let uses: Vec<usize> = h.state().code_ui().unwrap().found.as_ref().unwrap().1.iter().map(|u| u.1).collect();
    assert_eq!(uses, [6, 12]);
    shot(&mut h, "uses");
    h.key_press(Key::F12);
    h.run();
    assert_eq!(cursor(&h).0, 5);
    // F9 and a click on its number both say where Play stops.
    h.key_press(Key::F9);
    h.run();
    assert!(h.query_by_label("Stops at line 6").is_some());
    h.get_by_label("Stops at line 6").click();
    h.run();
    assert!(h.query_by_label("Stops at line 6").is_none());
}

#[test]
fn a_problem_is_on_its_line_and_the_panel_goes_there() {
    let (mut h, _p) = open("problem", &[("a.s", "a: ret\n"), ("own.s", &OWN.replace("ret\n\ntwice", "rte\n\ntwice"))]);
    let f = h.state().build_result().unwrap().as_ref().err().expect("it stops the build").errors.clone();
    assert_eq!((f[0].file.as_str(), &f[0].message[..7]), ("asm/own.s", "line 9:"));
    h.get_by_label("1 problem").click();
    h.run();
    h.get_by_label("asm/own.s, line 9").click();
    h.run();
    assert_eq!((h.state().view().as_str(), cursor(&h).0), ("code:asm/own.s", 8));
    shot(&mut h, "problem");
}

#[test]
fn an_event_and_the_engine_call_routines() {
    let (mut h, _p) = open("calls", &[("own.s", OWN)]);
    h.get_by_label("Game settings").click();
    h.run();
    let row = h.get_by_label("Every tick");
    row.scroll_to_me();
    h.run();
    h.get_by_role_and_label(egui::Role::ComboBox, "Every tick").click();
    h.run();
    h.get_by_label("count").click();
    h.run();
    assert_eq!(code::hook(h.state().project(), None, "tick").as_deref(), Some("count"));
    shot(&mut h, "hooks");
    // The event's form: its argument typed, and the result kept.
    let p = h.state().project().clone();
    let sc = model::scenes(&p).into_iter().next().unwrap();
    let id = sc.id().to_owned();
    let q = model::update_scene(&p, &id, |s| {
        s["scripts"]["init"] = serde_json::json!([{ "id": "e_asm", "type": "asm.call", "routine": "count" }]);
    });
    h.state_mut().apply(q);
    h.get_all_by_label(sc.name()).next().unwrap().click();
    h.run();
    h.get_by_label_contains("routine count()").click();
    h.run();
    h.get_by_label("Pass it a number").scroll_to_me();
    h.run();
    h.get_by_label("Pass it a number").click();
    h.run();
    h.get_by_label("Keep what it returns").click();
    h.run();
    shot(&mut h, "event");
    let e = model::find_event(h.state().project(), "e_asm").unwrap().0;
    assert_eq!(e["args"], serde_json::json!([0]));
    assert!(e["var"].as_str().is_some_and(|v| !v.is_empty()));
    built(&mut h);
    assert!(h.state().build_result().unwrap().is_ok());
}

#[test]
fn play_stops_at_a_line() {
    let (mut h, _p) = open("play", &[("own.s", OWN)]);
    let p = code::set_hook(h.state().project(), None, "tick", Some("count"));
    h.state_mut().apply(p);
    h.state_mut().go_to_line("asm/own.s", 7);
    h.run();
    h.key_press(Key::F9);
    h.run();
    h.key_press(Key::F5);
    h.step();
    for _ in 0..300 {
        h.step();
        if h.state().console().is_some_and(|c| c.code.stopped.is_some()) {
            break;
        }
    }
    h.step();
    assert_eq!(h.state().console().unwrap().code.stopped, Some(("asm/own.s".into(), 7)));
    shot(&mut h, "stopped");
    h.get_by_label("Next line").click();
    (0..4).for_each(|_| h.step());
    assert_eq!(h.state().console().unwrap().code.stopped, Some(("asm/own.s".into(), 8)));
    // Its link goes back to the code, at the line.
    h.get_by_label("asm/own.s, line 8").click();
    (0..4).for_each(|_| h.step());
    h.run();
    assert_eq!((h.state().view().as_str(), cursor(&h).0), ("code:asm/own.s", 7));
    let _ = CodeUi::field();
}
