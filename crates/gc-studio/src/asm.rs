//! A studio game's own assembly (phase 15; docs/assembly.md, Assembly in a studio game): the
//! `.s` files in the project's `asm/` folder, assembled into a bank of their own that the
//! engine enters through `engine/user.s`. The event `asm.call` calls a routine of theirs, and
//! `assembly` in project.json or a scene names routines the engine calls by itself.

use std::collections::{HashMap, HashSet};

use crate::project::Project;
use crate::{Diag, Files};

/// The folder of a project's own assembly.
pub const DIR: &str = "asm";
/// The most words an event passes to a routine (`ARG0`-`ARG7`).
pub const MAX_ARGS: usize = 8;
/// The bank's bytes: `engine/user.s`, the hooks' tables and the game's files share them.
pub const BANK: usize = 0x2000;

/// A routine the engine calls by itself.
pub const HOOKS: [(&str, &str); 3] = [("tick", "every tick"), ("sceneStart", "as a scene starts"), ("sceneEnd", "as a scene ends")];

/// The routines named by `assembly` in project.json or a scene, in `HOOKS`' order.
pub type Hooks = [Option<String>; 3];

/// What a game's own assembly may name of the engine's: a name (one ending in `*`: every name
/// that starts so) and what it is. The rest may change from one version to the next, so
/// naming it is a warning.
pub const PUBLIC: &[(&str, &str)] = &[
    ("ARG*", "ARG0-ARG7: the words the event passed, signed"),
    ("VAR_*", "VAR_id: the address of a number variable of the game (a signed word)"),
    ("FLAG_*", "FLAG_id: a flag's number, for api_flag"),
    ("SCENE_*", "SCENE_id: a scene, for next_scene"),
    ("ACTOR_*", "ACTOR_id: an actor's number in its scene, for api_actor (0: the player)"),
    ("SOUND_*", "SOUND_id: a sound effect, for api_sound"),
    ("MUSIC_*", "MUSIC_id: a tune, for api_music"),
    ("api_random", "rr0 = a random number, 0-65535"),
    ("api_actor", "rr10 = actor r4's record (its A_ fields). Uses r4"),
    ("api_anim", "the actor at rr10 plays animation r0, facing r1 (DIR_*). Uses rr0-rr4 and rr8"),
    ("api_remove", "remove the actor at rr10 (not the player). Uses rr0-rr8"),
    ("api_sound", "play the sound effect rr0 (SOUND_id). Uses rr0-rr10"),
    ("api_music", "play the music rr0 (MUSIC_id), or stop it (0). Uses rr0-rr10"),
    ("api_flag", "rr2 = the byte flag rr0 (FLAG_id) is in, r4 = its bit there. Uses rr0 and rr8"),
    ("api_div", "rr0 = rr0 / rr2, unsigned, and the remainder in rr8"),
    ("api_cell", "r0 = the wall cell at column r2, row r1 of the scene (CELL_*). Uses rr8 and rr12"),
    ("pad", "the buttons held: bits PAD_UP, PAD_DOWN, PAD_LEFT, PAD_RIGHT, PAD_PAUSE, PAD_A"),
    ("pad2", "the others held: bits PAD2_B, PAD2_C, PAD2_D, PAD2_TAP (the stylus)"),
    ("pad_new", "as pad, only those pressed this tick"),
    ("pad2_new", "as pad2, only those pressed this tick; PAD2_UP: the stylus let go"),
    ("touch_col", "the last cell touched: its column, 0-12"),
    ("touch_row", "and its row, 0-9"),
    ("tick_count", "ticks since power-on (a word)"),
    ("cam_x", "the camera: the world pixel at the screen's left (a word)"),
    ("cam_y", "and at its top"),
    ("scene_w", "the scene's width in pixels (a word)"),
    ("scene_h", "and its height"),
    ("cur_room", "the scene playing's number, in the scenes' order"),
    ("next_scene", "set it (SCENE_id) to go to a scene after this tick; first next_x, next_y and next_dir"),
    ("next_x", "where the player arrives, in pixels (a word)"),
    ("next_y", "the same, down"),
    ("next_dir", "the way it faces there (DIR_*; $FF: as it does)"),
    ("actors", "the actors' records, ACTOR_SIZE bytes each, the player's first"),
    ("ACTOR_SIZE", "32"),
    ("MAX_ACTORS", "16"),
    ("A_*", "the fields of an actor's record: A_X(rr10) (docs/engine.md, Actor layout)"),
    ("F_*", "the bits of A_FLAGS: F_ACTIVE, F_VISIBLE, F_SOLID"),
    ("DIR_*", "DIR_DOWN 0, DIR_UP 1, DIR_RIGHT 2, DIR_LEFT 3"),
    ("PAD*", "the bits of pad and pad2"),
    ("CELL_*", "CELL_SOLID 1, CELL_ONEWAY 2, CELL_LADDER 3"),
];

