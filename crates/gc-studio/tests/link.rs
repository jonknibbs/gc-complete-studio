//! Link play (phase 26, engine/link.s; docs/link.md): two consoles on a cable (COMplete's
//! `Cable` and `PairClock`, as `gc-cli link`), each running the same game under the BIOS the
//! tests boot (`boot::bios`). They find each other with Wait for player 2, take seats, join
//! (player 1's state copied to player 2) and play in lockstep: both players move, the same on
//! both consoles, a slow cable makes ticks wait, a lost input is asked for again, a desync is
//! caught, and a text box opened by player 2 is player 2's to answer. The link is lost when
//! the cable is pulled or a console gives up; a console of another game, or another build,
//! refuses to pair; a lone console says HELLO on its own.

mod common;

use common::*;
use gc_core::System;
use gc_core::bus::button;
use gc_core::uart::Uart;
use gc_host::link::cable::Cable;
use gc_host::link::pair::PairClock;
use gc_studio::json::Value;
use gc_studio::{Build, MemFiles};

/// Two scenes: the main one waits for player 2 (losing it goes to sc_lost), then notes
/// engine.linked and engine.link in a and b; sc_lost sets c. `extra` goes after.
fn game_with(extra: &str) -> MemFiles {
    project_scenes(&[
        (
            "sc_main",
            &format!(
                r#"{{ "id": "w", "type": "link.wait", "lost": "sc_lost" }},
                   {{ "id": "a", "type": "var.set", "var": "v_a", "value": {{ "engine": "linked" }} }},
                   {{ "id": "b", "type": "var.set", "var": "v_b", "value": {{ "engine": "link" }} }}{extra}"#
            ),
        ),
        ("sc_lost", r#"{ "id": "c", "type": "var.set", "var": "v_c", "value": 1 }"#),
    ])
}

fn game() -> Build {
    compiled(&game_with(""))
}

struct Console {
    sys: System,
    map: Value,
    sym: String,
}

impl Console {
    fn new(b: &Build) -> Console {
        Console { sys: launch(&b.rom, |_| {}), map: gc_studio::json::parse(&b.map).unwrap(), sym: b.sym.clone() }
    }

    fn var(&self, id: &str) -> i16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap();
        let Some(Value::Str(a)) = v.get("address") else { panic!() };
        let a = u16::from_str_radix(a, 16).unwrap();
        i16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }

    fn at(&self, name: &str) -> u16 {
        let l = self.sym.lines().find(|l| l.split_whitespace().nth(1) == Some(name)).unwrap_or_else(|| panic!("no {name}"));
        u16::from_str_radix(&l[3..7], 16).unwrap()
    }

    fn byte(&self, name: &str) -> u8 {
        self.sys.peek(self.at(name))
    }

    fn word(&self, name: &str) -> u16 {
        let a = self.at(name);
        u16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }

    /// Actor `slot`'s position (its hitbox's top-left, whole pixels).
    fn pos(&self, slot: u16) -> (u16, u16) {
        let a = self.at("actors") + slot * 32;
        let e = a + 0x800;
        (u16::from_be_bytes([self.sys.peek(e + 25), self.sys.peek(a + 2)]), u16::from_be_bytes([self.sys.peek(e + 26), self.sys.peek(a + 4)]))
    }

    fn playing(&self) -> bool {
        self.byte("lk_state") == LK_ON && self.byte("lk_mode") == LM_PLAY
    }

    fn hold(&mut self, buttons: u16) {
        self.sys.input_mut().buttons = buttons;
    }
}

const SGC: u16 = 0x40;
const TM0C: u16 = 0x50;
const LK_SEARCH: u8 = 1;
const LK_ON: u8 = 2;
const LK_OTHER: u8 = 3;
const LK_BUILD: u8 = 4;
const LK_LOST: u8 = 5;
const LK_DESYNC: u8 = 6;
const LM_PLAY: u8 = 2;
const P2: u16 = 15;

/// Two consoles on a cable, B started `phase` frames after A.
struct Pair {
    c: [Console; 2],
    clock: PairClock,
    cable: Cable,
    plugged: bool,
    /// Frames for which what console 1 sends is lost on the way.
    mute: u32,
}

impl Pair {
    fn new(a: &Build, b: &Build, phase: u32) -> Pair {
        Pair::with_delay(a, b, phase, 100)
    }

