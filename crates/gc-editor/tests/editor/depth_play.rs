//! Depth in Play, pixel for pixel (phase 30, milestone 5): the adventure, played with buttons
//! under both BIOSes, shows each frame what the scene's canvas draws: its picture, the actors
//! in the order of `gc_editor::depth` (each where the cart has it), and the scenery in front
//! the editor finds (`gc_editor::front`) over each actor behind it. Every sprite is made one
//! solid shade, so an actor is its frame's rectangle. On the way: the player walking up past
//! Grandpa (actors crossing), behind Home's table and in front of it, a scene change to the
//! village and on to the forest, past a tree and back, and the text box over a villager
//! standing behind Home's chest.

use std::path::Path;

use gc_core::button;
use gc_editor::depth::{self, Depth, Drawn};
use gc_editor::front;
use gc_editor::play::{BiosChoice, Console};
use gc_editor::project::{Project, read_folder};
use gc_studio::image::{Pens, decode_png, encode_png};
use serde_json::{Value, json};

/// The adventure with each sprite one solid shade (1, 2 and 3 in turn), no scene names shown,
/// and a villager standing behind Home's chest (x 154-169, y 132-147, its foot line 148),
/// under the text box. Without `front`, nothing stands in front of characters.
fn adventure(front: bool) -> Project {
    let mut p = read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/adventure")).unwrap();
    for (i, s) in gc_editor::model::sprites(&p).iter().enumerate() {
        let src = s["source"].as_str().unwrap();
        let img = decode_png(&p.files[src]).unwrap();
        let pens = Pens { w: img.w, h: img.h, px: vec![1 + (i % 3) as u8; img.w * img.h] };
        p = p.with_file(src, Some(encode_png(&pens, true)));
    }
    for path in p.files_in("scenes") {
        let mut s = p.read_json(&path).unwrap();
        s["showName"] = json!(false);
        if s["id"] == "sc_home" {
            s["actors"]["v_hidden"] = json!({ "name": "Hidden", "sprite": "sp_villager", "x": 162, "y": 140, "solid": false });
        }
        if !front {
            for pr in s.get_mut("props").and_then(Value::as_array_mut).into_iter().flatten() {
                pr.as_object_mut().unwrap().remove("front");
            }
        }
        p = p.with_json(&path, &s);
    }
    if !front {
        for path in p.files_in("backgrounds").into_iter().filter(|f| f.ends_with(".json")) {
            let mut v = p.read_json(&path).unwrap();
            for l in v.get_mut("layers").and_then(Value::as_array_mut).into_iter().flatten() {
                l.as_object_mut().unwrap().remove("front");
            }
            p = p.with_json(&path, &v);
        }
    }
    p
}

/// A sprite's frame size and origin, the same in all its frames.
fn frame(sprite: &Value) -> (i64, i64, i64, i64) {
    let mut all = vec![];
    for a in sprite["animations"].as_object().unwrap().values() {
        for fs in a["facings"].as_object().unwrap().values() {
            for f in fs.as_array().unwrap() {
                all.push((f["rect"]["w"].as_i64().unwrap(), f["rect"]["h"].as_i64().unwrap(), f["origin"]["x"].as_i64().unwrap(), f["origin"]["y"].as_i64().unwrap()));
            }
        }
    }
    assert!(all.windows(2).all(|w| w[0] == w[1]), "{}: frames of one size and origin", sprite["id"]);
    all[0]
}

/// Each actor slot's hitbox's top-left in the world, from the cart's RAM.
fn positions(sys: &gc_core::System) -> [(i64, i64); 16] {
    std::array::from_fn(|slot| {
        let a = 0xE100 + 32 * slot as u16;
        let word = |lo: u16, hi: u16| (((sys.peek(a + hi) as i16) << 8) | sys.peek(a + lo) as i16) as i64;
        (word(2, 0x800 + 25), word(4, 0x800 + 26))
    })
}

/// An actor as the canvas draws it: its key, its frame's rectangle and its shade.
type Drawing = (u16, (i64, i64, i64, i64), u8);

