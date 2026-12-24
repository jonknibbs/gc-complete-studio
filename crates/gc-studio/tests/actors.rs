//! Actors that move themselves and hit things (phase 7, milestone 2): the wander, follow and
//! patrol movement types (and phase 33's flee, patrols between two points and noticing the
//! player), speeds, hit scripts and collision groups, projectiles launched and
//! removed, removing actors, and patrolling enemies with gravity in a platformer. Runs under
//! the console's BIOS when its dumps are found,
//! otherwise the open BIOS (common::launch).

mod common;

use gc_core::button;
use gc_studio::image::{Pens, encode_png};
use gc_studio::{Build, MemFiles, build};

const ACTORS: u16 = 0xE100;
const EXT: u16 = 0x800;
const FLAGS: u16 = 0;
const X: u16 = 2;
const Y: u16 = 4;
const DIR: u16 = 15;
const GROUND: u16 = EXT + 10;
const MDIR: u16 = EXT + 24;

/// Open floor with walls round the edge of the screen, unless `rows` says otherwise.
fn open_rows() -> Vec<String> {
    vec![".".repeat(25); 20]
}

/// A project with one scene of type `kind`: an 8x8 box sprite (idle and walk) for the player
/// and the actors, a 4x4 bullet, and the variables `v_hits` and `v_ouch`.
fn project(kind: &str, rows: &[String], start: (i32, i32), actors: &str, scene_extra: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: &[u8]| {
        f.0.insert(path.to_owned(), data.to_vec());
    };
    let platform = if kind == "platformer" { r#", "platform": { "jumpHeight": 24 }"# } else { "" };
    put(
        "project.json",
        format!(
            r#"{{
  "format": "gcs-project", "version": 1,
  "cart": {{ "name": "ACTORS", "programId": "0000" }},
  "start": {{ "scene": "sc_room", "x": {}, "y": {}, "direction": "right" }},
  "player": {{ "sprite": "sp_box", "speed": 1{platform} }},
  "variables": {{
    "v_hits": {{ "name": "hits", "kind": "number" }},
    "v_ouch": {{ "name": "ouch", "kind": "number" }}
  }}
}}"#,
            start.0, start.1
        )
        .as_bytes(),
    );
    let collision = rows.iter().map(|r| format!("\"{r}\"")).collect::<Vec<_>>().join(",\n    ");
    put(
        "scenes/room.json",
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_room", "name": "Room", "type": "{kind}",
  "background": "bg_plain",
  "collision": [
    {collision}
  ],
  "actors": {{ {actors} }}
  {scene_extra}
}}"#
        )
        .as_bytes(),
    );
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#,
    );
    put("backgrounds/plain.png", &encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    put("sprites/box.png", &encode_png(&Pens { w: 16, h: 8, px: vec![2; 16 * 8] }, true));
    put(
        "sprites/box.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
  "hitbox": { "x": 0, "y": 0, "w": 8, "h": 8 },
  "animations": {
    "idle": { "facings": { "all": [{ "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 0, "y": 0 }, "duration": 10 }] } },
    "walk": { "facings": { "all": [{ "rect": { "x": 8, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 0, "y": 0 }, "duration": 10 }] } }
  } }"#,
    );
    put("sprites/bullet.png", &encode_png(&Pens { w: 4, h: 4, px: vec![3; 16] }, true));
    put(
        "sprites/bullet.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_bullet", "name": "Bullet", "source": "sprites/bullet.png",
  "hitbox": { "x": 0, "y": 0, "w": 4, "h": 4 },
  "animations": {
    "idle": { "facings": { "all": [{ "rect": { "x": 0, "y": 0, "w": 4, "h": 4 }, "origin": { "x": 0, "y": 0 }, "duration": 10 }] } }
  } }"#,
    );
    f
}

fn compiled(files: &MemFiles) -> Build {
    build(files).unwrap_or_else(|f| panic!("{}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

fn errors(files: &MemFiles) -> String {
    build(files).err().map(|f| f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default()
}

struct Console {
    sys: gc_core::System,
    map: gc_studio::json::Value,
}

impl Console {
    /// Under the console's BIOS when its dumps are found, else the open BIOS (common::launch).
    fn launch(b: &Build) -> Console {
        let sys = common::launch(&b.rom, |_| {});
        let mut c = Console { sys, map: gc_studio::json::parse(&b.map).unwrap() };
        c.frames(500);
        c
    }

    /// Under the studio's open BIOS, which starts the game at once: never skipped.
    fn open(b: &Build) -> Console {
        let img = gc_studio::bios::images();
        let mut sys = gc_core::System::new(gc_core::Bios::from_bytes(&img.internal, &img.kernel).unwrap());
        sys.insert_cart(0, gc_core::Cart::from_bytes(&b.rom).unwrap());
        let mut c = Console { sys, map: gc_studio::json::parse(&b.map).unwrap() };
        c.frames(30);
        c
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.sys.run_frame();
        }
    }

    fn hold(&mut self, buttons: u16, n: u32) {
        self.sys.input_mut().buttons = buttons;
        self.frames(n);
        self.sys.input_mut().buttons = 0;
    }

    /// A byte of actor `i`'s record (`EXT` + offset for its other fields).
    fn actor(&self, i: u16, off: u16) -> u8 {
        self.sys.peek(ACTORS + 32 * i + off)
    }
    fn active(&self, i: u16) -> bool {
        self.actor(i, FLAGS) & 1 != 0
    }
    fn pos(&self, i: u16) -> (u8, u8) {
        (self.actor(i, X), self.actor(i, Y))
    }

    fn var(&self, id: &str) -> i16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap();
        let Some(gc_studio::json::Value::Str(a)) = v.get("address") else { panic!() };
        let a = u16::from_str_radix(a, 16).unwrap();
        i16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }
}

/// Count every tick that `pred` holds, for `n` frames.
fn count(c: &mut Console, n: u32, mut pred: impl FnMut(&Console) -> bool) -> u32 {
    (0..n)
        .filter(|_| {
            c.frames(1);
            pred(c)
        })
        .count() as u32
}

#[test]
fn patrol_walks_its_way_and_turns_back_at_the_edge() {
    // A patrol at speed 2, facing right, from x 100; the player out of the way at the bottom.
    let actors = r#""a_guard": { "name": "Guard", "sprite": "sp_box", "x": 100, "y": 20, "direction": "right", "solid": false,
                    "movement": { "type": "patrol", "speed": 2 } }"#;
    let b = compiled(&project("topdown", &open_rows(), (20, 140), actors, ""));
    let mut c = Console::launch(&b);
    // It has been walking since the game started: watch it go back and forth for 300 frames.
    let (mut lo, mut hi, mut path, mut turns) = (255u8, 0u8, 0u32, 0);
    let (mut x, mut dir) = (c.actor(1, X), c.actor(1, DIR));
    for _ in 0..300 {
        c.frames(1);
        let (nx, nd) = (c.actor(1, X), c.actor(1, DIR));
        assert!(matches!(nd, 2 | 3), "facing across");
        assert_eq!(c.actor(1, MDIR), nd, "walking the way it faces");
        assert_eq!(c.actor(1, Y), 20, "along its row");
        assert!(nx.abs_diff(x) <= 4, "two pixels a tick (twice in a catch-up frame)");
        path += nx.abs_diff(x) as u32;
        turns += (nd != dir) as u32;
        lo = lo.min(nx);
        hi = hi.max(nx);
        (x, dir) = (nx, nd);
    }
    assert_eq!((lo, hi), (0, 192), "edge to edge");
    assert!(turns >= 2, "turning back at each edge: {turns}");
    assert!((560..=620).contains(&path), "two pixels a tick: {path} in 300 frames");
}

#[test]
fn patrol_turns_at_walls() {
    // A box of walls: columns 4 and 12 on row 5.
    let mut rows = open_rows();
    rows[5] = format!("....#.......#{}", ".".repeat(12));
    let actors = r#""a_guard": { "name": "Guard", "sprite": "sp_box", "x": 64, "y": 40, "direction": "left",
                    "movement": { "type": "patrol", "speed": 1 } }"#;
    let b = compiled(&project("topdown", &rows, (20, 140), actors, ""));
    let mut c = Console::launch(&b);
    let (mut lo, mut hi) = (255u8, 0u8);
    for _ in 0..300 {
        c.frames(1);
        lo = lo.min(c.actor(1, X));
        hi = hi.max(c.actor(1, X));
    }
    assert_eq!((lo, hi), (40, 88), "between the walls (x 40 to 96)");
}

#[test]
fn follow_walks_to_the_player_and_stops_touching_it() {
    let actors = r#""a_dog": { "name": "Dog", "sprite": "sp_box", "x": 150, "y": 20, "solid": false,
                  "movement": { "type": "follow", "speed": 1 } }"#;
    let b = compiled(&project("topdown", &open_rows(), (40, 100), actors, ""));
    let mut c = Console::launch(&b);
    c.frames(200);
    let (px, py) = c.pos(0);
    let (dx, dy) = c.pos(1);
    let touching = |a: u8, b: u8| a.abs_diff(b) <= 9;
    assert!(touching(px, dx) && touching(py, dy), "beside the player: player {px},{py}, dog {dx},{dy}");
    assert!(!(px.abs_diff(dx) < 8 && py.abs_diff(dy) < 8), "but not on top of it: {px},{py} / {dx},{dy}");
    assert_eq!(c.actor(1, MDIR), 0xFF, "standing");
    let at = c.pos(1);
    c.frames(30);
    assert_eq!(c.pos(1), at, "it stays");
    // The player walks off: it follows again.
    c.hold(button::DOWN, 40);
    c.frames(60);
    let (px, py) = c.pos(0);
    let (dx, dy) = c.pos(1);
    assert!(touching(px, dx) && touching(py, dy), "followed: player {px},{py}, dog {dx},{dy}");
}

#[test]
fn wander_moves_about_and_stays_out_of_walls() {
    // Walls round a 10x8-cell pen (x 40-119, y 40-103).
    let mut rows = open_rows();
    for (y, r) in rows.iter_mut().enumerate() {
        let mut b = r.clone().into_bytes();
        if y == 4 || y == 13 {
            b[4..=15].fill(b'#');
        } else if (5..13).contains(&y) {
            b[4] = b'#';
            b[15] = b'#';
        }
        *r = String::from_utf8(b).unwrap();
    }
    let actors = r#""a_hen": { "name": "Hen", "sprite": "sp_box", "x": 72, "y": 64,
                  "movement": { "type": "wander", "speed": 1 } }"#;
    let b = compiled(&project("topdown", &rows, (20, 140), actors, ""));
    let mut c = Console::launch(&b);
    let mut seen = std::collections::HashSet::new();
    let mut walked = 0;
    for _ in 0..600 {
        c.frames(1);
        let (x, y) = c.pos(1);
        assert!((40..=112).contains(&x) && (40..=96).contains(&y), "inside the pen: {x},{y}");
        seen.insert((x, y));
        walked += (c.actor(1, MDIR) != 0xFF) as u32;
    }
    assert!(seen.len() > 30, "it wandered: {} places", seen.len());
    assert!(walked > 60 && walked < 600, "walking some of the time, not all: {walked}");
}

