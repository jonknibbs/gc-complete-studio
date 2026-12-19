//! The HUD's text and numbers (phase 27, milestone 1; docs/engine.md, HUD): in a band at the
//! top or bottom of the screen that the world isn't drawn in, or over the scene. Played in the
//! emulator and compared with `gc_studio::engine::hud_onto` and the background at each page's
//! camera, pixel for pixel: numbers drawn again as they change, on both pages; the band kept
//! while the camera scrolls, under the text box and under a menu; over the scene, kept as an
//! actor walks through it; a scene's own HUD, or none; and the compiler's errors. Runs under
//! the console's BIOS when its dumps are found, otherwise the open BIOS.

mod common;

use gc_core::button;
use gc_studio::hud::{self, Hud, Record};
use gc_studio::image::{Pens, encode_png};
use gc_studio::json::Value;
use gc_studio::project::N;
use gc_studio::{Build, MemFiles};

const W: usize = 200;
const H: usize = 160;
const ACTORS: u16 = 0xE100;
const VARS: u16 = 0xE500;

/// The background: diagonal stripes of all four shades, so a picture drawn a row or a column
/// out of place shows.
fn background(w: usize, h: usize) -> Pens {
    Pens { w, h, px: (0..w * h).map(|i| (((i % w) / 8 + (i / w) / 6) % 4) as u8).collect() }
}

/// A scene: its id, type, background size, its own fields and its init events.
type Scene<'a> = (&'a str, &'a str, (usize, usize), &'a str, &'a str);

