//! Particles (phase 24, milestone 1; docs/engine.md, Particles): bursts in the engine, at a
//! point and at an actor, checked against `gc_studio::particles` (the editor's preview) tick
//! for tick from the pool in RAM; drawn and restored on both pages, so the screen is the
//! background and actors again when the last one dies, while the camera scrolls too; frozen
//! while the text box is open; the pool full. Runs under the open BIOS (common::Run) and, for
//! the screen, under the console's BIOS when its dumps are found (common::launch).

mod common;

use common::{Run, compiled, errors_of, project};
use gc_core::button;
use gc_studio::MemFiles;
use gc_studio::image::{Pens, encode_png};
use gc_studio::particles::{self, Effect, P_SIZE, PA_MAX, POOL, Pool};
use gc_studio::project::N;

/// A spark: 8 particles in every direction, slowing, falling, shrinking.
const SPARK: &str = r#"{ "format": "gcs-particles", "version": 1, "id": "fx_spark", "name": "Spark",
  "shape": { "frames": [{ "shade": 3, "size": 3 }, { "shade": 2, "size": 2 }, { "shade": 3, "size": 1 }], "ticks": 6 },
  "burst": 8, "spread": 32, "speed": [0.5, 2.0], "gravity": 0.0625, "drag": 4, "life": [20, 40] }"#;

/// A still dot that lives 255 ticks, 4 pixels above where it's put.
const DOT: &str = r#"{ "format": "gcs-particles", "version": 1, "id": "fx_dot", "name": "Dot",
  "shape": { "frames": [{ "shade": 3, "size": 2 }] }, "from": { "dx": 0, "dy": -4 },
  "speed": 0, "life": 255 }"#;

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
    model.burst(&fx, 0, 100, 80);
    let mut at = burst_tick;
    let mut seen = false;
    let mut live_frames = 0;
    for frame in 0..80 {
        let now = r.var("v_b") as u16;
        // The frame may have ended between the particles' tick and the script's: one tick
        // ahead of v_b is right too.
        while at < now {
            model.tick(&fx, 200, 160, false);
            at += 1;
        }
        let ram = live(pool(&r));
        if ram != model_bytes(&model) {
            let mut ahead = model.clone();
            ahead.tick(&fx, 200, 160, false);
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
/// shows), the player walking right with the camera, a burst at it every 20 ticks with
/// `burst` on, then none: the screen ends the same as without them, pixel for pixel.
fn scroller(burst: bool) -> (Vec<u8>, u8) {
    let mut f = MemFiles::default();
    f.0.insert(
        "project.json".into(),
        br#"{ "format": "gcs-project", "version": 1, "cart": { "name": "PARTS", "programId": "0000" },
  "start": { "scene": "sc_wide", "x": 40, "y": 80, "direction": "right" },
  "player": { "sprite": "sp_box", "speed": 2 } }"#
            .to_vec(),
    );
    let events = if burst {
        r#"{ "id": "d", "type": "control.wait", "ticks": 160 },
           { "id": "l", "type": "control.loop", "count": 6, "body": [
             { "id": "b", "type": "particles.burst", "effect": "fx_spark", "actor": "$player" },
             { "id": "w", "type": "control.wait", "ticks": 20 } ] }"#
    } else {
        ""
    };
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

/// What 16 particles cost the CPU, measured with the emulator's DMA timing model on (a blit
/// charges a machine cycle a pixel): the cycles from each entry into the particle bank to its
/// return, a frame, for squares of `size`, on a still screen (each particle restored and drawn
/// again every frame). Hardware numbers wait on the calibration ROM (docs/calibration.md).
fn cost(size: u8) -> [f64; 4] {
    let fx = format!(
        r#"{{ "format": "gcs-particles", "version": 1, "id": "fx_m", "name": "M",
  "shape": {{ "frames": [{{ "shade": 3, "size": {size} }}] }}, "burst": 16, "spread": 32, "speed": 0.25, "life": 255 }}"#
    );
    let events = r#"{ "id": "d", "type": "control.wait", "ticks": 60 },
        { "id": "b", "type": "particles.burst", "effect": "fx_m", "x": 100, "y": 80 }"#;
    let b = compiled(&with_effects(events, &[&fx]));
    let bank = b.sym.lines().find(|l| l.ends_with(" pa_tick")).map(|l| u8::from_str_radix(&l[..2], 16).unwrap()).unwrap();
    let entries: Vec<u16> = ["pa_tick", "pa_forget", "pa_restore", "pa_draw"].iter().map(|n| b.label(n).unwrap()).collect();
    let mut sys = common::launch(&b.rom, |sys| sys.set_dma_timing(true));
    for _ in 0..200 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(POOL + P_SIZE * PA_MAX as u16 + 2), 16, "16 alive");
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