#[test]
fn hit_scripts_run_once_as_a_touch_starts() {
    // A patrolling ghost (not solid) walks through the player; a solid crate the player walks
    // into. Each counts its hits in v_hits / v_ouch.
    let actors = r#"
      "a_ghost": { "name": "Ghost", "sprite": "sp_box", "x": 20, "y": 40, "direction": "right", "solid": false,
                   "movement": { "type": "patrol", "speed": 1 },
                   "scripts": { "hit": [{ "id": "e_h1", "type": "var.add", "var": "v_hits", "value": 1 }] } },
      "a_crate": { "name": "Crate", "sprite": "sp_box", "x": 120, "y": 120,
                   "scripts": { "hit": [{ "id": "e_h2", "type": "var.add", "var": "v_ouch", "value": 1 }] } }"#;
    let b = compiled(&project("topdown", &open_rows(), (100, 40), actors, ""));
    let mut c = Console::launch(&b);
    // The ghost goes back and forth through the player: one hit each time a touch starts (the
    // hitboxes overlap or meet), however long it lasts.
    let touching = |c: &Console| c.actor(1, X).abs_diff(c.actor(0, X)) <= 8;
    let (h0, mut starts, mut was, mut during) = (c.var("v_hits"), 0, touching(&c), 0);
    for _ in 0..600 {
        c.frames(1);
        let now = touching(&c);
        starts += (now && !was) as i16;
        during += now as u32;
        was = now;
    }
    assert!(starts >= 2 && during >= 14 * starts as u32, "it passed through the player {starts} times, {during} frames");
    // A frame's catch-up can join a start to the tick before; the count matches within one.
    let hits = c.var("v_hits") - h0;
    assert!(hits.abs_diff(starts) <= 1 && hits >= 2, "a hit for each pass: {hits} for {starts}");

    // Walk down into the crate's column, then into it from above: it blocks, and touching counts.
    c.hold(button::DOWN, 2);
    let mut ok = false;
    for _ in 0..30 {
        c.hold(button::RIGHT, 1);
        if c.actor(0, X) >= 120 {
            ok = true;
            break;
        }
    }
    assert!(ok);
    c.sys.input_mut().buttons = button::DOWN;
    c.frames(120);
    c.sys.input_mut().buttons = 0;
    assert_eq!(c.actor(0, Y), 112, "stopped on top of the solid crate");
    assert_eq!(c.var("v_ouch"), 1, "one hit while it touches");
    // Off and on again: another.
    c.hold(button::UP, 10);
    c.hold(button::DOWN, 30);
    assert_eq!(c.var("v_ouch"), 2);
}

