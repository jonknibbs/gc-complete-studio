//! The CPU budget (phase 34, docs/cpu-budget.md): what each thing a studio game can have costs
//! the CPU a frame, measured in the emulator with its DMA timing model on
//! (`System::set_dma_timing`: a blit charges a machine cycle a pixel), and the compiler's
//! estimate (`gc_studio::cpu`) held to it. The tables of docs/cpu-budget.md:
//!
//! ```text
//! cargo nextest run -p gc-studio --test cpu_budget --run-ignored only --no-capture
//! ```
//!
//! Each row is a small scene built here, played for a while, then measured for FRAMES
//! vblanks: the CPU's busy cycles each vblank (every cycle but the main loop's wait for a tick
//! and `wait_vblank`'s, so logic, drawing, interrupts and the BIOS's handlers all count), the
//! worst vblank, and the pictures drawn a vblank (below 1, the game has slowed down). A row
//! with a count gives the cost of one thing: its scene less its base's, divided by the count.
//! Hardware numbers wait on the calibration ROM (docs/calibration.md); the emulator's timing
//! differs from the console's in places.

mod common;

use gc_core::button;
use gc_studio::MemFiles;
use gc_studio::image::{Pens, encode_png};

/// A vblank's machine cycles: 5.5296 MHz at 59.73 Hz.
const VBLANK: f64 = 5_529_600.0 / 59.73;
/// Vblanks played before measuring, and measured.
const WARM: u32 = 90;
const FRAMES: u32 = 120;

/// A scene to measure.
#[derive(Clone)]
struct Scene {
    kind: &'static str,
    w: usize,
    h: usize,
    player: (i32, i32),
    actors: Vec<String>,
    /// The scene's init script's events.
    init: String,
    /// More of the scene's fields (`, "triggers": {...}`).
    scene: String,
    /// More of project.json's fields.
    project: String,
    /// Buttons held throughout.
    hold: u16,
    /// Actors (the player too) that must still be there at the end.
    alive: usize,
}

impl Scene {
    fn new(kind: &'static str) -> Scene {
        let player = if kind == "pointclick" { (0, 0) } else { (8, 120) };
        Scene {
            kind,
            w: 200,
            h: 160,
            player,
            actors: vec![],
            init: String::new(),
            scene: String::new(),
            project: String::new(),
            hold: 0,
            alive: (kind != "pointclick") as usize,
        }
    }

    /// `n` actors of `sprite` with `more` fields each, spread over the screen.
    fn actors(mut self, n: usize, sprite: &str, more: &str) -> Scene {
        for i in 0..n {
            let (x, y) = (24 + (i % 4) as i32 * 44, 16 + (i / 4) as i32 * 40);
            let more = more.replace("{X}", &x.to_string()).replace("{Y}", &y.to_string());
            self.actors.push(format!(
                r#""a{i}": {{ "name": "A{i}", "sprite": "{sprite}", "x": {x}, "y": {y}, "direction": "right", "solid": false{more} }}"#
            ));
        }
        self.alive += n;
        self
    }

    fn init(mut self, events: &str) -> Scene {
        self.init = events.to_owned();
        self
    }

    fn scene(mut self, fields: &str) -> Scene {
        self.scene = fields.to_owned();
        self
    }

    fn project(mut self, fields: &str) -> Scene {
        self.project = fields.to_owned();
        self
    }

    fn hold(mut self, buttons: u16) -> Scene {
        self.hold = buttons;
        self
    }

    fn size(mut self, w: usize, h: usize) -> Scene {
        self.w = w;
        self.h = h;
        self
    }

    fn player(mut self, x: i32, y: i32) -> Scene {
        self.player = (x, y);
        self
    }

