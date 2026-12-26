//! The engine's layout, checked against the assembled engine: the RAM blocks of engine/ram.s
//! stay apart and inside extended RAM, every constant the compiler keeps a copy of matches
//! the engine's, and the engine's code stays inside its budget in banks $20-$21.
//!
//! gc-asm's `.ds` only steps the address, so nothing else notices one block running into
//! the next: a variable too many in the $E000 block would silently overwrite the player.

mod common;

use gc_studio::{Build, engine, password, project};

fn engine() -> Build {
    common::compiled(&common::project(""))
}

fn label(b: &Build, name: &str) -> i64 {
    b.label(name).unwrap_or_else(|| panic!("no label {name} in the engine")) as i64
}

fn constant(b: &Build, name: &str) -> i64 {
    b.constant(name).unwrap_or_else(|| panic!("no constant {name} in the engine"))
}

#[test]
fn ram_blocks_stay_apart_and_inside_extended_ram() {
    let b = engine();
    let l = |name| label(&b, name);
    // E000-E003 and F3FC-F3FF are the BIOS's store and its signature (engine/ram.s): the
    // engine's RAM is between them, and F400-F7FF is the game's.
    assert_eq!(constant(&b, "STORE"), 0xE000);
    assert_eq!(constant(&b, "STORE_SIG"), 0xF3FC);
    assert_eq!(l("ram_start"), 0xE004, "the engine's RAM starts past the store's empty entry");
    // Each block's end, then the start of the block after it.
    let order = [
        ("e000_end", "actors"),
        ("actors_end", "threads"),
        ("fr_end", "cur_level"),
        ("ram_end", "actor_ext"),
        ("actor_ext_end", "scene_ram"),
        ("scene_ram_end", "pt_cells"),
        ("pt_end", "menu_open"),
        ("mn_end", "cur_room"),
        ("tap_end", "hud_on"),
    ];
    for (end, next) in order {
        assert!(
            l(end) <= l(next),
            "engine/ram.s: the block ending at {end} (${:04X}) runs into {next} (${:04X}) by {} bytes",
            l(end),
            l(next),
            l(end) - l(next)
        );
    }
    assert!(l("hud_end") <= 0xF3FC, "the HUD's RAM runs into the BIOS's store's signature at $F3FC");
    assert_eq!(l("actor_ext"), l("actors") + constant(&b, "A_EXT"), "actor_ext is A_EXT bytes after actors");
    // A save or password reaches the level as variable $FFFF: the word just below vars.
    assert_eq!(l("cur_level"), l("vars") - 2, "cur_level is the word below vars");
}

#[test]
fn record_fields_fit_their_records() {
    let b = engine();
    let size = constant(&b, "ACTOR_SIZE");
    let ext = constant(&b, "A_EXT");
    // A_* fields: offsets into an actor record, or into its second record at A_EXT.
    for (name, v) in b.consts.iter().filter(|(n, _)| n.starts_with("A_") && n != "A_EXT") {
        let off = if *v >= ext { v - ext } else { *v };
        assert!(off < size, "actor field {name} at offset {off} is past the {size}-byte record");
    }
    let size = constant(&b, "THREAD_SIZE");
    let stack_end = constant(&b, "T_STACK") + 2 * constant(&b, "STACK_DEPTH");
    for (name, v) in b.consts.iter().filter(|(n, _)| n.starts_with("T_")) {
        assert!(*v < size, "thread field {name} at offset {v} is past the {size}-byte record");
        if *v > constant(&b, "T_STACK") {
            assert!(*v >= stack_end, "thread field {name} at offset {v} is inside the stack (to {stack_end})");
        }
    }
}

