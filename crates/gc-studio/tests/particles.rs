//! Particles (phase 24, milestone 1; docs/engine.md, Particles): bursts in the engine, at a
//! point and at an actor, checked against `gc_studio::particles` (the editor's preview) tick
//! for tick from the pool in RAM; drawn and restored on both pages, so the screen is the
//! background and actors again when the last one dies, while the camera scrolls too; frozen
//! while the text box is open; the pool full. Then emitters, weather and walls (milestone 2),
//! and pictures and the build's budget (milestone 3). Runs under the open BIOS (common::Run) and, for
//! the screen, under the console's BIOS when its dumps are found (common::launch).

mod common;

use common::{Run, compiled, errors_of, project};
use gc_core::button;
use gc_studio::MemFiles;
use gc_studio::image::{Pens, encode_png};
use gc_studio::particles::{self, EM_MAX, EM_SIZE, Effect, P_SIZE, PA_MAX, POOL, Place, Pool};
use gc_studio::project::N;

/// A spark: 8 particles in every direction, slowing, falling, shrinking.
const SPARK: &str = r#"{ "format": "gcs-particles", "version": 1, "id": "fx_spark", "name": "Spark",
  "shape": { "frames": [{ "shade": 3, "size": 3 }, { "shade": 2, "size": 2 }, { "shade": 3, "size": 1 }], "ticks": 6 },
  "burst": 8, "spread": 32, "speed": [0.5, 2.0], "gravity": 0.0625, "drag": 4, "life": [20, 40] }"#;

/// A still dot that lives 255 ticks, 4 pixels above where it's put.
const DOT: &str = r#"{ "format": "gcs-particles", "version": 1, "id": "fx_dot", "name": "Dot",
  "shape": { "frames": [{ "shade": 3, "size": 2 }] }, "start": { "dx": 0, "dy": -4 },
  "speed": 0, "life": 255 }"#;

/// The one-screen scene of `common::project`, with no walls.
const OPEN: Place = Place { w: 200, h: 160, grid: &[], view_x: 0, view_y: 0, view_h: 160 };

fn effect(json: &str) -> Effect {
    let v = gc_studio::json::parse(json).unwrap();
    particles::load("particles/x.json", &N::root(&v)).unwrap()
}

/// The point-and-click project of `common::project` with the effects in `particles/`.
fn with_effects(events: &str, effects: &[&str]) -> MemFiles {
    let mut f = project(events);
    for (i, e) in effects.iter().enumerate() {
        f.0.insert(format!("particles/e{i}.json"), e.as_bytes().to_vec());
    }
    f
}

/// Every tick from now on, v_b = engine.tick and v_c = engine.particles.
const WATCH: &str = r#"{ "id": "w", "type": "control.loop", "body": [
      { "id": "w1", "type": "var.set", "var": "v_b", "value": { "engine": "tick" } },
      { "id": "w2", "type": "var.set", "var": "v_c", "value": { "engine": "particles" } },
      { "id": "w3", "type": "control.wait", "ticks": 1 } ] }"#;

/// The pool's records in RAM, P_LIFE to P_FT of each.
fn pool(r: &Run) -> Vec<[u8; 14]> {
    (0..PA_MAX as u16)
        .map(|i| std::array::from_fn(|k| r.sys.peek(POOL + i * P_SIZE + k as u16)))
        .collect()
}

fn model_bytes(m: &Pool) -> Vec<[u8; 14]> {
    m.p.iter().map(|p| if p.life == 0 { [0; 14] } else { p.bytes() }).collect()
}

/// Only the live records (a dead one keeps what it had).
fn live(v: Vec<[u8; 14]>) -> Vec<[u8; 14]> {
    v.into_iter().map(|r| if r[0] == 0 { [0; 14] } else { r }).collect()
}

#[test]
fn a_burst_moves_as_the_preview_says() {
    let events = format!(
        r#"{{ "id": "d", "type": "control.wait", "ticks": 120 }},
           {{ "id": "b", "type": "particles.burst", "effect": "fx_spark", "x": 100, "y": 80 }},
           {{ "id": "t", "type": "var.set", "var": "v_a", "value": {{ "engine": "tick" }} }}, {WATCH}"#
    );
    let fx = [effect(SPARK)];
    let mut r = Run::start(&compiled(&with_effects(&events, &[SPARK])));
    let bg = r.sys.framebuffer()[0];
    assert_eq!(r.var("v_a"), -1, "not yet");
    while r.var("v_a") == -1 {
        r.frames(1);
    }
    let burst_tick = r.var("v_a") as u16;
    let mut model = Pool::default();
    model.burst(&fx, 0, 100, 80, &OPEN);
    let mut at = burst_tick;
    let mut seen = false;
    let mut live_frames = 0;
    for frame in 0..80 {
        let now = r.var("v_b") as u16;
        // The frame may have ended between the particles' tick and the script's: one tick
        // ahead of v_b is right too.
        while at < now {
            model.tick(&fx, &OPEN, false);
            at += 1;
        }
        let ram = live(pool(&r));
        if ram != model_bytes(&model) {
            let mut ahead = model.clone();
            ahead.tick(&fx, &OPEN, false);
            assert_eq!(ram, model_bytes(&ahead), "frame {frame}, tick {now}: the pool is the preview's");
        } else {
            assert_eq!(r.var("v_c") as usize, model.alive(), "engine.particles");
        }
        live_frames += (model.alive() > 0) as u32;
        if frame == 10 {
            r.shot("particles-burst");
        }
        seen |= r.sys.framebuffer().iter().any(|&p| p != bg);
        r.frames(1);
    }
    assert!(seen, "the particles were drawn");
    assert!(live_frames >= 18, "compared while they lived: {live_frames} frames");
    assert_eq!(model.alive(), 0, "every particle's life is over");
    assert_eq!(r.var("v_c"), 0);
    assert!(r.sys.framebuffer().iter().all(|&p| p == bg), "the screen is the background again");
}

