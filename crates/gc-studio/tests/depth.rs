//! Depth (phase 30, milestone 1): actors drawn in order of their feet in top-down and
//! point-and-click scenes, the one lower on the screen in front, whatever their slots; an
//! actor's `depth` of `behind` or `front` over that; platformers and shmups keep slot order
//! with the same two overrides; and the player walking up past an actor goes behind it.
//! Read from the screen. Runs under the console's BIOS when its dumps are found, otherwise
//! the open BIOS (common::launch).

mod common;

use gc_core::button;
use gc_studio::image::{Pens, encode_png};
use gc_studio::{Build, MemFiles};

const W: usize = 200;

/// A one-scene project of type `kind` with no walls: a 16x16 sprite for each shade 1-3
/// (`sp_1`, `sp_2`, `sp_3`, hitbox the whole picture, origin its top-left), the player
/// `sp_1` starting at `start`, and `actors` in the scene.
fn project(kind: &str, start: (i32, i32), actors: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let platform = if kind == "platformer" { r#", "platform": { "jumpHeight": 24 }"# } else { "" };
    let pj = format!(
        r#"{{ "format": "gcs-project", "version": 1, "cart": {{ "name": "DEPTH", "programId": "0000" }},
  "start": {{ "scene": "sc_room", "x": {}, "y": {}, "direction": "down" }},
  "player": {{ "sprite": "sp_1", "speed": 1{platform} }} }}"#,
        start.0, start.1
    );
    f.0.insert("project.json".into(), pj.into_bytes());
    // A platformer's floor: the bottom row of cells.
    let floor = if kind == "platformer" {
        let rows: Vec<String> = (0..20).map(|r| format!("\"{}\"", if r == 19 { "#" } else { "." }.repeat(25))).collect();
        format!(r#", "collision": [ {} ]"#, rows.join(", "))
    } else {
        String::new()
    };
    let scene = format!(
        r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_room", "name": "Room", "type": "{kind}",
  "background": "bg_plain"{floor}, "actors": {{ {actors} }} }}"#
    );
    f.0.insert("scenes/room.json".into(), scene.into_bytes());
    f.0.insert(
        "backgrounds/plain.json".into(),
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#.to_vec(),
    );
    f.0.insert("backgrounds/plain.png".into(), encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    for shade in 1..=3 {
        f.0.insert(format!("sprites/s{shade}.png"), encode_png(&Pens { w: 16, h: 16, px: vec![shade; 256] }, true));
        let sprite = format!(
            r#"{{ "format": "gcs-sprite", "version": 1, "id": "sp_{shade}", "name": "S{shade}", "source": "sprites/s{shade}.png",
  "hitbox": {{ "x": 0, "y": 0, "w": 16, "h": 16 }},
  "animations": {{ "idle": {{ "facings": {{ "all": [{{ "rect": {{ "x": 0, "y": 0, "w": 16, "h": 16 }}, "origin": {{ "x": 0, "y": 0 }}, "duration": 10 }}] }} }} }} }}"#
        );
        f.0.insert(format!("sprites/s{shade}.json"), sprite.into_bytes());
    }
    f
}