    /// A cable whose bytes take `delay` CPU cycles to cross it.
    fn with_delay(a: &Build, b: &Build, phase: u32, delay: u64) -> Pair {
        let mut c = [Console::new(a), Console::new(b)];
        for _ in 0..phase {
            c[1].sys.run_frame();
        }
        let clock = PairClock::plug_in([&c[0].sys, &c[1].sys], 512);
        let mut cable = Cable::new(delay);
        let [x, y] = &mut c;
        cable.exchange(0, [x.sys.link_mut(), y.sys.link_mut()]);
        Pair { c, clock, cable, plugged: true, mute: 0 }
    }

    /// Run until both consoles play in lockstep (joining done), at most `n` frames.
    fn join(&mut self, n: u32) {
        for _ in 0..n {
            self.frames(1);
            if self.c.iter().all(Console::playing) {
                return;
            }
        }
        panic!("not playing after {n} frames: {:?}", self.c.iter().map(|c| (c.byte("lk_state"), c.byte("lk_mode"), c.byte("lk_chunk"))).collect::<Vec<_>>());
    }

    /// The console that is player `n` (1 or 2).
    fn player(&mut self, n: u8) -> &mut Console {
        let i = self.c.iter().position(|c| c.byte("lk_seat") == n - 1).unwrap();
        &mut self.c[i]
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            let [x, y] = &mut self.c;
            if self.plugged {
                let cable = &mut self.cable;
                let mute = self.mute > 0;
                self.clock
                    .run_frame([&mut x.sys, &mut y.sys], |now, uarts: [&mut Uart; 2]| {
                        if mute {
                            uarts[1].take_wire();
                        }
                        cable.exchange(now, uarts);
                        Ok::<(), ()>(())
                    })
                    .unwrap();
                self.mute = self.mute.saturating_sub(1);
            } else {
                x.sys.run_frame();
                y.sys.run_frame();
            }
        }
    }

    /// Pull the cable: each console's far lines read high again, and nothing crosses.
    fn unplug(&mut self) {
        self.plugged = false;
        for c in &mut self.c {
            c.sys.link_mut().set_far_handshake(Default::default());
        }
    }
}

#[test]
fn two_consoles_find_each_other_and_take_seats() {
    let b = game();
    let mut p = Pair::new(&b, &b, 7);
    p.frames(60);
    for (i, c) in p.c.iter().enumerate() {
        assert_eq!(c.byte("lk_state"), LK_ON, "console {i} linked");
        assert_eq!(c.var("v_a"), -1, "console {i}: Wait for player 2 waits while they join");
    }
    let seats = [p.c[0].byte("lk_seat"), p.c[1].byte("lk_seat")];
    assert!(seats == [0, 1] || seats == [1, 0], "one player 1, one player 2: {seats:?}");
    let lower = if p.c[0].word("lk_num") < p.c[1].word("lk_num") { 0 } else { 1 };
    assert_eq!(p.c[lower].byte("lk_seat"), 0, "the lower number is player 1");
    // Joined: the scene starts again on both, and Wait for player 2 goes on.
    p.join(300);
    p.frames(10);
    for (i, c) in p.c.iter().enumerate() {
        assert_eq!(c.var("v_a"), 1, "console {i}: engine.linked");
        assert_eq!(c.var("v_b"), LK_ON as i16, "console {i}: engine.link");
        assert_eq!(c.var("v_c"), -1, "console {i} didn't go to the lost scene");
    }
    assert_eq!(p.c[0].word("rng"), p.c[1].word("rng"), "the same random numbers");
    // In lockstep ten seconds on, with nothing lost, no tick waiting and no desync.
    p.frames(600);
    let t = [p.c[0].word("lk_t"), p.c[1].word("lk_t")];
    assert!(t[0].abs_diff(t[1]) <= 2 && t[0] > 550, "both run every tick: {t:?}");
    for (i, c) in p.c.iter().enumerate() {
        assert!(c.playing(), "console {i} still linked");
        assert_eq!(c.word("lk_bad"), 0);
        assert_eq!(c.word("lk_over"), 0);
        assert_eq!(c.word("lk_desyncs"), 0);
        assert!(c.word("lk_waits") < 10, "console {i}: few waits ({})", c.word("lk_waits"));
    }
}