#[test]
fn projectiles_fly_hit_and_are_removed() {
    // B launches a bullet from the player (group 1) the way it faces, at 2 pixels a tick. A
    // target (hit by group 1) counts the hit and removes itself; a wall at column 20 stops
    // bullets; a ghost in group 2 lets them through.
    let mut rows = open_rows();
    for r in &mut rows[..10] {
        let mut b = r.clone().into_bytes();
        b[20] = b'#';
        *r = String::from_utf8(b).unwrap();
    }
    let actors = r#"
      "a_target": { "name": "Target", "sprite": "sp_box", "x": 120, "y": 100, "collisionGroup": "2", "hitBy": ["1"],
                    "scripts": { "hit": [
                      { "id": "e_t1", "type": "var.add", "var": "v_hits", "value": 1 },
                      { "id": "e_t2", "type": "actor.remove", "actor": "$self" } ] } },
      "a_ghost": { "name": "Ghost", "sprite": "sp_box", "x": 80, "y": 100, "solid": false, "hitBy": ["2"],
                   "scripts": { "hit": [{ "id": "e_g1", "type": "var.add", "var": "v_ouch", "value": 1 }] } }"#;
    let fire = r#", "scripts": { "init": [{ "id": "e_l", "type": "control.loop", "body": [
        { "id": "e_w", "type": "input.wait", "buttons": ["b"] },
        { "id": "e_f", "type": "actor.launch", "actor": "$player", "sprite": "sp_bullet", "speed": 2, "group": "1" } ] }] }"#;
    let b = compiled(&project("topdown", &rows, (20, 100), actors, fire));
    let mut c = Console::launch(&b);
    // Slot 3 is the first free one: after the player, the target and the ghost.
    assert!(!c.active(3));
    c.hold(button::B, 2);
    c.frames(1);
    assert!(c.active(3), "a bullet");
    let (bx, by) = c.pos(3);
    assert!((24..=36).contains(&bx) && by == 102, "from the player's centre: {bx},{by}");
    c.frames(10);
    assert!(c.actor(3, X) >= bx + 16, "flying right two pixels a tick: {}", c.actor(3, X));
    // Through the ghost (group 1 isn't what hits it), into the target.
    let mut gone = 0;
    for i in 0..80 {
        c.frames(1);
        if !c.active(3) {
            gone = i;
            break;
        }
    }
    assert!(gone > 0, "the bullet is gone");
    assert_eq!((c.var("v_hits"), c.var("v_ouch")), (1, 0), "it hit the target only");
    c.frames(2);
    assert!(!c.active(1), "the target removed itself");

    // The next one flies to the wall at x 160, which stops it, and nothing else is hit.
    c.hold(button::UP, 30); // up into rows 0-9, beside the wall
    c.hold(button::RIGHT, 1);
    let y = c.actor(0, Y);
    assert!(y < 80, "beside the wall: y {y}");
    c.hold(button::B, 2);
    let mut last = 0;
    for _ in 0..90 {
        c.frames(1);
        if !c.active(3) && !c.active(1) {
            break;
        }
        last = c.actor(3, X).max(c.actor(1, X));
    }
    assert!(!c.active(1) && !c.active(3), "removed at the wall");
    assert!((150..=156).contains(&last), "it got to the wall: x {last}");
    assert_eq!(c.var("v_hits"), 1);
}

#[test]
fn the_player_is_hit_by_enemy_bullets_and_lifetimes_end() {
    // A turret on the right fires left every 40 ticks (group 2); the player's hit script counts
    // them. A second launch with a lifetime of 10 ticks never gets far.
    let actors = r#"
      "a_turret": { "name": "Turret", "sprite": "sp_box", "x": 180, "y": 60, "direction": "left",
                    "scripts": { "init": [{ "id": "e_l", "type": "control.loop", "body": [
                      { "id": "e_w", "type": "control.wait", "ticks": 40 },
                      { "id": "e_f", "type": "actor.launch", "actor": "$self", "sprite": "sp_bullet", "speed": 3, "group": "2" } ] }] } },
      "a_short": { "name": "Short", "sprite": "sp_box", "x": 100, "y": 130, "direction": "left",
                   "scripts": { "init": [
                      { "id": "e_c", "type": "input.wait", "buttons": ["c"] },
                      { "id": "e_s", "type": "actor.launch", "actor": "$self", "sprite": "sp_bullet", "speed": 1, "group": "3", "lifetime": 10 } ] } }"#;
    let hit = r#", "playerHitBy": ["2"], "scripts": { "playerHit": [{ "id": "e_p", "type": "var.add", "var": "v_ouch", "value": 1 }] }"#;
    let b = compiled(&project("topdown", &open_rows(), (40, 60), actors, hit));
    let mut c = Console::launch(&b);
    let n0 = c.var("v_ouch");
    assert!(n0 >= 2, "the turret has been firing since the game started: {n0}");
    c.frames(400);
    let n = c.var("v_ouch") - n0;
    assert!((9..=11).contains(&n), "a bullet every 40 ticks hit the player: {n} in 400 frames");
    // C: the short-lived one is gone within its lifetime, a few pixels from where it started.
    // Counted from the press, so none of its life passes uncounted while C is held (the
    // script waits for C once, so holding it on does nothing more).
    let short = |c: &Console| (3..16).find(|&i| c.active(i) && c.actor(i, Y) > 120);
    c.sys.input_mut().buttons = button::C;
    let alive = count(&mut c, 30, |c| short(c).is_some());
    c.sys.input_mut().buttons = 0;
    assert!((8..=12).contains(&alive), "lived about 10 ticks: {alive}");
}

#[test]
fn platformer_enemies_fall_and_patrol_their_platform() {
    // A solid platform at row 12 (y 96), columns 5-10 (x 40-87); the floor at row 19.
    let mut rows = open_rows();
    rows[19] = "#".repeat(25);
    rows[12] = format!("{}{}{}", ".".repeat(5), "#".repeat(6), ".".repeat(14));
    let actors = r#"
      "a_slug": { "name": "Slug", "sprite": "sp_box", "x": 60, "y": 20, "direction": "up",
                  "movement": { "type": "patrol", "speed": 1 } },
      "a_bat": { "name": "Bat", "sprite": "sp_box", "x": 150, "y": 20, "solid": false } "#;
    let b = compiled(&project("platformer", &rows, (20, 144), actors, ""));
    let mut c = Console::launch(&b);
    c.frames(60);
    assert_eq!((c.actor(1, Y), c.actor(1, GROUND)), (88, 1), "fell onto the platform");
    assert!(matches!(c.actor(1, DIR), 2 | 3), "facing across");
    assert_eq!(c.pos(2), (150, 20), "a static actor doesn't fall");
    let (mut lo, mut hi) = (255u8, 0u8);
    for _ in 0..300 {
        c.frames(1);
        assert_eq!(c.actor(1, Y), 88, "it never walks off");
        lo = lo.min(c.actor(1, X));
        hi = hi.max(c.actor(1, X));
    }
    assert_eq!((lo, hi), (40, 80), "from end to end of the platform");
}