    fn files(&self) -> MemFiles {
        let mut f = MemFiles::default();
        let mut put = |path: &str, data: Vec<u8>| {
            f.0.insert(path.to_owned(), data);
        };
        let platform = if self.kind == "platformer" { r#", "platform": { "jumpHeight": 24 }"# } else { "" };
        put(
            "project.json",
            format!(
                r#"{{ "format": "gcs-project", "version": 1, "cart": {{ "name": "COST", "programId": "0000" }},
  "start": {{ "scene": "sc_room", "x": {}, "y": {}, "direction": "right" }},
  "player": {{ "sprite": "sp_box", "speed": 1{platform} }},
  "variables": {{ "v_a": {{ "name": "a", "kind": "number" }}, "v_b": {{ "name": "b", "kind": "number" }} }}{} }}"#,
                self.player.0, self.player.1, self.project
            )
            .into_bytes(),
        );
        // A platformer's floor: the bottom row of cells.
        let floor = if self.kind == "platformer" {
            let rows: Vec<String> =
                (0..self.h / 8).map(|r| format!("\"{}\"", if r == self.h / 8 - 1 { "#" } else { "." }.repeat(self.w / 8))).collect();
            format!(r#", "collision": [ {} ]"#, rows.join(", "))
        } else {
            String::new()
        };
        put(
            "scenes/room.json",
            format!(
                r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_room", "name": "Room", "type": "{}",
  "background": "bg_stripes"{floor}, "actors": {{ {} }}, "scripts": {{ "init": [ {} ] }}{} }}"#,
                self.kind,
                self.actors.join(", "),
                self.init,
                self.scene
            )
            .into_bytes(),
        );
        put(
            "backgrounds/stripes.json",
            br#"{ "format": "gcs-background", "version": 1, "id": "bg_stripes", "name": "Stripes", "source": "backgrounds/stripes.png" }"#.to_vec(),
        );
        let (w, h) = (self.w, self.h);
        let px = (0..w * h).map(|i| (((i % w) / 3 + (i / w) / 5) % 3) as u8).collect();
        put("backgrounds/stripes.png", encode_png(&Pens { w, h, px }, false));
        for (id, size) in [("sp_box", 8), ("sp_big", 16), ("sp_huge", 32)] {
            put(&format!("sprites/{id}.png"), encode_png(&Pens { w: size, h: size, px: vec![3; size * size] }, true));
            put(
                &format!("sprites/{id}.json"),
                format!(
                    r#"{{ "format": "gcs-sprite", "version": 1, "id": "{id}", "name": "{id}", "source": "sprites/{id}.png",
  "hitbox": {{ "x": 0, "y": 0, "w": {size}, "h": {size} }},
  "animations": {{ "idle": {{ "facings": {{ "all": [
    {{ "rect": {{ "x": 0, "y": 0, "w": {size}, "h": {size} }}, "origin": {{ "x": 0, "y": 0 }}, "duration": 255 }} ] }} }} }} }}"#
                )
                .into_bytes(),
            );
        }
        // Two frames of 8x8, each shown 4 ticks: an animated area that changes often.
        let px = (0..16 * 8).map(|i| if (i % 16) < 8 { 3 } else { 1 }).collect();
        put("sprites/anim.png", encode_png(&Pens { w: 16, h: 8, px }, true));
        put(
            "sprites/anim.json",
            br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_anim", "name": "Anim", "source": "sprites/anim.png",
  "hitbox": { "x": 0, "y": 0, "w": 8, "h": 8 },
  "animations": { "idle": { "facings": { "all": [
    { "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 0, "y": 0 }, "duration": 4 },
    { "rect": { "x": 8, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 0, "y": 0 }, "duration": 4 } ] } } } }"#
                .to_vec(),
        );
        let music = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shmup/music/saucers.json");
        put("music/saucers.json", std::fs::read(music).unwrap());
        put(
            "sounds/blip.json",
            br#"{ "format": "gcs-sound", "version": 1, "id": "sf_blip", "name": "Blip", "channel": 0, "ticksPerRow": 3,
  "instruments": { "blip": { "wave": [-8,-7,-6,-5,-4,-3,-2,-1,0,1,2,3,4,5,6,7,-8,-7,-6,-5,-4,-3,-2,-1,0,1,2,3,4,5,6,7], "volume": [28] } },
  "rows": ["C6 blip", "G6"] }"#
                .to_vec(),
        );
        let wave: Vec<i16> = (0..72_000).map(|i| if (i * 600 / 8000) % 2 == 0 { 20_000 } else { -20_000 }).collect();
        put("sounds/boom.wav", gc_studio::sound::wav_16(8000, &wave));
        put(
            "sounds/boom.json",
            br#"{ "format": "gcs-sound", "version": 1, "id": "sf_boom", "name": "Boom", "sample": "sounds/boom.wav" }"#.to_vec(),
        );
        // Particles that stay a while: a burst of a number of squares of 1x1 or 8x8.
        for (name, size) in [("fx_dot", 1), ("fx_square", 8)] {
            for n in [4, 8, 16] {
                let id = format!("{name}_{n}");
                put(
                    &format!("particles/{id}.json"),
                    format!(
                        r#"{{ "format": "gcs-particles", "version": 1, "id": "{id}", "name": "{id}",
  "shape": {{ "frames": [{{ "shade": 3, "size": {size} }}] }}, "burst": {n}, "spread": 32, "speed": 0.25, "life": 255 }}"#
                    )
                    .into_bytes(),
                );
            }
        }
        f
    }
}

/// What a scene measured.
#[derive(Clone, Copy)]
struct Stat {
    /// Busy cycles a vblank: the mean and the worst.
    mean: f64,
    worst: u64,
    /// Pictures drawn a vblank.
    pictures: f64,
}