#[test]
fn pulling_the_cable_loses_the_link_and_goes_to_the_lost_scene() {
    let b = game();
    let mut p = Pair::new(&b, &b, 3);
    p.join(300);
    p.unplug();
    p.frames(10);
    for (i, c) in p.c.iter().enumerate() {
        assert_eq!(c.byte("lk_state"), LK_LOST, "console {i} lost the link at once (its CTS went high)");
        assert_eq!(c.var("v_c"), 1, "console {i} went to the lost scene");
    }
}

#[test]
fn a_lone_console_says_hello_until_b_gives_up() {
    let b = game();
    let mut c = Console::new(&b);
    for _ in 0..70 {
        c.sys.run_frame();
    }
    assert_eq!(c.byte("lk_state"), LK_SEARCH);
    let sent = c.sys.link_mut().take_sent();
    // F0, the version, the program id, the build's hash, our number, heard (0), the sum.
    let num = c.word("lk_num").to_be_bytes();
    let hash = (b.constant("LK_HASH").unwrap() as u16).to_be_bytes();
    let mut hello = vec![0xF0, 2, 0, 0, hash[0], hash[1], num[0], num[1], 0];
    hello.push(hello.iter().fold(0u8, |s, b| s.wrapping_add(*b)) ^ 0x5A);
    assert!(sent.len() >= 20, "a HELLO every half second: {sent:02X?}");
    for packet in sent.chunks(10) {
        assert_eq!(packet, &hello[..packet.len()]);
    }
    c.sys.input_mut().buttons = button::B;
    for _ in 0..3 {
        c.sys.run_frame();
    }
    c.sys.input_mut().buttons = 0;
    for _ in 0..10 {
        c.sys.run_frame();
    }
    assert_eq!(c.byte("lk_state"), LK_LOST, "B gave up");
    assert_eq!(c.var("v_c"), 1, "and it went to the lost scene");
    c.sys.link_mut().take_sent();
    for _ in 0..60 {
        c.sys.run_frame();
    }
    assert!(c.sys.link_mut().take_sent().is_empty(), "nothing more is sent");
}