/// Whether `name` is one of the engine's a game may use.
pub fn is_public(name: &str) -> bool {
    PUBLIC.iter().any(|(n, _)| match n.strip_suffix('*') {
        Some(start) => name.starts_with(start),
        None => *n == name,
    })
}

/// The project's `.s` files directly in `asm/`, sorted: what goes in the bank, in this order.
/// Files in it with another ending are there to be `.include`d or `.incbin`ed.
pub fn files(files: &dyn Files) -> Vec<String> {
    let mut v: Vec<String> = files.list(DIR).into_iter().filter(|n| n.ends_with(".s")).map(|n| format!("{DIR}/{n}")).collect();
    v.sort();
    v
}

/// A word of assembly: where it starts in the line, and whether a `:` follows it at the
/// line's start (it is defined there).
pub struct Word<'a> {
    pub at: usize,
    pub text: &'a str,
    pub label: bool,
}

/// The names in a line of assembly, without its comment and strings: labels, mnemonics,
/// registers and symbols alike. A local label keeps its dot.
pub fn words(line: &str) -> Vec<Word<'_>> {
    let mut v = vec![];
    let b = line.as_bytes();
    let (mut i, mut quote) = (0, None);
    while i < b.len() {
        let c = b[i];
        match quote {
            Some(q) => {
                if c == b'\\' && q == b'"' {
                    i += 1;
                } else if c == q {
                    quote = None;
                }
                i += 1;
            }
            None if c == b';' => break,
            None if c == b'"' || c == b'\'' => {
                quote = Some(c);
                i += 1;
            }
            None if c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'$' | b'%') => {
                let from = i;
                i += 1;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.') {
                    i += 1;
                }
                if !c.is_ascii_digit() && !matches!(c, b'$' | b'%') {
                    v.push(Word { at: from, text: &line[from..i], label: line[..from].trim().is_empty() && line[i..].starts_with(':') });
                }
            }
            None => i += 1,
        }
    }
    v
}

/// The global labels a source defines, with their lines from 1.
pub fn labels(text: &str) -> Vec<(String, usize)> {
    text.lines()
        .enumerate()
        .flat_map(|(n, l)| words(l).into_iter().filter(|w| w.label && !w.text.starts_with('.')).map(move |w| (w.text.to_owned(), n + 1)))
        .collect()
}

/// The names a source defines: its labels, and its `NAME = value` constants.
fn defined(text: &str) -> HashSet<String> {
    let mut out: HashSet<String> = labels(text).into_iter().map(|(l, _)| l).collect();
    for l in text.lines() {
        if let Some(w) = words(l).first()
            && l[w.at + w.text.len()..].trim_start().starts_with('=')
            && l[..w.at].trim().is_empty()
        {
            out.insert(w.text.to_owned());
        }
    }
    out
}

/// The project's own assembly.
#[derive(Debug, Default, Clone)]
pub struct Own {
    /// Its files, by path, in the order they go in the bank.
    pub files: Vec<(String, String)>,
    /// Every global label, and where it is.
    pub labels: HashMap<String, (String, usize)>,
}