#[test]
fn set_speed_changes_the_player_and_scripted_walks() {
    let actors = r#"
      "a_runner": { "name": "Runner", "sprite": "sp_box", "x": 20, "y": 20, "movement": { "type": "static", "speed": 4 },
                    "scripts": { "init": [{ "id": "e_m", "type": "actor.move_to", "actor": "$self", "x": 180, "y": 20 },
                                          { "id": "e_d", "type": "var.set", "var": "v_hits", "value": 1 }] } }"#;
    let fast = r#", "scripts": { "init": [{ "id": "e_s", "type": "actor.set_speed", "actor": "$player", "speed": 2 }] }"#;
    let b = compiled(&project("topdown", &open_rows(), (20, 100), actors, fast));
    let mut c = Console::launch(&b);
    // 160 pixels at 4 a tick: there in about 40 ticks, long before.
    assert_eq!(c.var("v_hits"), 1, "the runner got there");
    assert_eq!(c.pos(1), (180, 20));
    let x0 = c.actor(0, X);
    c.hold(button::RIGHT, 20);
    let moved = c.actor(0, X) - x0;
    assert!((36..=44).contains(&moved), "the player walks two pixels a tick: {moved} in 20 frames");
}

/// A Set speed without a speed: the actor's own again, and the player's; not `$self` in a
/// custom script.
#[test]
fn set_speed_without_one_goes_back_to_its_own() {
    let actors = r#""a_w": { "name": "W", "sprite": "sp_box", "x": 100, "y": 20, "movement": { "type": "patrol", "speed": 2 },
        "scripts": { "init": [{ "id": "e_1", "type": "actor.set_speed", "actor": "$self", "speed": 4 },
                              { "id": "e_2", "type": "actor.set_speed", "actor": "$player", "speed": 4 },
                              { "id": "e_3", "type": "control.wait", "ticks": 60 },
                              { "id": "e_4", "type": "actor.set_speed", "actor": "$self" },
                              { "id": "e_5", "type": "actor.set_speed", "actor": "$player" }] } }"#;
    let mut c = Console::open(&compiled(&project("topdown", &open_rows(), (20, 140), actors, "")));
    assert_eq!(c.actor(1, EXT + 13), 4, "as the script set it");
    c.frames(100);
    assert_eq!((c.actor(1, EXT + 13), c.actor(1, EXT + 14)), (2, 0), "its own again");
    let x0 = c.actor(0, X);
    c.hold(button::RIGHT, 20);
    let moved = c.actor(0, X) - x0;
    assert!((18..=22).contains(&moved), "the player's own, a pixel a tick: {moved} in 20 frames");

    let mut f = project("topdown", &open_rows(), (20, 140), "", "");
    f.0.insert(
        "scripts/slow.json".into(),
        br#"{ "format": "gcs-script", "version": 1, "id": "s_slow", "name": "slow", "script": [{ "id": "e_s", "type": "actor.set_speed", "actor": "$self" }] }"#.to_vec(),
    );
    assert!(errors(&f).contains("a custom script can't tell whose own speed"), "{}", errors(&f));
    // Nor whose animation to skip.
    f.0.insert(
        "scripts/slow.json".into(),
        br#"{ "format": "gcs-script", "version": 1, "id": "s_slow", "name": "slow", "script": [{ "id": "e_s", "type": "actor.set_animation", "actor": "$self", "animation": "walk", "optional": true }] }"#.to_vec(),
    );
    assert!(errors(&f).contains("whose animation to skip"), "{}", errors(&f));
}

/// An optional animation the sprite lacks, or that goes round for ever, is skipped; one that
/// isn't optional is an error. Hold the player still and Let the player move do.
#[test]
fn optional_animations_and_holding_the_player() {
    let play = |name: &str, optional: bool| {
        let actors = format!(
            r#""a_w": {{ "name": "W", "sprite": "sp_box", "x": 100, "y": 20,
            "scripts": {{ "init": [{{ "id": "e_1", "type": "actor.set_animation", "actor": "$self", "animation": "{name}", "optional": {optional}, "wait": true }},
                                  {{ "id": "e_2", "type": "player.hold" }},
                                  {{ "id": "e_3", "type": "control.wait", "ticks": 80 }},
                                  {{ "id": "e_4", "type": "player.release" }},
                                  {{ "id": "e_5", "type": "control.wait", "ticks": 200 }}] }} }}"#
        );
        project("topdown", &open_rows(), (20, 140), &actors, "")
    };
    assert!(errors(&play("die", false)).contains("no animation \"die\""));
    for name in ["die", "walk"] {
        let mut c = Console::open(&compiled(&play(name, true)));
        let x0 = c.actor(0, X);
        c.hold(button::RIGHT, 20);
        assert_eq!(c.actor(0, X), x0, "held still: the script went on past {name}");
        c.frames(60);
        c.hold(button::RIGHT, 20);
        assert!(c.actor(0, X) > x0 + 15, "let go");
    }
}

#[test]
fn movement_hits_and_launches_are_checked() {
    let rows = open_rows();
    let one = |actor: &str| errors(&project("topdown", &rows, (20, 100), actor, ""));
    let e = one(r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": { "type": "teleport" } }"#);
    assert!(e.contains("unknown movement \"teleport\""), "{e}");
    let e = one(r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": { "type": "wander", "speed": 0.3 } }"#);
    assert!(e.contains("a speed is 1/16 to 8"), "{e}");
    let e = one(r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "collisionGroup": "4" }"#);
    assert!(e.contains("unknown collision group \"4\""), "{e}");
    let e = one(
        r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0,
              "scripts": { "init": [{ "id": "e1", "type": "actor.remove", "actor": "$player" }] } }"#,
    );
    assert!(e.contains("the player can't be removed"), "{e}");
    let e = one(
        r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0,
              "scripts": { "init": [{ "id": "e1", "type": "actor.launch", "actor": "$self", "sprite": "sp_nope", "speed": 1 }] } }"#,
    );
    assert!(e.contains("no sprite \"sp_nope\""), "{e}");

    // What the scene's init script sets up.
    let b = compiled(&project(
        "topdown",
        &rows,
        (20, 100),
        r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": { "type": "follow" }, "collisionGroup": "3",
                  "hitBy": ["player", "1"], "scripts": { "hit": [] } }"#,
        "",
    ));
    // The bytes and words after an opcode, whatever lines they are on.
    let after = |op: &str, n: usize| {
        let i = b.source.find(op).unwrap_or_else(|| panic!("no {op}"));
        let s = b.source[i..].replace(".db", " ").replace(".dw", " ").replace("w:", "");
        s.split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).take(n).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(after("OP_AMOVET", 4), "OP_AMOVET 1 2 $0080", "follow at the default half a pixel a tick");
    assert_eq!(after("OP_AHIT", 5), "OP_AHIT 1 8 3 g_hit_a", "group 3, hit by the player and group 1");
}