#[test]
fn another_game_or_another_build_refuses_to_pair() {
    let b = game();
    let other_build = compiled(&game_with(r#", { "id": "d", "type": "var.set", "var": "v_d", "value": 7 }"#));
    let mut p = Pair::new(&b, &other_build, 5);
    p.frames(120);
    for (i, c) in p.c.iter().enumerate() {
        assert_eq!(c.byte("lk_state"), LK_BUILD, "console {i}: another build of the game");
        assert_eq!(c.var("v_a"), -1, "console {i} still waits");
    }
    let mut files = game_with("");
    let pj = String::from_utf8(files.0["project.json"].clone()).unwrap().replace(r#""programId": "0000""#, r#""programId": "0042""#);
    files.0.insert("project.json".into(), pj.into_bytes());
    let other_game = compiled(&files);
    let mut p = Pair::new(&b, &other_game, 5);
    p.frames(120);
    for (i, c) in p.c.iter().enumerate() {
        assert_eq!(c.byte("lk_state"), LK_OTHER, "console {i}: another game");
    }
}

/// Timer0 is the UART's while the link is open (docs/link.md, (b)): a sample effect is
/// silent until it closes, and then plays again.
#[test]
fn samples_are_silent_while_linked_and_play_once_it_closes() {
    let wave: Vec<i16> = (0..8_000).map(|i| if (i * 600 / 8000) % 2 == 0 { 20_000 } else { -20_000 }).collect();
    let mut f = game_with(
        r#", { "id": "e1", "type": "sound.effect", "sound": "sf_boom" },
           { "id": "e2", "type": "control.wait", "ticks": 10 },
           { "id": "e3", "type": "var.set", "var": "v_d", "value": 1 },
           { "id": "e4", "type": "control.wait", "ticks": 60 },
           { "id": "e5", "type": "link.close" },
           { "id": "e6", "type": "sound.effect", "sound": "sf_boom" },
           { "id": "e7", "type": "control.wait", "ticks": 10 },
           { "id": "e8", "type": "var.set", "var": "v_e", "value": { "engine": "link" } }"#,
    );
    f.0.insert(
        "sounds/boom.json".into(),
        br#"{ "format": "gcs-sound", "version": 1, "id": "sf_boom", "name": "Boom", "sample": "sounds/boom.wav" }"#.to_vec(),
    );
    f.0.insert("sounds/boom.wav".into(), gc_studio::sound::wav_16(8000, &wave));
    let b = compiled(&f);
    assert!(
        b.warnings.iter().any(|w| w.message.contains("samples are silent while the link is open")),
        "the build says so: {:?}",
        b.warnings.iter().map(|w| &w.message).collect::<Vec<_>>()
    );
    assert!(game().warnings.is_empty(), "and only with a sample");
    let mut p = Pair::new(&b, &b, 4);
    let mut linked_with_effect = false;
    for _ in 0..600 {
        p.frames(1);
        let c = &p.c[0];
        if c.var("v_d") == 1 && c.var("v_e") == -1 && c.playing() {
            linked_with_effect = true;
            assert_eq!(c.byte("smp_state"), 0, "no sample plays while linked");
            assert_eq!(c.sys.peek(TM0C) & 0x80, 0x80, "Timer0 runs the UART");
            assert_ne!(c.sys.peek(SGC), 0x88, "the DAC isn't on");
        }
        if c.var("v_d") == 1 && c.var("v_e") != -1 {
            break;
        }
    }
    let c = &p.c[0];
    assert!(linked_with_effect, "the effect was asked for while linked: {:?}", ["v_a", "v_b", "v_c", "v_d", "v_e"].map(|v| c.var(v)));
    let c = &p.c[0];
    assert_eq!(c.var("v_e"), 0, "the link closed (LK_OFF)");
    assert_ne!(c.byte("smp_state"), 0, "and the sample plays");
    assert_eq!(c.sys.peek(SGC), 0x88, "through the DAC");
}


/// A top-down scene for two: Wait for player 2 notes engine.linked in a; an actor to the
/// right of where player 2 comes in notes who talked to it in d, says hello, and then sets e.
fn duo() -> Build {
    let mut f = project_scenes(&[
        (
            "sc_main",
            r#"{ "id": "w", "type": "link.wait", "lost": "sc_lost" },
               { "id": "a", "type": "var.set", "var": "v_a", "value": { "engine": "linked" } }"#,
        ),
        ("sc_lost", r#"{ "id": "c", "type": "var.set", "var": "v_c", "value": 1 }"#),
    ]);
    let scene = String::from_utf8(f.0["scenes/sc_main.json"].clone()).unwrap();
    let scene = scene.replace(r#""type": "pointclick""#, r#""type": "topdown""#).replace(
        r#""scripts":"#,
        r#""actors": { "a_npc": { "name": "Npc", "sprite": "sp_box", "x": 150, "y": 80, "scripts": { "interact": [
             { "id": "n1", "type": "var.set", "var": "v_d", "value": { "engine": "who" } },
             { "id": "n2", "type": "text.show", "pages": ["Hello"] },
             { "id": "n3", "type": "var.set", "var": "v_e", "value": 1 } ] } } },
           "scripts":"#,
    );
    f.0.insert("scenes/sc_main.json".into(), scene.into_bytes());
    compiled(&f)
}

/// Both run until neither moves: the consoles are at the same tick, give or take.
fn settle(p: &mut Pair) {
    for c in &mut p.c {
        c.hold(0);
    }
    p.frames(20);
}

fn same_on_both(p: &Pair) {
    for slot in [0, P2] {
        assert_eq!(p.c[0].pos(slot), p.c[1].pos(slot), "actor {slot} is in the same place on both consoles");
    }
    assert_eq!(p.c[0].word("rng"), p.c[1].word("rng"));
    for (i, c) in p.c.iter().enumerate() {
        assert_eq!(c.word("lk_desyncs"), 0, "console {i}: no desync");
        assert!(c.playing(), "console {i} still playing");
    }
}

#[test]
fn both_players_move_the_same_on_both_consoles() {
    let b = duo();
    let mut p = Pair::new(&b, &b, 5);
    p.join(300);
    p.frames(5);
    let (p1, p2) = (p.c[0].pos(0), p.c[0].pos(P2));
    assert_eq!(p2, (p1.0 + 16, p1.1), "player 2 comes in beside player 1");
    assert_eq!(p.c[0].byte("actors") & 4, 4, "slot 0 is the player");
    assert_eq!(p.c[0].sys.peek(p.c[0].at("actors") + P2 * 32) & 5, 1, "player 2's actor is active, and not the player");
    same_on_both(&p);
    // Player 1 goes up, player 2 down.
    p.player(1).hold(button::UP);
    p.player(2).hold(button::DOWN);
    p.frames(30);
    settle(&mut p);
    let c = &p.c[0];
    assert!(c.pos(0).1 < p1.1 - 20, "player 1 went up: {:?} from {p1:?}", c.pos(0));
    assert_eq!(c.pos(0).0, p1.0);
    assert!(c.pos(P2).1 > p2.1 + 20, "player 2 went down: {:?} from {p2:?}", c.pos(P2));
    assert_eq!(c.pos(P2).0, p2.0);
    same_on_both(&p);
}