/// The screen as the canvas draws it, the actors at `at` (each slot's hitbox's top-left): each
/// pixel's shade, and how many of the actors' pixels scenery in front covers with another
/// shade.
fn canvas(p: &Project, scene_id: &str, at: &[(i64, i64); 16]) -> (Vec<u8>, usize) {
    let scene = gc_editor::model::scene_by_id(p, scene_id).unwrap().scene;
    let pj = p.read_json("project.json").unwrap();
    let sprites = gc_editor::model::sprites(p);
    let by_feet = depth::by_feet(scene["type"].as_str().unwrap());
    let mut out = front::scene_picture(p, &scene).unwrap().px;
    let f = front::of_scene(p, &scene);
    let mut actors: Vec<Drawing> = vec![];
    for (key, d) in depth::keyed(p, scene_id, &scene, true) {
        let (sprite, depth) = match &d {
            Drawn::Start => (pj["player"]["sprite"].clone(), Depth::Feet),
            Drawn::Actor(id) => (scene["actors"][id]["sprite"].clone(), Depth::of(&scene["actors"][id], Depth::Feet)),
            Drawn::Object(id) => (pj["objects"][id]["sprite"].clone(), Depth::Feet),
            other => panic!("{other:?}: not on the way"),
        };
        let (i, s) = sprites.iter().enumerate().find(|(_, s)| s["id"] == sprite).unwrap();
        let slot = (key & 15) as usize;
        let (hx, hy) = at[slot];
        let hb = &s["hitbox"];
        let (w, h, ox, oy) = frame(s);
        let (x, y) = (hx - hb["x"].as_i64().unwrap() - ox, hy - hb["y"].as_i64().unwrap() - oy);
        let feet = hy + hb["h"].as_i64().unwrap();
        actors.push((depth::key(depth, by_feet, feet, slot), (x, y, w, h), 1 + (i % 3) as u8));
    }
    actors.sort_by_key(|a| a.0);
    let mut covered = 0;
    for (key, (x, y, w, h), shade) in actors {
        for yy in y.max(0)..(y + h).min(160) {
            for xx in x.max(0)..(x + w).min(200) {
                let i = (yy * 200 + xx) as usize;
                out[i] = shade;
                // The pieces with a higher key over the actor, where they have pixels.
                for pc in f.pieces.iter().filter(|pc| pc.key > key) {
                    let (px, py) = (xx - pc.x as i64, yy - pc.y as i64);
                    if px < 0 || py < 0 || px >= pc.w as i64 || py >= pc.h as i64 {
                        continue;
                    }
                    if let Some(s) = gc_studio::front::shades(pc)[(py * pc.w as i64 + px) as usize] {
                        covered += usize::from(s != shade);
                        out[i] = s;
                    }
                }
            }
        }
    }
    (out, covered)
}

/// The shades on a console's screen.
fn screen(c: &Console) -> Vec<u8> {
    let pal = gc_core::system::lcd_palette(c.sys.peek(gc_core::regs::LCDC));
    c.sys.framebuffer().iter().map(|v| pal.iter().position(|p| p == v).map_or(9, |k| k as u8)).collect()
}

/// The adventure with scenery in front, and beside it the same without, played in step.
struct Pair {
    p: Project,
    plain_p: Project,
    b: gc_studio::Build,
    c: Console,
    plain: Console,
    bios: BiosChoice,
    check: bool,
    /// The actors' places the screen shows: the cart draws a frame from those its last frame
    /// left (the RAM is a frame ahead of the screen).
    shown: [(i64, i64); 16],
    plain_shown: [(i64, i64); 16],
    frames: usize,
    boxes: usize,
    /// Each scene's actors' pixels covered by scenery in front, over the frames checked.
    covered: std::collections::BTreeMap<String, usize>,
}