#[test]
fn scripted_moves_stop_at_walls_and_solid_actors() {
    // Four walkers head right from x 20 to 180: on row 2 into a wall (column 12, x 96), on
    // row 4 into the same wall without collide, at y 60 into a solid block at x 100, and at
    // y 100 into the player at x 100. Each sets a variable once its walk is over.
    let mut rows = open_rows();
    rows[2] = format!("{}#{}", ".".repeat(12), ".".repeat(12));
    rows[4] = rows[2].clone();
    let walk = |id: &str, y: i32, ev: &str, var: &str| {
        format!(
            r#""{id}": {{ "name": "{id}", "sprite": "sp_box", "x": 20, "y": {y}, "solid": false,
                 "scripts": {{ "init": [{ev}, {{ "id": "{id}_d", "type": "var.set", "var": "{var}", "value": 1 }}] }} }}"#
        )
    };
    let to = |id: &str, y: i32, collide: bool| format!(r#"{{ "id": "{id}_m", "type": "actor.move_to", "actor": "$self", "x": 180, "y": {y}, "collide": {collide} }}"#);
    let actors = [
        walk("a_wall", 16, &to("a_wall", 16, true), "v_hits"),
        walk("a_ghost", 32, &to("a_ghost", 32, false), "v_ouch"),
        walk("a_bump", 60, r#"{ "id": "a_bump_m", "type": "actor.move_by", "actor": "$self", "dx": 160, "dy": 0, "collide": true }"#, "v_a"),
        walk("a_meet", 100, &to("a_meet", 100, true), "v_b"),
        r#""a_block": { "name": "Block", "sprite": "sp_box", "x": 100, "y": 60 }"#.to_owned(),
    ]
    .join(",
");
    let mut f = project("topdown", &rows, (100, 100), &actors, "");
    let vars = r#""v_a": { "name": "a", "kind": "number" }, "v_b": { "name": "b", "kind": "number" },"#;
    let pj = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""variables": {"#, &format!(r#""variables": {{ {vars}"#));
    f.0.insert("project.json".into(), pj.into_bytes());
    let b = compiled(&f);
    assert!(b.warnings.is_empty(), "collide is no longer warned about: {:?}", b.warnings);
    let mut c = Console::open(&b);
    c.frames(240);
    assert_eq!(c.pos(1), (88, 16), "stopped at the wall, its hitbox touching it");
    assert_eq!(c.pos(2), (180, 32), "without collide, through it");
    assert_eq!(c.pos(3), (92, 60), "stopped at the solid block");
    assert_eq!(c.pos(4), (92, 100), "stopped at the player");
    assert_eq!(c.pos(0), (100, 100), "who stays put");
    for (i, var) in [(1, "v_hits"), (2, "v_ouch"), (3, "v_a"), (4, "v_b")] {
        assert_eq!(c.var(var), 1, "walker {i}'s script went on once its walk was over");
        assert_eq!(c.actor(i, FLAGS) & 0x90, 0, "walker {i} is walking no more");
        assert_eq!(c.actor(i, DIR), 2, "walker {i} faces right, the way it tried");
    }
    let at = c.pos(1);
    c.frames(30);
    assert_eq!(c.pos(1), at, "and it stays");
}

// ---------------------------------------------------------------- phase 33: behaviour

const MOVE: u16 = EXT + 12;
const SPEED: u16 = EXT + 13;
/// MOVE_LOOKS: A_MOVE's bit 7, an actor that looks for the player.
const LOOKS: u8 = 0x80;

impl Console {
    fn speed(&self, i: u16) -> u16 {
        u16::from_be_bytes([self.actor(i, SPEED), self.actor(i, SPEED + 1)])
    }
}

#[test]
fn patrol_with_a_range_walks_between_two_points() {
    // Two guards with a 40-pixel range, one starting at its left end facing right, one at its
    // right end facing left: each walks between x 60 and 100, never to the screen's edges.
    let actors = r#"
      "a_right": { "name": "Right", "sprite": "sp_box", "x": 60, "y": 20, "direction": "right", "solid": false,
                   "movement": { "type": "patrol", "speed": 1, "range": 40 } },
      "a_left": { "name": "Left", "sprite": "sp_box", "x": 100, "y": 60, "direction": "left", "solid": false,
                  "movement": { "type": "patrol", "speed": 1, "range": 40 } },
      "a_down": { "name": "Down", "sprite": "sp_box", "x": 150, "y": 30, "direction": "down", "solid": false,
                  "movement": { "type": "patrol", "speed": 2, "range": 24 } }"#;
    let b = compiled(&project("topdown", &open_rows(), (20, 140), actors, ""));
    let mut c = Console::launch(&b);
    let mut seen = [(255u8, 0u8); 3];
    for _ in 0..400 {
        c.frames(1);
        for (i, s) in seen.iter_mut().enumerate() {
            let v = if i == 2 { c.actor(3, Y) } else { c.actor(i as u16 + 1, X) };
            *s = (s.0.min(v), s.1.max(v));
        }
        assert_eq!((c.actor(1, Y), c.actor(2, Y), c.actor(3, X)), (20, 60, 150), "each along its line");
    }
    assert_eq!(seen[0], (60, 100), "from its start, right 40 pixels and back");
    assert_eq!(seen[1], (60, 100), "from its start, left 40 pixels and back");
    assert_eq!(seen[2], (30, 54), "from its start, down 24 pixels and back");
}

#[test]
fn flee_walks_away_from_the_player() {
    let actors = r#""a_hen": { "name": "Hen", "sprite": "sp_box", "x": 100, "y": 80, "solid": false,
                  "movement": { "type": "flee", "speed": 1 } }"#;
    let b = compiled(&project("topdown", &open_rows(), (80, 70), actors, ""));
    let mut c = Console::launch(&b);
    // The player starts up and left of it: it ran until they were 48 pixels apart, and stays.
    c.frames(60);
    let (px, py) = c.pos(0);
    let (x, y) = c.pos(1);
    let gap = |a: i32, b: i32| (a - b).abs() - 8;
    assert_eq!(gap(x.into(), px.into()).max(gap(y.into(), py.into())), 49, "just out of reach: {:?} from {:?}", (x, y), (px, py));
    assert_eq!(c.actor(1, MDIR), 0xFF, "standing");
    // The player comes after it: into the far corner, with nowhere further to go.
    c.hold(button::RIGHT | button::DOWN, 100);
    assert_eq!(c.pos(1), (192, 152), "against the screen's edges");
    assert_eq!(c.actor(1, MDIR), 0xFF);
}

/// It stays where it's put until the player comes near, so it is still there when a game
/// starts with the player across the room.
#[test]
fn flee_stands_until_the_player_is_near() {
    let actors = r#""a_hen": { "name": "Hen", "sprite": "sp_box", "x": 120, "y": 70, "solid": false,
                  "movement": { "type": "flee", "speed": 1 } }"#;
    let b = compiled(&project("topdown", &open_rows(), (20, 70), actors, ""));
    let mut c = Console::launch(&b);
    c.frames(120);
    assert_eq!(c.pos(1), (120, 70), "92 pixels away: it hasn't moved");
    c.hold(button::RIGHT, 60);
    c.frames(1);
    assert!(c.pos(1).0 > 120, "and runs once they come close: {:?}", c.pos(1));
}