/// A top-down scene for two with `more` in it, after Wait for player 2.
fn scene_for_two(more: &str) -> Build {
    let mut f = project_scenes(&[("sc_main", r#"{ "id": "w", "type": "link.wait" }"#)]);
    let scene = String::from_utf8(f.0["scenes/sc_main.json"].clone()).unwrap();
    let scene = scene.replace(r#""type": "pointclick""#, r#""type": "topdown""#).replace(r#""scripts":"#, &format!(r#"{more}, "scripts":"#));
    f.0.insert("scenes/sc_main.json".into(), scene.into_bytes());
    compiled(&f)
}

/// Linked, the scene keeps its walls: each player walks as far as the wall on its side and no
/// further, and nothing else is in the way.
#[test]
fn walls_stop_both_players() {
    let row = format!("\"{}#{}#{}\"", ".".repeat(5), ".".repeat(14), ".".repeat(4));
    let b = scene_for_two(&format!(r#""collision": [ {} ]"#, vec![row; 20].join(", ")));
    let mut p = Pair::new(&b, &b, 5);
    let grid = p.c[0].at("scene_grid");
    p.join(300);
    p.frames(5);
    let y = p.c[0].pos(0).1;
    p.player(1).hold(button::LEFT);
    p.player(2).hold(button::RIGHT);
    p.frames(100);
    settle(&mut p);
    // The walls are the cells at 40-47 and 160-167; a hitbox is 8 pixels wide.
    assert_eq!((p.c[0].pos(0), p.c[0].pos(P2)), ((48, y), (152, y)), "each at its wall");
    same_on_both(&p);
    // Along the walls, to the bottom of the scene (its hitbox is 4 pixels high).
    p.player(1).hold(button::DOWN);
    p.player(2).hold(button::DOWN);
    p.frames(120);
    settle(&mut p);
    assert_eq!((p.c[0].pos(0), p.c[0].pos(P2)), ((48, 156), (152, 156)), "nothing else in the way");
    same_on_both(&p);
    for c in &p.c {
        assert_ne!(c.sys.peek(grid) & 0x80, 0, "the grid's address is still in MMU4's window");
    }
}

/// Each player's taps reach both consoles, on the region touched, and letting go counts where
/// that player last touched, wherever the other has touched since.
#[test]
fn each_players_taps_are_the_same_on_both_consoles() {
    let region = |id: &str, col: u8, n: u8| {
        format!(
            r#""{id}": {{ "name": "{id}", "col": {col}, "row": 0, "cols": 5, "rows": 10, "scripts": {{
                 "tap": [ {{ "id": "{id}1", "type": "var.set", "var": "v_a", "value": {n} }},
                          {{ "id": "{id}2", "type": "var.set", "var": "v_b", "value": {{ "engine": "who" }} }} ],
                 "release": [ {{ "id": "{id}3", "type": "var.set", "var": "v_d", "value": {n} }},
                              {{ "id": "{id}4", "type": "var.set", "var": "v_e", "value": {{ "engine": "who" }} }} ] }} }}"#
        )
    };
    let b = scene_for_two(&format!(r#""touchRegions": {{ {}, {} }}"#, region("tr_left", 0, 1), region("tr_right", 8, 2)));
    let mut p = Pair::new(&b, &b, 5);
    p.join(300);
    p.frames(5);
    let touch = |p: &mut Pair, n: u8, at: Option<(u8, u8)>| {
        p.player(n).sys.input_mut().stylus = at;
        p.frames(12);
    };
    let both = |p: &Pair, vars: &[&str], want: &[i16], what: &str| {
        for (i, c) in p.c.iter().enumerate() {
            assert_eq!(vars.iter().map(|v| c.var(v)).collect::<Vec<_>>(), want, "console {i}: {what}");
        }
    };
    for (first, second) in [(1u8, 2u8), (2, 1)] {
        let (f, s) = (first as i16, second as i16);
        touch(&mut p, first, Some((2, 3)));
        both(&p, &["v_a", "v_b"], &[1, f], "the first player's tap, on the left");
        touch(&mut p, second, Some((9, 6)));
        both(&p, &["v_a", "v_b"], &[2, s], "the other's, on the right");
        touch(&mut p, first, None);
        both(&p, &["v_d", "v_e"], &[1, f], "the first lets go, on the left");
        touch(&mut p, second, None);
        both(&p, &["v_d", "v_e"], &[2, s], "the other lets go, on the right");
    }
    same_on_both(&p);
}

#[test]
fn a_slow_cable_makes_ticks_wait_and_they_stay_in_step() {
    let b = duo();
    // Three frames each way: more than the two ticks an input is sent ahead.
    let mut p = Pair::with_delay(&b, &b, 5, 3 * 92_160);
    p.join(600);
    p.player(1).hold(button::LEFT);
    p.player(2).hold(button::DOWN);
    p.frames(60);
    settle(&mut p);
    p.frames(20);
    for (i, c) in p.c.iter().enumerate() {
        assert!(c.word("lk_waits") > 20, "console {i}: ticks waited ({})", c.word("lk_waits"));
        assert_eq!(c.word("lk_bad"), 0);
    }
    same_on_both(&p);
    let t = p.c[0].word("lk_t");
    assert!(t > 40, "and they went on: tick {t}");
}

#[test]
fn a_lost_input_is_asked_for_again() {
    let b = duo();
    let mut p = Pair::new(&b, &b, 5);
    p.join(300);
    p.player(2).hold(button::RIGHT);
    p.frames(10);
    p.mute = 4; // what console 1 sends for four frames is lost
    p.frames(60);
    settle(&mut p);
    assert!(p.c[0].word("lk_resends") > 0, "console 0 asked again");
    assert!(p.c[0].word("lk_waits") >= 10, "and waited meanwhile ({})", p.c[0].word("lk_waits"));
    same_on_both(&p);
}

#[test]
fn a_desync_is_caught_and_goes_to_the_lost_scene() {
    let b = duo();
    let mut p = Pair::new(&b, &b, 5);
    p.join(300);
    p.frames(10);
    // A variable differs on one console: a bug, or a cosmic ray.
    let a = p.c[1].map.get("variables").and_then(|v| v.get("v_e")).and_then(|v| v.get("address")).cloned();
    let Some(Value::Str(a)) = a else { panic!() };
    let a = u16::from_str_radix(&a, 16).unwrap();
    p.c[1].sys.poke(a + 1, 42);
    p.frames(40);
    for (i, c) in p.c.iter().enumerate() {
        assert_eq!(c.byte("lk_state"), LK_DESYNC, "console {i} saw the desync");
        assert_eq!(c.word("lk_desyncs"), 1);
        assert_eq!(c.var("v_c"), 1, "console {i} went to the lost scene");
    }
}

#[test]
fn player_2_talks_and_answers_its_own_text_box() {
    let b = duo();
    let mut p = Pair::new(&b, &b, 5);
    p.join(300);
    // Player 2 walks right, up to the actor, and talks to it.
    p.player(2).hold(button::RIGHT);
    p.frames(40);
    p.player(2).hold(button::A);
    p.frames(3);
    settle(&mut p);
    for (i, c) in p.c.iter().enumerate() {
        assert_eq!(c.var("v_d"), 2, "console {i}: engine.who is 2");
        assert_eq!(c.var("v_e"), -1, "console {i}: the text box is open");
    }
    // Player 1's A doesn't close it; player 2's does.
    p.player(1).hold(button::A);
    p.frames(3);
    settle(&mut p);
    assert_eq!(p.c[0].var("v_e"), -1, "player 1 can't answer player 2's text box");
    p.player(2).hold(button::A);
    p.frames(3);
    settle(&mut p);
    for (i, c) in p.c.iter().enumerate() {
        assert_eq!(c.var("v_e"), 1, "console {i}: player 2 closed it");
    }
    same_on_both(&p);
}


/// `examples/quest`'s Two players: from the title and the menu on each console, Wait for
/// player 2 joins them, and both play level 1 together, each moving its own player.
#[test]
fn the_quest_plays_for_two() {
    quest_for_two();
}

/// The quest for two, in its first room.
fn quest_for_two() -> Pair {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quest");
    let b = gc_studio::build(&gc_studio::DirFiles(dir)).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let mut p = Pair::new(&b, &b, 9);
    let press = |p: &mut Pair, k: u16| {
        for c in &mut p.c {
            c.hold(k);
        }
        p.frames(4);
        for c in &mut p.c {
            c.hold(0);
        }
        p.frames(8);
    };
    p.frames(90);
    // The title, then the menu: Two players is the third option shown (no Continue yet).
    press(&mut p, button::A);
    p.frames(40);
    for _ in 0..2 {
        press(&mut p, button::DOWN);
    }
    press(&mut p, button::A);
    p.join(600);
    p.frames(60);
    let at = |c: &Console, s: &str| c.word("cur_scene") == b.label(&format!("g_sc_{s}")).unwrap();
    for (i, c) in p.c.iter().enumerate() {
        assert!(at(c, "sc_room"), "console {i} plays level 1");
    }
    let start = (p.c[0].pos(0), p.c[0].pos(P2));
    p.player(1).hold(button::DOWN);
    p.player(2).hold(button::UP);
    p.frames(20);
    settle(&mut p);
    let c = &p.c[0];
    assert!(c.pos(0).1 > start.0.1, "player 1 went down: {:?} from {:?}", c.pos(0), start.0);
    assert!(c.pos(P2).1 < start.1.1, "player 2 went up: {:?} from {:?}", c.pos(P2), start.1);
    same_on_both(&p);
    p
}

/// Through the door, the card between the levels and on to the second room, whoever opens it:
/// each change of scene fades, and the first tick of a scene that fades in waits for both
/// players' inputs as every other does.
#[test]
fn the_quest_goes_on_to_its_second_room_for_two() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quest");
    let b = gc_studio::build(&gc_studio::DirFiles(dir)).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let at = |c: &Console, s: &str| c.word("cur_scene") == b.label(&format!("g_sc_sc_{s}")).unwrap();
    for who in [1, 2] {
        let mut p = quest_for_two();
        // Back to the door's height, then across to it.
        p.player(1).hold(button::UP);
        p.player(2).hold(button::DOWN);
        p.frames(20);
        settle(&mut p);
        p.player(who).hold(button::RIGHT);
        for _ in 0..400 {
            p.frames(1);
            if !at(&p.c[0], "room") {
                break;
            }
        }
        for c in &mut p.c {
            c.hold(0);
        }
        p.frames(400);
        for (i, c) in p.c.iter().enumerate() {
            assert!(at(c, "garden"), "player {who} opened the door: console {i} is in the garden (link {}, {} desyncs)", c.byte("lk_state"), c.word("lk_desyncs"));
        }
        // Both walk there.
        let start = (p.c[0].pos(0), p.c[0].pos(P2));
        p.player(1).hold(button::DOWN);
        p.player(2).hold(button::DOWN);
        p.frames(20);
        settle(&mut p);
        assert!(p.c[0].pos(0).1 > start.0.1 && p.c[0].pos(P2).1 > start.1.1, "both went down");
        same_on_both(&p);
    }
}

/// `examples/sticks`, the turn-based example: Whose turn hands the game's menu from one
/// player's buttons to the other's; the player whose turn it isn't can't take it.
#[test]
fn sticks_takes_turns() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sticks");
    let b = gc_studio::build(&gc_studio::DirFiles(dir)).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let mut p = Pair::new(&b, &b, 6);
    p.join(600);
    p.frames(60);
    let tap = |p: &mut Pair, n: u8, k: u16| {
        p.player(n).hold(k);
        p.frames(4);
        p.player(n).hold(0);
        p.frames(10);
    };
    let both = |p: &Pair, v: &str| {
        let (a, b) = (p.c[0].var(v), p.c[1].var(v));
        assert_eq!(a, b, "{v} is the same on both consoles");
        a
    };
    assert_eq!((both(&p, "v_left"), both(&p, "v_turn")), (15, 1));
    tap(&mut p, 2, button::A);
    assert_eq!(both(&p, "v_left"), 15, "not player 2's turn");
    tap(&mut p, 1, button::DOWN);
    tap(&mut p, 1, button::A);
    assert_eq!((both(&p, "v_left"), both(&p, "v_turn")), (13, 2), "player 1 took 2");
    tap(&mut p, 1, button::A);
    assert_eq!(both(&p, "v_left"), 13, "not player 1's turn");
    tap(&mut p, 2, button::A);
    assert_eq!((both(&p, "v_left"), both(&p, "v_turn")), (12, 1), "player 2 took 1");
    same_on_both(&p);
}