/// An actor of sprite `sp_<shade>` at `x`, `y`, not solid, with `extra` fields.
fn actor(id: &str, shade: u8, x: i32, y: i32, extra: &str) -> String {
    format!(r#""{id}": {{ "name": "{id}", "sprite": "sp_{shade}", "x": {x}, "y": {y}, "solid": false{extra} }}"#)
}

fn compiled(f: &MemFiles) -> Build {
    gc_studio::build(f).unwrap_or_else(|e| panic!("{}", e.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

struct Console(gc_core::System);

impl Console {
    fn launch(f: &MemFiles) -> Console {
        let mut sys = common::launch(&compiled(f).rom, |_| {});
        for _ in 0..500 {
            sys.run_frame();
        }
        Console(sys)
    }

    fn at(&self, x: usize, y: usize) -> u8 {
        self.0.framebuffer()[y * W + x]
    }

    fn hold(&mut self, buttons: u16, n: u32) {
        self.0.input_mut().buttons = buttons;
        for _ in 0..n {
            self.0.run_frame();
        }
        self.0.input_mut().buttons = 0;
        for _ in 0..4 {
            self.0.run_frame();
        }
    }
}

/// Two actors overlapping where `a` (slot 1, shade 1) covers x 60-75, y 70-85 and `b` (slot 2,
/// shade 3) x 68-83, y 60-75: `a`'s feet are lower. The player (shade 1) stands out of the
/// way. Returns the shade seen where they overlap, beside `a`'s and `b`'s own.
fn overlap(kind: &str, a_extra: &str, b_extra: &str) -> (u8, u8, u8) {
    let actors = [actor("a", 1, 60, 70, a_extra), actor("b", 3, 68, 60, b_extra)].join(", ");
    let c = Console::launch(&project(kind, (150, 100), &actors));
    let (a, b, both) = (c.at(62, 80), c.at(80, 62), c.at(72, 72));
    assert_ne!(a, b, "{kind}: the two shades differ on the screen");
    (both, a, b)
}

#[test]
fn the_actor_lower_on_the_screen_is_drawn_in_front() {
    let (both, a, _) = overlap("topdown", "", "");
    assert_eq!(both, a, "a's feet are lower: it is in front, though b's slot is drawn later");
    // b moved below a: b in front.
    let actors = [actor("a", 1, 60, 70, ""), actor("b", 3, 68, 76, "")].join(", ");
    let c = Console::launch(&project("topdown", (150, 100), &actors));
    assert_eq!(c.at(72, 80), c.at(80, 90), "b's feet are lower now: it is in front");
}

#[test]
fn point_and_click_scenes_sort_by_feet_too() {
    let (both, a, _) = overlap("pointclick", "", "");
    assert_eq!(both, a);
}

#[test]
fn behind_and_front_override_the_feet() {
    let (both, _, b) = overlap("topdown", r#", "depth": "behind""#, "");
    assert_eq!(both, b, "a is behind everything");
    let (both, _, b) = overlap("topdown", "", r#", "depth": "front""#);
    assert_eq!(both, b, "b is in front of everything");
    // Both behind: by slot, as the engine draws ties.
    let (both, _, b) = overlap("topdown", r#", "depth": "behind""#, r#", "depth": "behind""#);
    assert_eq!(both, b, "two behind: the later slot over the earlier");
}

#[test]
fn platformers_and_shmups_keep_slot_order_with_the_overrides() {
    for kind in ["platformer", "shmup"] {
        let (both, _, b) = overlap(kind, "", "");
        assert_eq!(both, b, "{kind}: slot order, b drawn later");
        let (both, a, _) = overlap(kind, r#", "depth": "front""#, "");
        assert_eq!(both, a, "{kind}: a in front");
        let (both, a, _) = overlap(kind, "", r#", "depth": "behind""#);
        assert_eq!(both, a, "{kind}: b behind");
    }
}

#[test]
fn the_player_walking_up_past_an_actor_goes_behind_it() {
    // The player (slot 0, shade 1) below a shade-3 actor at x 92-107, y 50-65, overlapping it.
    let c0 = Console::launch(&project("topdown", (92, 60), &actor("tree", 3, 92, 50, "")));
    let mut c = c0;
    let player = c.at(100, 73);
    let tree = c.at(100, 51);
    assert_ne!(player, tree);
    assert_eq!(c.at(100, 62), player, "the player's feet (76) are lower: in front of the actor");
    // Up 20 pixels: its feet (56) are above the actor's (66), so the actor is drawn over it.
    c.hold(button::UP, 20);
    assert_eq!(c.at(100, 50), tree, "the player's feet are higher now: behind the actor");
    assert_eq!(c.at(100, 42), player, "the player's top still shows above the actor");
    // And back down: in front again.
    c.hold(button::DOWN, 20);
    assert_eq!(c.at(100, 62), player);
}

#[test]
fn a_bad_depth_is_an_error() {
    let f = project("topdown", (150, 100), &actor("a", 1, 60, 70, r#", "depth": "middle""#));
    let e = common::errors_of(&f);
    assert!(e.contains("is not a depth"), "{e}");
}

/// The cycles `depth_sort` takes each time it runs, from its call to its return, with the
/// emulator's DMA timing on: the mean and the worst over `frames` vblanks with `buttons` held.
fn sort_cycles(f: &MemFiles, frames: u64, buttons: u16, dma: bool) -> (f64, u64, u32) {
    let b = compiled(f);
    let mut sys = common::launch(&b.rom, |sys| sys.set_dma_timing(dma));
    let entry = b.label("depth_sort").unwrap();
    let (mut sum, mut worst, mut n) = (0u64, 0u64, 0u32);
    let mut open: Option<(u16, u64)> = None;
    let first = sys.frame();
    sys.input_mut().buttons = buttons;
    while sys.frame() < first + frames {
        sys.step();
        let (pc, sp) = (sys.cpu().pc, sys.cpu().sp);
        match open {
            None if pc == entry => open = Some((sp, sys.cycles())),
            Some((s, t)) if sp > s => {
                let c = sys.cycles() - t;
                (sum, worst, n) = (sum + c, worst.max(c), n + 1);
                open = None;
            }
            _ => {}
        }
    }
    (sum as f64 / n.max(1) as f64, worst, n)
}

#[test]
fn what_the_sort_costs() {
    // In a top-down scene, cycles of depth_sort's own (DMA timing off: with it on, the CPU
    // pays for the restores' blits while it sorts). Measured on 2026-12-20: 897 for the player
    // alone (the flags of the 16 slots looked at), 6,690 with 16 actors drawn (about 360 an
    // actor more), 7% of a vblank. An actor's own blit costs about 3,300 (hud_cost.rs).
    let actors: Vec<String> = (0..15).map(|i| actor(&format!("a{i}"), 1 + (i % 3) as u8, 10 + 36 * (i % 5) as i32, 10 + 40 * (i / 5) as i32, "")).collect();
    let (mean, worst, n) = sort_cycles(&project("topdown", (100, 140), &actors.join(", ")), 120, button::LEFT, false);
    eprintln!("16 actors, top-down: depth_sort {mean:.0} cycles mean, {worst} worst, {n} sorts ({:.1}% of a vblank)", 100.0 * mean / gc_studio::engine::FRAME_CYCLES as f64);
    assert!(n > 100 && mean < 8_000.0, "{mean}");
    let (mean, worst, n) = sort_cycles(&project("topdown", (100, 140), ""), 120, button::LEFT, false);
    eprintln!("the player alone, top-down: depth_sort {mean:.0} cycles mean, {worst} worst, {n} sorts");
    assert!(n > 100 && mean < 1_200.0, "{mean}");
    // A platformer with no depth set keeps slot order and never sorts.
    let (_, _, n) = sort_cycles(&project("platformer", (100, 100), &actors[..4].join(", ")), 60, 0, false);
    assert_eq!(n, 0, "slot order: no sort");
}