/// A project with these variables (all numbers), `hud` in project.json (or none), and scenes
/// (id, type, background size, the scene's own fields, init events); the first is the start,
/// the player at 100, 80.
fn project(vars: &[&str], game_hud: Option<&str>, scenes: &[Scene]) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: Vec<u8>| {
        f.0.insert(path.to_owned(), data);
    };
    let vars: Vec<String> = vars.iter().map(|v| format!(r#""{v}": {{ "name": "{v}", "kind": "number" }}"#)).collect();
    let hud = game_hud.map_or(String::new(), |h| format!(r#", "hud": {h}"#));
    put(
        "project.json",
        format!(
            r#"{{ "format": "gcs-project", "version": 1,
  "cart": {{ "name": "HUD", "programId": "0C27" }},
  "start": {{ "scene": "{}", "x": 100, "y": 80 }},
  "player": {{ "sprite": "sp_box", "speed": 2 }},
  "variables": {{ {} }}{hud} }}"#,
            scenes[0].0,
            vars.join(", ")
        )
        .into_bytes(),
    );
    for (id, kind, (w, h), fields, init) in scenes {
        let bg = format!("bg_{w}x{h}");
        put(
            &format!("scenes/{id}.json"),
            format!(
                r#"{{ "format": "gcs-scene", "version": 1, "id": "{id}", "name": "{id}", "type": "{kind}", "background": "{bg}"
                     {fields}, "scripts": {{ "init": [ {init} ] }} }}"#
            )
            .into_bytes(),
        );
        put(&format!("backgrounds/{bg}.json"), format!(r#"{{ "format": "gcs-background", "version": 1, "id": "{bg}", "name": "{bg}", "source": "backgrounds/{bg}.png" }}"#).into_bytes());
        put(&format!("backgrounds/{bg}.png"), encode_png(&background(*w, *h), false));
    }
    put("sprites/box.png", encode_png(&Pens { w: 8, h: 8, px: vec![1; 64] }, true));
    put(
        "sprites/box.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
              "hitbox": { "x": -4, "y": -4, "w": 8, "h": 4 },
              "animations": { "idle": { "facings": { "all": [
                { "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 4, "y": 8 }, "duration": 255 } ] } } } }"#
            .to_vec(),
    );
    f
}

struct Console {
    sys: gc_core::System,
    map: Value,
    b: Build,
}

impl Console {
    fn play(f: &MemFiles) -> Console {
        let b = common::compiled(f);
        let sys = common::launch(&b.rom, |_| {});
        let mut c = Console { sys, map: gc_studio::json::parse(&b.map).unwrap(), b };
        c.frames(30);
        c
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.sys.run_frame();
        }
    }

    fn press(&mut self, buttons: u16) {
        self.sys.input_mut().buttons = buttons;
        self.frames(3);
        self.sys.input_mut().buttons = 0;
        self.frames(10);
    }

    fn label(&self, name: &str) -> u16 {
        self.b.label(name).unwrap_or_else(|| panic!("no {name}"))
    }

    fn byte(&self, name: &str) -> u8 {
        self.sys.peek(self.label(name))
    }

    fn word(&self, a: u16) -> u16 {
        u16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }

    fn var(&self, id: &str) -> i16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap_or_else(|| panic!("{id} in the map"));
        let Some(Value::Str(a)) = v.get("address") else { panic!() };
        self.word(u16::from_str_radix(a, 16).unwrap()) as i16
    }

    /// A variable's index in `vars`, as the compiler gave it.
    fn index(&self, id: &str) -> Result<u8, String> {
        let v = self.map.get("variables").and_then(|v| v.get(id)).ok_or(format!("no variable {id}"))?;
        let Some(Value::Str(a)) = v.get("address") else { panic!() };
        Ok(((u16::from_str_radix(a, 16).unwrap() - VARS) / 2) as u8)
    }

    /// The HUD `json` as the engine keeps it.
    fn records(&self, json: &str) -> (Hud, Vec<Record>) {
        let v = gc_studio::json::parse(json).unwrap();
        let h = hud::parse(&N::root(&v), true).unwrap();
        let recs = hud::records(&h, &|id| self.index(id)).unwrap();
        (h, recs)
    }

    /// The VRAM page the LCD shows.
    fn shown(&self) -> u16 {
        (self.sys.peek(gc_core::regs::LCDC) >> 6 & 1) as u16
    }

    /// Whether the page the LCD shows holds `bg` in the view at that page's camera (except
    /// under the player's rectangle on it) and the HUD `h` over it, as `hud_onto` draws it with
    /// the variables' values now; the first difference if it doesn't. VRAM's pens, not the
    /// LCD's shades.
    fn shows(&self, h: Option<&(Hud, Vec<Record>)>, bg: &Pens) -> Result<(), String> {
        self.shows_then(h, bg, None)
    }

    /// The pen at x, y on the page the LCD shows.
    fn pen(&self, x: usize, y: usize) -> u8 {
        self.sys.bus().vram()[0x2000 * self.shown() as usize + 40 * x + y / 4] >> (6 - 2 * (y % 4)) & 3
    }

    /// `shows`, or the same with variable `lag` one less: a value that goes up each few ticks
    /// may have changed since the page was drawn.
    fn shows_then(&self, h: Option<&(Hud, Vec<Record>)>, bg: &Pens, lag: Option<&str>) -> Result<(), String> {
        let now = self.shows_at(h, bg, None);
        match lag {
            Some(v) if now.is_err() => self.shows_at(h, bg, Some(self.index(v).unwrap())),
            _ => now,
        }
    }

    fn shows_at(&self, h: Option<&(Hud, Vec<Record>)>, bg: &Pens, lag: Option<u8>) -> Result<(), String> {
        let page = self.shown();
        let pen = |x: usize, y: usize| self.pen(x, y);
        let (y0, vh) = (self.byte("view_y0") as usize, self.byte("view_h") as usize);
        let cam = self.label("page_cam") + 4 * page;
        let (cx, cy) = (self.word(cam), self.word(cam + 2));
        let mut want = Pens::new(W, H);
        let mut check = vec![false; W * H];
        for y in y0..y0 + vh {
            for x in 0..W {
                let (wx, wy) = (cx as usize + x, cy.wrapping_add(y as u16) as usize);
                want.px[y * W + x] = bg.px[wy * bg.w + wx];
                check[y * W + x] = true;
            }
        }
        if let Some((h, recs)) = h {
            gc_studio::engine::hud_onto(&mut want, h, recs, &|i| self.word(VARS + 2 * i as u16) as i16 - (lag == Some(i)) as i16);
            if h.place != hud::Place::Over {
                let b0 = hud::band_y0(h) as usize;
                check[b0 * W..(b0 + h.height as usize) * W].fill(true);
            }
        }
        let rect = ACTORS + 6 + 4 * page;
        let (rx, ry, rw, rh) = (self.sys.peek(rect) as usize, self.sys.peek(rect + 1) as usize, self.sys.peek(rect + 2) as usize, self.sys.peek(rect + 3) as usize);
        let bad = (0..W * H).find(|&i| {
            let (x, y) = (i % W, i / W);
            let player = rw > 0 && (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y);
            check[i] && !player && pen(x, y) != want.px[i]
        });
        match bad {
            None => Ok(()),
            Some(i) => Err(format!("page {page} (camera {cx}, {cy}): at {}, {} the pen is {}, not {}", i % W, i / W, pen(i % W, i / W), want.px[i])),
        }
    }

    /// `shows` on the page shown, then on the other once it is.
    fn shows_both(&mut self, h: Option<&(Hud, Vec<Record>)>, bg: &Pens, what: &str) {
        let first = self.shown();
        for f in 0..2 {
            self.shows(h, bg).unwrap_or_else(|e| {
                self.shot(what);
                panic!("{what}, page {f}: {e}")
            });
            for _ in 0..6 {
                self.frames(1);
                if self.shown() != first {
                    break;
                }
            }
        }
    }

    fn shot(&self, name: &str) {
        let path = std::env::temp_dir().join(format!("gcs-hud-{name}.png"));
        std::fs::write(path, gc_host::png::encode_rgba(200, 160, &self.sys.framebuffer_rgba())).unwrap();
    }
}

/// A band at the top: the score in words with a value, lives padded with spaces, a time
/// padded with zeros, and a hidden number.
const TOP: &str = r#"{ "place": "top", "height": 16, "paper": 1, "elements": [
  { "id": "score", "kind": "text", "text": "Score {$v_score}", "x": 2, "y": 4 },
  { "id": "lives", "kind": "number", "var": "v_lives", "digits": 3, "pad": "space", "x": 100, "y": 4, "ink": "light" },
  { "id": "time", "kind": "number", "var": "v_time", "digits": 4, "x": 150, "y": 4 },
  { "id": "secret", "kind": "number", "var": "v_time", "digits": 2, "x": 186, "y": 4, "shown": false }
] }"#;

const VARS_USED: &[&str] = &["v_score", "v_lives", "v_time", "v_done"];

#[test]
fn a_band_at_the_top_keeps_its_numbers_up_to_date() {
    let init = r#"
      { "id": "i1", "type": "var.set", "var": "v_score", "value": 120 },
      { "id": "i2", "type": "var.set", "var": "v_lives", "value": 3 },
      { "id": "i3", "type": "var.set", "var": "v_time", "value": 75 },
      { "id": "i4", "type": "control.wait", "ticks": 60 },
      { "id": "i5", "type": "var.add", "var": "v_score", "value": 1005 },
      { "id": "i6", "type": "var.set", "var": "v_lives", "value": -12 },
      { "id": "i7", "type": "var.set", "var": "v_time", "value": 9 },
      { "id": "i8", "type": "var.set", "var": "v_done", "value": 1 }"#;
    let f = project(VARS_USED, Some(TOP), &[("sc_a", "topdown", (400, 320), "", init)]);
    let mut c = Console::play(&f);
    let h = c.records(TOP);
    let bg = background(400, 320);
    assert_eq!((c.byte("view_y0"), c.byte("view_h")), (16, 144), "the view is below the band");
    assert_eq!(c.var("v_done"), 0);
    c.shows_both(Some(&h), &bg, "top");
    c.shot("top");
    c.frames(60);
    assert_eq!(c.var("v_done"), 1);
    c.shows_both(Some(&h), &bg, "top-changed");
    c.shot("top-changed");
}

#[test]
fn the_band_stays_while_the_camera_scrolls() {
    let init = r#"{ "id": "i1", "type": "var.set", "var": "v_score", "value": 5 }"#;
    let f = project(VARS_USED, Some(TOP), &[("sc_a", "topdown", (400, 320), "", init)]);
    let mut c = Console::play(&f);
    let h = c.records(TOP);
    let bg = background(400, 320);
    // Down and right to the scene's far corner, every frame checked, then back up.
    c.sys.input_mut().buttons = button::RIGHT | button::DOWN;
    for i in 0..150 {
        c.frames(1);
        c.shows(Some(&h), &bg).unwrap_or_else(|e| {
            c.shot("scroll");
            panic!("frame {i} going down: {e}")
        });
    }
    let cam = c.label("cam_y");
    assert_eq!(c.word(cam), 320 - 144 - 16, "the camera reaches the scene's bottom, the view's height above it, less the band");
    c.sys.input_mut().buttons = button::UP;
    for i in 0..150 {
        c.frames(1);
        c.shows(Some(&h), &bg).unwrap_or_else(|e| panic!("frame {i} going up: {e}"));
    }
    assert_eq!(c.word(cam), (-16i16) as u16, "at the scene's top the screen's top row is above the world by the band");
    c.sys.input_mut().buttons = 0;
}

/// A band at the bottom.
const BOTTOM: &str = r#"{ "place": "bottom", "height": 8, "paper": 3, "elements": [
  { "id": "score", "kind": "number", "var": "v_score", "digits": 5, "x": 0, "y": 0, "ink": "light" },
  { "id": "name", "kind": "text", "text": "the far end", "x": 120, "y": 0, "ink": "light" }
] }"#;