#[test]
fn the_compilers_copies_match_the_engine() {
    let b = engine();
    let r = |name| label(&b, name);
    let c = |name| constant(&b, name);
    use engine::ram;
    let labels = [("actors", ram::ACTORS as i64), ("vars", ram::VARS as i64), ("flags", ram::FLAGS as i64)];
    let consts = [
        ("ACTOR_SIZE", ram::ACTOR_SIZE as i64),
        ("MAX_ACTORS", ram::MAX_ACTORS as i64),
        ("DEPTH_FEET", gc_studio::project::Depth::Feet as i64),
        ("DEPTH_BEHIND", gc_studio::project::Depth::Behind as i64),
        ("DEPTH_FRONT", gc_studio::project::Depth::Front as i64),
        ("FR_VIS", gc_studio::front::MAX_VISIBLE as i64),
        ("MAX_VARS", ram::MAX_VARS as i64),
        ("MAX_FLAGS", ram::MAX_FLAGS as i64),
        ("MAX_THREADS", ram::MAX_THREADS as i64),
        ("STACK_DEPTH", ram::STACK_DEPTH as i64),
        ("OBJ_MAX", ram::OBJ_MAX as i64),
        ("OBJ_SIZE", ram::OBJ_SIZE as i64),
        ("OB_GONE", ram::OB_GONE as i64),
        ("A_VARS", ram::A_VARS as i64),
        ("THREAD_SIZE", ram::THREAD_SIZE as i64),
        ("T_OWNER", ram::T_OWNER as i64),
        ("T_BANK", ram::T_BANK as i64),
        ("BOX_Y", engine::BOX_Y as i64),
        ("BOX_H", engine::BOX_H as i64),
        ("PA_MAX", gc_studio::particles::PA_MAX as i64),
        ("P_SIZE", gc_studio::particles::P_SIZE as i64),
        ("EM_MAX", gc_studio::particles::EM_MAX as i64),
        ("EM_SIZE", gc_studio::particles::EM_SIZE as i64),
        ("PA_SEED", gc_studio::particles::PA_SEED as i64),
        ("TEXT_LINES", engine::TEXT_LINES as i64),
        ("TEXT_COLS", engine::TEXT_COLS as i64),
        ("GRID_COL", engine::GRID_COL as i64),
        ("PT_COLS", engine::PT_COLS as i64),
        ("PT_ROWS", engine::PT_ROWS as i64),
        ("PT_ROW_H", engine::PT_ROW_H as i64),
        ("MENU_MAX", gc_studio::script::MENU_MAX as i64),
        ("MN_TWO", 1),
        ("MN_WRAP", 2),
        ("MN_LIGHT", 4),
        ("MN_SPRITE", 8),
        ("MN_STEP2", 16),
        ("MN_PAUSE", 32),
        ("AF_MIRROR", gc_studio::AF_MIRROR as i64),
        ("AF_ONCE", gc_studio::AF_ONCE as i64),
        ("AF_HOLD", gc_studio::AF_HOLD as i64),
        ("AF_EVENTS", gc_studio::AF_EVENTS as i64),
        ("SCENE_MAX", gc_studio::SCENE_MAX as i64),
        ("PW_CHARS", password::MAX_CHARS as i64),
        ("PW_BYTES", password::MAX_BYTES as i64),
        ("GRID_W", project::GRID_W as i64),
        ("GRID_H", project::GRID_H as i64),
        ("CELL_SOLID", project::CELL_SOLID as i64),
        ("CELL_ONEWAY", project::CELL_ONEWAY as i64),
        ("CELL_LADDER", project::CELL_LADDER as i64),
        ("GROUP_PLAYER", project::GROUP_PLAYER as i64),
    ];
    let mut wrong = vec![];
    for (name, ours) in labels {
        if r(name) != ours {
            wrong.push(format!("{name}: the engine has ${:04X}, the compiler ${ours:04X}", r(name)));
        }
    }
    for (name, ours) in consts {
        if c(name) != ours {
            wrong.push(format!("{name}: the engine has {}, the compiler {ours}", c(name)));
        }
    }
    if c("SAVE_BYTES") * 8 != gc_studio::SAVE_BITS as i64 {
        wrong.push(format!("SAVE_BITS: the engine's SAVE_BYTES is {}, the compiler's {}", c("SAVE_BYTES"), gc_studio::SAVE_BITS / 8));
    }
    assert!(wrong.is_empty(), "the compiler's copies of engine constants are stale:\n{}", wrong.join("\n"));
}