#[test]
fn a_burst_at_an_actor_starts_at_its_middle() {
    // The scene's player isn't there (point and click): a burst at it makes nothing.
    let events = r#"{ "id": "b", "type": "particles.burst", "effect": "fx_dot", "actor": "$player" },
                    { "id": "c", "type": "var.set", "var": "v_a", "value": { "engine": "particles" } }"#;
    let r = Run::start(&compiled(&with_effects(events, &[DOT])));
    assert_eq!(r.var("v_a"), 0, "no actor: no particles");
    // An actor: sp_box's hitbox is 8x4 at its origin less (4, 4); the dot is 4 above its middle.
    let mut f = with_effects(
        r#"{ "id": "b", "type": "particles.burst", "effect": "fx_dot", "actor": "a_box" }"#,
        &[DOT],
    );
    let scene = String::from_utf8(f.0["scenes/sc_main.json"].clone()).unwrap().replace(
        r#""scripts""#,
        r#""actors": { "a_box": { "name": "box", "sprite": "sp_box", "x": 50, "y": 60 } }, "scripts""#,
    );
    f.0.insert("scenes/sc_main.json".into(), scene.into_bytes());
    let r = Run::start(&compiled(&f));
    let p = pool(&r);
    let alive: Vec<_> = p.iter().filter(|p| p[0] != 0).collect();
    assert_eq!(alive.len(), 1);
    let (x, y) = (u16::from_be_bytes([alive[0][2], alive[0][3]]), u16::from_be_bytes([alive[0][5], alive[0][6]]));
    assert_eq!((x, y), (50 - 4 + 4, 60 - 4 + 2 - 4), "its hitbox's middle, then the effect's offset");
}

#[test]
fn a_full_pool_drops_the_new_ones() {
    let events = r#"{ "id": "b1", "type": "particles.burst", "effect": "fx_dot", "x": 20, "y": 20 },
        { "id": "l", "type": "control.loop", "count": 20, "body": [
          { "id": "b2", "type": "particles.burst", "effect": "fx_dot", "x": 40, "y": 20 } ] },
        { "id": "c", "type": "var.set", "var": "v_a", "value": { "engine": "particles" } }"#;
    let r = Run::start(&compiled(&with_effects(events, &[DOT])));
    assert_eq!(r.var("v_a"), PA_MAX as i16, "the pool is full");
    let drop = u16::from_be_bytes([r.sys.peek(POOL + P_SIZE * PA_MAX as u16 + 3), r.sys.peek(POOL + P_SIZE * PA_MAX as u16 + 4)]);
    assert_eq!(drop, 21 - PA_MAX as u16, "the rest were dropped");
    // The first is still the first: one already showing never loses its place.
    assert_eq!(u16::from_be_bytes([r.sys.peek(POOL + 2), r.sys.peek(POOL + 3)]), 20);
}

#[test]
fn particles_hold_while_the_text_box_is_open() {
    let events = r#"{ "id": "b", "type": "particles.burst", "effect": "fx_spark", "x": 100, "y": 40 },
        { "id": "t", "type": "text.show", "pages": ["Hold on"] }"#;
    let mut r = Run::start(&compiled(&with_effects(events, &[SPARK])));
    let before = pool(&r);
    r.frames(30);
    assert_eq!(pool(&r), before, "nothing moved while the box was open");
    assert!(before.iter().any(|p| p[0] != 0));
    r.press(button::A);
    r.frames(10);
    assert_ne!(pool(&r), before, "they move again once it closes");
}