#[test]
fn a_band_at_the_bottom_comes_back_after_the_text_box() {
    let init = r#"
      { "id": "i1", "type": "var.set", "var": "v_score", "value": 42 },
      { "id": "i2", "type": "control.wait", "ticks": 30 },
      { "id": "i3", "type": "text.show", "pages": ["Hello"] },
      { "id": "i4", "type": "var.set", "var": "v_score", "value": 43 },
      { "id": "i5", "type": "var.set", "var": "v_done", "value": 1 }"#;
    let f = project(VARS_USED, Some(BOTTOM), &[("sc_a", "topdown", (200, 160), "", init)]);
    let mut c = Console::play(&f);
    let h = c.records(BOTTOM);
    let bg = background(200, 160);
    assert_eq!((c.byte("view_y0"), c.byte("view_h")), (0, 152));
    c.shows_both(Some(&h), &bg, "bottom");
    c.frames(40);
    for (x, y) in [(100, 155), (3, 150), (50, 157)] {
        assert_eq!(c.pen(x, y), gc_studio::engine::textbox_pixel(x, y - 108), "the box covers the band at {x}, {y}");
    }
    c.shot("bottom-box");
    c.press(button::A);
    assert_eq!(c.var("v_done"), 1, "the box closed");
    c.frames(5);
    c.shows_both(Some(&h), &bg, "bottom-after-box");
}