impl Own {
    pub fn load(f: &dyn Files) -> Own {
        let files: Vec<(String, String)> = files(f).into_iter().filter_map(|p| Some((p.clone(), String::from_utf8_lossy(&f.read(&p).ok()?).into_owned()))).collect();
        let labels = files.iter().flat_map(|(p, t)| labels(t).into_iter().map(|(l, n)| (l, (p.clone(), n)))).collect();
        Own { files, labels }
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Why `routine` can't be called, if it can't.
    pub fn missing(&self, routine: &str) -> Option<String> {
        if self.is_empty() {
            Some(format!("\"{routine}\": the game has no assembly of its own (a .s file in {DIR}/)"))
        } else if !self.labels.contains_key(routine) {
            Some(format!("no file in {DIR}/ has a routine \"{routine}\" (a label at the start of a line)"))
        } else {
            None
        }
    }
}

/// The user bank's source, from its `.include` of `user.s` to the end of its RAM: the hooks'
/// tables, the names of the game's things, and the files.
pub(crate) fn source(p: &Project, own: &Own, bank: u8, slots: &[(String, u8)]) -> Vec<String> {
    let hook = |h: &Option<String>| h.clone().unwrap_or_else(|| "0".into());
    let row = |h: &Hooks| format!("        .dw {}", h.iter().map(hook).collect::<Vec<_>>().join(", "));
    let scenes = p.scenes.iter().any(|s| s.assembly.iter().any(Option::is_some));
    let mut l = vec![format!("UA_SCENES = {}", scenes as u8)];
    for (id, i) in slots {
        l.push(format!("VAR_{id} = vars + {}", 2 * *i as usize));
    }
    for (i, v) in p.vars.iter().filter(|v| v.flag).enumerate() {
        l.push(format!("FLAG_{} = {i}", v.id));
    }
    for s in &p.scenes {
        l.push(format!("SCENE_{} = g_sc_{}", s.id, s.id));
        l.extend(s.actors.iter().enumerate().map(|(i, a)| format!("ACTOR_{} = {}", a.id, i + 1)));
    }
    for s in &p.sounds {
        l.push(if s.effect.is_some() { format!("SOUND_{} = g_sf_{}", s.id, s.id) } else { format!("MUSIC_{} = g_mu_{}", s.id, s.id) });
    }
    l.extend([format!("        .bank ${bank:02X}"), "        .org $6000".into(), "        .include \"user.s\"".into(), "ua_hooks:".into(), row(&p.assembly)]);
    if scenes {
        l.push("ua_scene_hooks:".into());
        l.extend(p.scenes.iter().map(|s| row(&s.assembly)));
    }
    l.extend(["        .data".into(), "        .org ua_game".into(), "        .program".into(), "ua_own:".into()]);
    for (path, _) in &own.files {
        l.extend([format!("        .include \"{path}\""), "        .program".into()]);
    }
    l.push("ua_code_end:".into());
    l.extend([format!("        .if (bank(ua_code_end) - ${bank:02X}) * {BANK} + (ua_code_end & ${:04X}) > {BANK}", BANK - 1), format!("        .error \"{FULL}\""), "        .endif".into()]);
    l.extend(["        .data".into(), "ua_ram_end:".into(), "        .program".into()]);
    l
}

/// The project's file a location's name is: files are named as the source writes them, those
/// in `asm/` from other files of it by their bare names.
pub fn path_of(f: &dyn Files, name: &str) -> Option<String> {
    if name.starts_with("asm/") {
        return Some(name.to_owned());
    }
    let engine = crate::engine::SOURCES.iter().any(|(n, _)| *n == name) || name == "game.s";
    let p = format!("{DIR}/{name}");
    (!engine && f.read(&p).is_ok()).then_some(p)
}

/// What the generated source says when the bank is over-full.
const FULL: &str = "the user bank is full";

/// The assembler's errors that are in the project's own files, as the build says them; None
/// if any is elsewhere (the compiler's).
pub(crate) fn errors(f: &dyn Files, errors: &[gc_asm::AsmError], bank: Option<u8>) -> Option<Vec<Diag>> {
    let mut out: Vec<Diag> = vec![];
    if errors.iter().any(|e| e.0.ends_with(FULL)) {
        return Some(vec![full()]);
    }
    for e in errors {
        let Some((file, line, message)) = e.place().and_then(|(n, l, m)| Some((path_of(f, n)?, l, m))) else {
            // One of ours may bring others down with it, so ours are the ones to say.
            continue;
        };
        if bank.is_some_and(|b| message.contains(&format!("bank ${b:02X} is full"))) {
            return Some(vec![full()]);
        }
        out.push(Diag { file, message: format!("line {line}: {message}") });
    }
    (!out.is_empty()).then_some(out)
}

/// The assembly doesn't fit its bank.
fn full() -> Diag {
    Diag { file: DIR.into(), message: format!("the game's own assembly takes more than its bank holds ({BANK} bytes, a few hundred of them the engine's)") }
}

/// Warnings for the engine's private names used in the project's own files. `engine` is every
/// name the build defines.
pub(crate) fn private_names(own: &Own, engine: &HashSet<&str>) -> Vec<Diag> {
    let mine: HashSet<String> = own.files.iter().flat_map(|(_, t)| defined(t)).collect();
    let mut out = vec![];
    for (path, text) in &own.files {
        let mut said = HashSet::new();
        for (n, l) in text.lines().enumerate() {
            for w in words(l) {
                if engine.contains(w.text) && !mine.contains(w.text) && !is_public(w.text) && said.insert(w.text) {
                    out.push(Diag { file: path.clone(), message: format!("line {}: \"{}\" is the engine's own, and may change or go in another version of the studio", n + 1, w.text) });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_leave_out_comments_strings_and_numbers() {
        let w = |l| words(l).iter().map(|w| (w.text.to_owned(), w.label)).collect::<Vec<_>>();
        assert_eq!(w("go:  mov r0, #$FF ; not this"), [("go".into(), true), ("mov".into(), false), ("r0".into(), false)]);
        assert_eq!(w(".l:  .db \"a;b\", 'c', x+1, 12"), [(".l".into(), true), (".db".into(), false), ("x".into(), false)]);
        assert_eq!(labels("a: ret\n.b: ret\n  c = 1\nd:\n"), [("a".to_owned(), 1), ("d".to_owned(), 4)]);
    }

    #[test]
    fn public_names() {
        for n in ["ARG0", "VAR_v_score", "pad", "A_X", "PAD2_B", "api_random"] {
            assert!(is_public(n), "{n}");
        }
        for n in ["trig_mask", "pad_x", "vars", "ua_go"] {
            assert!(!is_public(n), "{n}");
        }
    }
}