fn measure(s: &Scene) -> Stat {
    let b = gc_studio::build(&s.files()).unwrap_or_else(|e| panic!("{}", e.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")));
    measure_build(&b, s.hold, s.alive, WARM)
}

/// A cart played with `hold` held, `actors` of them at least still there at the end.
fn measure_build(b: &gc_studio::Build, hold: u16, actors: usize, warm: u32) -> Stat {
    let l = |n: &str| b.label(n).unwrap_or_else(|| panic!("no {n}"));
    let idle = [l("main")..l("main.run"), l("wait_vblank.w")..l("wait_vblank.done")];
    let frame = l("frame");
    let mut sys = common::launch(&b.rom, |sys| sys.set_dma_timing(true));
    sys.input_mut().buttons = hold;
    for _ in 0..warm {
        sys.run_frame();
    }
    let (mut busy, mut pictures, mut frames) = (0u64, 0u32, vec![]);
    let mut at = sys.frame();
    let end = at + FRAMES as u64;
    while sys.frame() < end {
        let pc = sys.cpu().pc;
        pictures += (pc == frame) as u32;
        let t = sys.cycles();
        sys.step();
        if !idle.iter().any(|r| r.contains(&pc)) {
            busy += sys.cycles() - t;
        }
        if sys.frame() != at {
            frames.push(busy);
            busy = 0;
            at = sys.frame();
        }
    }
    let alive = (0..16u16).filter(|i| sys.peek(0xE100 + i * 32) & 1 != 0).count();
    assert!(alive >= actors, "{} actors of {} still there at the end", alive, actors);
    Stat {
        mean: frames.iter().sum::<u64>() as f64 / frames.len() as f64,
        worst: *frames.iter().max().unwrap(),
        pictures: pictures as f64 / FRAMES as f64,
    }
}

/// Scenes measured side by side, each on a thread and a console of its own.
fn measure_all(scenes: &[Scene]) -> Vec<Stat> {
    std::thread::scope(|t| {
        let all: Vec<_> = scenes.iter().map(|s| t.spawn(|| measure(s))).collect();
        all.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

fn pct(c: f64) -> String {
    format!("{:.0}%", 100.0 * c / VBLANK)
}

/// A table of scenes measured whole.
fn whole(title: &str, rows: &[(&str, Scene)]) {
    println!("\n### {title}\n");
    println!("| Scene | Busy a frame | Share | Worst frame | Pictures a frame |");
    println!("|---|---|---|---|---|");
    let scenes: Vec<Scene> = rows.iter().map(|r| r.1.clone()).collect();
    for ((what, _), m) in rows.iter().zip(measure_all(&scenes)) {
        println!("| {what} | {:.0} | {} | {} | {:.2} |", m.mean, pct(m.mean), m.worst, m.pictures);
    }
}

/// A table of things, each measured as `counts` of it added to `base`: one's cost.
/// A row of `each`: what it is, the counts measured, and the scene with that many.
type Row<'a> = (&'a str, &'a [usize], &'a dyn Fn(usize) -> Scene);

fn each(title: &str, base: &Scene, rows: &[Row]) {
    let b = measure(base);
    println!("\n### {title}\n");
    println!("Base: {:.0} cycles a frame ({}).\n", b.mean, pct(b.mean));
    println!("| Thing | Each, a frame | Share each | With the most | Its share | Pictures a frame |");
    println!("|---|---|---|---|---|---|");
    for (what, counts, make) in rows {
        let mut each = f64::NAN;
        let mut last = (0, b);
        let scenes: Vec<Scene> = counts.iter().map(|&n| make(n)).collect();
        for (&n, m) in counts.iter().zip(measure_all(&scenes)) {
            // Once the game slows down, a vblank holds less than a picture's drawing: the
            // largest count that keeps up gives the cost each.
            if m.pictures > 0.98 {
                each = (m.mean - b.mean) / n as f64;
            }
            last = (n, m);
        }
        let (n, m) = last;
        let each = if each.is_nan() { "-".to_owned() } else { format!("{each:.0} | {}", pct(each)) };
        let each = if each == "-" { "- | -".to_owned() } else { each };
        println!("| {what} | {each} | {n}: {:.0} | {} | {:.2} |", m.mean, pct(m.mean), m.pictures);
    }
}

/// An event that bursts the effect.
fn burst(fx: &str) -> String {
    format!(r#"{{ "id": "b", "type": "particles.burst", "effect": "{fx}", "x": 100, "y": 80 }}"#)
}

const PATROL: &str = r#", "movement": { "type": "patrol", "speed": 1 }"#;

/// The compiler's estimate of a scene against the emulator's measure of it, the player walking.
#[test]
fn the_estimate_is_what_the_emulator_measures() {
    let walk = Scene::new("topdown").hold(button::RIGHT);
    let mv = |t: &str| format!(r#", "movement": {{ "type": "{t}", "speed": 1 }}"#);
    let far = walk.clone().size(800, 160).player(100, 80);
    let trigs: Vec<String> = (0..12).map(|i| format!(r#""tr{i}": {{ "name": "Tr{i}", "rect": {{ "x": {}, "y": 8, "w": 8, "h": 8 }} }}"#, 100 + (i % 10) * 9)).collect();
    let hud = r#", "hud": { "place": "top", "height": 16, "paper": 0, "elements": [ { "id": "h1", "kind": "text", "text": "SCORE", "x": 0, "y": 4 }, { "id": "h2", "kind": "number", "var": "v_a", "x": 36, "y": 4 } ] }"#;
    let rows: Vec<(&str, Scene)> = vec![
        ("point and click", Scene::new("pointclick")),
        ("top-down", walk.clone()),
        ("platformer", Scene::new("platformer").hold(button::RIGHT)),
        ("shmup", Scene::new("shmup").hold(button::RIGHT)),
        ("scrolling", far.clone()),
        ("scrolling past 8 actors", far.clone().actors(8, "sp_box", "")),
        ("8 standing", walk.clone().actors(8, "sp_box", "")),
        ("6 standing, 32x32", walk.clone().actors(6, "sp_huge", "")),
        ("5 wandering", walk.clone().actors(5, "sp_box", &mv("wander"))),
        ("4 patrolling", walk.clone().actors(4, "sp_box", PATROL)),
        ("3 following", walk.clone().actors(3, "sp_box", &mv("follow"))),
        ("4 noticing", walk.clone().actors(4, "sp_box", r#", "notice": { "distance": 24, "movement": "static" }"#)),
        ("3 patrolling in a platformer", Scene::new("platformer").hold(button::RIGHT).actors(3, "sp_box", PATROL)),
        ("12 triggers", walk.clone().scene(&format!(r#", "triggers": {{ {} }}"#, trigs.join(", ")))),
        ("a HUD", walk.clone().project(hud)),
        ("8 particles", walk.clone().init(&burst("fx_square_8"))),
        ("8 particles and 4 standing", walk.clone().actors(4, "sp_box", "").init(&burst("fx_dot_8"))),
        ("a loop every tick", walk.clone().init(r#"{ "id": "lp", "type": "control.loop", "body": [
        { "id": "a", "type": "var.add", "var": "v_a", "value": 1 }, { "id": "b", "type": "var.add", "var": "v_b", "value": 1 },
        { "id": "c", "type": "var.add", "var": "v_a", "value": 1 }, { "id": "w", "type": "control.wait", "ticks": 1 } ] }"#)),
    ];
    let scenes: Vec<Scene> = rows.iter().map(|r| r.1.clone()).collect();
    let mut wrong = vec![];
    for ((what, s), m) in rows.iter().zip(measure_all(&scenes)) {
        assert!(m.pictures > 0.95, "{what} keeps up: {:.2}", m.pictures);
        let b = gc_studio::build(&s.files()).unwrap_or_else(|e| panic!("{:?}", e.errors));
        // The music in every scene here isn't played by it.
        let c = &b.usage.scenes[0];
        let est = c.parts.iter().filter(|p| p.what != "Music").map(|p| p.cycles).sum::<usize>() as f64;
        let off = 100.0 * (est / m.mean - 1.0);
        println!("{what}: estimated {est:.0}, measured {:.0} ({off:+.0}%)", m.mean);
        if !(-10.0..=15.0).contains(&off) {
            wrong.push(format!("{what}: estimated {est:.0}, measured {:.0} ({off:+.0}%)\n{:?}", m.mean, c.parts));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
#[ignore]
fn cpu_costs() {
    println!("A vblank is {VBLANK:.0} cycles.");
    let walk = Scene::new("topdown").hold(button::RIGHT);
    whole(
        "The engine and the player",
        &[
            ("Point and click, nothing in it", Scene::new("pointclick")),
            ("Top-down, the player standing", Scene::new("topdown")),
            ("Top-down, the player walking", walk.clone()),
            ("Platformer, the player standing", Scene::new("platformer")),
            ("Platformer, the player running", Scene::new("platformer").hold(button::RIGHT)),
            ("Shmup, the player flying", Scene::new("shmup").hold(button::RIGHT)),
            ("Top-down 800 wide, the player walking and the camera scrolling", walk.clone().size(800, 160).player(100, 80)),
            (
                "The same with 8 standing actors on the way",
                walk.clone().size(800, 160).player(100, 80).actors(8, "sp_box", ""),
            ),
        ],
    );

    let base = Scene::new("topdown");
    let mv = |t: &str| format!(r#", "movement": {{ "type": "{t}", "speed": 1 }}"#);
    let (patrol, wander, follow, flee) = (mv("patrol"), mv("wander"), mv("follow"), mv("flee"));
    let path = r#", "movement": { "type": "path", "speed": 1, "loop": true, "points": [{ "x": {X}, "y": 100 }, { "x": 180, "y": 100 }] }"#;
    let notice = r#", "notice": { "distance": 24, "movement": "follow" }"#;
    each(
        "Actors (top-down, the player standing)",
        &base,
        &[
            ("Standing, 8x8", &[1, 4, 8], &|n| base.clone().actors(n, "sp_box", "")),
            ("Standing, 16x16", &[1, 4, 8], &|n| base.clone().actors(n, "sp_big", "")),
            ("Standing, 32x32", &[1, 4, 8], &|n| base.clone().actors(n, "sp_huge", "")),
            ("Wandering, 8x8", &[1, 4, 8], &|n| base.clone().actors(n, "sp_box", &wander)),
            ("Patrolling, 8x8", &[1, 4, 8], &|n| base.clone().actors(n, "sp_box", &patrol)),
            ("Patrolling, 16x16", &[1, 4, 8], &|n| base.clone().actors(n, "sp_big", &patrol)),
            ("Following the player, 8x8", &[1, 4, 8], &|n| base.clone().actors(n, "sp_box", &follow)),
            ("Fleeing the player, 8x8", &[1, 4, 8], &|n| base.clone().actors(n, "sp_box", &flee)),
            ("On a path, 8x8", &[1, 4, 8], &|n| base.clone().actors(n, "sp_box", path)),
            ("Standing, looking for the player (notice), 8x8", &[1, 4, 8], &|n| base.clone().actors(n, "sp_box", notice)),
            ("Animated area, 8x8, a frame every 4 ticks", &[1, 4, 8], &|n| {
                let areas: Vec<String> = (0..n)
                    .map(|i| format!(r#""ar{i}": {{ "name": "Ar{i}", "x": {}, "y": {}, "sprite": "sp_anim", "animation": "idle" }}"#, 24 + (i % 4) * 44, 16 + (i / 4) * 40))
                    .collect();
                base.clone().scene(&format!(r#", "animatedAreas": {{ {} }}"#, areas.join(", ")))
            }),
        ],
    );

    let wide = Scene::new("topdown").size(800, 160);
    let far = |n: usize, more: &str| {
        let mut s = wide.clone().actors(n, "sp_box", more);
        for x in [24, 68, 112, 156] {
            s.actors = s.actors.iter().map(|a| a.replace(&format!(r#""x": {x},"#), &format!(r#""x": {},"#, x + 500))).collect();
        }
        s
    };
    each(
        "Off the screen (top-down, 800 wide, the player standing at the left)",
        &wide,
        &[("Standing", &[4, 8], &|n| far(n, "")), ("Wandering", &[4, 8], &|n| far(n, &wander)), ("Patrolling", &[4, 8], &|n| far(n, &patrol))],
    );
    let trigger = |s: &Scene, n: usize| {
        let trigs: Vec<String> = (0..n).map(|i| format!(r#""tr{i}": {{ "name": "Tr{i}", "rect": {{ "x": {}, "y": 8, "w": 8, "h": 8 }} }}"#, 100 + (i % 10) * 9)).collect();
        s.clone().scene(&format!(r#", "triggers": {{ {} }}"#, trigs.join(", ")))
    };
    let far_walk = walk.clone().size(800, 160).player(100, 80);
    each("Triggers, the player walking and the camera scrolling", &far_walk, &[("A trigger", &[8, 16], &|n| trigger(&far_walk, n))]);

    let plat = Scene::new("platformer");
    let shmup = Scene::new("shmup");
    each(
        "Actors in other scenes",
        &plat,
        &[
            ("Standing in a platformer (slot order), 8x8", &[1, 4, 8], &|n| plat.clone().actors(n, "sp_box", "")),
            ("Patrolling in a platformer", &[1, 4], &|n| plat.clone().actors(n, "sp_box", &patrol)),
            ("A moving platform", &[1, 4], &|n| plat.clone().actors(n, "sp_box", r#", "movement": { "type": "platform", "speed": 1, "range": 40 }"#)),
        ],
    );
    let fly = r#", "direction": "left", "movement": { "type": "zigzag", "speed": 1, "width": 16 }"#;
    each(
        "Shmup enemies",
        &shmup,
        &[("Zigzagging, 8x8", &[1, 4, 8], &|n| {
            let mut s = shmup.clone();
            for i in 0..n {
                s.actors.push(format!(r#""e{i}": {{ "name": "E{i}", "sprite": "sp_box", "x": {}, "y": {}, "solid": false{fly} }}"#, 120 + 8 * (i % 2), 10 + 18 * i));
            }
            s.alive += n;
            s
        })],
    );

    // Scenery in front: a 32x32 prop standing over each actor (its foot line below their feet).
    each(
        "Scenery in front",
        &base.clone().actors(8, "sp_box", ""),
        &[("A 32x32 prop in front of an actor (8 actors)", &[1, 4, 8], &|n| {
            let props: Vec<String> = (0..n)
                .map(|i| format!(r#"{{ "id": "p{i}", "sprite": "sp_huge", "frame": 0, "x": {}, "y": {}, "front": true, "footLine": 150 }}"#, 16 + (i % 4) as i32 * 44, 8 + (i / 4) as i32 * 40))
                .collect();
            base.clone().actors(8, "sp_box", "").scene(&format!(r#", "props": [ {} ]"#, props.join(", ")))
        })],
    );

    // A thread doing n events a tick.
    let events = |body: &str, n: usize| {
        let body: Vec<String> = (0..n).map(|i| body.replace("{I}", &i.to_string())).collect();
        format!(
            r#"{{ "id": "lp", "type": "control.loop", "body": [ {}, {{ "id": "w", "type": "control.wait", "ticks": 1 }} ] }}"#,
            body.join(", ")
        )
    };
    let threads = |n: usize| {
        let actors: Vec<String> = (0..n)
            .map(|i| {
                format!(
                    r#""t{i}": {{ "name": "T{i}", "sprite": "sp_box", "x": 180, "y": 0, "solid": false, "visible": false, "scripts": {{ "init": [ {{ "id": "lp{i}", "type": "control.loop", "body": [ {{ "id": "w{i}", "type": "control.wait", "ticks": 1 }} ] }} ] }} }}"#
                )
            })
            .collect();
        let mut s = base.clone();
        s.actors = actors;
        s.alive += n;
        s
    };
    each(
        "Script threads",
        &base,
        &[("A thread looping once a tick (on a hidden actor)", &[1, 4, 7], &threads)],
    );
    each(
        "Scripts (a script running every tick)",
        &base.clone().init(&events(r#"{ "id": "c", "type": "comment", "text": "" }"#, 1)),
        &[
            ("var.add (Add to a variable)", &[1, 5, 10], &|n| base.clone().init(&events(r#"{ "id": "e{I}", "type": "var.add", "var": "v_a", "value": 1 }"#, n))),
            ("var.set to an expression (a + b * 3)", &[1, 5, 10], &|n| {
                base.clone().init(&events(
                    r#"{ "id": "e{I}", "type": "var.set", "var": "v_a", "value": { "op": "+", "args": [{ "var": "v_a" }, { "op": "*", "args": [{ "var": "v_b" }, 3] }] } }"#,
                    n,
                ))
            }),
            ("control.if on a comparison", &[1, 5, 10], &|n| {
                base.clone().init(&events(
                    r#"{ "id": "e{I}", "type": "control.if", "condition": { "op": ">", "args": [{ "var": "v_a" }, 5] }, "then": [] }"#,
                    n,
                ))
            }),
            ("actor.set_position on the player", &[1, 5, 10], &|n| {
                base.clone().init(&events(r#"{ "id": "e{I}", "type": "actor.set_position", "actor": "$player", "x": 8, "y": 120 }"#, n))
            }),
        ],
    );

    each(
        "Triggers (the player outside them)",
        &base,
        &[("A trigger", &[1, 8, 16], &|n| {
            let trigs: Vec<String> =
                (0..n).map(|i| format!(r#""tr{i}": {{ "name": "Tr{i}", "rect": {{ "x": {}, "y": 8, "w": 8, "h": 8 }} }}"#, 100 + (i % 10) * 9)).collect();
            base.clone().scene(&format!(r#", "triggers": {{ {} }}"#, trigs.join(", ")))
        })],
    );

    let print = |text: &str| format!(r#"{{ "id": "p", "type": "text.print", "text": "{text}", "row": 0, "column": 0 }}"#);
    let hud = r#", "hud": { "place": "top", "height": 16, "paper": 0, "elements": [
      { "id": "h1", "kind": "text", "text": "SCORE", "x": 0, "y": 4 },
      { "id": "h2", "kind": "number", "var": "v_a", "x": 36, "y": 4 },
      { "id": "h3", "kind": "bar", "var": "v_b", "max": 100, "x": 120, "y": 5 } ] }"#;
    let count = r#"{ "id": "lp", "type": "control.loop", "body": [
        { "id": "a", "type": "var.add", "var": "v_a", "value": 1 },
        { "id": "b", "type": "var.set", "var": "v_b", "value": { "op": "%", "args": [{ "var": "v_a" }, 100] } },
        { "id": "w", "type": "control.wait", "ticks": 1 } ] }"#;
    let count_print = r#"{ "id": "lp", "type": "control.loop", "body": [
        { "id": "a", "type": "var.add", "var": "v_a", "value": 1 },
        { "id": "p", "type": "text.print", "text": "SCORE {$v_a}", "row": 0, "column": 0 },
        { "id": "w", "type": "control.wait", "ticks": 1 } ] }"#;
    whole(
        "Text and the HUD (top-down, the player standing)",
        &[
            ("Nothing (the base)", base.clone()),
            ("A line of printed text (30 characters), once", base.clone().init(&print("SCORE 00000  LIVES 3  TIME 99"))),
            ("Printed text with a value, printed again every tick", base.clone().init(count_print)),
            ("The text box open", base.clone().init(r#"{ "id": "t", "type": "text.show", "pages": ["Hello there, traveller."] }"#)),
            ("A HUD band: text, a number and a bar, unchanged", base.clone().project(hud)),
            ("The same HUD, the number and bar changing every tick", base.clone().project(hud).init(count)),
        ],
    );

    let blips = r#"{ "id": "lp", "type": "control.loop", "body": [
        { "id": "s", "type": "sound.effect", "sound": "sf_blip" },
        { "id": "w", "type": "control.wait", "ticks": 8 } ] }"#;
    whole(
        "Sound (top-down, the player standing)",
        &[
            ("Nothing (the base)", base.clone()),
            ("Music playing", base.clone().init(r#"{ "id": "m", "type": "sound.music", "music": "mu_saucers" }"#)),
            ("A sound effect every 8 ticks", base.clone().init(blips)),
            ("A sample playing (8 kHz)", base.clone().init(r#"{ "id": "s", "type": "sound.effect", "sound": "sf_boom" }"#)),
        ],
    );

    each(
        "Particles (top-down, the player standing; drawn again every frame)",
        &base,
        &[
            ("A particle, 1x1", &[4, 8, 16], &|n| base.clone().init(&burst(&format!("fx_dot_{n}")))),
            ("A particle, 8x8", &[4, 8, 16], &|n| base.clone().init(&burst(&format!("fx_square_{n}")))),
        ],
    );
}

/// Where a scene's busy cycles go: each cycle put to the engine routine (the label before it,
/// in the bank mapped there) it was spent in, the BIOS's below $4000 as one. The routines
/// taking the most, a frame. `docs/cpu-budget.md`, What is left, comes from these.
fn profile(what: &str, s: &Scene) {
    let b = gc_studio::build(&s.files()).unwrap_or_else(|e| panic!("{}", e.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")));
    let l = |n: &str| b.label(n).unwrap();
    let idle = [l("main")..l("main.run"), l("wait_vblank.w")..l("wait_vblank.done")];
    // Global labels by bank, sorted.
    let mut labels: std::collections::BTreeMap<u8, Vec<(u16, String)>> = Default::default();
    for line in b.sym.lines() {
        let (at, name) = line.split_once(' ').unwrap();
        if name.contains('.') || at.starts_with("--") {
            continue;
        }
        let (bank, addr) = at.split_once(':').unwrap();
        labels.entry(u8::from_str_radix(bank, 16).unwrap()).or_default().push((u16::from_str_radix(addr, 16).unwrap(), name.to_owned()));
    }
    for v in labels.values_mut() {
        v.sort();
    }
    let name = |sys: &gc_core::System, pc: u16| -> String {
        if pc < 0x4000 {
            return "(the BIOS)".into();
        }
        let bank = if pc < 0x6000 { 0x20 } else if pc < 0x8000 { sys.peek(0x27) } else { sys.peek(0x28) };
        let v = labels.get(&bank).map(Vec::as_slice).unwrap_or(&[]);
        match v.partition_point(|(a, _)| *a <= pc) {
            0 => format!("?{bank:02X}:{pc:04X}"),
            i => v[i - 1].1.clone(),
        }
    };
    let mut sys = common::launch(&b.rom, |sys| sys.set_dma_timing(true));
    sys.input_mut().buttons = s.hold;
    for _ in 0..WARM {
        sys.run_frame();
    }
    let mut spent: std::collections::HashMap<String, u64> = Default::default();
    let end = sys.frame() + FRAMES as u64;
    while sys.frame() < end {
        let pc = sys.cpu().pc;
        let t = sys.cycles();
        let n = if idle.iter().any(|r| r.contains(&pc)) { None } else { Some(name(&sys, pc)) };
        sys.step();
        if let Some(n) = n {
            *spent.entry(n).or_default() += sys.cycles() - t;
        }
    }
    let mut v: Vec<_> = spent.into_iter().collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.1));
    let total: u64 = v.iter().map(|x| x.1).sum();
    println!("\n{what}: {:.0} a frame", total as f64 / FRAMES as f64);
    for (n, c) in v.iter().take(14) {
        println!("  {n:<20} {:>7.0}  {:>4.1}%", *c as f64 / FRAMES as f64, 100.0 * *c as f64 / total as f64);
    }
}

#[test]
#[ignore]
fn cpu_profiles() {
    let base = Scene::new("topdown");
    profile("Point and click, nothing in it", &Scene::new("pointclick"));
    profile("Top-down, the player standing", &base);
    profile("8 standing actors", &base.clone().actors(8, "sp_box", ""));
    profile("4 patrolling actors", &base.clone().actors(4, "sp_box", r#", "movement": { "type": "patrol", "speed": 1 }"#));
    profile("4 actors on a path", &base.clone().actors(4, "sp_box", r#", "movement": { "type": "path", "speed": 1, "loop": true, "points": [{ "x": {X}, "y": 100 }, { "x": 180, "y": 100 }] }"#));
    profile("10 Add to a variable every tick", &base.clone().init(r#"{ "id": "lp", "type": "control.loop", "body": [
        { "id": "a0", "type": "var.add", "var": "v_a", "value": 1 }, { "id": "a1", "type": "var.add", "var": "v_a", "value": 1 },
        { "id": "a2", "type": "var.add", "var": "v_a", "value": 1 }, { "id": "a3", "type": "var.add", "var": "v_a", "value": 1 },
        { "id": "a4", "type": "var.add", "var": "v_a", "value": 1 }, { "id": "a5", "type": "var.add", "var": "v_a", "value": 1 },
        { "id": "a6", "type": "var.add", "var": "v_a", "value": 1 }, { "id": "a7", "type": "var.add", "var": "v_a", "value": 1 },
        { "id": "a8", "type": "var.add", "var": "v_a", "value": 1 }, { "id": "a9", "type": "var.add", "var": "v_a", "value": 1 },
        { "id": "w", "type": "control.wait", "ticks": 1 } ] }"#));
    profile("A sample playing", &base.clone().init(r#"{ "id": "s", "type": "sound.effect", "sound": "sf_boom" }"#));
    profile("Printed text with a value, every tick", &base.clone().init(r#"{ "id": "lp", "type": "control.loop", "body": [
        { "id": "a", "type": "var.add", "var": "v_a", "value": 1 },
        { "id": "p", "type": "text.print", "text": "SCORE {$v_a}", "row": 0, "column": 0 },
        { "id": "w", "type": "control.wait", "ticks": 1 } ] }"#));
    let mut tr = base.clone();
    let trigs: Vec<String> = (0..16).map(|i| format!(r#""tr{i}": {{ "name": "Tr{i}", "rect": {{ "x": {}, "y": 8, "w": 8, "h": 8 }} }}"#, 100 + (i % 10) * 9)).collect();
    tr.scene = format!(r#", "triggers": {{ {} }}"#, trigs.join(", "));
    profile("16 triggers", &tr);
}

/// A scene past the limit is warned about, saying what to cut; the game's own limit moves it.
#[test]
fn a_scene_past_the_limit_is_a_warning_naming_what_to_cut() {
    let busy = |s: Scene| -> Vec<String> {
        let b = gc_studio::build(&s.files()).unwrap_or_else(|e| panic!("{:?}", e.errors));
        b.warnings.into_iter().map(|w| w.to_string()).filter(|w| w.contains("of each frame is busy")).collect()
    };
    assert!(busy(Scene::new("topdown").actors(3, "sp_box", PATROL)).is_empty());
    let w = busy(Scene::new("topdown").actors(10, "sp_box", PATROL));
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].starts_with("scenes/room.json: ") && w[0].contains("goes on 10 actors that patrol (68%)"), "{}", w[0]);
    // Particles count with the rest: neither these actors nor the burst is too much alone.
    let six = Scene::new("topdown").actors(6, "sp_box", "");
    assert!(busy(six.clone()).is_empty() && busy(Scene::new("topdown").init(&burst("fx_dot_8"))).is_empty());
    let w = busy(six.init(&burst("fx_dot_16")));
    assert!(w.len() == 1 && w[0].contains("goes on 16 particles at once (60%)"), "{w:?}");
    assert!(busy(Scene::new("topdown").actors(10, "sp_box", PATROL).project(r#", "cpuLimit": 95"#)).is_empty(), "the game's own limit");
    assert_eq!(busy(Scene::new("topdown").actors(3, "sp_box", PATROL).project(r#", "cpuLimit": 30"#)).len(), 1);
}

/// What the estimate takes for the examples, and that the scenes they start in are measured
/// near it or under: it is a scene with everything going.
#[test]
fn the_examples_start_under_their_estimates() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut n = 0;
    std::thread::scope(|t| {
        for dir in std::fs::read_dir(root).unwrap().map(|d| d.unwrap().path()).filter(|d| d.join("project.json").exists()) {
            n += 1;
            t.spawn(move || {
                // Past the scene's name and its opening scripts.
                let name = dir.file_name().unwrap().to_string_lossy().into_owned();
                let b = gc_studio::build(&gc_studio::DirFiles(dir)).unwrap_or_else(|e| panic!("{name}: {:?}", e.errors));
                let start = measure_build(&b, 0, 0, 600);
                let most = b.usage.scenes.iter().max_by_key(|c| c.cycles).unwrap();
                println!("{name}: starts at {:.0}; the busiest is {} at {}%: {:?}", start.mean, most.name, most.percent(), most.parts);
                assert!(start.mean < 1.1 * most.cycles as f64, "{name}: {:.0} measured, {} at most", start.mean, most.cycles);
                assert!(!b.warnings.iter().any(|w| w.message.contains("of each frame is busy")), "{name}: {:?}", b.warnings);
            });
        }
    });
    assert!(n >= 5, "{n} examples");
}
