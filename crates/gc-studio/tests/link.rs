//! Link play (phase 26, engine/link.s; docs/link.md): two consoles on a cable (COMplete's
//! `Cable` and `PairClock`, as `gc-cli link`), each running the same game under the BIOS the
//! tests boot (`boot::bios`). They find each other with Wait for player 2, take seats, keep
//! the link alive, and lose it when the cable is pulled or a console gives up; a console of
//! another game, or another build, refuses to pair; a lone console says HELLO on its own.

mod common;

use common::*;
use gc_core::System;
use gc_core::bus::button;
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
}

const SGC: u16 = 0x40;
const TM0C: u16 = 0x50;
const LK_SEARCH: u8 = 1;
const LK_ON: u8 = 2;
const LK_OTHER: u8 = 3;
const LK_BUILD: u8 = 4;
const LK_LOST: u8 = 5;

/// Two consoles on a cable with `delay` CPU cycles of it, B started `phase` frames after A.
struct Pair {
    c: [Console; 2],
    clock: PairClock,
    cable: Cable,
    plugged: bool,
}

impl Pair {
    fn new(a: &Build, b: &Build, phase: u32) -> Pair {
        let mut c = [Console::new(a), Console::new(b)];
        for _ in 0..phase {
            c[1].sys.run_frame();
        }
        let clock = PairClock::plug_in([&c[0].sys, &c[1].sys], 512);
        let mut cable = Cable::new(100);
        let [x, y] = &mut c;
        cable.exchange(0, [x.sys.link_mut(), y.sys.link_mut()]);
        Pair { c, clock, cable, plugged: true }
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            let [x, y] = &mut self.c;
            if self.plugged {
                let cable = &mut self.cable;
                self.clock
                    .run_frame([&mut x.sys, &mut y.sys], |now, uarts| {
                        cable.exchange(now, uarts);
                        Ok::<(), ()>(())
                    })
                    .unwrap();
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
    p.frames(120);
    for (i, c) in p.c.iter().enumerate() {
        assert_eq!(c.byte("lk_state"), LK_ON, "console {i} linked");
        assert_eq!(c.var("v_a"), 1, "console {i}: engine.linked");
        assert_eq!(c.var("v_b"), LK_ON as i16, "console {i}: engine.link");
        assert_eq!(c.var("v_c"), -1, "console {i} didn't go to the lost scene");
        assert_eq!(c.word("lk_bad"), 0, "console {i}: no bad packets");
        assert_eq!(c.word("lk_over"), 0, "console {i}: no bytes lost");
    }
    let seats = [p.c[0].byte("lk_seat"), p.c[1].byte("lk_seat")];
    assert!(seats == [0, 1] || seats == [1, 0], "one player 1, one player 2: {seats:?}");
    let lower = if p.c[0].word("lk_num") < p.c[1].word("lk_num") { 0 } else { 1 };
    assert_eq!(p.c[lower].byte("lk_seat"), 0, "the lower number is player 1");
    // Kept alive: still linked ten seconds on, with nothing lost.
    p.frames(600);
    for (i, c) in p.c.iter().enumerate() {
        assert_eq!(c.byte("lk_state"), LK_ON, "console {i} still linked");
        assert_eq!(c.word("lk_bad"), 0);
        assert_eq!(c.word("lk_over"), 0);
    }
}

#[test]
fn pulling_the_cable_loses_the_link_and_goes_to_the_lost_scene() {
    let b = game();
    let mut p = Pair::new(&b, &b, 3);
    p.frames(120);
    assert_eq!(p.c[0].byte("lk_state"), LK_ON);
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
    let mut hello = vec![0xF0, 1, 0, 0, hash[0], hash[1], num[0], num[1], 0];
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
    let mut p = Pair::new(&b, &b, 4);
    let mut linked_with_effect = false;
    for _ in 0..400 {
        p.frames(1);
        let c = &p.c[0];
        if c.var("v_d") == 1 && c.var("v_e") == -1 && c.byte("lk_state") == LK_ON {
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