/// Bytes of banks $20-$21 the engine's code may take. The game's tables share the rest of
/// the 16 KiB (gc_studio::CODE_LIMIT): about 5.7 KB, with this at 10,496. Raise it only on
/// purpose, and update the engine's size in docs/plan.md and docs/studio.md with it. (It was
/// 12,800 until phase 11's milestone 0 moved saves, passwords, sound data and movement out, and
/// 10,240 until phase 34's faster paths, 205 bytes worth about 4,000 cycles of every frame.)
const ENGINE_BUDGET: i64 = 10_496;

#[test]
fn the_engine_stays_inside_its_budget() {
    let b = engine();
    // `BB:AAAA engine_end`: an address in the MMU2-MMU3 windows, $4000-$7FFF, banks $20-$21.
    let line = b.sym.lines().find(|l| l.ends_with(" engine_end")).expect("engine_end in the symbols");
    let bank = i64::from_str_radix(&line[0..2], 16).unwrap();
    let addr = i64::from_str_radix(&line[3..7], 16).unwrap();
    let size = (bank - 0x20) * 0x2000 + (addr & 0x1FFF) - 0x20;
    assert!(
        size <= ENGINE_BUDGET,
        "the engine takes {size} bytes, over its budget of {ENGINE_BUDGET}: that leaves {} of {} for the game's tables",
        gc_studio::CODE_LIMIT as i64 - size,
        gc_studio::CODE_LIMIT
    );
    println!("engine: {size} of {ENGINE_BUDGET} bytes budgeted, {} of {} in all", size, gc_studio::CODE_LIMIT);
}

/// Bytes of the text bank (engine/text.s with menu.s, run at $6000 through MMU3) the engine's
/// code may take: the whole bank, since saves moved to their own (phase 13).
const TEXT_BANK_BUDGET: i64 = 8_192;

#[test]
fn the_text_bank_stays_inside_its_budget() {
    let b = engine();
    let size = label(&b, "text_end") - 0x6000;
    assert!(size <= TEXT_BANK_BUDGET, "the text bank's code takes {size} bytes, over its budget of {TEXT_BANK_BUDGET}");
    println!("text bank: {size} of {TEXT_BANK_BUDGET} bytes budgeted");
}

/// Bytes of the save bank (engine/save.s, run at $6000 through MMU3) its code may take. The
/// game's save, password and objects' tables follow it in the bank, so this budget plus the
/// largest tables the compiler allows must fit the bank's 8 KiB.
const SAVE_BANK_BUDGET: i64 = 3_584;

#[test]
fn the_save_bank_stays_inside_its_budget() {
    let b = engine();
    let size = label(&b, "save_end") - 0x6000;
    assert!(size <= SAVE_BANK_BUDGET, "the save bank's code takes {size} bytes, over its budget of {SAVE_BANK_BUDGET}");
    // The largest tables: an entry (5 bytes) for every bit a save or a password holds, after
    // a 4-byte header each; then the objects' (a count, GO_SIZE bytes an object) and their
    // names in the inventory (15 characters and a 0).
    let objects = 1 + (constant(&b, "GO_SIZE") as usize + constant(&b, "INV_NAME") as usize) * engine::ram::OBJ_MAX;
    let tables = (4 + 5 * gc_studio::SAVE_BITS + 4 + 5 * gc_studio::password::MAX_BITS + objects) as i64;
    assert!(SAVE_BANK_BUDGET + tables <= 0x2000, "the budget leaves {} bytes for tables of up to {tables}", 0x2000 - SAVE_BANK_BUDGET);
    println!("save bank: {size} of {SAVE_BANK_BUDGET} bytes budgeted; tables up to {tables}");
}