/// Running away because it noticed the player goes by its own distance, not flee's.
#[test]
fn a_noticing_actor_flees_from_further_off() {
    let mut c = guard(r#"{ "distance": 100, "movement": "flee", "returns": false }"#);
    c.frames(60);
    assert_eq!(c.actor(1, MOVE), LOOKS | 8, "fleeing");
    assert_eq!(c.pos(1).0, 192, "to the edge, though more than 48 pixels off");
}

/// A guard at x 160 facing left, standing until it notices the player within 24 pixels, then
/// following at half a pixel a tick and counting `v_hits`; the player starts 32 pixels away.
fn guard(notice: &str) -> Console {
    let actors = format!(
        r#""a_guard": {{ "name": "Guard", "sprite": "sp_box", "x": 160, "y": 20, "direction": "left", "solid": false,
                    "notice": {notice},
                    "scripts": {{ "notice": [{{ "id": "e_n", "type": "var.add", "var": "v_hits", "value": 1 }}] }} }}"#
    );
    let b = compiled(&project("topdown", &open_rows(), (120, 20), &actors, ""));
    Console::launch(&b)
}

#[test]
fn an_actor_notices_the_player_chases_them_and_goes_back() {
    let mut c = guard(r#"{ "distance": 24, "movement": "follow" }"#);
    assert_eq!((c.var("v_hits"), c.pos(1), c.actor(1, MOVE)), (0, (160, 20), LOOKS), "32 pixels away: not yet (standing, looking)");
    c.hold(button::RIGHT, 10);
    c.frames(1);
    assert_eq!(c.var("v_hits"), 1, "the notice script ran once");
    assert_eq!(c.actor(1, MOVE), LOOKS | 2, "following");
    c.frames(60);
    assert!(c.pos(1).0 < 150, "it came after the player: {:?}", c.pos(1));
    assert_eq!(c.var("v_hits"), 1, "still once");
    // The player walks off down, faster than it: it gives up and walks back to its post.
    c.hold(button::DOWN, 120);
    c.frames(200);
    assert_eq!((c.pos(1), c.actor(1, MOVE)), ((160, 20), LOOKS), "back where it noticed the player, standing");
    assert_eq!(c.speed(1), 0x80, "at its own speed");
    // And notices them again.
    c.hold(button::UP, 120);
    c.frames(30);
    assert_eq!(c.var("v_hits"), 2, "noticed again");
}

#[test]
fn noticing_ahead_only_faster_and_for_good() {
    // Both face left, 40 pixels' sight ahead only: the player is behind the first (to its
    // right) and ahead of the second.
    let notice = r#""notice": { "distance": 40, "movement": "follow", "ahead": true, "faster": true, "returns": false }"#;
    let actors = format!(
        r#""a_back": {{ "name": "Back", "sprite": "sp_box", "x": 100, "y": 20, "direction": "left", "solid": false, {notice} }},
           "a_front": {{ "name": "Front", "sprite": "sp_box", "x": 140, "y": 20, "direction": "left", "solid": false, {notice} }}"#
    );
    let b = compiled(&project("topdown", &open_rows(), (118, 20), &actors, ""));
    let mut c = Console::launch(&b);
    assert_eq!((c.actor(1, MOVE), c.pos(1), c.speed(1)), (LOOKS, (100, 20), 0x80), "behind it: not noticed");
    assert_eq!((c.actor(2, MOVE), c.speed(2)), (LOOKS | 2, 0x100), "ahead of it: noticed, following twice as fast");
    // The player walks off down, out of sight: the second keeps following, for good.
    c.hold(button::DOWN, 140);
    c.frames(100);
    assert_eq!(c.actor(2, MOVE), LOOKS | 2, "it never goes back");
    assert!(c.pos(2).1 > 60, "it came down after the player: {:?}", c.pos(2));
    assert_eq!(c.actor(1, MOVE), LOOKS, "the first never saw the player");
}

#[test]
fn notice_settings_are_checked_and_set_up() {
    let rows = open_rows();
    let one = |actor: &str| errors(&project("topdown", &rows, (20, 100), actor, ""));
    let e = one(r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "notice": { "distance": 0, "movement": "follow" } }"#);
    assert!(e.contains("distance"), "{e}");
    let e = one(r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "notice": { "distance": 8, "movement": "platform" } }"#);
    assert!(e.contains("can't become a moving platform"), "{e}");
    let b = compiled(&project(
        "topdown",
        &rows,
        (20, 100),
        r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": { "type": "patrol", "range": 30 },
                  "notice": { "distance": 32, "movement": "flee", "ahead": true, "faster": true }, "scripts": { "notice": [] } }"#,
        "",
    ));
    let after = |op: &str, n: usize| {
        let i = b.source.find(op).unwrap_or_else(|| panic!("no {op}"));
        let s = b.source[i..].replace(".db", " ").replace(".dw", " ").replace("w:", "");
        s.split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).take(n).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(after("OP_AMOVET", 5), "OP_AMOVET 1 3 $0080 30", "a patrol with its range");
    assert_eq!(after("OP_ASENSE", 7), "OP_ASENSE 1 32 7 8 0 g_notice_a", "ahead, returns and faster; flee; never gives up; its script");
}

// ---------------------------------------------------------------- phase 33: paths, Set movement, near, giving up

/// A_LIFE and A_MTIMER: a path walker's point (a word).
const LIFE: u16 = EXT + 22;

impl Console {
    fn point(&self, i: u16) -> u16 {
        u16::from_be_bytes([self.actor(i, LIFE), self.actor(i, LIFE + 1)])
    }
}

#[test]
fn a_path_walks_its_points_and_back_or_round() {
    // Both start at (40, y) with points 60 pixels right and then 40 down. The first comes back
    // the way it went; the second goes round, straight back across the diagonal.
    let actors = r#"
      "a_back": { "name": "Back", "sprite": "sp_box", "x": 40, "y": 20, "solid": false,
                  "movement": { "type": "path", "speed": 1, "points": [{ "x": 100, "y": 20 }, { "x": 100, "y": 60 }] } },
      "a_round": { "name": "Round", "sprite": "sp_box", "x": 40, "y": 90, "solid": false,
                   "movement": { "type": "path", "speed": 1, "loop": true, "points": [{ "x": 100, "y": 90 }, { "x": 100, "y": 130 }] } }"#;
    let b = compiled(&project("topdown", &open_rows(), (170, 150), actors, ""));
    let mut c = Console::launch(&b);
    let mut seen: [Vec<(u8, u8)>; 2] = [vec![], vec![]];
    for _ in 0..700 {
        c.frames(1);
        for (i, s) in seen.iter_mut().enumerate() {
            s.push(c.pos(i as u16 + 1));
        }
    }
    for (i, s) in seen.iter().enumerate() {
        let y0 = [20, 90][i];
        for p in [(40, y0), (100, y0), (100, y0 + 40)] {
            assert!(s.contains(&p), "actor {} reaches {p:?}", i + 1);
        }
        assert!(s.iter().all(|&(x, y)| (40..=100).contains(&x) && (y0..=y0 + 40).contains(&y)), "actor {} stays on its path", i + 1);
    }
    // Back the way it came: never off its two lines. Round: across the diagonal.
    assert!(seen[0].iter().all(|&(x, y)| y == 20 || x == 100), "the first goes back along its lines");
    assert!(seen[1].contains(&(70, 100)), "the second comes back across the diagonal");
    assert!(!seen[0].contains(&(70, 30)));
}

