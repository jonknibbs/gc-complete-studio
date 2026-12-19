//! The HUD in the editor so far (phase 27, milestone 3): Show the HUD and Hide the HUD, named
//! in a script's list, offering the elements of the game's HUD and the scenes' own, and
//! built; and the status bar's HUD meter, there only when the game has a HUD.

use std::path::{Path, PathBuf};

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
    assert!(h.query_by_label("HUD").is_none(), "no HUD, no meter");
    drop(h);
    let with = Copy::new("with", &with_hud(&demo()));
    let h = with.built();
    let u = *h.state().usage().unwrap();
    // Two elements of 16; the bar's 13 bytes of 144.
    assert_eq!((u.hud_elements, u.hud_bytes), (2, 13));
    assert!(h.query_by_label("HUD").is_some(), "the HUD meter");
    assert!(h.query_all_by_label("13%").next().is_some(), "13% beside it (2 of 16 elements, the fuller)");
}