#[test]
fn a_menu_over_the_band_leaves_it_whole() {
    // A menu, then a pause menu (the game holds still), each printed over the band.
    let init = r#"
      { "id": "i1", "type": "var.set", "var": "v_score", "value": 77 },
      { "id": "m1", "type": "menu", "options": [ "Go on", "Stop" ], "column": 0, "row": 0, "var": "v_lives" },
      { "id": "i2", "type": "var.set", "var": "v_done", "value": 1 },
      { "id": "i3", "type": "var.set", "var": "v_score", "value": 78 },
      { "id": "w1", "type": "control.wait", "ticks": 40 },
      { "id": "m2", "type": "menu", "options": [ "Resume", "Quit" ], "column": 10, "row": 0, "var": "v_lives", "pause": true },
      { "id": "i4", "type": "var.set", "var": "v_done", "value": 2 }"#;
    let f = project(VARS_USED, Some(TOP), &[("sc_a", "topdown", (400, 320), "", init)]);
    let mut c = Console::play(&f);
    let h = c.records(TOP);
    let bg = background(400, 320);
    for (done, what) in [(1, "menu"), (2, "pause-menu")] {
        c.frames(30);
        assert!(c.shows(Some(&h), &bg).is_err(), "the {what} shows over the band");
        c.shot(what);
        c.press(button::A);
        assert_eq!(c.var("v_done"), done, "the {what} closed");
        c.frames(5);
        c.shows_both(Some(&h), &bg, what);
    }
}

/// Over the scene, where the player walks.
const OVER: &str = r#"{ "place": "over", "elements": [
  { "id": "score", "kind": "text", "text": "Score {$v_score}", "x": 60, "y": 60 },
  { "id": "time", "kind": "number", "var": "v_time", "digits": 3, "pad": "space", "x": 60, "y": 70, "ink": "light" }
] }"#;

#[test]
fn over_the_scene_it_is_kept_as_the_player_walks_through_it() {
    let init = r#"
      { "id": "i1", "type": "var.set", "var": "v_score", "value": 300 },
      { "id": "l1", "type": "control.loop", "body": [
        { "id": "l2", "type": "control.wait", "ticks": 7 },
        { "id": "l3", "type": "var.add", "var": "v_time", "value": 1 }
      ] }"#;
    let f = project(VARS_USED, Some(OVER), &[("sc_a", "topdown", (200, 160), "", init)]);
    let mut c = Console::play(&f);
    let h = c.records(OVER);
    let bg = background(200, 160);
    assert_eq!((c.byte("view_y0"), c.byte("view_h")), (0, 160));
    c.shows_then(Some(&h), &bg, Some("v_time")).unwrap_or_else(|e| panic!("over: {e}"));
    // Up through both lines and back, the time going up all the while.
    for (way, n) in [(button::UP, 30), (button::LEFT, 10), (button::DOWN, 30)] {
        c.sys.input_mut().buttons = way;
        for i in 0..n {
            c.frames(1);
            c.shows_then(Some(&h), &bg, Some("v_time")).unwrap_or_else(|e| {
                c.shot("over-walk");
                panic!("walking {way:02X}, frame {i}: {e}")
            });
        }
    }
    c.sys.input_mut().buttons = 0;
    assert!(c.var("v_time") > 5);
}