/// Bytes of the motion bank (engine/motion.s, run at $6000 through MMU3) its code may take: a
/// memory bank of its own, held well under its 8 KiB because it runs every tick (4,096 until
/// phase 33's noticing the player, 4,608 until its paths, giving up and the actor ops).
const MOTION_BANK_BUDGET: i64 = 5_120;

/// The motion bank (motion.s and the sound driver, sound.s) runs in place of bank $21, so it reaches the engine only through the m_
/// wrappers, which map $21 back around the call, and is entered only through the tick's
/// farcall of mo_move_actor (update, below $6000), move_platform, launch and the actor ops (amo): the
/// stubs before tx_end, below $6000. Every call or jump out of
/// motion.s must go to one of them, and it may name no label of the engine's banks (a table
/// there isn't mapped while it runs).
#[test]
fn the_motion_bank_reaches_the_engine_only_through_its_wrappers() {
    let b = engine();
    let at = |name: &str| -> Option<(String, u16)> {
        let line = b.sym.lines().find(|l| l.split_once(' ').is_some_and(|(_, n)| n == name))?;
        let (bank, addr) = line.split_once(' ').unwrap().0.split_once(':').unwrap();
        Some((bank.to_owned(), u16::from_str_radix(addr, 16).ok()?))
    };
    let at = |name: &str| at(name).unwrap_or_else(|| panic!("no {name}"));
    let motion_bank = at("mo_move_actor").0;
    assert!(at("mo_move_actor").1 >= 0x6000 && motion_bank != at("show_text").0, "a bank of its own, at 6000");
    let size = label(&b, "motion_end") - 0x6000;
    assert!(size <= MOTION_BANK_BUDGET, "the motion bank takes {size} bytes, over its budget of {MOTION_BANK_BUDGET}");
    let entries_end = at("tx_end").1;
    assert!(entries_end < 0x6000);
    assert!(at("update").0 == "20" && at("update").1 < 0x6000, "update, which farcalls mo_move_actor, is below $6000");
    for stub in ["move_platform", "launch", "amo", "sound_tick", "op_music", "sfx_play", "m_try_move", "m_cell_at"] {
        let (bank, addr) = at(stub);
        assert!(bank == "20" && addr < entries_end, "{stub} at {bank}:{addr:04X} is with the entries, below $6000");
    }
    // motion.s, with the sound driver (sound.s) it includes.
    let file = |name: &str| gc_studio::engine::SOURCES.iter().find(|(n, _)| *n == name).unwrap().1;
    let src = &format!("{}
{}", file("motion.s"), file("sound.s"));
    let own: Vec<&str> = src
        .lines()
        .filter_map(|l| l.split_once(':').or_else(|| l.split_once(" = ")).map(|(n, _)| n.trim()))
        .filter(|n| !n.is_empty() && !n.starts_with(';') && !n.starts_with('.') && !n.contains(' '))
        .collect();
    let (mut calls, mut words) = (0, 0);
    for l in src.lines() {
        let l = l.split(';').next().unwrap();
        let l = l.split_once(':').filter(|(n, _)| !n.contains(' ')).map_or(l, |(_, rest)| rest).trim();
        if l.starts_with('.') || l.is_empty() {
            continue;
        }
        let (op, operands) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
        for word in operands.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.')) {
            if word.is_empty() || word.starts_with('.') || own.contains(&word) || word.starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let Some(line) = b.sym.lines().find(|s| s.split_once(' ').is_some_and(|(_, n)| n == word)) else { continue };
            if line.starts_with("--") {
                continue; // RAM
            }
            let (bank, addr) = at(word);
            if ["call", "jmp", "br"].contains(&op) {
                assert!(bank == "20" && addr < entries_end, "motion.s calls {word} at {bank}:{addr:04X}: call the engine through an m_ wrapper");
                calls += 1;
            } else {
                panic!("motion.s names {word} at {bank}:{addr:04X}, in the engine's banks, which aren't all mapped while it runs");
            }
            words += 1;
        }
    }
    assert!(calls >= 18 && words == calls, "the check sees motion.s's calls out ({calls})");
    println!("motion bank: {size} of {MOTION_BANK_BUDGET} bytes budgeted");
}