impl Pair {
    fn new(bios: BiosChoice) -> Pair {
        let p = adventure(true);
        let build = |p: &Project| gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>()));
        let b = build(&p);
        let start = |rom: &[u8]| {
            let mut c = Console::new(&bios, rom).unwrap();
            while !c.launched() {
                c.launch_step();
            }
            c
        };
        let plain_p = adventure(false);
        let (c, plain) = (start(&b.rom), start(&build(&plain_p).rom));
        let mut g = Pair { p, plain_p, b, c, plain, bios, check: false, shown: [(0, 0); 16], plain_shown: [(0, 0); 16], frames: 0, boxes: 0, covered: Default::default() };
        g.step(0, 60);
        g.check = true;
        g
    }
    fn byte(&self, name: &str) -> u8 {
        self.c.sys.peek(self.b.label(name).unwrap())
    }
    fn scene(&self) -> String {
        let a = self.b.label("cur_scene").unwrap();
        let at = u16::from_be_bytes([self.c.sys.peek(a), self.c.sys.peek(a + 1)]);
        gc_editor::model::scenes(&self.p).into_iter().map(|s| s.id().to_owned()).find(|id| self.b.label(&format!("g_sc_{id}")) == Some(at)).unwrap()
    }
    /// The player's hitbox, top left.
    fn player(&self) -> (i32, i32) {
        (self.c.sys.peek(0xE102) as i32, self.c.sys.peek(0xE104) as i32)
    }
    /// `n` frames with `buttons` held, each checked against the canvas.
    fn step(&mut self, buttons: u16, n: usize) {
        for _ in 0..n {
            self.c.sys.input_mut().buttons = buttons;
            self.plain.sys.input_mut().buttons = buttons;
            let before = (positions(&self.c.sys), positions(&self.plain.sys));
            self.c.frame();
            self.plain.frame();
            (self.shown, self.plain_shown) = before;
            if self.check {
                self.compare();
            }
        }
    }
    /// The screen against the canvas. Where the plain cart's screen isn't its canvas, it
    /// shows the text box (a rectangle: what it holds can match the canvas in places), and the
    /// box is over everything: there the screen is the plain cart's. While the box is
    /// printing (a little more each frame, before `text_open` is set) the cart with scenery
    /// in front, with more to do a frame, can be a column behind: its screen may show the
    /// canvas there still.
    fn compare(&mut self) {
        let scene = self.scene();
        let (want, covered) = canvas(&self.p, &scene, &self.shown);
        let (plain_want, _) = canvas(&self.plain_p, &scene, &self.plain_shown);
        let (got, plain) = (screen(&self.c), screen(&self.plain));
        let unlike: Vec<usize> = (0..200 * 160).filter(|&i| plain[i] != plain_want[i]).collect();
        let open = !unlike.is_empty();
        let (x0, x1) = (unlike.iter().map(|i| i % 200).min().unwrap_or(1), unlike.iter().map(|i| i % 200).max().unwrap_or(0));
        let (y0, y1) = (unlike.iter().map(|i| i / 200).min().unwrap_or(1), unlike.iter().map(|i| i / 200).max().unwrap_or(0));
        let boxed = |i: usize| (x0..=x1).contains(&(i % 200)) && (y0..=y1).contains(&(i / 200));
        let printed = self.byte("text_open") != 0 && self.plain.sys.peek(self.b.label("text_open").unwrap()) != 0;
        // Which cart is ahead while the box prints depends on their phase, which moves with
        // the BIOS's timing: where the plain cart still shows its canvas inside the box, this
        // one may show the box already, so a pen the box shows.
        let box_pens: std::collections::BTreeSet<u8> = unlike.iter().map(|&i| plain[i]).collect();
        let ahead = |i: usize| !printed && plain[i] == plain_want[i] && box_pens.contains(&got[i]);
        let wrong: Vec<(usize, usize)> = (0..200 * 160)
            .filter(|&i| if boxed(i) { got[i] != plain[i] && (printed || got[i] != want[i]) && !ahead(i) } else { got[i] != want[i] })
            .map(|i| (i % 200, i / 200))
            .collect();
        if !wrong.is_empty() {
            let dir = std::env::temp_dir();
            let save = |name: &str, px: &[u8]| std::fs::write(dir.join(format!("gcs-depth-play-{name}.png")), encode_png(&Pens { w: 200, h: 160, px: px.iter().map(|&v| v.min(3)).collect() }, false)).unwrap();
            save("cart", &got);
            save("canvas", &want);
            save("plain", &plain);
            let what: Vec<String> = wrong.iter().take(8).map(|&(x, y)| {
                let i = y * 200 + x;
                format!("({x}, {y}): {} for {}, plain {} for {}", got[i], want[i], plain[i], plain_want[i])
            }).collect();
            panic!("{:?}, {scene}, frame {} (the player at {:?}, the text box {}): {} pixels unlike the canvas's: {}", self.bios, self.frames, self.player(), if open { "open" } else { "shut" }, wrong.len(), what.join("; "));
        }
        self.frames += 1;
        if open {
            self.boxes += 1;
        } else {
            *self.covered.entry(scene).or_default() += covered;
        }
    }
    /// Hold `dir` until the player's hitbox reaches `to` on that axis, or it is stopped.
    fn walk(&mut self, dir: u16, to: i32) {
        let axis = |g: &Pair| if dir & (button::LEFT | button::RIGHT) != 0 { g.player().0 } else { g.player().1 };
        let back = dir & (button::LEFT | button::UP) != 0;
        let (mut last, mut still) = (axis(self), 0);
        while (if back { axis(self) > to } else { axis(self) < to }) && still < 8 {
            self.step(dir, 1);
            let now = axis(self);
            still = if now == last { still + 1 } else { 0 };
            last = now;
        }
        self.step(0, 4);
    }
    fn walk_x(&mut self, x: i32) {
        self.walk(if x < self.player().0 { button::LEFT } else { button::RIGHT }, x);
    }
    fn walk_y(&mut self, y: i32) {
        self.walk(if y < self.player().1 { button::UP } else { button::DOWN }, y);
    }
    fn press(&mut self, buttons: u16) {
        self.step(buttons, 3);
        self.step(0, 20);
    }
    /// Hold `dir` until the scene is `scene`, unchecked through the fade, then let it settle.
    fn leave(&mut self, dir: u16, scene: &str) {
        self.check = false;
        for _ in 0..300 {
            if self.scene() == scene {
                break;
            }
            self.step(dir, 1);
        }
        assert_eq!(self.scene(), scene, "{:?}: on to {scene}, from {:?}", self.bios, self.player());
        self.step(0, 40);
        self.check = true;
        self.step(0, 1);
    }
}

