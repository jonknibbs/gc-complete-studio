//! The HUD (phase 27, milestones 1 and 2; docs/engine.md, HUD): text, numbers, bars, icons
//! and pictures, in a band at the top or bottom of the screen that the world isn't drawn in,
//! or over the scene. Played in the emulator and compared with `gc_studio::engine::hud_onto`
//! and the background at each page's camera, pixel for pixel: numbers, bars and icons drawn
//! again as they change, on both pages; the band kept while the camera scrolls, under the
//! text box and under a menu; over the scene, kept as an actor walks through it; a scene's
//! own HUD, or none; and the compiler's errors. Runs under the console's BIOS when its dumps
//! are found, otherwise the open BIOS.

mod common;

use gc_core::button;
use gc_studio::hud::{self, Hud, PicRef, Record};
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

/// Pictures drawn from rows of `.` (pen 0, see-through in a sprite) and digits.
fn pens(rows: &[&str]) -> Pens {
    let (w, h) = (rows[0].len(), rows.len());
    Pens { w, h, px: rows.iter().flat_map(|r| r.bytes().map(|b| if b == b'.' { 0 } else { b - b'0' })).collect() }
}

/// The test project's sprites (besides the player's box): a heart, an empty heart, and a coin
/// with two frames (the second its edge).
fn heart() -> Pens {
    pens(&[".33.33.", "3223223", "3222223", ".32223.", "..323..", "...3..."])
}
fn heart_empty() -> Pens {
    pens(&[".22.22.", "2..2..2", "2.....2", ".2...2.", "..2.2..", "...2..."])
}
fn coin() -> Pens {
    pens(&["..3333....33....", ".322223...32....", "32211223..32....", "32122123..32....", "32122123..32....", "32211223..32....", ".322223...32....", "..3333....33...."])
}