#[test]
fn a_path_point_it_cant_reach_is_passed_by() {
    // A wall down x 80-87 blocks the way to its first point: stopped, it goes on to the
    // second, and back to its start.
    let mut rows = open_rows();
    for r in rows.iter_mut() {
        r.replace_range(10..11, "#");
    }
    let actors = r#""a_p": { "name": "P", "sprite": "sp_box", "x": 40, "y": 20, "solid": false,
                    "movement": { "type": "path", "speed": 1, "points": [{ "x": 120, "y": 20 }, { "x": 40, "y": 120 }] } }"#;
    let b = compiled(&project("topdown", &rows, (170, 150), actors, ""));
    let mut c = Console::launch(&b);
    let mut ys = vec![];
    for _ in 0..600 {
        c.frames(1);
        assert!(c.pos(1).0 + 8 <= 80, "never through the wall: {:?}", c.pos(1));
        ys.push(c.pos(1).1);
    }
    assert!(ys.contains(&120) && ys.contains(&20), "on to its second point and back");
}

#[test]
fn set_movement_changes_how_an_actor_moves() {
    // A standing guard with a path it doesn't walk yet. Walking into the first trigger sets it
    // following at a pixel a tick; into the second, off along its path at its own speed.
    let actors = r#""a_g": { "name": "G", "sprite": "sp_box", "x": 150, "y": 20, "solid": false,
                    "movement": { "type": "static", "points": [{ "x": 150, "y": 140 }] } }"#;
    let triggers = r#", "triggers": {
      "t_follow": { "name": "Follow", "rect": { "x": 20, "y": 120, "w": 16, "h": 8 }, "scripts": { "enter": [
        { "id": "e1", "type": "actor.set_movement", "actor": "a_g", "movement": "follow", "speed": 1 }] } },
      "t_path": { "name": "Path", "rect": { "x": 60, "y": 120, "w": 16, "h": 8 }, "scripts": { "enter": [
        { "id": "e2", "type": "actor.set_movement", "actor": "a_g", "movement": "path" }] } } }"#;
    let b = compiled(&project("topdown", &open_rows(), (20, 100), actors, triggers));
    let mut c = Console::launch(&b);
    assert_eq!((c.actor(1, MOVE), c.pos(1)), (0, (150, 20)), "standing");
    c.hold(button::DOWN, 20);
    c.frames(2);
    assert_eq!((c.actor(1, MOVE), c.speed(1)), (2, 0x100), "following, a pixel a tick");
    c.frames(40);
    assert!(c.pos(1).0 < 130 && c.pos(1).1 > 40, "coming for the player: {:?}", c.pos(1));
    c.hold(button::RIGHT, 40);
    c.frames(2);
    assert_eq!((c.actor(1, MOVE), c.speed(1)), (9, 0x100), "on its path, its speed kept");
    c.frames(300);
    let mut seen = vec![];
    for _ in 0..300 {
        c.frames(1);
        seen.push(c.pos(1));
    }
    assert!(seen.contains(&(150, 140)) && seen.contains(&(150, 20)), "between its start and its point: {:?}", &seen[..4]);
}

#[test]
fn a_script_asks_if_the_player_is_near_an_actor() {
    // Each tick: v_hits = whether the player is within 16 pixels of the post, v_ouch = and in
    // front of it (it faces left).
    let actors = r#""a_post": { "name": "Post", "sprite": "sp_box", "x": 100, "y": 20, "direction": "left", "solid": false,
                       "scripts": { "update": [
                         { "id": "u1", "type": "var.set", "var": "v_hits", "value": { "actor": "a_post", "near": 16 } },
                         { "id": "u2", "type": "var.set", "var": "v_ouch", "value": { "actor": "a_post", "near": 16, "ahead": true } }] } }"#;
    let b = compiled(&project("topdown", &open_rows(), (60, 20), actors, ""));
    let mut c = Console::launch(&b);
    assert_eq!((c.var("v_hits"), c.var("v_ouch")), (0, 0), "32 pixels away");
    c.hold(button::RIGHT, 20); // 12 pixels away, to its left: in front
    c.frames(2);
    assert_eq!((c.var("v_hits"), c.var("v_ouch")), (1, 1), "near, in front");
    c.hold(button::DOWN, 40); // below it, more than 16 pixels
    c.hold(button::RIGHT, 34);
    c.hold(button::UP, 40); // back up, just to its right: behind it
    c.frames(2);
    // 40 frames are 40 or 41 ticks, by where the game started in its first frame: a pixel either way.
    assert!(c.pos(0).1.abs_diff(20) <= 1, "back on its row: {:?}", c.pos(0));
    assert!(c.pos(0).0 > 108, "{:?}", c.pos(0));
    assert_eq!((c.var("v_hits"), c.var("v_ouch")), (1, 0), "near, behind it");
}