/// The test project with `n` more sprites, each with its own idle and walk animations (no
/// two alike, so none is stored once for two), each standing in a scene as an actor.
fn with_sprites(n: usize) -> gc_studio::MemFiles {
    let mut f = common::project("");
    let fr = |d: usize| format!(r#"{{ "rect": {{ "x": 0, "y": 0, "w": 8, "h": 8 }}, "origin": {{ "x": 4, "y": 8 }}, "duration": {d} }}"#);
    for i in 0..n {
        let (a, b) = (1 + i % 255, 1 + i / 255);
        let sprite = format!(
            r#"{{ "format": "gcs-sprite", "version": 1, "id": "sp_{i}", "name": "S{i}", "source": "sprites/box.png",
  "hitbox": {{ "x": -4, "y": -4, "w": 8, "h": 4 }},
  "animations": {{ "idle": {{ "facings": {{ "all": [{}, {}] }} }}, "walk": {{ "facings": {{ "all": [{}, {}, {}] }} }} }} }}"#,
            fr(a), fr(b), fr(b), fr(a), fr(a)
        );
        f.0.insert(format!("sprites/s{i}.json"), sprite.into_bytes());
    }
    for (c, ids) in (0..n).collect::<Vec<_>>().chunks(12).enumerate() {
        let actors: Vec<String> = ids
            .iter()
            .enumerate()
            .map(|(j, i)| format!(r#""a_{i}": {{ "name": "A{i}", "sprite": "sp_{i}", "x": {}, "y": 40, "solid": false }}"#, 10 + 14 * j))
            .collect();
        let scene = format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_{c}", "name": "S{c}", "type": "topdown",
  "background": "bg_plain", "actors": {{ {} }} }}"#,
            actors.join(", ")
        );
        f.0.insert(format!("scenes/s{c}.json"), scene.into_bytes());
    }
    f
}

#[test]
fn tables_too_big_for_the_fixed_banks_are_an_error() {
    let fits = common::compiled(&with_sprites(20));
    // Each of these sprites takes the same: its record and two animations.
    let per = (fits.usage.code - common::compiled(&with_sprites(10)).usage.code) / 10;
    let room = (fits.usage.code_limit - fits.usage.code) / per;
    // Just past the limit, and so far past it that the tables run beyond the banks' window
    // (which the assembler stops at first): the same error, not a compiler bug.
    for n in [20 + room + 1, 20 + 3 * room] {
        let e = common::errors_of(&with_sprites(n));
        assert!(e.contains("the engine and the game's tables") && e.contains("take more than"), "{n} sprites: {e}");
        assert!(!e.contains("compiler bug"), "{n} sprites: {e}");
    }
}