#[test]
fn each_scene_shows_the_games_hud_its_own_or_none() {
    // The game's shows in top-down scenes; sc_b (point and click) has none; sc_c its own.
    let game = TOP.replacen("{ \"place\"", "{ \"scenes\": [\"topdown\"], \"place\"", 1);
    let own = r#"{ "place": "bottom", "height": 16, "paper": 2, "elements": [
      { "id": "here", "kind": "number", "var": "v_here", "digits": 2, "x": 10, "y": 4 } ] }"#;
    let next = |to: &str| format!(r#"{{ "id": "n_{to}", "type": "control.wait", "ticks": 40 }}, {{ "id": "c_{to}", "type": "scene.change", "scene": "{to}" }}"#);
    let c_init = r#"{ "id": "c1", "type": "var.set", "var": "v_here", "value": 9 }"#;
    let f = project(
        VARS_USED,
        Some(&game),
        &[
            ("sc_a", "topdown", (200, 160), "", &next("sc_b")),
            ("sc_b", "pointclick", (200, 160), "", &next("sc_c")),
            ("sc_c", "topdown", (200, 160), &format!(r#", "variables": {{ "v_here": {{ "name": "here", "kind": "number" }} }}, "hud": {own}"#), c_init),
        ],
    );
    let mut c = Console::play(&f);
    let bg = background(200, 160);
    let h = c.records(&game);
    c.shows_both(Some(&h), &bg, "game-hud");
    c.frames(45);
    assert_eq!((c.byte("view_y0"), c.byte("view_h"), c.byte("hud_on")), (0, 160, 0), "sc_b has none");
    c.shows_both(None, &bg, "no-hud");
    c.frames(45);
    let v = gc_studio::json::parse(own).unwrap();
    let oh = hud::parse(&N::root(&v), false).unwrap();
    // sc_c's variable is the first after the globals.
    let recs = hud::records(&oh, &|_| Ok(VARS_USED.len() as u8)).unwrap();
    assert_eq!(c.var("v_done"), 0);
    c.shows_both(Some(&(oh, recs)), &bg, "own-hud");
}

#[test]
fn the_compiler_checks_the_hud() {
    let one = |hud: &str| common::errors_of(&project(VARS_USED, Some(hud), &[("sc_a", "topdown", (200, 160), "", "")]));
    let e = one(r#"{ "elements": [ { "id": "a", "kind": "number", "var": "v_nope", "x": 0, "y": 0 } ] }"#);
    assert!(e.contains("there is no global variable \"v_nope\""), "{e}");
    let e = one(r#"{ "elements": [ { "id": "a", "kind": "text", "text": "TOO FAR", "x": 180, "y": 0 } ] }"#);
    assert!(e.contains("runs off the screen's right edge"), "{e}");
    let e = one(r#"{ "height": 8, "elements": [ { "id": "a", "kind": "text", "text": "LOW", "x": 0, "y": 4 } ] }"#);
    assert!(e.contains("runs out of the band"), "{e}");
    let e = one(r#"{ "height": 12 }"#);
    assert!(e.contains("not a multiple of 8"), "{e}");
    let many: Vec<String> = (0..9).map(|i| format!(r#"{{ "id": "e{i}", "kind": "text", "text": "{{$v_score}}{{$v_time}}", "x": 0, "y": 0 }}"#)).collect();
    let e = one(&format!(r#"{{ "place": "over", "elements": [ {} ] }}"#, many.join(", ")));
    assert!(e.contains("the engine keeps 16"), "{e}");
    let e = one(r#"{ "elements": [ { "id": "a", "kind": "bar", "x": 0, "y": 0 } ] }"#);
    assert!(e.contains("bars, icons and pictures come later"), "{e}");
}