#[test]
fn play_shows_what_the_canvas_draws() {
    let mut bioses = vec![BiosChoice::Open];
    if let Some(d) = gc_editor::play::default_bios_dir() {
        bioses.push(BiosChoice::Dumps(d));
    }
    for bios in bioses {
        let mut g = Pair::new(bios);
        assert_eq!(g.scene(), "sc_home");
        // Up past Grandpa, and back down beside him; he talks, the box over the villager
        // behind the chest.
        g.walk_x(147);
        g.walk_y(50);
        g.walk_y(90);
        g.step(button::RIGHT, 1);
        g.press(button::A);
        assert_ne!(g.byte("text_open"), 0, "Grandpa talks");
        for _ in 0..4 {
            if g.byte("text_open") != 0 {
                g.press(button::A);
            }
        }
        // Round to the table's far side and down behind it; up, and round to its near side.
        g.walk_y(44);
        g.walk_x(92);
        g.walk(button::DOWN, 120);
        assert!(g.player().1 < 72, "behind the table: {:?}", g.player());
        g.walk_y(44);
        g.walk_x(60);
        g.walk_y(100);
        g.walk_x(92);
        g.walk(button::UP, 30);
        assert!(g.player().1 > 80, "in front of the table: {:?}", g.player());
        // Out of the door to the village, and south to the forest.
        g.walk_y(126);
        g.walk_x(91);
        g.leave(button::DOWN, "sc_village");
        g.walk_y(70);
        g.walk_x(74);
        g.leave(button::DOWN, "sc_forest");
        // Past a tree and back.
        g.walk_y(104);
        g.walk_x(70);
        g.walk_y(60);
        g.walk_y(130);
        let covered = g.covered.clone();
        eprintln!("{:?}: {} frames checked, {} with the text box open; actors' pixels covered: {covered:?}", g.bios, g.frames, g.boxes);
        assert!(g.boxes > 0, "the text box was checked");
        for scene in ["sc_home", "sc_forest"] {
            assert!(covered.get(scene).is_some_and(|&n| n > 0), "{scene}: someone was behind something: {covered:?}");
        }
    }
}
