//! Depth (phase 30, milestone 1): actors drawn in order of their feet in top-down and
//! point-and-click scenes, the one lower on the screen in front, whatever their slots; an
//! actor's `depth` of `behind` or `front` over that; platformers and shmups keep slot order
//! with the same two overrides; and the player walking up past an actor goes behind it.
//! Milestone 2: scenery in front (props and layers marked `front`, foot lines, `always`)
//! drawn over the actors standing behind it, and what both cost. Read from the screen. Runs under the console's BIOS when its dumps are found, otherwise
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

/// The cycles the engine routine `label` takes each time it runs, from its call to its
/// return, with the emulator's DMA timing on if `dma`: the mean, the worst and how many times
/// it ran over `frames` vblanks with `buttons` held.
fn cycles(f: &MemFiles, label: &str, frames: u64, buttons: u16, dma: bool) -> (f64, u64, u32) {
    let b = compiled(f);
    let mut sys = common::launch(&b.rom, |sys| sys.set_dma_timing(dma));
    let entry = b.label(label).unwrap();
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
    let (mean, worst, n) = cycles(&project("topdown", (100, 140), &actors.join(", ")), "depth_sort", 120, button::LEFT, false);
    eprintln!("16 actors, top-down: depth_sort {mean:.0} cycles mean, {worst} worst, {n} sorts ({:.1}% of a vblank)", 100.0 * mean / gc_studio::engine::FRAME_CYCLES as f64);
    assert!(n > 100 && mean < 8_000.0, "{mean}");
    let (mean, worst, n) = cycles(&project("topdown", (100, 140), ""), "depth_sort", 120, button::LEFT, false);
    eprintln!("the player alone, top-down: depth_sort {mean:.0} cycles mean, {worst} worst, {n} sorts");
    assert!(n > 100 && mean < 1_200.0, "{mean}");
    // A platformer with no depth set keeps slot order and never sorts.
    let (_, _, n) = cycles(&project("platformer", (100, 100), &actors[..4].join(", ")), "depth_sort", 60, 0, false);
    assert_eq!(n, 0, "slot order: no sort");
}

// ---------------------------------------------------------------- scenery in front (milestone 2)

/// A 16x32 tree in shade 3 with a see-through hole (pen 0) at x 7-8, y 4-11 of it.
fn tree() -> Pens {
    let mut p = Pens { w: 16, h: 32, px: vec![3; 16 * 32] };
    for y in 4..12 {
        for x in 7..9 {
            p.px[y * 16 + x] = 0;
        }
    }
    p
}