/// The picture `r` names, as the compiler cuts it.
fn pic(r: &PicRef) -> Result<Pens, String> {
    let c = coin();
    match (r.sprite.as_str(), r.frame) {
        ("sp_heart", 0) => Ok(heart()),
        ("sp_heart_empty", 0) => Ok(heart_empty()),
        ("sp_coin", f) if f < 2 => Ok(c.crop(8 * f, 0, 8, 8)),
        _ => Err(format!("no picture {r:?}")),
    }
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
    for (id, px, frames) in [("sp_heart", heart(), 1), ("sp_heart_empty", heart_empty(), 1), ("sp_coin", coin(), 2)] {
        let (w, h) = (px.w / frames, px.h);
        put(&format!("sprites/{id}.png"), encode_png(&px, true));
        let fr: Vec<String> = (0..frames).map(|k| format!(r#"{{ "rect": {{ "x": {}, "y": 0, "w": {w}, "h": {h} }}, "origin": {{ "x": 0, "y": 0 }}, "duration": 10 }}"#, k * w)).collect();
        put(
            &format!("sprites/{id}.json"),
            format!(
                r#"{{ "format": "gcs-sprite", "version": 1, "id": "{id}", "name": "{id}", "source": "sprites/{id}.png",
                     "hitbox": {{ "x": 0, "y": 0, "w": {w}, "h": {h} }}, "animations": {{ "idle": {{ "facings": {{ "all": [ {} ] }} }} }} }}"#,
                fr.join(", ")
            )
            .into_bytes(),
        );
    }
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
        let recs = hud::records(&h, &|id| self.index(id), &pic).unwrap();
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
        let now = self.shows_at(h, bg, &|i| self.value(i));
        match lag {
            Some(v) if now.is_err() => {
                let lag = self.index(v).unwrap();
                self.shows_at(h, bg, &|i| self.value(i) - (i == lag) as i16)
            }
            _ => now,
        }
    }

    /// Variable `i`'s value now.
    fn value(&self, i: u8) -> i16 {
        self.word(VARS + 2 * i as u16) as i16
    }

    /// `shows` with the variables' values as `value` gives them.
    fn shows_at(&self, h: Option<&(Hud, Vec<Record>)>, bg: &Pens, value: &dyn Fn(u8) -> i16) -> Result<(), String> {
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
            gc_studio::engine::hud_onto(&mut want, h, recs, value);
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

    /// Run until variable `id` is `v` (at most 300 frames), then `settle` frames more.
    fn until(&mut self, id: &str, v: i16, settle: u32) {
        for _ in 0..300 {
            if self.var(id) == v {
                self.frames(settle);
                return;
            }
            self.frames(1);
        }
        panic!("{id} never became {v}");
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
    let recs = hud::records(&oh, &|_| Ok(VARS_USED.len() as u8), &pic).unwrap();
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
    let many: Vec<String> = (0..9).map(|i| format!(r#"{{ "id": "e{i}", "kind": "text", "text": "{{$v_score}}{{$v_time}}", "x": 0, "y": {} }}"#, 10 * i)).collect();
    let e = one(&format!(r#"{{ "place": "over", "elements": [ {} ] }}"#, many.join(", ")));
    assert!(e.contains("the engine keeps 16"), "{e}");
    let e = one(r#"{ "elements": [ { "id": "a", "kind": "sprite", "x": 0, "y": 0 } ] }"#);
    assert!(e.contains("text, number, bar, icons or picture"), "{e}");
    let e = one(r#"{ "elements": [ { "id": "a", "kind": "bar", "var": "v_score", "max": "v_nope", "x": 0, "y": 0 } ] }"#);
    assert!(e.contains("there is no global variable \"v_nope\""), "{e}");
    let e = one(r#"{ "elements": [ { "id": "a", "kind": "bar", "var": "v_score", "max": 9, "length": 20, "segments": 12, "x": 0, "y": 0 } ] }"#);
    assert!(e.contains("has room for 9 segments, not 12"), "{e}");
    let e = one(r#"{ "elements": [ { "id": "a", "kind": "bar", "var": "v_score", "max": 9, "thickness": 20, "x": 0, "y": 0 } ] }"#);
    assert!(e.contains("20 pixels tall from y 0, it runs out of the band"), "{e}");
    let e = one(r#"{ "elements": [ { "id": "a", "kind": "icons", "var": "v_lives", "max": 30, "icon": "sp_heart", "x": 0, "y": 0 } ] }"#);
    assert!(e.contains("240 pixels wide from x 0"), "{e}");
    let e = one(r#"{ "elements": [ { "id": "a", "kind": "icons", "var": "v_lives", "max": 3, "icon": "sp_heart", "empty": "sp_coin", "x": 0, "y": 0 } ] }"#);
    assert!(e.contains("the empty picture is 8x8, the icon 7x6"), "{e}");
    let e = one(r#"{ "elements": [ { "id": "a", "kind": "picture", "picture": { "sprite": "sp_coin", "frame": 2 }, "x": 0, "y": 0 } ] }"#);
    assert!(e.contains("there is no frame 2"), "{e}");
    let e = one(r#"{ "elements": [ { "id": "a", "kind": "picture", "picture": "sp_nope", "x": 0, "y": 0 } ] }"#);
    assert!(e.contains("there is no sprite \"sp_nope\""), "{e}");
    let bars: Vec<String> = (0..12).map(|i| format!(r#"{{ "id": "b{i}", "kind": "bar", "var": "v_score", "max": 9, "x": 0, "y": {} }}"#, 10 * i)).collect();
    let e = one(&format!(r#"{{ "place": "over", "elements": [ {} ] }}"#, bars.join(", ")));
    assert!(e.contains("take 156 bytes; the engine keeps 144"), "{e}");
}

/// A band of bars: from the left with a border, from the right in segments, from the bottom
/// out of a variable, with no border, and out of a maximum over 255 (halved until it's a byte).
const BARS: &str = r#"{ "place": "top", "height": 24, "paper": 0, "elements": [
  { "id": "hp", "kind": "bar", "var": "v_hp", "max": 100, "length": 60, "thickness": 6, "x": 2, "y": 2 },
  { "id": "mp", "kind": "bar", "var": "v_mp", "max": 8, "length": 50, "thickness": 7, "from": "right", "segments": 8, "full": 2, "empty": 0, "x": 70, "y": 2 },
  { "id": "fuel", "kind": "bar", "var": "v_fuel", "max": "v_tank", "length": 22, "thickness": 5, "from": "bottom", "x": 130, "y": 1 },
  { "id": "xp", "kind": "bar", "var": "v_xp", "max": 1000, "length": 90, "thickness": 3, "border": false, "full": 3, "empty": 1, "x": 2, "y": 14 },
  { "id": "lbl", "kind": "text", "text": "HP", "x": 150, "y": 8 }
] }"#;

const BAR_VARS: &[&str] = &["v_hp", "v_mp", "v_fuel", "v_tank", "v_xp", "v_stage"];

#[test]
fn bars_fill_and_empty_as_their_values_change() {
    // Each stage sets the values, then v_stage, then waits.
    let stages: &[[i32; 5]] = &[
        [70, 3, 10, 20, 500],     // part full
        [69, 4, 11, 20, 501],     // a pixel's change, a segment's, a pixel's, under one pixel's
        [100, 8, 20, 20, 1000],   // full
        [0, 0, 0, 20, 0],         // empty
        [250, 99, 30, 20, 3000],  // over the maximum: full
        [-5, -1, 10, 0, -1000],   // below 0, and a maximum of 0: empty
        [33, 1, 7, 9, 999],       // and back
    ];
    let mut init = vec![];
    for (k, s) in stages.iter().enumerate() {
        for (v, x) in ["v_hp", "v_mp", "v_fuel", "v_tank", "v_xp"].iter().zip(s) {
            init.push(format!(r#"{{ "id": "s{k}{v}", "type": "var.set", "var": "{v}", "value": {x} }}"#));
        }
        init.push(format!(r#"{{ "id": "s{k}", "type": "var.set", "var": "v_stage", "value": {} }}, {{ "id": "w{k}", "type": "control.wait", "ticks": 40 }}"#, k + 1));
    }
    let f = project(BAR_VARS, Some(BARS), &[("sc_a", "topdown", (400, 320), "", &init.join(", "))]);
    let mut c = Console::play(&f);
    let h = c.records(BARS);
    let bg = background(400, 320);
    for k in 0..stages.len() {
        c.until("v_stage", k as i16 + 1, 4);
        c.shows_both(Some(&h), &bg, &format!("bars-{k}"));
        if k == 0 {
            c.shot("bars");
        }
    }
}

/// A band of icons: hearts up to 5 with empty ones, half hearts up to 3, coins with nothing for
/// the rest, a coin's edge (a frame) as a picture, and a coin beside a number.
const ICONS: &str = r#"{ "place": "bottom", "height": 16, "paper": 1, "elements": [
  { "id": "lives", "kind": "icons", "var": "v_lives", "max": 5, "icon": "sp_heart", "empty": "sp_heart_empty", "x": 2, "y": 1 },
  { "id": "health", "kind": "icons", "var": "v_health", "max": 3, "icon": "sp_heart", "empty": "sp_heart_empty", "half": true, "gap": 2, "x": 2, "y": 9 },
  { "id": "coins", "kind": "icons", "var": "v_coins", "max": 4, "icon": "sp_coin", "gap": 0, "x": 50, "y": 4 },
  { "id": "edge", "kind": "picture", "picture": { "sprite": "sp_coin", "frame": 1 }, "x": 90, "y": 4 },
  { "id": "count", "kind": "icons", "var": "v_coins", "icon": "sp_coin", "beside": true, "digits": 3, "pad": "zero", "x": 110, "y": 4 }
] }"#;

const ICON_VARS: &[&str] = &["v_lives", "v_health", "v_coins", "v_stage"];

#[test]
fn icons_count_up_and_down_with_half_icons() {
    let stages: &[[i32; 3]] = &[[3, 5, 2], [2, 4, 3], [5, 6, 4], [0, 0, 0], [9, 1, 12], [-2, 3, 1]];
    let mut init = vec![];
    for (k, s) in stages.iter().enumerate() {
        for (v, x) in ["v_lives", "v_health", "v_coins"].iter().zip(s) {
            init.push(format!(r#"{{ "id": "s{k}{v}", "type": "var.set", "var": "{v}", "value": {x} }}"#));
        }
        init.push(format!(r#"{{ "id": "s{k}", "type": "var.set", "var": "v_stage", "value": {} }}, {{ "id": "w{k}", "type": "control.wait", "ticks": 40 }}"#, k + 1));
    }
    let f = project(ICON_VARS, Some(ICONS), &[("sc_a", "topdown", (200, 160), "", &init.join(", "))]);
    let mut c = Console::play(&f);
    let h = c.records(ICONS);
    let bg = background(200, 160);
    for k in 0..stages.len() {
        c.until("v_stage", k as i16 + 1, 4);
        c.shows_both(Some(&h), &bg, &format!("icons-{k}"));
        if k == 0 {
            c.shot("icons");
        }
    }
}

/// Over the scene: a bar and hearts where the player walks, see-through where their pen is 0.
const ART_OVER: &str = r#"{ "place": "over", "elements": [
  { "id": "hp", "kind": "bar", "var": "v_hp", "max": 40, "length": 44, "thickness": 5, "empty": 0, "x": 70, "y": 60 },
  { "id": "lives", "kind": "icons", "var": "v_lives", "max": 4, "icon": "sp_heart", "empty": "sp_heart_empty", "x": 70, "y": 68 }
] }"#;

#[test]
fn bars_and_icons_over_the_scene_are_kept_as_the_player_walks_through_them() {
    // Each 7 ticks the bar grows 3 and a heart fills, so a page may show the step before.
    let init = r#"
      { "id": "l1", "type": "control.loop", "body": [
        { "id": "l2", "type": "control.wait", "ticks": 7 },
        { "id": "l3", "type": "var.add", "var": "v_hp", "value": 3 },
        { "id": "l4", "type": "var.add", "var": "v_lives", "value": 1 }
      ] }"#;
    let f = project(&["v_hp", "v_lives"], Some(ART_OVER), &[("sc_a", "topdown", (200, 160), "", init)]);
    let mut c = Console::play(&f);
    let h = c.records(ART_OVER);
    let bg = background(200, 160);
    c.shot("art-over");
    let (hp, lives) = (c.index("v_hp").unwrap(), c.index("v_lives").unwrap());
    for (way, n) in [(button::UP, 30), (button::LEFT, 6), (button::DOWN, 30)] {
        c.sys.input_mut().buttons = way;
        for i in 0..n {
            c.frames(1);
            let before = |v: u8| c.value(v) - if v == hp { 3 } else { (v == lives) as i16 };
            c.shows_at(Some(&h), &bg, &|v| c.value(v)).or_else(|_| c.shows_at(Some(&h), &bg, &before)).unwrap_or_else(|e| {
                c.shot("art-over-walk");
                panic!("walking {way:02X}, frame {i}: {e}")
            });
        }
    }
    c.sys.input_mut().buttons = 0;
    assert!(c.var("v_hp") > 20);
}

/// `h` with the elements in `hidden` hidden, or all of them with `all`, as the engine keeps
/// them after HUDHIDE.
fn hiding(h: &(Hud, Vec<Record>), hidden: &[&str], all: bool) -> (Hud, Vec<Record>) {
    let recs = h.1.iter().map(|r| Record { shown: r.shown && !all && !hidden.contains(&r.element.as_str()), ..r.clone() }).collect();
    (h.0.clone(), recs)
}

/// Init events: each step's events, then v_stage set to the step's number and a wait.
fn steps(steps: &[&str]) -> String {
    let mut init = vec![];
    for (k, s) in steps.iter().enumerate() {
        if !s.is_empty() {
            init.push(s.to_string());
        }
        init.push(format!(r#"{{ "id": "st{k}", "type": "var.set", "var": "v_stage", "value": {} }}, {{ "id": "wt{k}", "type": "control.wait", "ticks": 40 }}"#, k + 1));
    }
    init.join(", ")
}

/// A HUD to hide and show: a text with a value, a number, a bar and hearts.
fn hideable(place: &str) -> String {
    let (y, dy) = if place == "over" { (60, 10) } else { (1, 8) };
    format!(
        r#"{{ "place": "{place}", "height": 16, "paper": 2, "elements": [
  {{ "id": "score", "kind": "text", "text": "Score {{$v_score}}", "x": 2, "y": {y} }},
  {{ "id": "lives", "kind": "number", "var": "v_lives", "digits": 2, "x": 90, "y": {y} }},
  {{ "id": "hp", "kind": "bar", "var": "v_lives", "max": 9, "length": 40, "thickness": 5, "x": 120, "y": {y} }},
  {{ "id": "hearts", "kind": "icons", "var": "v_lives", "max": 3, "icon": "sp_heart", "empty": "sp_heart_empty", "x": 2, "y": {} }}
] }}"#,
        y + dy
    )
}

#[test]
fn events_hide_and_show_the_hud_and_its_elements() {
    let ev = |id: &str, ty: &str, el: Option<&str>| match el {
        Some(e) => format!(r#"{{ "id": "{id}", "type": "{ty}", "element": "{e}" }}"#),
        None => format!(r#"{{ "id": "{id}", "type": "{ty}" }}"#),
    };
    let set = r#"{ "id": "v1", "type": "var.set", "var": "v_score", "value": 31 }, { "id": "v2", "type": "var.set", "var": "v_lives", "value": 2 }"#;
    let script = steps(&[
        set,
        &ev("e1", "hud.hide", Some("lives")),
        &format!("{}, {}", ev("e2", "hud.hide", Some("score")), ev("e3", "hud.hide", Some("hp"))),
        &ev("e4", "hud.hide", None),
        // Shown again while the whole HUD is hidden: it stays hidden until the HUD is shown.
        &format!("{}, {}", ev("e5", "hud.show", Some("lives")), ev("e6", "hud.hide", Some("hearts"))),
        &ev("e7", "hud.show", None),
        // Hidden twice, shown twice: as once.
        &format!("{}, {}, {}, {}", ev("e8", "hud.hide", Some("lives")), ev("e9", "hud.hide", Some("lives")), ev("e10", "hud.show", Some("score")), ev("e11", "hud.show", Some("score"))),
    ]);
    // What each step leaves hidden, and whether the whole HUD is.
    let want: [(&[&str], bool); 7] = [
        (&[], false),
        (&["lives"], false),
        (&["lives", "score", "hp"], false),
        (&["lives", "score", "hp"], true),
        (&["score", "hp", "hearts"], true),
        (&["score", "hp", "hearts"], false),
        (&["lives", "hp", "hearts"], false),
    ];
    for place in ["top", "over"] {
        let hud = hideable(place);
        let f = project(&["v_score", "v_lives", "v_stage"], Some(&hud), &[("sc_a", "topdown", (200, 160), "", &script)]);
        let mut c = Console::play(&f);
        let h = c.records(&hud);
        let bg = background(200, 160);
        for (k, (hidden, all)) in want.iter().enumerate() {
            c.until("v_stage", k as i16 + 1, 4);
            c.shows_both(Some(&hiding(&h, hidden, *all)), &bg, &format!("hide-{place}-{k}"));
        }
    }
}

#[test]
fn an_element_shows_while_its_condition_holds() {
    // The game's HUD: the boss's bar while v_boss is above 0, in each scene that shows it.
    let hud = r#"{ "place": "bottom", "height": 8, "paper": 0, "elements": [
      { "id": "score", "kind": "number", "var": "v_score", "digits": 3, "x": 0, "y": 0 },
      { "id": "boss", "kind": "bar", "var": "v_boss", "max": 10, "length": 50, "thickness": 6, "x": 100, "y": 1,
        "when": { "op": ">", "args": [{ "var": "v_boss" }, 0] } }
    ] }"#;
    let a = steps(&[
        r#"{ "id": "a1", "type": "var.set", "var": "v_score", "value": 7 }"#,
        r#"{ "id": "a2", "type": "var.set", "var": "v_boss", "value": 6 }"#,
        r#"{ "id": "a3", "type": "var.add", "var": "v_boss", "value": -2 }"#,
        r#"{ "id": "a4", "type": "var.set", "var": "v_boss", "value": 0 }"#,
        // A script can't keep it shown: the condition wins at the next tick.
        r#"{ "id": "a5", "type": "hud.show", "element": "boss" }"#,
        r#"{ "id": "a6", "type": "var.set", "var": "v_boss", "value": 10 }"#,
        r#"{ "id": "a7", "type": "scene.change", "scene": "sc_b" }"#,
    ]);
    let f = project(&["v_score", "v_boss", "v_stage"], Some(hud), &[("sc_a", "topdown", (200, 160), "", &a), ("sc_b", "topdown", (200, 160), "", "")]);
    let mut c = Console::play(&f);
    let h = c.records(hud);
    assert!(!h.1[1].shown, "an element with a condition starts hidden");
    let bg = background(200, 160);
    for (k, shown) in [false, true, true, false, false, true].into_iter().enumerate() {
        c.until("v_stage", k as i16 + 1, 4);
        let now = hiding(&h, if shown { &[] } else { &["boss"] }, false);
        let now = (now.0, now.1.into_iter().map(|r| Record { shown: r.element != "boss" || shown, ..r }).collect());
        c.shows_both(Some(&now), &bg, &format!("when-{k}"));
    }
    // In the next scene its condition is looked at too: v_boss is 10, so it shows.
    c.frames(60);
    assert_eq!(c.word(c.label("cur_scene")), c.label("g_sc_sc_b"), "in sc_b");
    let now = (h.0.clone(), h.1.iter().map(|r| Record { shown: true, ..r.clone() }).collect());
    c.shows_both(Some(&now), &bg, "when-next-scene");
}

#[test]
fn the_compiler_checks_events_conditions_and_places() {
    let with = |hud: &str, init: &str| common::errors_of(&project(VARS_USED, Some(hud), &[("sc_a", "topdown", (200, 160), "", init)]));
    let e = with(r#"{ "elements": [ { "id": "a", "kind": "number", "var": "v_score", "x": 0, "y": 0 }, { "id": "b", "kind": "text", "text": "HI", "x": 20, "y": 4 } ] }"#, "");
    assert!(e.contains("elements \"a\" and \"b\" are over each other"), "{e}");
    let e = with(r#"{ "elements": [ { "id": "a", "kind": "number", "var": "v_score", "x": 0, "y": 0 }, { "id": "a", "kind": "text", "text": "HI", "x": 60, "y": 4 } ] }"#, "");
    assert!(e.contains("two elements are called \"a\""), "{e}");
    let ok = r#"{ "elements": [ { "id": "a", "kind": "number", "var": "v_score", "x": 0, "y": 0 } ] }"#;
    let e = with(ok, r#"{ "id": "h1", "type": "hud.hide", "element": "nope" }"#);
    assert!(e.contains("no HUD has an element \"nope\""), "{e}");
    assert_eq!(with(ok, r#"{ "id": "h1", "type": "hud.hide", "element": "a" }, { "id": "h2", "type": "hud.show" }"#), "");
    let e = with(r#"{ "elements": [ { "id": "a", "kind": "number", "var": "v_score", "x": 0, "y": 0, "when": { "var": "v_nope" } } ] }"#, "");
    assert!(e.contains("v_nope"), "{e}");
}

#[test]
fn the_build_counts_the_huds_room_and_its_worst_picture() {
    let none = common::compiled(&project(VARS_USED, None, &[("sc_a", "topdown", (200, 160), "", "")])).usage;
    assert_eq!((none.hud_elements, none.hud_bytes, none.hud_worst_cycles), (0, 0, 0));
    assert_eq!((none.hud_element_limit, none.hud_byte_limit), (16, 144));
    // TOP: "Score " (6 bytes) and its value, two numbers (3 and 4 digits) and a hidden one (2).
    let u = common::compiled(&project(VARS_USED, Some(TOP), &[("sc_a", "topdown", (200, 160), "", "")])).usage;
    assert_eq!((u.hud_elements, u.hud_bytes), (5, 6));
    assert_eq!(u.hud_worst_cycles, 4 * 700 + 1_100 * (6 + 3 + 4 + 2));
    // A scene's own HUD counts too: the larger is the game's figure.
    let own = format!(r#", "hud": {}"#, hideable("over"));
    let u = common::compiled(&project(VARS_USED, Some(TOP), &[("sc_a", "topdown", (200, 160), "", ""), ("sc_b", "topdown", (200, 160), &own, "")])).usage;
    assert_eq!((u.hud_elements, u.hud_bytes), (5, 6 + 13 + 13));
    assert_eq!(u.hud_worst_cycles, (700 + 1_100 * 6 + 1_500) + (700 + 1_100 * 2 + 1_500) + 2 * (4_200 + 1_500));
}