#[test]
fn an_unknown_effect_is_an_error() {
    let e = errors_of(&with_effects(r#"{ "id": "b", "type": "particles.burst", "effect": "fx_nope", "x": 1, "y": 1 }"#, &[DOT]));
    assert!(e.contains("there is no particle effect \"fx_nope\""), "{e}");
}

/// A top-down scene 400 pixels wide on a striped background (so a rectangle restored wrong
/// shows), with these start events.
fn wide(events: &str) -> MemFiles {
    let mut f = MemFiles::default();
    f.0.insert(
        "project.json".into(),
        br#"{ "format": "gcs-project", "version": 1, "cart": { "name": "PARTS", "programId": "0000" },
  "start": { "scene": "sc_wide", "x": 40, "y": 80, "direction": "right" },
  "player": { "sprite": "sp_box", "speed": 2 } }"#
            .to_vec(),
    );
    f.0.insert(
        "scenes/wide.json".into(),
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_wide", "name": "Wide", "type": "topdown",
  "background": "bg_stripes", "scripts": {{ "init": [ {events} ] }} }}"#
        )
        .into_bytes(),
    );
    f.0.insert(
        "backgrounds/stripes.json".into(),
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_stripes", "name": "Stripes", "source": "backgrounds/stripes.png" }"#.to_vec(),
    );
    let px = (0..400 * 160).map(|i| (((i % 400) / 3 + (i / 400) / 5) % 3) as u8).collect();
    f.0.insert("backgrounds/stripes.png".into(), encode_png(&Pens { w: 400, h: 160, px }, false));
    f.0.insert("sprites/box.png".into(), encode_png(&Pens { w: 8, h: 8, px: vec![3; 64] }, true));
    f.0.insert(
        "sprites/box.json".into(),
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
              "hitbox": { "x": 0, "y": 0, "w": 8, "h": 8 },
              "animations": { "idle": { "facings": { "all": [
                { "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 0, "y": 0 }, "duration": 255 } ] } } } }"#
            .to_vec(),
    );
    f
}

/// `wide`, the player walking right with the camera, a burst at it every 20 ticks with
/// `burst` on, then none: the screen ends the same as without them, pixel for pixel.
fn scroller(burst: bool) -> (Vec<u8>, u8) {
    let events = if burst {
        r#"{ "id": "d", "type": "control.wait", "ticks": 160 },
           { "id": "l", "type": "control.loop", "count": 6, "body": [
             { "id": "b", "type": "particles.burst", "effect": "fx_spark", "actor": "$player" },
             { "id": "w", "type": "control.wait", "ticks": 20 } ] }"#
    } else {
        ""
    };
    let mut f = wide(events);
    f.0.insert("particles/spark.json".into(), SPARK.as_bytes().to_vec());
    let mut sys = common::launch(&compiled(&f).rom, |_| {});
    for _ in 0..150 {
        sys.run_frame();
    }
    sys.input_mut().buttons = button::RIGHT;
    let mut most = 0;
    for i in 0..120 {
        sys.run_frame();
        most = most.max(sys.peek(POOL + P_SIZE * PA_MAX as u16 + 2));
        if burst && i == 50 {
            let path = std::env::temp_dir().join("gcs-particles-scroll.png");
            std::fs::write(path, gc_host::png::encode_rgba(200, 160, &sys.framebuffer_rgba())).unwrap();
        }
    }
    sys.input_mut().buttons = 0;
    for _ in 0..60 {
        sys.run_frame();
    }
    (sys.framebuffer().to_vec(), most)
}

#[test]
fn the_screen_is_whole_again_after_a_scroll_full_of_particles() {
    let ((with, most), (without, _)) = (scroller(true), scroller(false));
    assert!(most >= 8, "particles flew while the camera moved: {most} at most");
    let differ = with.iter().zip(&without).filter(|(a, b)| a != b).count();
    assert_eq!(differ, 0, "pixels left by particles");
}

/// The emitters in RAM: (effect + 1, x, y, ticks to the next burst, bursts left), 0 a free one.
fn emitters(b: &gc_studio::Build, sys: &gc_core::System) -> Vec<(u8, u16, u16, u8, u16)> {
    let at = b.label("pa_em").unwrap();
    let word = |a: u16| u16::from_be_bytes([sys.peek(a), sys.peek(a + 1)]);
    (0..EM_MAX as u16).map(|i| at + i * EM_SIZE).map(|a| (sys.peek(a), word(a + 3), word(a + 5), sys.peek(a + 7), word(a + 8))).collect()
}

/// Play a game whose start script waits, starts something and sets v_a to the tick, then
/// watches (WATCH); `start` does the same to the model. Every frame for `frames`, the pool in
/// RAM is the model's, at the script's tick or one ahead of it. The most alive at once.
fn as_the_preview(b: &gc_studio::Build, fx: &[Effect], at: &Place, frames: u32, start: impl Fn(&mut Pool)) -> usize {
    let mut r = Run::start(b);
    while r.var("v_a") == -1 {
        r.frames(1);
    }
    let mut tick = r.var("v_a") as u16;
    let mut model = Pool::default();
    start(&mut model);
    let mut most = 0;
    for frame in 0..frames {
        let now = r.var("v_b") as u16;
        while tick < now {
            model.tick(fx, at, false);
            tick += 1;
        }
        let ram = live(pool(&r));
        if ram != model_bytes(&model) {
            let mut ahead = model.clone();
            ahead.tick(fx, at, false);
            assert_eq!(ram, model_bytes(&ahead), "frame {frame}, tick {now}: the pool is the preview's");
        }
        most = most.max(model.alive());
        if frame == 20 {
            // Drawn too, not only moved.
            r.shot(&format!("particles-{}", fx[0].id));
            let bg = r.sys.framebuffer()[0];
            assert!(r.sys.framebuffer().iter().any(|&p| p != bg), "{}: particles on the screen", fx[0].id);
        }
        r.frames(1);
    }
    most
}

/// `events` once a while has passed, then v_a = the tick, then the watch.
fn later(events: &str) -> String {
    format!(r#"{{ "id": "d", "type": "control.wait", "ticks": 120 }}, {events},
        {{ "id": "t", "type": "var.set", "var": "v_a", "value": {{ "engine": "tick" }} }}, {WATCH}"#)
}

/// Smoke: 2 puffs every 7 ticks from a 20x6 box, rising; 6 bursts in all.
const SMOKE: &str = r#"{ "format": "gcs-particles", "version": 1, "id": "fx_smoke", "name": "Smoke",
  "shape": { "frames": [{ "shade": 1, "size": 4 }, { "shade": 2, "size": 2 }], "ticks": 9 }, "burst": 2, "every": 7, "count": 6,
  "start": { "kind": "box", "w": 20, "h": 6, "dy": -3 }, "spread": 3, "speed": [0.25, 0.75], "gravity": -0.0078125, "life": [15, 35] }"#;

#[test]
fn an_emitter_makes_its_bursts_as_the_preview_says() {
    let fx = [effect(SMOKE)];
    let b = compiled(&with_effects(&later(r#"{ "id": "e", "type": "particles.emit", "effect": "fx_smoke", "x": 100, "y": 90 }"#), &[SMOKE]));
    let most = as_the_preview(&b, &fx, &OPEN, 100, |m| m.emit(&fx, 0, 100, 90));
    assert!(most >= 6, "puffs from several bursts at once: {most}");
    // Its 6 bursts made, it is free again and the screen is clean.
    let mut r = Run::start(&b);
    r.frames(260);
    assert!(emitters(&b, &r.sys).iter().all(|e| e.0 == 0));
    let bg = r.sys.framebuffer()[0];
    assert!(r.sys.framebuffer().iter().all(|&p| p == bg), "the background again");
}

/// `common::project`'s scene with these fields too.
fn with_fields(mut f: MemFiles, fields: &str) -> MemFiles {
    let s = String::from_utf8(f.0["scenes/sc_main.json"].clone()).unwrap().replace(r#""scripts""#, &format!(r#"{fields}, "scripts""#));
    f.0.insert("scenes/sc_main.json".into(), s.into_bytes());
    f
}

/// A room 10 cells by 8 in the middle of the screen: its rows, and the grid of them.
fn room() -> (String, Vec<u8>) {
    let solid = |x: usize, y: usize| (7..18).contains(&x) && (6..15).contains(&y) && (x == 7 || x == 17 || y == 6 || y == 14);
    let rows: Vec<String> = (0..20).map(|y| (0..25).map(|x| if solid(x, y) { '#' } else { '.' }).collect()).collect();
    let grid = (0..500).map(|i| solid(i % 25, i / 25) as u8).collect();
    (format!(r#""collision": {}"#, rows.iter().map(|r| format!("\"{r}\"")).collect::<Vec<_>>().join(", ").replacen('"', "[\"", 1) + "]"), grid)
}

#[test]
fn walls_stop_particles_or_turn_them_back() {
    let (rows, grid) = room();
    let at = Place { grid: &grid, ..OPEN };
    for walls in ["bounce", "stop"] {
        let json = format!(
            r#"{{ "format": "gcs-particles", "version": 1, "id": "fx_{walls}", "name": "W", "shape": {{ "frames": [{{ "shade": 3, "size": 2 }}] }},
  "burst": 12, "spread": 32, "speed": [1.0, 3.0], "gravity": 0.03125, "life": [60, 90], "walls": "{walls}" }}"#
        );
        let fx = [effect(&json)];
        let events = later(&format!(r#"{{ "id": "b", "type": "particles.burst", "effect": "fx_{walls}", "x": 100, "y": 80 }}"#));
        let b = compiled(&with_fields(with_effects(&events, &[&json]), &rows));
        as_the_preview(&b, &fx, &at, 100, |m| m.burst(&fx, 0, 100, 80, &at));
        // And the model does what the words say.
        let mut m = Pool::default();
        m.burst(&fx, 0, 100, 80, &at);
        for _ in 0..50 {
            m.tick(&fx, &at, false);
            for p in m.p.iter().filter(|p| p.life != 0) {
                let (x, y) = p.pos();
                assert!((64..136).contains(&x) && (56..112).contains(&y), "{walls}: inside the room, not at {x}, {y}");
            }
        }
        assert_eq!(m.alive(), if walls == "bounce" { 12 } else { 0 }, "{walls}");
    }
}

/// Snow: one flake every 6 ticks along the top, drifting down.
const SNOW: &str = r#"{ "format": "gcs-particles", "version": 1, "id": "fx_snow", "name": "Snow",
  "shape": { "frames": [{ "shade": 3, "size": 2 }] }, "every": 6, "start": { "kind": "top" },
  "direction": 16, "spread": 3, "speed": [1.0, 2.0], "life": 255 }"#;

#[test]
fn weather_falls_from_the_scenes_start_as_the_preview_says() {
    let fx = [effect(SNOW)];
    // The scene's start is the model's: its first burst at the tick after its script ran.
    let events = format!(r#"{{ "id": "t", "type": "var.set", "var": "v_a", "value": {{ "engine": "tick" }} }}, {WATCH}"#);
    let b = compiled(&with_fields(with_effects(&events, &[SNOW]), r#""weather": "fx_snow""#));
    let mut r = Run::start(&b);
    let mut model = Pool::default();
    model.emit(&fx, 0, 0, 0);
    let mut tick = r.var("v_a") as u16;
    for frame in 0..250 {
        let now = r.var("v_b") as u16;
        while tick < now {
            model.tick(&fx, &OPEN, false);
            tick += 1;
        }
        let ram = live(pool(&r));
        if ram != model_bytes(&model) {
            let mut ahead = model.clone();
            ahead.tick(&fx, &OPEN, false);
            assert_eq!(ram, model_bytes(&ahead), "frame {frame}, tick {now}");
        }
        r.frames(1);
    }
    r.shot("particles-snow");
    assert!(model.alive() >= 12, "it goes on: {} flakes", model.alive());
    let across: Vec<u16> = model.p.iter().filter(|p| p.life != 0).map(|p| p.pos().0).collect();
    assert!(across.iter().any(|&x| x < 60) && across.iter().any(|&x| x > 140), "all along the top: {across:?}");
}

#[test]
fn weather_stays_in_view_while_the_camera_scrolls() {
    let snow = |on: bool| {
        let mut f = wide(if on { r#"{ "id": "w", "type": "control.wait", "ticks": 500 }, { "id": "s", "type": "particles.stop", "effect": "fx_snow" }"# } else { "" });
        f.0.insert("particles/snow.json".into(), SNOW.as_bytes().to_vec());
        if on {
            let s = String::from_utf8(f.0["scenes/wide.json"].clone()).unwrap().replace(r#""scripts""#, r#""weather": "fx_snow", "scripts""#);
            f.0.insert("scenes/wide.json".into(), s.into_bytes());
        }
        let b = compiled(&f);
        let mut sys = common::launch(&b.rom, |_| {});
        for _ in 0..150 {
            sys.run_frame();
        }
        let cam = b.label("cam_x").unwrap();
        let word = |sys: &gc_core::System, a: u16| u16::from_be_bytes([sys.peek(a), sys.peek(a + 1)]) as i32;
        let (from, mut fewest) = (word(&sys, cam), 16);
        sys.input_mut().buttons = button::RIGHT;
        // To the scene's far end, so both runs stop with the camera at the same place.
        for i in 0..220 {
            sys.run_frame();
            let c = word(&sys, cam);
            let xs: Vec<i32> = (0..PA_MAX as u16).map(|i| POOL + i * P_SIZE).filter(|&a| on && sys.peek(a) != 0).map(|a| word(&sys, a + 2)).collect();
            // The camera moves after the particles' tick, 2 pixels at most (4 if it catches up).
            assert!(xs.iter().all(|x| (-4..204).contains(&(x - c))), "frame {i}: camera {c}, {xs:?}");
            fewest = fewest.min(xs.len());
        }
        sys.input_mut().buttons = 0;
        assert_eq!((from, word(&sys, cam)), (0, 200), "the camera crossed the scene");
        for _ in 0..500 {
            sys.run_frame();
        }
        (sys.framebuffer().to_vec(), fewest)
    };
    let ((with, fewest), (without, _)) = (snow(true), snow(false));
    assert!(fewest >= 8, "it doesn't thin out as the camera moves: {fewest} at least");
    assert_eq!(with.iter().zip(&without).filter(|(a, b)| a != b).count(), 0, "pixels left by the snow once it stopped");
}

/// A trail: a still dot every 10 ticks.
const TRAIL: &str = r#"{ "format": "gcs-particles", "version": 1, "id": "fx_trail", "name": "Trail",
  "shape": { "frames": [{ "shade": 3, "size": 1 }] }, "speed": 0, "every": 10, "life": 60 }"#;
const BOX: &str = r#""actors": { "a_box": { "name": "box", "sprite": "sp_box", "x": 50, "y": 60 } }"#;

#[test]
fn an_emitter_follows_its_actor_until_its_gone() {
    let events = r#"{ "id": "d0", "type": "control.wait", "ticks": 120 },
        { "id": "e", "type": "particles.emit", "effect": "fx_trail", "actor": "a_box" },
        { "id": "m", "type": "actor.move_to", "actor": "a_box", "x": 110, "y": 60 },
        { "id": "a", "type": "var.set", "var": "v_a", "value": 1 },
        { "id": "w", "type": "control.wait", "ticks": 30 },
        { "id": "h", "type": "actor.hide", "actor": "a_box" },
        { "id": "h2", "type": "control.wait", "ticks": 80 },
        { "id": "b", "type": "var.set", "var": "v_b", "value": { "engine": "particles" } },
        { "id": "s", "type": "actor.show", "actor": "a_box" },
        { "id": "s2", "type": "control.wait", "ticks": 30 },
        { "id": "c", "type": "var.set", "var": "v_c", "value": { "engine": "particles" } },
        { "id": "r", "type": "actor.remove", "actor": "a_box" },
        { "id": "d", "type": "var.set", "var": "v_d", "value": 1 },
        { "id": "r2", "type": "control.wait", "ticks": 80 },
        { "id": "z", "type": "var.set", "var": "v_done", "value": 1 }"#;
    let b = compiled(&with_fields(with_effects(events, &[TRAIL]), BOX));
    let mut r = Run::start(&b);
    let mut seen = std::collections::BTreeSet::new();
    while r.var("v_a") != 1 {
        for p in pool(&r).iter().filter(|p| p[0] != 0) {
            seen.insert((u16::from_be_bytes([p[2], p[3]]), u16::from_be_bytes([p[5], p[6]])));
        }
        r.frames(1);
    }
    let xs: Vec<u16> = seen.iter().map(|p| p.0).collect();
    assert!(seen.iter().all(|p| p.1 == 58), "at its hitbox's middle: {seen:?}");
    assert!(xs.len() >= 3 && xs.windows(2).all(|w| w[1] - w[0] == 10), "a dot each 10 ticks of its walk: {xs:?}");
    while r.var("v_d") != 1 {
        r.frames(1);
    }
    assert_eq!(r.var("v_b"), 0, "none while it was hidden");
    assert!(r.var("v_c") >= 2, "and again once it showed");
    r.frames(1);
    assert!(emitters(&b, &r.sys).iter().all(|e| e.0 == 0), "gone with its actor");
    while r.var("v_done") != 1 {
        r.frames(1);
    }
    assert!(pool(&r).iter().all(|p| p[0] == 0));
}

#[test]
fn emitters_start_over_stop_and_run_out() {
    let emit = |id: &str, fx: &str, x: u32| format!(r#"{{ "id": "{id}", "type": "particles.emit", "effect": "{fx}", "x": {x}, "y": 40 }}"#);
    let running = |events: &str| {
        let b = compiled(&with_fields(with_effects(events, &[TRAIL, DOT]), BOX));
        let r = Run::start(&b);
        emitters(&b, &r.sys).iter().filter(|e| e.0 != 0).map(|e| (e.0, e.1)).collect::<Vec<_>>()
    };
    let four = [emit("a", "fx_trail", 10), emit("b", "fx_dot", 20), emit("c", "fx_trail", 30), emit("d", "fx_dot", 40)].join(", ");
    assert_eq!(running(&four), [(1, 10), (2, 20), (1, 30), (2, 40)]);
    assert_eq!(running(&format!("{four}, {}", emit("e", "fx_dot", 50))).len(), 4, "a fifth doesn't start");
    assert_eq!(running(&format!("{}, {}", emit("a", "fx_trail", 10), emit("b", "fx_trail", 10))), [(1, 10)], "the same one starts over");
    assert_eq!(running(&format!(r#"{four}, {{ "id": "s", "type": "particles.stop", "effect": "fx_trail" }}"#)), [(2, 20), (2, 40)]);
    assert_eq!(running(&format!(r#"{four}, {{ "id": "s", "type": "particles.stop" }}"#)), []);
    let on = |fx: &str| format!(r#"{{ "id": "on_{fx}", "type": "particles.emit", "effect": "{fx}", "actor": "a_box" }}"#);
    let mixed = format!("{}, {}, {}", emit("a", "fx_dot", 10), on("fx_dot"), on("fx_trail"));
    assert_eq!(running(&format!(r#"{mixed}, {{ "id": "s", "type": "particles.stop", "actor": "a_box" }}"#)), [(2, 10)], "the actor's");
    assert_eq!(running(&format!(r#"{mixed}, {{ "id": "s", "type": "particles.stop", "effect": "fx_dot", "actor": "a_box" }}"#)).len(), 2, "that one on the actor");
}

#[test]
fn an_emitter_holds_with_the_text_box_unless_its_effect_runs() {
    for (run, moves) in [("freeze", false), ("run", true)] {
        let fx = TRAIL.replace(r#""every""#, &format!(r#""paused": "{run}", "every""#));
        let events = r#"{ "id": "e", "type": "particles.emit", "effect": "fx_trail", "x": 100, "y": 40 },
            { "id": "t", "type": "text.show", "pages": ["Hold on"] }"#;
        let mut r = Run::start(&compiled(&with_effects(events, &[&fx])));
        let before = pool(&r);
        r.frames(25);
        assert_eq!(pool(&r) != before, moves, "{run}");
    }
}

#[test]
fn a_scene_change_ends_the_emitters() {
    let mut f = common::project_scenes(&[
        ("sc_main", r#"{ "id": "e", "type": "particles.emit", "effect": "fx_trail", "x": 100, "y": 40 }, { "id": "w", "type": "control.wait", "ticks": 30 },
            { "id": "c", "type": "scene.change", "scene": "sc_next", "x": 0, "y": 0 }"#),
        ("sc_next", r#"{ "id": "n", "type": "var.set", "var": "v_done", "value": 1 }"#),
    ]);
    f.0.insert("particles/t.json".into(), TRAIL.as_bytes().to_vec());
    let b = compiled(&f);
    let mut r = Run::start(&b);
    r.frames(120);
    assert_eq!(r.var("v_done"), 1);
    assert!(emitters(&b, &r.sys).iter().all(|e| e.0 == 0) && pool(&r).iter().all(|p| p[0] == 0));
}

#[test]
fn a_burst_where_the_screen_is_touched() {
    let touch = r#"[ { "id": "b", "type": "particles.burst", "effect": "fx_dot", "at": "touch" } ]"#;
    let mut f = with_effects("", &[DOT]);
    let s = String::from_utf8(f.0["scenes/sc_main.json"].clone()).unwrap().replace(r#""init": [  ]"#, &format!(r#""touch": {touch}"#));
    f.0.insert("scenes/sc_main.json".into(), s.into_bytes());
    let mut r = Run::start(&compiled(&f));
    r.tap(6, 4);
    let p: Vec<_> = pool(&r).into_iter().filter(|p| p[0] != 0).collect();
    assert_eq!(p.len(), 1);
    // Column 6 is 93-107, row 4 64-79; the dot is 4 up.
    assert_eq!((u16::from_be_bytes([p[0][2], p[0][3]]), u16::from_be_bytes([p[0][5], p[0][6]])), (100, 72 - 4));
}

#[test]
fn weather_that_cannot_fall_is_an_error() {
    let e = errors_of(&with_fields(with_effects("", &[DOT]), r#""weather": "fx_dot""#));
    assert!(e.contains("doesn't start along the top"), "{e}");
    let e = errors_of(&with_fields(with_effects("", &[DOT]), r#""weather": "fx_nope""#));
    assert!(e.contains("there is no particle effect \"fx_nope\""), "{e}");
}

/// What 16 particles cost the CPU, measured with the emulator's DMA timing model on (a blit
/// charges a machine cycle a pixel): the cycles from each entry into the particle bank to its
/// return, a frame, for squares of `size`, on a still screen (each particle restored and drawn
/// again every frame). Hardware numbers wait on the calibration ROM (docs/calibration.md).
fn cost(size: u8) -> [f64; 4] {
    cost_of(&format!(r#"{{ "shade": 3, "size": {size} }}"#), 16)
}

/// The same for `n` particles of one frame.
fn cost_of(frame: &str, n: u8) -> [f64; 4] {
    let fx = format!(
        r#"{{ "format": "gcs-particles", "version": 1, "id": "fx_m", "name": "M", "source": "particles/leaves.png",
  "shape": {{ "frames": [{frame}] }}, "burst": {n}, "spread": 32, "speed": 0.25, "life": 255 }}"#
    );
    let events = r#"{ "id": "d", "type": "control.wait", "ticks": 60 },
        { "id": "b", "type": "particles.burst", "effect": "fx_m", "x": 100, "y": 80 }"#;
    let b = compiled(&with_leaves(events, &[&fx]));
    let bank = b.sym.lines().find(|l| l.ends_with(" pa_tick")).map(|l| u8::from_str_radix(&l[..2], 16).unwrap()).unwrap();
    let entries: Vec<u16> = ["pa_tick", "pa_forget", "pa_restore", "pa_draw"].iter().map(|n| b.label(n).unwrap()).collect();
    let mut sys = common::launch(&b.rom, |sys| sys.set_dma_timing(true));
    for _ in 0..200 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(POOL + P_SIZE * PA_MAX as u16 + 2), n, "all alive");
    let mut spent = [0u64; 4];
    let mut open: Option<(usize, u16, u64)> = None;
    let frames = 120;
    let start = sys.frame();
    while sys.frame() < start + frames {
        let (pc, sp) = (sys.cpu().pc, sys.cpu().sp);
        match open {
            Some((i, entry_sp, t)) if sp > entry_sp => {
                spent[i] += sys.cycles() - t;
                open = None;
            }
            None if sys.peek(0x27) == bank => {
                if let Some(i) = entries.iter().position(|&e| e == pc) {
                    open = Some((i, sp, sys.cycles()));
                }
            }
            _ => {}
        }
        sys.step();
    }
    spent.map(|c| c as f64 / frames as f64)
}

#[test]
fn what_16_particles_cost() {
    // A vblank's machine cycles: 5.5296 MHz / 59.73 Hz.
    let vblank = 5_529_600.0 / 59.73;
    for size in [1, 2, 4, 8] {
        let [tick, forget, restore, draw] = cost(size);
        let all = tick + forget + restore + draw;
        eprintln!(
            "16 squares of {size}x{size}: moving {tick:>6.0}, restoring {restore:>6.0}, drawing {draw:>6.0} (+{forget:.0}) cycles a frame: {all:>6.0}, {:.1}% of a vblank",
            100.0 * all / vblank
        );
        assert!(all < vblank, "16 particles take {all:.0} cycles a frame");
    }
}

/// Two 8x8 pictures side by side: an L of three shades, unlike any way it's turned over, and
/// a small dark cross.
fn leaves() -> Pens {
    let l = ["3.......", "3.......", "32......", "32......", "321.....", "321.....", "32222222", "33333333"];
    let x = ["........", "...3....", "...3....", ".33333..", "...3....", "...3....", "........", "........"];
    let pen = |c: u8| if c == b'.' { 0 } else { c - b'0' };
    Pens { w: 16, h: 8, px: (0..8).flat_map(|y| l[y].bytes().chain(x[y].bytes()).map(pen).collect::<Vec<_>>()).collect() }
}

/// A still leaf: its first picture for 30 ticks, then its second.
const LEAF: &str = r#"{ "format": "gcs-particles", "version": 1, "id": "fx_leaf", "name": "Leaf",
  "source": "particles/leaves.png",
  "shape": { "frames": [{ "rect": { "x": 0, "y": 0, "w": 8, "h": 8 } }, { "rect": { "x": 9, "y": 1, "w": 5, "h": 5 } }], "ticks": 30 },
  "speed": 0, "life": 250 }"#;

fn with_leaves(events: &str, effects: &[&str]) -> MemFiles {
    let mut f = with_effects(events, effects);
    f.0.insert("particles/leaves.png".into(), encode_png(&leaves(), true));
    f
}

/// The screen with nothing on it, with a picture's inked pixels drawn at (x, y), cut at its edges.
fn drawn_at(bg: u8, ink: &dyn Fn(u8) -> u8, pictures: &[(&Pens, i32, i32)]) -> Vec<u8> {
    let mut v = vec![bg; 200 * 160];
    for (p, x, y) in pictures {
        for (i, &pen) in p.px.iter().enumerate() {
            let (px, py) = (x + (i % p.w) as i32, y + (i / p.w) as i32);
            if pen != 0 && (0..200).contains(&px) && (0..160).contains(&py) {
                v[py as usize * 200 + px as usize] = ink(pen);
            }
        }
    }
    v
}

#[test]
fn pictures_are_drawn_the_right_way_up_and_cut_at_the_edges() {
    // In the open, and over each edge of the screen.
    let at = [(100, 80), (1, 40), (198, 60), (50, 2), (70, 158)];
    let burst: Vec<String> = at.iter().enumerate().map(|(i, (x, y))| format!(r#"{{ "id": "b{i}", "type": "particles.burst", "effect": "fx_leaf", "x": {x}, "y": {y} }}"#)).collect();
    let b = compiled(&with_leaves(&later(&burst.join(", ")), &[LEAF]));
    let (l, x) = (leaves().crop(0, 0, 8, 8), leaves().crop(9, 1, 5, 5));
    let mut r = Run::start(&b);
    while r.var("v_a") == -1 {
        r.frames(1);
    }
    let bg = r.sys.framebuffer()[0];
    for (wait, p, name) in [(12, &l, "leaf"), (40, &x, "cross")] {
        r.frames(wait);
        r.shot(&format!("particles-{name}"));
        let half = (p.w / 2) as i32;
        let pictures: Vec<_> = at.iter().map(|&(x, y)| (p, x - half, y - half)).collect();
        // What each pen shows as: read where the first picture has it, then held to everywhere.
        let ink = |pen: u8| {
            let i = p.px.iter().position(|&q| q == pen).unwrap();
            r.sys.framebuffer()[(80 - half as usize + i / p.w) * 200 + 100 - half as usize + i % p.w]
        };
        let want = drawn_at(bg, &ink, &pictures);
        let differ = r.sys.framebuffer().iter().zip(&want).filter(|(a, b)| a != b).count();
        assert_eq!(differ, 0, "{name}: {differ} pixels differ");
        assert!(want.iter().filter(|&&p| p != bg).count() > 20, "{name}: inked");
    }
    // The background again after them.
    r.frames(260);
    assert!(r.sys.framebuffer().iter().all(|&p| p == bg));
}

#[test]
fn pictures_go_in_the_cart_once_and_only_with_particles() {
    let burst = r#"{ "id": "b", "type": "particles.burst", "effect": "fx_leaf", "x": 9, "y": 9 }"#;
    let one = compiled(&with_leaves(burst, &[LEAF]));
    let two = compiled(&with_leaves(burst, &[LEAF, &LEAF.replace("fx_leaf", "fx_other")]));
    let frames = |b: &gc_studio::Build| -> Vec<String> {
        b.source.lines().skip_while(|l| !l.starts_with("pa_frames:")).skip(1).take_while(|l| l.contains(".db")).map(str::to_owned).collect()
    };
    let (one, two) = (frames(&one), frames(&two));
    assert_eq!((one.len(), two.len()), (2, 4));
    assert_eq!((&two[..2], &two[2..]), (&one[..], &one[..]), "the same pictures, the same place");
    // Nothing starts it: no particle bank, and no error.
    assert!(!compiled(&with_leaves("", &[LEAF])).source.contains("pa_frames"));
}

#[test]
fn pictures_that_cannot_be_used_are_errors() {
    let err = |from: &str, to: &str| {
        let fx = LEAF.replace(from, to);
        assert_ne!(fx, LEAF, "{from}");
        errors_of(&with_leaves("", &[&fx]))
    };
    let e = err(r#""w": 8"#, r#""w": 9"#);
    assert!(e.contains("9x8: a particle is at most 8x8"), "{e}");
    let e = err(r#""x": 9"#, r#""x": 12"#);
    assert!(e.contains("frames[1]") && e.contains("outside the 16x8 image"), "{e}");
    let e = err("leaves.png", "none.png");
    assert!(e.contains("particles/none.png"), "{e}");
    let e = err(r#""source": "particles/leaves.png","#, "");
    assert!(e.contains("needs the image"), "{e}");
    let e = err("leaves.png", "leaves.aseprite");
    assert!(e.contains("sourceFrame"), "{e}");
    let e = err(r#"{ "rect": { "x": 9"#, r#"{ "shade": 1, "size": 2, "rect": { "x": 9"#);
    assert!(e.contains("not both"), "{e}");
    // More frames than the particle bank's table numbers.
    let many = vec![r#"{ "shade": 3, "size": 1 }"#; 257].join(", ");
    let e = errors_of(&with_effects("", &[&format!(r#"{{ "format": "gcs-particles", "version": 1, "id": "fx_l", "name": "L", "shape": {{ "frames": [{many}] }} }}"#)]));
    assert!(e.contains("257 frames; a game has at most 256"), "{e}");
}

/// The warnings of a build, as lines.
fn warnings(b: &gc_studio::Build) -> String {
    b.warnings.iter().map(|w| w.to_string()).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_budget_counts_what_a_scene_can_have_at_once() {
    let usage = |b: &gc_studio::Build| (b.usage.particles, b.usage.particle_limit, b.usage.emitters, b.usage.emitter_limit);
    // None: no pool.
    assert_eq!(usage(&compiled(&with_effects("", &[SPARK]))), (0, 0, 0, 0));
    // Bursts count one at a time, the biggest.
    let burst = |id: &str, fx: &str| format!(r#"{{ "id": "{id}", "type": "particles.burst", "effect": "{fx}", "x": 9, "y": 9 }}"#);
    let b = compiled(&with_effects(&format!("{}, {}", burst("a", "fx_spark"), burst("b", "fx_dot")), &[SPARK, DOT]));
    assert_eq!(usage(&b), (8, PA_MAX, 0, EM_MAX));
    assert_eq!(warnings(&b), "");
    // Smoke: 2 puffs every 7 ticks living up to 35 is 10 at once. The same one twice is one
    // emitter; at another place, another.
    let emit = |id: &str, x: u8| format!(r#"{{ "id": "{id}", "type": "particles.emit", "effect": "fx_smoke", "x": {x}, "y": 90 }}"#);
    let smoke = |events: &[String]| compiled(&with_effects(&events.join(", "), &[SMOKE, SPARK]));
    let b = smoke(&[emit("a", 10), emit("b", 10)]);
    assert_eq!(usage(&b), (10, PA_MAX, 1, EM_MAX));
    let b = smoke(&[emit("a", 10), burst("c", "fx_spark")]);
    assert_eq!(usage(&b), (18, PA_MAX, 1, EM_MAX));
    assert!(warnings(&b).contains("a burst of 8 may lose some"), "{}", warnings(&b));
    let b = smoke(&[emit("a", 10), emit("b", 20)]);
    assert_eq!(usage(&b), (20, PA_MAX, 2, EM_MAX));
    assert!(warnings(&b).contains("keep 20 particles alive at once and there is room for 16"), "{}", warnings(&b));
    let b = smoke(&[emit("a", 10), emit("b", 20), emit("c", 30), emit("d", 40), emit("e", 50)]);
    assert_eq!(usage(&b), (40, PA_MAX, 5, EM_MAX), "4 of the 5 run");
    assert!(warnings(&b).contains("5 particle emitters; 4 run at once"), "{}", warnings(&b));
    // A full pool is most of a frame: it warns that the game may slow down.
    assert!(warnings(&b).contains("may slow down"), "{}", warnings(&b));
}

#[test]
fn the_most_an_emitter_keeps_alive_is_what_the_preview_finds() {
    // Few enough that the pool never drops one.
    let slow_snow = SNOW.replace(r#""every": 6"#, r#""every": 30"#);
    let count = SMOKE.replace(r#""count": 6"#, r#""count": 3"#);
    for json in [SMOKE, TRAIL, &count, &slow_snow] {
        let fx = [effect(json)];
        let mut m = Pool::default();
        m.emit(&fx, 0, 100, 90);
        let mut most = 0;
        for _ in 0..2000 {
            m.tick(&fx, &OPEN, false);
            most = most.max(m.alive());
        }
        let estimate = fx[0].kept_alive();
        assert_eq!(m.drop, 0);
        assert!(most <= estimate && estimate <= most + fx[0].burst as usize * 2, "{}: {most} in the preview, {estimate} estimated", fx[0].id);
    }
}

#[test]
fn the_builds_estimate_of_a_scenes_particles() {
    // 8, which still draw a picture every vblank (16 don't, so they'd measure low).
    let measured = cost_of(r#"{ "rect": { "x": 0, "y": 0, "w": 8, "h": 8 } }"#, 8).iter().sum::<f64>();
    let estimate = (8 * particles::CYCLES_EACH) as f64;
    eprintln!("8 pictures of 8x8: {measured:.0} cycles a frame, {estimate:.0} estimated");
    assert!((measured - estimate).abs() < 0.1 * estimate, "measured {measured:.0}, estimated {estimate:.0}");
}

/// Pictures drawn in Aseprite make the same cart as the same ones in a PNG.
#[test]
fn aseprite_pictures_compile_like_png_ones() {
    use gc_studio::aseprite::write::{CelSpec, file};
    let burst = r#"{ "id": "b", "type": "particles.burst", "effect": "fx_leaf", "x": 9, "y": 9 }"#;
    let png = LEAF.replace(r#""x": 9, "y": 1, "w": 5, "h": 5"#, r#""x": 8, "y": 0, "w": 8, "h": 8"#);
    let ase = png
        .replace("leaves.png", "leaves.aseprite")
        .replace(r#""rect": { "x": 0, "y": 0, "w": 8, "h": 8 }"#, r#""sourceFrame": 0"#)
        .replace(r#""rect": { "x": 8, "y": 0, "w": 8, "h": 8 }"#, r#""sourceFrame": 1"#);
    let cel = |x: usize| {
        let px = leaves().crop(x, 0, 8, 8).px.iter().map(|&p| {
            let g = gc_studio::image::GREYS[p as usize];
            [g, g, g, if p == 0 { 0 } else { 255 }]
        }).collect();
        vec![Some(CelSpec::Image(0, 0, 8, 8, px))]
    };
    let with = |fx: &str| {
        let mut f = with_leaves(burst, &[fx]);
        f.0.insert("particles/leaves.aseprite".into(), file(8, 8, &[("art", true)], &[cel(0), cel(8)], &[]));
        f
    };
    assert!(compiled(&with(&png)).rom == compiled(&with(&ase)).rom, "the same cart");
    let e = errors_of(&with(&ase.replace(r#""sourceFrame": 1"#, r#""sourceFrame": 2"#)));
    assert!(e.contains("has no frame 2"), "{e}");
}