/// `project`'s files with a tree at (100, 50): a still prop marked `front` (its foot line
/// its bottom, 82, unless `foot`), drawn into the background.
fn with_tree_prop(mut f: MemFiles, foot: Option<i32>) -> MemFiles {
    f.0.insert("sprites/tree.png".into(), encode_png(&tree(), true));
    f.0.insert(
        "sprites/tree.json".into(),
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_tree", "name": "Tree", "source": "sprites/tree.png",
  "hitbox": { "x": 0, "y": 0, "w": 16, "h": 32 },
  "animations": { "idle": { "facings": { "all": [{ "rect": { "x": 0, "y": 0, "w": 16, "h": 32 }, "origin": { "x": 0, "y": 0 }, "duration": 10 }] } } } }"#
            .to_vec(),
    );
    let foot = foot.map_or(String::new(), |y| format!(r#", "footLine": {y}"#));
    let scene = String::from_utf8(f.0["scenes/room.json"].clone()).unwrap();
    let at = scene.rfind('}').unwrap();
    let scene = format!(r#"{}, "props": [{{ "id": "p_tree", "sprite": "sp_tree", "x": 100, "y": 50, "front": true{foot} }}] }}"#, scene[..at].trim_end());
    f.0.insert("scenes/room.json".into(), scene.into_bytes());
    f
}

/// `project`'s files with the same tree in a background layer marked `front` (`always`
/// gives `"always"`): the flattened picture has it drawn in, the layer has only it.
fn with_tree_layer(mut f: MemFiles, always: bool) -> MemFiles {
    let mut flat = Pens { w: 200, h: 160, px: vec![0; 200 * 160] };
    let mut layer = flat.clone();
    let t = tree();
    for y in 0..32 {
        for x in 0..16 {
            let pen = t.px[y * 16 + x];
            if pen != 0 {
                flat.px[(50 + y) * 200 + 100 + x] = pen;
                layer.px[(50 + y) * 200 + 100 + x] = pen;
            }
        }
    }
    let front = if always { r#""always""# } else { "true" };
    f.0.insert("backgrounds/plain.png".into(), encode_png(&flat, false));
    f.0.insert("backgrounds/plain.layers/ly_ground.png".into(), encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    f.0.insert("backgrounds/plain.layers/ly_trees.png".into(), encode_png(&layer, true));
    f.0.insert(
        "backgrounds/plain.json".into(),
        format!(
            r#"{{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png",
  "layers": [
    {{ "id": "ly_ground", "name": "Ground", "picture": "backgrounds/plain.layers/ly_ground.png" }},
    {{ "id": "ly_trees", "name": "Trees", "picture": "backgrounds/plain.layers/ly_trees.png", "front": {front} }} ] }}"#
        )
        .into_bytes(),
    );
    f
}

/// The player (shade 1, 16x16) walks up past the tree (x 100-115, y 50-81, its foot line 82)
/// from below: in front while its feet are below the foot line, behind once they're above.
fn walk_up_past_the_tree(f: &MemFiles) {
    let mut c = Console::launch(f);
    let (player, tree) = (c.at(108, 100), c.at(104, 60));
    assert_ne!(player, tree, "the player's shade and the tree's");
    let bg = c.at(20, 20);
    // Up to y 70: its feet at 86, below the foot line: in front, over the tree's bottom rows.
    c.hold(button::UP, 20);
    assert_eq!(c.at(104, 75), player, "feet below the foot line: the player in front");
    // Up to y 60: its feet at 76, above it: the tree drawn over it where they overlap.
    c.hold(button::UP, 10);
    assert_eq!(c.at(104, 70), tree, "feet above the foot line: the tree in front");
    assert_eq!(c.at(104, 62), tree);
    // The tree's see-through hole (x 107-108, y 54-61) shows the player behind it.
    assert_eq!(c.at(107, 60), player, "through the tree's hole, the player");
    assert_eq!(c.at(104, 49), bg, "nothing above the tree");
    // And back down to y 70: in front again.
    c.hold(button::DOWN, 10);
    assert_eq!(c.at(104, 75), player);
}

#[test]
fn a_prop_in_front_covers_the_player_walking_behind_it() {
    walk_up_past_the_tree(&with_tree_prop(project("topdown", (100, 90), ""), None));
}

#[test]
fn a_layer_in_front_covers_the_player_walking_behind_it() {
    walk_up_past_the_tree(&with_tree_layer(project("topdown", (100, 90), ""), false));
}

#[test]
fn a_foot_line_moves_where_the_player_goes_behind() {
    // The foot line at 70 instead of 82: at y 60 (feet 76) the player is still in front.
    let mut c = Console::launch(&with_tree_prop(project("topdown", (100, 90), ""), Some(70)));
    let player = c.at(108, 100);
    c.hold(button::UP, 30);
    assert_eq!(c.at(104, 70), player, "feet 76, below the foot line at 70: in front");
    c.hold(button::UP, 10);
    assert_ne!(c.at(104, 60), player, "feet 66: behind");
}

#[test]
fn scenery_in_front_covers_actors_in_slot_order_scenes_and_not_those_in_front() {
    // In a platformer, front scenery is always in front; an actor `front` stays over it.
    let f = with_tree_layer(project("platformer", (150, 100), &[actor("a", 1, 96, 60, ""), actor("b", 2, 108, 60, r#", "depth": "front""#)].join(", ")), false);
    let c = Console::launch(&f);
    let (tree, a, b) = (c.at(104, 51), c.at(97, 62), c.at(120, 62));
    assert_ne!(tree, a);
    assert_eq!(c.at(102, 66), tree, "a (x 96-111) is behind the tree");
    assert_eq!(c.at(110, 66), b, "b, in front, is over it");
    // `always` in a top-down scene: in front of an actor standing lower than its bottom.
    let f = with_tree_layer(project("topdown", (150, 120), &actor("a", 1, 96, 70, "")), true);
    let c = Console::launch(&f);
    assert_eq!(c.at(102, 75), c.at(104, 51), "always in front, whatever the feet");
}

#[test]
fn the_scenery_in_front_is_checked() {
    // A front layer of another size than the background.
    let mut f = with_tree_layer(project("topdown", (150, 100), ""), false);
    f.0.insert("backgrounds/plain.layers/ly_trees.png".into(), encode_png(&Pens { w: 100, h: 160, px: vec![1; 100 * 160] }, true));
    assert!(common::errors_of(&f).contains("the background is 200x160"), "{}", common::errors_of(&f));
    // Too many pieces on the screen at once: 20 lone pixels, each a line lower than the last
    // (on one line they would be joined).
    let mut f = with_tree_layer(project("topdown", (150, 100), ""), false);
    let mut layer = Pens { w: 200, h: 160, px: vec![0; 200 * 160] };
    for i in 0..20 {
        layer.px[(10 + i) * 200 + 4 + 8 * i] = 3;
    }
    f.0.insert("backgrounds/plain.layers/ly_trees.png".into(), encode_png(&layer, true));
    let e = common::errors_of(&f);
    assert!(e.contains("up to 20 pictures of scenery in front show at once"), "{e}");
}

#[test]
fn what_scenery_in_front_costs() {
    // 16 actors in a top-down scene around the tree (a prop in front), the player walking
    // left under it: the cycles of each fr_over (after each actor's blit: the compares, and
    // the tree's blit over an actor behind it), with the emulator's DMA timing on, so the
    // blits count. Measured on 2026-12-20, open BIOS: 382 mean an actor (most of them stand
    // above the tree's foot line, so its rectangle is compared with theirs), 1,146 worst (the
    // tree drawn over the player): about 6,100 a frame, 6.6% of a vblank. With none, 70.
    let actors: Vec<String> = (0..15).map(|i| actor(&format!("a{i}"), 1 + (i % 3) as u8, 10 + 36 * (i % 5) as i32, 10 + 40 * (i / 5) as i32, "")).collect();
    let f = with_tree_prop(project("topdown", (100, 60), &actors.join(", ")), None);
    let (mean, worst, n) = cycles(&f, "fr_over", 120, button::LEFT, true);
    eprintln!("16 actors and the tree, top-down: fr_over {mean:.0} cycles mean, {worst} worst, {n} times");
    assert!(n > 16 * 100 && mean < 1_000.0 && worst < 6_000, "{mean} {worst}");
    // No scenery in front: fr_over looks at fr_n and goes.
    let (mean, _, n) = cycles(&project("topdown", (100, 60), &actors.join(", ")), "fr_over", 60, 0, true);
    eprintln!("no scenery in front: fr_over {mean:.0} cycles mean, {n} times");
    assert!(n > 16 * 50 && mean < 100.0, "{mean}");
    // fr_cull, in a scene twice the screen's width with the camera following the player
    // left: once a frame while it scrolls, a tree looked at. Measured: 477 mean, 807 worst.
    let mut f = with_tree_prop(project("topdown", (300, 60), ""), None);
    f.0.insert("backgrounds/plain.png".into(), encode_png(&Pens { w: 400, h: 160, px: vec![0; 400 * 160] }, false));
    let (mean, worst, n) = cycles(&f, "fr_cull", 120, button::LEFT, false);
    eprintln!("scrolling, one tree: fr_cull {mean:.0} cycles mean, {worst} worst, {n} times");
    assert!(n > 100 && mean < 1_500.0, "{mean}");
}

#[test]
fn the_budget_counts_scenery_in_front_and_warns_of_a_slow_scene() {
    // The tree alone: one picture on the screen, a little of a frame, no warning.
    let b = compiled(&with_tree_prop(project("topdown", (40, 120), ""), None));
    assert_eq!((b.usage.front_pictures, b.usage.front_picture_limit), (1, gc_studio::front::MAX_VISIBLE));
    assert_eq!(b.usage.front_worst_cycles, gc_studio::front::worst_cycles(1, 1));
    assert!(b.warnings.iter().all(|w| !w.to_string().contains("scenery in front")), "{:?}", b.warnings);
    // No scenery in front: nothing counted.
    let b = compiled(&project("topdown", (40, 120), ""));
    assert_eq!((b.usage.front_pictures, b.usage.front_worst_cycles), (0, 0));
    // Twelve posts across the screen in a layer, each standing a line lower than the last (so
    // not joined), and 15 actors: too much of a frame.
    let mut f = with_tree_layer(project("topdown", (40, 120), &(0..15).map(|i| actor(&format!("a{i}"), 1, 8 + 12 * i, 100, "")).collect::<Vec<_>>().join(", ")), false);
    let mut posts = Pens { w: 200, h: 160, px: vec![0; 200 * 160] };
    for k in 0..12 {
        for y in 60..90 + k {
            for x in 0..4 {
                posts.px[y * 200 + 4 + 16 * k + x] = 3;
            }
        }
    }
    f.0.insert("backgrounds/plain.layers/ly_trees.png".into(), encode_png(&posts, true));
    f.0.insert("backgrounds/plain.png".into(), encode_png(&posts, false));
    let b = compiled(&f);
    assert_eq!(b.usage.front_pictures, 12);
    let warned: Vec<String> = b.warnings.iter().map(|w| w.to_string()).filter(|w| w.contains("scenery in front")).collect();
    assert_eq!(warned.len(), 1, "{:?}", b.warnings);
    assert!(warned[0].contains("16 actors") && warned[0].contains("12 pictures"), "{}", warned[0]);
}