#[test]
fn an_actor_gives_up_after_a_time() {
    let mut c = guard(r#"{ "distance": 24, "movement": "follow", "giveUp": 2 }"#);
    c.hold(button::RIGHT, 10);
    c.frames(1);
    assert_eq!((c.var("v_hits"), c.actor(1, MOVE)), (1, LOOKS | 2), "noticed");
    // The player stays close: about 2 seconds (120 ticks, in beats of 16) later it gives up.
    let n = count(&mut c, 200, |c| c.actor(1, MOVE) == LOOKS | 2);
    assert!((100..=135).contains(&n), "it followed for {n} ticks");
    c.frames(120);
    assert_eq!((c.pos(1), c.actor(1, MOVE), c.var("v_hits")), ((160, 20), LOOKS, 1), "back at its post, not noticing the player still near");
    // The player goes out of its distance and comes back: it notices them again.
    c.hold(button::LEFT, 30);
    c.frames(2);
    c.hold(button::RIGHT, 30);
    c.frames(2);
    assert_eq!(c.var("v_hits"), 2, "noticed again");
}

#[test]
fn paths_set_movement_and_giving_up_are_checked() {
    let rows = open_rows();
    let one = |actor: &str, extra: &str| errors(&project("topdown", &rows, (20, 100), actor, extra));
    let e = one(r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": { "type": "path" } }"#, "");
    assert!(e.contains("a path needs its points"), "{e}");
    let pts = (0..17).map(|i| format!(r#"{{ "x": {i}, "y": 0 }}"#)).collect::<Vec<_>>().join(", ");
    let e = one(&format!(r#""a": {{ "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": {{ "type": "path", "points": [{pts}] }} }}"#), "");
    assert!(e.contains("1 to 16 points"), "{e}");
    let e = one(r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": { "type": "path", "points": [{ "x": 300, "y": 0 }] } }"#, "");
    assert!(e.contains("off the scene"), "{e}");
    let e = one(
        r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": { "type": "path", "points": [{ "x": 9, "y": 0 }] },
                  "notice": { "distance": 8, "movement": "wander" } }"#,
        "",
    );
    assert!(e.contains("on a path can follow"), "{e}");
    let e = one(r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "notice": { "distance": 8, "movement": "follow", "giveUp": 0 } }"#, "");
    assert!(e.contains("giveUp"), "{e}");
    let ev = |ev: &str| one(r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0 }"#, &format!(r#", "scripts": {{ "init": [{ev}] }}"#));
    let e = ev(r#"{ "id": "e", "type": "actor.set_movement", "actor": "a", "movement": "path" }"#);
    assert!(e.contains("has no path"), "{e}");
    let e = ev(r#"{ "id": "e", "type": "actor.set_movement", "actor": "$player", "movement": "follow" }"#);
    assert!(e.contains("the player moves by the buttons"), "{e}");
    let e = ev(r#"{ "id": "e", "type": "actor.set_movement", "actor": "a", "movement": "platform" }"#);
    assert!(e.contains("can't be set to move"), "{e}");
    // Set up: AMOVET then APATH; ASENSE with its beats (2 seconds: 120 ticks, 8 beats).
    let b = compiled(&project(
        "topdown",
        &rows,
        (20, 100),
        r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": { "type": "path", "points": [{ "x": 9, "y": 0 }] },
                  "notice": { "distance": 16, "movement": "follow", "giveUp": 2 } }"#,
        r#", "scripts": { "init": [{ "id": "e", "type": "actor.set_movement", "actor": "a", "movement": "patrol", "range": 20 }] }"#,
    ));
    // The n tokens of the source from the first run that starts with `start`'s.
    let toks: Vec<String> = b.source.replace(".db", " ").replace(".dw", " ").split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).map(str::to_owned).collect();
    let after = |start: &str, n: usize| {
        let want: Vec<&str> = start.split(' ').collect();
        let i = (0..toks.len()).find(|&i| toks[i..].starts_with(&want.iter().map(|w| w.to_string()).collect::<Vec<_>>())).unwrap_or_else(|| panic!("no {start}"));
        toks[i..i + n].join(" ")
    };
    assert_eq!(after("OP_AMOVET 1 9", 5), "OP_AMOVET 1 9 $0080 0", "a path");
    assert_eq!(after("OP_APATH", 3), "OP_APATH 1 g_path_a");
    assert_eq!(after("OP_ASENSE", 7), "OP_ASENSE 1 16 2 2 8 0", "returns; follow; 8 beats; no script");
    assert!(b.source.contains("g_path_a = scene_ram + "), "its path in the scene's data");
    assert_eq!(after("OP_AMOVET 1 3", 5), "OP_AMOVET 1 3 $0000 20", "the event: a patrol at the speed it has, 20 pixels");
}

#[test]
fn a_guard_on_a_path_chases_the_player_and_goes_back_to_it() {
    // A guard walking between x 100 and 160 on row y 20 at half a pixel a tick, noticing the
    // player within 16 pixels.
    // The player stands below its path: it comes after them, then, the player gone, walks back
    // and on along its path.
    let actors = r#""a_g": { "name": "G", "sprite": "sp_box", "x": 100, "y": 20, "solid": false,
                    "movement": { "type": "path", "speed": 0.5, "points": [{ "x": 160, "y": 20 }] },
                    "notice": { "distance": 16, "movement": "follow" } }"#;
    let b = compiled(&project("topdown", &open_rows(), (130, 40), actors, ""));
    let mut c = Console::open(&b);
    let n = count(&mut c, 120, |c| c.actor(1, MOVE) == LOOKS | 2);
    assert!(n > 0, "it noticed the player as it went by");
    c.hold(button::DOWN, 90); // the player walks off, down and away
    let mut seen = vec![];
    for _ in 0..600 {
        c.frames(1);
        seen.push((c.pos(1), c.actor(1, MOVE)));
    }
    let (pos, mv) = *seen.last().unwrap();
    assert_eq!(mv, LOOKS | 9, "on its path again");
    assert!((0xEB00..0xEF00).contains(&c.point(1)), "its place on its path, in the scene's data, kept: ${:04X}", c.point(1));
    assert_eq!(pos.1, 20, "back on its row");
    assert!(seen.iter().any(|s| s.0 == (100, 20)) && seen.iter().any(|s| s.0 == (160, 20)), "to both ends");
}

#[test]
fn set_movement_in_a_platformer_falls_and_walks_across() {
    // A static bat up in the air facing down: set to patrol, it falls to the floor and walks
    // left and right.
    let mut rows = open_rows();
    rows[19] = "#".repeat(25);
    let actors = r#""a_bat": { "name": "Bat", "sprite": "sp_box", "x": 100, "y": 20, "direction": "down", "solid": false,
                      "scripts": { "init": [{ "id": "e", "type": "actor.set_movement", "actor": "$self", "movement": "patrol", "speed": 1 }] } }"#;
    let b = compiled(&project("platformer", &rows, (20, 144), actors, ""));
    let mut c = Console::launch(&b);
    assert_eq!((c.actor(1, Y), c.actor(1, GROUND)), (144, 1), "fell to the floor");
    assert!(matches!(c.actor(1, DIR), 2 | 3), "facing across");
    let x = c.actor(1, X);
    c.frames(20);
    assert_ne!(c.actor(1, X), x, "walking");
    assert_eq!(c.actor(1, Y), 144);
}

/// An animation only a notice script plays has a number too.
#[test]
fn a_notice_script_plays_an_animation_nothing_else_does() {
    let actors = r#""a_guard": { "name": "Guard", "sprite": "sp_box", "x": 160, "y": 20, "solid": false,
        "notice": { "distance": 24, "movement": "follow" },
        "scripts": { "notice": [{ "id": "e_n", "type": "actor.set_animation", "actor": "$self", "animation": "alert" }] } }"#;
    let mut f = project("topdown", &open_rows(), (120, 20), actors, "");
    let sprite = f.0.iter_mut().find(|(k, v)| k.starts_with("sprites/") && String::from_utf8_lossy(v).contains("\"sp_box\"")).unwrap().1;
    let mut v: serde_json::Value = serde_json::from_slice(sprite).unwrap();
    v["animations"]["alert"] = v["animations"]["idle"].clone();
    *sprite = serde_json::to_vec(&v).unwrap();
    assert!(compiled(&f).source.contains("OP_AANIM"));
}