/// A game with link play (a Wait for player 2), so the build has the link bank.
fn link_game() -> Build {
    common::compiled(&common::project(r#"{ "id": "w", "type": "link.wait" }"#))
}

/// Bytes of the link bank (engine/link.s, run at $6000 through MMU3) its code may take: a
/// memory bank of its own (8 KiB), half kept for online play's milestones.
const LINK_BANK_BUDGET: i64 = 4_096;

/// Bytes link play adds to the engine's banks (the UART handler, lk_next, op_link, lk_pass
/// and the hooks), over ENGINE_BUDGET, in a game with it.
const LINK_ENGINE_EXTRA: i64 = 320;

/// The link bank runs in place of bank $21 and is entered only through the farcalls of
/// lk_boot (boot), lk_gate (the main loop), lk_input, lk_p2_in and lk_p2_out (update) and
/// lk_op (op_link). It calls the engine only at lk_next, below $6000, and names no label of
/// the engine's banks but uart_irq (its address, for the vector): player 2's moves and
/// checks, which need the engine's tables, run in the engine (lk_pass) between lk_p2_in and
/// lk_p2_out. The UART's handler is below $6000 in bank $20, where the BIOS's stub maps it; a
/// game without link play has none of it. Its RAM is in F600-F7FF. The save bank's tables
/// stay in the save bank.
#[test]
fn the_link_bank_is_apart_and_reaches_the_engine_only_below_6000() {
    let b = link_game();
    let at = |name: &str| -> (String, u16) {
        let line = b.sym.lines().find(|l| l.split_once(' ').is_some_and(|(_, n)| n == name)).unwrap_or_else(|| panic!("no {name}"));
        let (bank, addr) = line.split_once(' ').unwrap().0.split_once(':').unwrap();
        (bank.to_owned(), u16::from_str_radix(addr, 16).unwrap())
    };
    let link_bank = at("lk_gate").0;
    assert!(at("lk_gate").1 >= 0x6000 && link_bank != at("mo_move_actor").0 && link_bank != at("show_text").0, "a bank of its own, at 6000");
    let size = label(&b, "link_end") - 0x6000;
    assert!(size <= LINK_BANK_BUDGET, "the link bank takes {size} bytes, over its budget of {LINK_BANK_BUDGET}");
    // What must sit below $6000 (the motion bank's entries, up to tx_end; the interrupts'
    // handlers) still does, with the handler and op_link pushing the rest of bank $20 along.
    for name in ["uart_irq", "lk_next", "lk_pass", "op_link", "update", "dma_go", "start", "tick_irq", "smp_irq", "amo", "tx_end"] {
        let (bank, addr) = at(name);
        assert!(bank == "20" && addr < 0x6000, "{name} at {bank}:{addr:04X} is below $6000");
    }
    let calls = names_outside(&b, "link.s", &["lk_next"], &["uart_irq"]);
    assert!(calls.contains(&"lk_next".to_owned()) && calls.contains(&"uart_irq".to_owned()), "the check sees link.s's names: {calls:?}");
    assert!(label(&b, "lk_ram") >= 0xF600 && label(&b, "lk_end") <= 0xF800, "the link's RAM is in F600-F7FF");
    for table in ["g_save", "g_pass", "g_obj"] {
        assert_eq!(at(table).0, at("sv_pw_tick").0, "{table} is in the save bank, which reads it");
    }
    let end = |b: &Build| {
        let line = b.sym.lines().find(|l| l.ends_with(" engine_end")).unwrap();
        let bank = i64::from_str_radix(&line[0..2], 16).unwrap();
        (bank - 0x20) * 0x2000 + (i64::from_str_radix(&line[3..7], 16).unwrap() & 0x1FFF) - 0x20
    };
    let (with, without) = (end(&b), end(&engine()));
    assert!(with - without <= LINK_ENGINE_EXTRA, "link play adds {} bytes to the engine, over its {LINK_ENGINE_EXTRA}", with - without);
    assert!(b.label("uart_irq").is_some() && engine().label("uart_irq").is_none(), "only a game with link play has the handler");
    println!("link bank: {size} of {LINK_BANK_BUDGET} bytes budgeted; the engine {} bytes more", with - without);
}

/// The bank and address of a label.
fn at(b: &Build, name: &str) -> (String, u16) {
    let line = b.sym.lines().find(|l| l.split_once(' ').is_some_and(|(_, n)| n == name)).unwrap_or_else(|| panic!("no {name}"));
    let (bank, addr) = line.split_once(' ').unwrap().0.split_once(':').unwrap();
    (bank.to_owned(), u16::from_str_radix(addr, 16).unwrap())
}

/// The engine labels that `file`, a bank run at $6000 through MMU3, names: each must be below
/// $6000 in bank $20 (mapped while it runs), and be one of `calls` if it's called or jumped to,
/// else one of `others`.
fn names_outside(b: &Build, file: &str, calls: &[&str], others: &[&str]) -> Vec<String> {
    let src = gc_studio::engine::SOURCES.iter().find(|(n, _)| *n == file).unwrap().1;
    let own: Vec<&str> = src
        .lines()
        .filter_map(|l| l.split_once(':').or_else(|| l.split_once(" = ")).map(|(n, _)| n.trim()))
        .filter(|n| !n.is_empty() && !n.starts_with(';') && !n.starts_with('.') && !n.contains(' '))
        .collect();
    let home = own.iter().filter_map(|n| b.sym.lines().find(|l| l.split_once(' ').is_some_and(|(_, x)| x == *n))).find(|l| !l.starts_with("--")).map(|l| l[..2].to_owned()).unwrap();
    let mut named = vec![];
    for l in src.lines() {
        let l = l.split(';').next().unwrap();
        let l = l.split_once(':').filter(|(n, _)| !n.contains(' ')).map_or(l, |(_, rest)| rest).trim();
        if l.starts_with('.') || l.is_empty() {
            continue;
        }
        let (op, operands) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
        for word in operands.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.')) {
            if word.is_empty() || word.starts_with('.') || own.contains(&word) || word.starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let Some(line) = b.sym.lines().find(|s| s.split_once(' ').is_some_and(|(_, n)| n == word)) else { continue };
            if line.starts_with("--") {
                continue; // RAM, or a constant
            }
            let (bank, addr) = at(b, word);
            if bank == home && addr >= 0x6000 {
                continue; // in its own bank: the compiler's tables after it
            }
            assert!(bank == "20" && addr < 0x6000, "{file} names {word} at {bank}:{addr:04X}, which isn't mapped while it runs");
            if ["call", "jmp", "br"].contains(&op) {
                assert!(calls.contains(&word), "{file} calls the engine only at {calls:?}, not {word}");
            } else {
                assert!(others.contains(&word), "{file} names no engine label but {others:?}, not {word}");
            }
            named.push(word.to_owned());
        }
    }
    named
}

/// A game with particles (a burst), so the build has the particle bank.
fn particle_game() -> Build {
    let mut f = common::project(r#"{ "id": "b", "type": "particles.burst", "effect": "fx_dot", "x": 10, "y": 10 }"#);
    f.0.insert(
        "particles/dot.json".into(),
        br#"{ "format": "gcs-particles", "version": 1, "id": "fx_dot", "name": "Dot", "shape": { "frames": [{ "shade": 3, "size": 1 }] } }"#.to_vec(),
    );
    common::compiled(&f)
}

/// Bytes of the particle bank's code (engine/particles.s, run at $6000 through MMU3): a
/// memory bank of its own (8 KiB), shared with the effects' tables, its code kept to a
/// third so many effects have room.
const PARTICLE_BANK_BUDGET: i64 = gc_studio::particles::CODE_BYTES as i64;

/// Bytes particles add to the engine's banks (op_part and the hooks) in a game with them.
const PARTICLE_ENGINE_EXTRA: i64 = 240;

/// Link play and particles in one game: a bank each, and the drawing and logic they call still
/// below $6000.
#[test]
fn link_play_and_particles_fit_together() {
    let mut f = common::project(
        r#"{ "id": "b", "type": "particles.burst", "effect": "fx_dot", "x": 10, "y": 10 },
           { "id": "v", "type": "var.set", "var": "v_a", "value": { "engine": "link" } }"#,
    );
    f.0.insert(
        "particles/dot.json".into(),
        br#"{ "format": "gcs-particles", "version": 1, "id": "fx_dot", "name": "Dot", "shape": { "frames": [{ "shade": 3, "size": 1 }] } }"#.to_vec(),
    );
    let b = common::compiled(&f);
    assert_ne!(at(&b, "pa_tick").0, at(&b, "lk_next").0);
    for name in ["bg_blit", "dma_go", "clip", "under_box", "pt_mark", "add_signed", "pal_fx", "div8", "cell_at", "lk_next", "uart_irq"] {
        let (bank, addr) = at(&b, name);
        assert!(bank == "20" && addr < 0x6000, "{name} at {bank}:{addr:04X}");
    }
}

/// The particle bank runs in place of bank $21 and is entered only through the farcalls of
/// pa_boot (boot), pa_scene (scene_start), pa_tick (update), pa_forget, pa_restore and
/// pa_draw (draw_page), pa_op (op_part) and pa_gone (remove_actor). It calls the engine only below $6000, at the
/// drawing's and the collision grid's routines, and names no other label of the engine's banks: an actor's middle,
/// which needs the sprites' table, is found in the engine (op_part). Its RAM is in F400-F57F.
/// A game without particles has none of it.
#[test]
fn the_particle_bank_is_apart_and_reaches_the_engine_only_below_6000() {
    let b = particle_game();
    let bank = at(&b, "pa_tick").0;
    assert!(at(&b, "pa_tick").1 >= 0x6000 && bank != at(&b, "mo_move_actor").0 && bank != at(&b, "show_text").0, "a bank of its own, at 6000");
    let size = label(&b, "particles_end") - 0x6000;
    assert!(size <= PARTICLE_BANK_BUDGET, "the particle bank's code takes {size} bytes, over its budget of {PARTICLE_BANK_BUDGET}");
    assert_eq!(at(&b, "pa_fx").0, bank, "the effects are in the particle bank, which reads them");
    for name in ["op_part", "update", "draw_page", "scene_start", "start", "bg_blit", "dma_go", "clip", "under_box", "pt_mark", "add_signed", "pal_fx", "div8", "cell_at", "remove_actor"] {
        let (bank, addr) = at(&b, name);
        assert!(bank == "20" && addr < 0x6000, "{name} at {bank}:{addr:04X} is below $6000");
    }
    let called = names_outside(&b, "particles.s", &["add_signed", "clip", "under_box", "pt_mark", "bg_blit", "dma_go", "pal_fx", "div8", "cell_at"], &[]);
    assert!(called.contains(&"bg_blit".to_owned()) && called.contains(&"clip".to_owned()), "the check sees particles.s's names: {called:?}");
    assert!(label(&b, "pa_ram") >= 0xF400 && label(&b, "pa_end") <= 0xF580, "the particles' RAM is in F400-F57F");
    assert_eq!(label(&b, "pa_pool"), gc_studio::particles::POOL as i64, "the pool where gc_studio::particles reads it");
    assert_eq!(label(&b, "pa_frames") - label(&b, "pa_fx"), constant(&b, "PE_SIZE"), "an effect's entry, as tables() writes it");
    let end = |b: &Build| {
        let line = b.sym.lines().find(|l| l.ends_with(" engine_end")).unwrap();
        let bank = i64::from_str_radix(&line[0..2], 16).unwrap();
        (bank - 0x20) * 0x2000 + (i64::from_str_radix(&line[3..7], 16).unwrap() & 0x1FFF) - 0x20
    };
    let (with, without) = (end(&b), end(&engine()));
    assert!(with - without <= PARTICLE_ENGINE_EXTRA, "particles add {} bytes to the engine, over its {PARTICLE_ENGINE_EXTRA}", with - without);
    assert!(engine().label("pa_tick").is_none() && engine().constant("PARTICLES") == Some(0), "a game without particles has none of it");
    println!("particle bank: {size} of {PARTICLE_BANK_BUDGET} bytes budgeted; the engine {} bytes more", with - without);
}
