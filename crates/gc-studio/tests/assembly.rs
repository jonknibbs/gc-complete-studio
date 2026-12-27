//! A studio game's own assembly (phase 15, milestone 3; `gc_studio::asm`, `engine/user.s`):
//! routines in the project's `asm/` folder called from an event with arguments and a result,
//! and by the engine every tick and as scenes start and end; the RAM they have; what they may
//! use of the engine; and what the build says when something in them is wrong.

mod common;

use common::*;
use gc_studio::MemFiles;

fn with(mut f: MemFiles, files: &[(&str, &str)]) -> MemFiles {
    for (p, t) in files {
        f.0.insert((*p).to_owned(), t.as_bytes().to_vec());
    }
    f
}

/// `text` added to project.json's object, or a scene's.
fn json(mut f: MemFiles, path: &str, text: &str) -> MemFiles {
    let s = String::from_utf8(f.0[path].clone()).unwrap();
    let at = s.rfind('}').unwrap();
    f.0.insert(path.to_owned(), format!("{}, {text} }}", &s[..at]).into_bytes());
    f
}

fn call(id: &str, routine: &str, args: &str, var: &str) -> String {
    format!(r#"{{ "id": "{id}", "type": "asm.call", "routine": "{routine}", "args": [ {args} ], "var": "{var}" }}"#)
}

const DONE: &str = r#"{ "id": "done", "type": "var.set", "var": "v_done", "value": 1 }"#;

fn run(f: &MemFiles) -> Run {
    let mut r = Run::start(&compiled(f));
    r.frames(120);
    r
}

#[test]
fn an_event_calls_a_routine_with_arguments_and_takes_its_result() {
    // Three arguments in the order given, a result, and every register and MMU4 trodden on.
    let asm = "
calc:   movw rr0, ARG0          ; a * 1 - b + c
        movw rr2, ARG1
        subw rr0, rr2
        movw rr2, ARG2
        addw rr0, rr2
        jmp trash
none:   movw rr0, #1234
        ret
trash:  movw rr4, #$FFFF
        movw rr6, rr4
        movw rr8, rr4
        movw rr10, rr4
        movw rr12, rr4
        movw rr14, rr4
        mov MMU4, r4
        ret
";
    let events = format!(
        "{}, {}, {{ \"id\": \"n\", \"type\": \"asm.call\", \"routine\": \"none\" }}, {DONE}",
        call("a", "calc", r#"100, { "op": "*", "args": [ 3, 4 ] }, -8"#, "v_a"),
        call("b", "none", "", "v_b")
    );
    let r = run(&with(project(&events), &[("asm/math.s", asm)]));
    assert_eq!((r.var("v_a"), r.var("v_b"), r.var("v_done")), (100 - 12 - 8, 1234, 1));
}

#[test]
fn the_engine_calls_the_hooks_every_tick_and_as_scenes_start_and_end() {
    // The game's hooks count in its own RAM, the second scene's its own start.
    let hooks = "
        .data
n_tick: .ds 2
n_go:   .ds 1
        .program
tick:   movw rr0, n_tick
        incw rr0
        movw n_tick, rr0
        ret
begin:  mov r0, n_go
        inc r0
        mov n_go, r0
        ret
";
    let more = "
ended:  mov r0, n_go            ; the ones started by then, and the room it is
        mov VAR_v_a + 1, r0
        clr r0
        mov VAR_v_a, r0
        mov VAR_v_b, r0
        mov r0, cur_room
        mov VAR_v_b + 1, r0
        ret
second: movw rr0, #77
        movw VAR_v_c, rr0
        ret
";
    let go = r#"{ "id": "w", "type": "control.wait", "ticks": 40 }, { "id": "g", "type": "scene.change", "scene": "sc_two", "x": 100, "y": 80 }"#;
    let f = with(project_scenes(&[("sc_one", go), ("sc_two", DONE)]), &[("asm/a.s", hooks), ("asm/b.s", more)]);
    let f = json(f, "project.json", r#""assembly": { "tick": "tick", "sceneStart": "begin", "sceneEnd": "ended" }"#);
    let f = json(f, "scenes/sc_two.json", r#""assembly": { "sceneStart": "second" }"#);
    let b = compiled(&f);
    let mut r = Run::start(&b);
    r.frames(160);
    let at = |n: &str| b.label(n).unwrap();
    assert_eq!((r.var("v_done"), r.var("v_a"), r.var("v_b"), r.var("v_c")), (1, 1, 0, 77));
    assert_eq!(r.sys.peek(at("n_go")), 2, "both scenes' starts");
    // A tick each tick, as the engine counts them.
    let word = |r: &Run, a: u16| u16::from_be_bytes([r.sys.peek(a), r.sys.peek(a + 1)]);
    let (n, t) = (word(&r, at("n_tick")), word(&r, at("tick_count")));
    r.frames(30);
    assert_eq!(word(&r, at("n_tick")) - n, word(&r, at("tick_count")) - t);
    assert!(word(&r, at("n_tick")) > n + 25);
    assert_eq!((b.usage.asm_ram, b.usage.asm_limit > 7900), (3, true));
}

#[test]
fn the_engines_routines_a_game_may_call() {
    let asm = "
go:     movw rr0, #FLAG_f_on    ; set a flag
        call api_flag
        mov r0, @rr2
        or r0, r4
        mov @rr2, r0
        movw rr0, #1000         ; divide
        movw rr2, #7
        call api_div
        movw VAR_v_a, rr0
        movw VAR_v_b, rr8
        clr r4                  ; the player's x
        call api_actor
        clr r0
        mov r1, A_XH(rr10)
        mov r0, r1
        mov r1, A_X(rr10)
        movw VAR_v_c, rr0
        call api_random
        movw VAR_v_d, rr0
        mov r2, #3              ; a wall, and beside it
        mov r1, #2
        call api_cell
        mov VAR_v_e, r0
        mov r2, #4
        mov r1, #2
        call api_cell
        mov VAR_v_e + 1, r0
        movw rr0, #SOUND_sf_x
        call api_sound
        movw rr0, #0
        call api_music
        ret
";
    let mut f = project(&format!(r#"{{ "id": "c", "type": "asm.call", "routine": "go" }}, {{ "id": "i", "type": "control.if", "condition": {{ "var": "f_on" }}, "then": [ {DONE} ] }}"#));
    let p = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""variables": {"#, r#""variables": { "f_no": { "name": "no", "kind": "flag" }, "f_on": { "name": "on", "kind": "flag" }, "#);
    f.0.insert("project.json".into(), p.into_bytes());
    let row = |r: usize| if r == 2 { format!("\"...#{}\"", ".".repeat(21)) } else { format!("\"{}\"", ".".repeat(25)) };
    let walls = format!(r#""collision": [ {} ]"#, (0..20).map(row).collect::<Vec<_>>().join(", "));
    let f = json(f, "scenes/sc_main.json", &walls);
    let sound = r#"{ "format": "gcs-sound", "version": 1, "id": "sf_x", "name": "X", "channel": 0, "ticksPerRow": 3,
  "instruments": { "blip": { "wave": [-8,-7,-6,-5,-4,-3,-2,-1,0,1,2,3,4,5,6,7,-8,-7,-6,-5,-4,-3,-2,-1,0,1,2,3,4,5,6,7], "volume": [28] } },
  "rows": ["C6 blip", "G6"] }"#;
    let f = with(f, &[("asm/go.s", asm), ("sounds/x.json", sound)]);
    let b = compiled(&f);
    assert!(b.warnings.is_empty(), "all public: {:?}", b.warnings);
    let r = run(&f);
    assert_eq!(r.var("v_done"), 1, "the flag set");
    assert_eq!((r.var("v_a"), r.var("v_b")), (142, 6));
    assert_eq!(r.var("v_c"), 96, "the hitbox's left: 100 - 4");
    assert_ne!(r.var("v_d"), -1);
    assert_eq!(r.var("v_e"), 0x0100, "a wall, then none");
}

#[test]
fn what_is_wrong_is_said_at_its_file_and_line() {
    let e = |asm: &str, events: &str| errors_of(&with(project(events), &[("asm/a.s", asm)]));
    let go = r#"{ "id": "c", "type": "asm.call", "routine": "go" }"#;
    assert_eq!(e("go: ret\n\n mvo r0, r1\n", go), "asm/a.s: line 3: no encoding for `mvo r0, r1`");
    assert_eq!(e("go: ret\n .include \"b.inc\"\n", go), "asm/a.s: line 2: b.inc: not found");
    assert!(e("og: ret\n", go).contains(r#"no file in asm/ has a routine "go""#), "{}", e("og: ret\n", go));
    assert!(errors_of(&project(go)).contains("no assembly of its own"));
    // An included file is one of the folder's, and its lines are its own.
    let f = with(project(go), &[("asm/a.s", "go: ret\n .include \"b.inc\"\n"), ("asm/b.inc", " nop\n bad r0\n")]);
    assert_eq!(errors_of(&f), "asm/b.inc: line 2: no encoding for `bad r0`");
    // Too much code, too much RAM.
    assert!(e("go: ret\n .ds 8200, 0\n", go).starts_with("asm: the game's own assembly takes more than its bank holds"), "{}", e("go: ret\n .ds 8200, 0\n", go));
    assert!(e("go: ret\n .data\nbig: .ds 1100\n .program\n", go).contains("asks for 1100 bytes of RAM (.data); it has 1004"), "{}", e("go: ret\n .data\nbig: .ds 1100\n", go));
    // A hook that isn't there.
    let f = json(with(project(DONE), &[("asm/a.s", "go: ret\n")]), "project.json", r#""assembly": { "tick": "nope" }"#);
    assert!(errors_of(&f).starts_with("project.json: assembly.tick: no file in asm/"), "{}", errors_of(&f));
}

#[test]
fn the_engines_own_names_are_warned_about() {
    let asm = "go: movw rr0, trig_in\n movw rr0, vars\n mov r0, pad\n ret\n";
    let b = compiled(&with(project(r#"{ "id": "c", "type": "asm.call", "routine": "go" }"#), &[("asm/a.s", asm)]));
    let w: Vec<String> = b.warnings.iter().map(|w| w.to_string()).collect();
    assert_eq!(w.len(), 2, "{w:?}");
    assert!(w[0].starts_with("asm/a.s: line 1: \"trig_in\" is the engine's own") && w[1].contains("line 2: \"vars\""), "{w:?}");
    // Where its lines went: what breakpoints use.
    let go = b.label("go").unwrap();
    assert_eq!(b.lines.iter().map(|l| (&*l.file, l.line, l.addr)).next(), Some(("asm/a.s", 1, go)));
    assert_eq!(b.lines.len(), 4);
}

/// Every name in the public list is one the engine has, its routines below $6000, where they
/// stay mapped while the user bank runs; and a game without assembly has none of it.
#[test]
fn the_public_names_are_the_engines() {
    let f = with(project(r#"{ "id": "c", "type": "asm.call", "routine": "go" }"#), &[("asm/a.s", "go: ret\n")]);
    let b = compiled(&f);
    let names: Vec<&str> = b.sym.lines().filter_map(|l| l.split_once(' ')).map(|x| x.1).chain(b.consts.iter().map(|c| c.0.as_str())).collect();
    for (n, _) in gc_studio::asm::PUBLIC {
        let game_s = ["SOUND_*", "MUSIC_*", "FLAG_*", "ACTOR_*"].contains(n); // (this one has none)
        match n.strip_suffix('*') {
            Some(start) => assert!(game_s || names.iter().any(|x| x.starts_with(start)), "{n}"),
            None => assert!(names.contains(n), "{n}"),
        }
        if n.starts_with("api_") {
            assert!(b.label(n).unwrap() < 0x6000, "{n}");
        }
    }
    let without = compiled(&project(DONE));
    assert!(without.label("ua_go").is_none() && without.label("api_random").is_none() && without.usage.asm_limit == 0);
}

/// With link play the top half of the RAM is the link's, and both banks are there.
#[test]
fn assembly_and_link_play_fit_together() {
    let e = format!(r#"{{ "id": "l", "type": "link.close" }}, {}, {DONE}"#, call("a", "go", "5", "v_a"));
    let f = with(project(&e), &[("asm/a.s", "go: movw rr0, ARG0\n incw rr0\n ret\n .data\nx: .ds 4\n .program\n")]);
    let b = compiled(&f);
    assert_eq!(b.usage.asm_ram_limit, 0x200 - 20);
    let r = run(&f);
    assert_eq!((r.var("v_a"), r.var("v_done")), (6, 1));
}

/// With particles (phase 24), whose pool has the start of the RAM, the assembly's is above it;
/// with link play as well, all three banks are there, each event's opcode does its own work,
/// and what is called while another bank is in $6000-7FFF stays below it.
#[test]
fn assembly_and_particles_fit_together() {
    for link in [false, true] {
        let close = if link { r#"{ "id": "l", "type": "link.close" },"# } else { "" };
        let e = format!(
            r#"{close} {}, {{ "id": "b", "type": "particles.burst", "effect": "fx_dot", "x": 60, "y": 60 }}, {}, {DONE}"#,
            call("a", "fill", "", "v_a"),
            call("c", "sum", "", "v_b")
        );
        // It fills all its RAM before the burst, and adds it up after.
        let room = if link { 108 } else { 620 };
        let f = with(
            project(&e),
            &[(
                "asm/a.s",
                &format!(
                    "fill: movw rr2, #x\n mov r4, #1\n.l: mov (rr2)+, r4\n cmpw rr2, #x + {room}\n br nz, .l\n movw rr0, #7\n ret\n\
                     sum: movw rr2, #x\n movw rr0, #0\n clr r4\n.l: mov r5, (rr2)+\n addw rr0, rr4\n cmpw rr2, #x + {room}\n br nz, .l\n ret\n\
                     .data\nx: .ds {room}\n .program\n"
                ),
            )],
        );
        let dot = r#"{ "format": "gcs-particles", "version": 1, "id": "fx_dot", "name": "Dot", "burst": 5, "life": 250, "speed": 0,
  "shape": { "frames": [{ "shade": 3, "size": 2 }] } }"#;
        let f = with(f, &[("particles/dot.json", dot)]);
        let b = compiled(&f);
        assert_eq!((b.usage.asm_ram, b.usage.asm_ram_limit), (room, room), "link play: {link}");
        let at = |n: &str| b.label(n).unwrap_or_else(|| panic!("no {n}"));
        assert!(at("pa_end") <= at("ua_ram") && at("ua_ram_end") <= if link { at("lk_ram") } else { 0xF800 });
        for n in ["bg_blit", "dma_go", "clip", "under_box", "pt_mark", "add_signed", "pal_fx", "div8", "cell_at", "op_part", "op_asm", "update", "draw_page", "scene_start", "change_scene", "remove_actor", "api_cell", "start"] {
            assert!(at(n) < 0x6000, "{n} at {:04X}, link play: {link}", at(n));
        }
        let r = run(&f);
        assert_eq!((r.var("v_a"), r.var("v_b"), r.var("v_done")), (7, room as i16, 1), "link play: {link}");
        assert_eq!(r.sys.peek(at("pa_alive")), 5, "the burst, link play: {link}");
    }
}

/// `examples/echo`, the tutorial "Your own assembly" (its page types it; crates/gc-editor's
/// tutorials test): the actor walks where the player was 30 ticks ago, and the dice are fair
/// enough. Under the console's BIOS where it's found, and the open one.
#[test]
fn the_echo_example_plays() {
    let b = gc_studio::build(&gc_studio::DirFiles("../../examples/echo".into())).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    assert!(b.usage.asm > 0 && b.usage.asm_ram == 62, "{} {}", b.usage.asm, b.usage.asm_ram);
    let mut r = Run::start(&b);
    r.frames(60);
    let at = |r: &Run, a: u16| (r.sys.peek(a + 2), r.sys.peek(a + 4));
    assert_eq!(at(&r, 0xE100), at(&r, 0xE120), "both stand still");
    r.sys.input_mut().buttons = gc_core::button::LEFT;
    let mut been = vec![];
    for _ in 0..60 {
        r.frames(1);
        been.push(at(&r, 0xE100));
    }
    let echo = at(&r, 0xE120);
    let late = been.len() - 1 - been.iter().rposition(|p| *p == echo).expect("where the player was");
    assert!((28..=32).contains(&late), "half a second behind: {late} frames");
}

/// What the engine's side of a call costs, in cycles: the numbers docs/engine.md gives.
#[test]
fn what_a_call_costs() {
    let f = with(project(""), &[("asm/a.s", "none: ret\n")]);
    let f = json(f, "project.json", r#""assembly": { "tick": "none" }"#);
    let b = compiled(&f);
    let at = |n: &str| b.label(n).unwrap();
    let mut r = Run::start(&b);
    r.frames(60);
    let mut most = 0;
    for _ in 0..20 {
        r.sys.set_breakpoints(vec![at("ua_hook")]);
        while !matches!(r.sys.run_frame(), gc_core::StopReason::Breakpoint(_)) {}
        let (from, sp) = (r.sys.cycles(), r.sys.cpu().sp);
        while r.sys.cpu().sp <= sp {
            r.sys.step();
        }
        most = most.max(r.sys.cycles() - from);
    }
    println!("an empty routine called every tick: {most} cycles");
    assert!(most < 1000, "{most}");
}
