//! The game's own assembly in a project (phase 15; `gc_studio::asm`): the `.s` files of its
//! `asm/` folder made, renamed and deleted, the routines in them, where a name is defined and
//! used, the routines the engine calls by itself, a line's parts for its colours, and what an
//! instruction costs.

use gc_studio::asm::{DIR, HOOKS, PUBLIC, labels, words};
use serde_json::{Value, json};

use crate::model;
use crate::project::Project;

/// The project's `.s` files, as the build takes them.
pub fn files(p: &Project) -> Vec<String> {
    gc_studio::asm::files(p)
}

/// A file's name for lists: without its folder and ending.
pub fn stem(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path).trim_end_matches(".s")
}

/// A file's text, its lines ending in `\n` alone.
pub fn text(p: &Project, path: &str) -> Option<String> {
    Some(String::from_utf8_lossy(p.files.get(path)?).replace("\r\n", "\n"))
}

/// The project with a file's text changed; lines keep the endings the file had.
pub fn with_text(p: &Project, path: &str, text: &str) -> Project {
    let crlf = p.files.get(path).is_some_and(|d| d.windows(2).any(|w| w == b"\r\n"));
    let text = if crlf { text.replace('\n', "\r\n") } else { text.to_owned() };
    p.with_file(path, Some(text.into_bytes()))
}

/// Why a file can't be called `name`, if it can't. `now`: the file being renamed.
pub fn bad_name(p: &Project, name: &str, now: Option<&str>) -> Option<String> {
    let path = path(name);
    let typed = name.trim().trim_end_matches(".s");
    if typed.is_empty() || !typed.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Some("letters, digits, - and _ only".into());
    }
    // (Windows' folders don't tell capitals apart.)
    p.files.keys().any(|k| k.eq_ignore_ascii_case(&path) && Some(k.as_str()) != now).then(|| format!("there is a file {} already", stem(&path)))
}

/// The file a typed name is.
pub fn path(name: &str) -> String {
    format!("{DIR}/{}.s", name.trim().trim_end_matches(".s"))
}

/// A name no file has: `base`, or it with a number.
pub fn free_name(p: &Project, base: &str) -> String {
    std::iter::once(base.to_owned()).chain((2..).map(|n| format!("{base}{n}"))).find(|n| bad_name(p, n, None).is_none()).unwrap()
}

/// A new file, with a routine to start from named after it. Returns its path.
pub fn new_file(p: &Project, name: &str) -> (Project, String) {
    let path = path(name);
    let mut label: String = stem(&path).chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    if label.starts_with(|c: char| c.is_ascii_digit()) {
        label.insert(0, '_');
    }
    let have = routines(p);
    let label = std::iter::once(label.clone()).chain((2..).map(|n| format!("{label}_{n}"))).find(|l| have.iter().all(|r| r.name != *l) && !taken(l)).unwrap();
    let text = format!(
        "; Called by the event Call routine, or by the engine (Game settings, Your own assembly).
;
; A routine starts at its label and ends with ret. It gets words in ARG0 to ARG7, gives one
; back in rr0, and may change any register.

{label}:
        movw rr0, ARG0          ; twice what it's given
        addw rr0, rr0
        ret
"
    );
    (p.with_file(&path, Some(text.into_bytes())), path)
}

/// Names a new routine can't have: registers and conditions, which the assembler reads first.
fn taken(l: &str) -> bool {
    let register = |rest: &str| rest.parse::<u8>().is_ok_and(|n| n < 16);
    l.strip_prefix("rr").is_some_and(register) || l.strip_prefix('r').is_some_and(register) || gc_studio::asm::is_public(l) || matches!(l, "f" | "z" | "nz" | "c" | "nc" | "lt" | "gt" | "le" | "ge" | "eq" | "ne" | "ult" | "uge" | "ule" | "ugt" | "ov" | "nov" | "mi" | "pl")
}

/// A file under another name.
pub fn rename(p: &Project, from: &str, name: &str) -> Project {
    let Some(d) = p.files.get(from) else { return p.clone() };
    p.with_file(from, None).with_file(&path(name), Some(d.to_vec()))
}

/// A label at the start of a line in one of the game's files.
#[derive(Clone, Debug, PartialEq)]
pub struct Routine {
    pub name: String,
    pub file: String,
    /// From 1.
    pub line: usize,
}

/// Every global label of the game's own files, in order.
pub fn routines(p: &Project) -> Vec<Routine> {
    files(p).into_iter().flat_map(|f| labels(&text(p, &f).unwrap_or_default()).into_iter().map(|(name, line)| Routine { name, file: f.clone(), line }).collect::<Vec<_>>()).collect()
}

/// The labels a script or the engine may call: not those of `.data` or of tables, as far as
/// the text shows it (what follows is an instruction).
pub fn callable(p: &Project) -> Vec<Routine> {
    let texts: Vec<(String, Vec<String>)> = files(p).into_iter().map(|f| (f.clone(), text(p, &f).unwrap_or_default().lines().map(str::to_owned).collect())).collect();
    routines(p)
        .into_iter()
        .filter(|r| {
            let Some((_, lines)) = texts.iter().find(|(f, _)| *f == r.file) else { return false };
            let first = lines[r.line - 1..].iter().flat_map(|l| words(l).into_iter().filter(|w| !w.label).map(|w| w.text.to_ascii_lowercase()).take(1).collect::<Vec<_>>()).next();
            first.is_some_and(|w| !w.starts_with('.'))
        })
        .collect()
}

/// Where a name is defined: a file of the game's and its line (a label, or `NAME = value`). A
/// local label (`.loop`) is looked for under the global label `line` of `file` is under.
pub fn definition(p: &Project, name: &str, file: &str, line: usize) -> Option<(String, usize)> {
    if name.starts_with('.') {
        let t = text(p, file)?;
        let lines: Vec<&str> = t.lines().collect();
        let (from, to) = around(&lines, line);
        return (from..to).find(|&n| words(lines[n]).iter().any(|w| w.label && w.text == name)).map(|n| (file.to_owned(), n + 1));
    }
    for f in files(p) {
        let t = text(p, &f).unwrap_or_default();
        for (n, l) in t.lines().enumerate() {
            let w = words(l);
            let Some(first) = w.first().filter(|w| w.text == name && l[..w.at].trim().is_empty()) else { continue };
            if first.label || l[first.at + name.len()..].trim_start().starts_with('=') {
                return Some((f, n + 1));
            }
        }
    }
    None
}

/// The lines (from 0, the end not in it) of the global label that line `line` (from 1) is under.
fn around(lines: &[&str], line: usize) -> (usize, usize) {
    let global = |n: &usize| words(lines[*n]).iter().any(|w| w.label && !w.text.starts_with('.'));
    let at = line.clamp(1, lines.len().max(1)) - 1;
    let from = (0..(at + 1).min(lines.len())).rev().find(global).unwrap_or(0);
    let to = (at + 1..lines.len()).find(global).unwrap_or(lines.len());
    (from, to)
}

/// Every line of the game's files that names `name`: the file, the line from 1 and its text.
pub fn uses(p: &Project, name: &str, file: &str, line: usize) -> Vec<(String, usize, String)> {
    let mut out = vec![];
    for f in files(p) {
        let t = text(p, &f).unwrap_or_default();
        let lines: Vec<&str> = t.lines().collect();
        let (from, to) = match name.starts_with('.') {
            true if f != file => continue,
            true => around(&lines, line),
            false => (0, lines.len()),
        };
        out.extend((from..to).filter(|&n| words(lines[n]).iter().any(|w| w.text == name)).map(|n| (f.clone(), n + 1, lines[n].trim().to_owned())));
    }
    out
}

/// The name at byte `at` of a line (or just before it).
pub fn word_at(line: &str, at: usize) -> Option<String> {
    words(line).into_iter().find(|w| w.at <= at && at <= w.at + w.text.len()).map(|w| w.text.to_owned())
}

/// What one of the engine's public names is.
pub fn about(name: &str) -> Option<&'static str> {
    PUBLIC.iter().find(|(n, _)| n.strip_suffix('*').map_or(*n == name, |s| name.starts_with(s))).map(|(_, a)| *a)
}

/// The names the build gives the game's things (`VAR_v_score`), with what people call them.
pub fn names(p: &Project) -> Vec<(String, String)> {
    let mut out = vec![];
    let pj = model::project_json(p);
    for (id, v) in pj["variables"].as_object().into_iter().flatten() {
        let start = if v["kind"] == "flag" { "FLAG" } else { "VAR" };
        out.push((format!("{start}_{id}"), v["name"].as_str().unwrap_or(id).to_owned()));
    }
    for s in model::scenes(p) {
        out.push((format!("SCENE_{}", s.id()), s.name().to_owned()));
    }
    for (list, start) in [(model::sound_effects(p), "SOUND"), (model::music(p), "MUSIC")] {
        out.extend(list.iter().filter_map(|s| Some((format!("{start}_{}", s["id"].as_str()?), s["name"].as_str()?.to_owned()))));
    }
    out
}

/// The routine the engine calls at `hook` (one of `gc_studio::asm::HOOKS`), in the whole game
/// or in a scene.
pub fn hook(p: &Project, scene: Option<&str>, hook: &str) -> Option<String> {
    let v = match scene {
        Some(id) => model::scene_by_id(p, id)?.scene,
        None => model::project_json(p),
    };
    v["assembly"][hook].as_str().map(str::to_owned)
}

/// Whether the game or the scene names any.
pub fn has_hooks(p: &Project, scene: Option<&str>) -> bool {
    HOOKS.iter().any(|(k, _)| hook(p, scene, k).is_some())
}

/// The project with `routine` at `hook`; none left, nothing is kept.
pub fn set_hook(p: &Project, scene: Option<&str>, hook: &str, routine: Option<&str>) -> Project {
    let change = |v: &mut Value| {
        if !v["assembly"].is_object() {
            v["assembly"] = json!({});
        }
        let a = v["assembly"].as_object_mut().unwrap();
        match routine {
            Some(r) => a.insert(hook.to_owned(), r.into()),
            None => a.shift_remove(hook),
        };
        if a.is_empty() {
            v.as_object_mut().unwrap().shift_remove("assembly");
        }
    };
    match scene {
        Some(id) => model::update_scene(p, id, change),
        None => model::update_project_json(p, change),
    }
}

/// What a piece of a line is, for its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Plain,
    Comment,
    Text,
    Number,
    Label,
    /// `mov`, and macros used as instructions.
    Instruction,
    /// `.db`
    Directive,
    Register,
    /// One of the engine's or the build's names.
    Engine,
}

/// A line in pieces, end to end.
pub fn parts(line: &str) -> Vec<(Part, &str)> {
    let mut marks: Vec<(usize, usize, Part)> = vec![];
    let list = words(line);
    let mut first = true;
    for w in &list {
        let l = w.text.to_ascii_lowercase();
        let number = |r: &str| r.parse::<u8>().is_ok_and(|n| n < 16);
        let equate = first && line[w.at + w.text.len()..].trim_start().starts_with('=');
        let part = if w.label {
            Part::Label
        } else if equate {
            first = false;
            Part::Label
        } else if first {
            first = false;
            if l.starts_with('.') { Part::Directive } else { Part::Instruction }
        } else if l.strip_prefix("rr").is_some_and(number) || l.strip_prefix('r').is_some_and(number) || gc_asm::names::addr(w.text).is_some() {
            Part::Register
        } else if gc_studio::asm::is_public(w.text) {
            Part::Engine
        } else {
            Part::Plain
        };
        marks.push((w.at, w.at + w.text.len(), part));
    }
    // What `words` leaves out: strings, numbers and the comment.
    let b = line.as_bytes();
    let mut out: Vec<(Part, &str)> = vec![];
    let mut push = |part: Part, from: usize, to: usize| {
        if from < to {
            out.push((part, &line[from..to]));
        }
    };
    let (mut i, mut plain) = (0, 0);
    let mut marks = marks.into_iter().peekable();
    while i < b.len() {
        let (part, to) = if let Some(&(at, to, part)) = marks.peek()
            && at == i
        {
            marks.next();
            (part, to)
        } else if b[i] == b';' {
            (Part::Comment, b.len())
        } else if matches!(b[i], b'"' | b'\'') {
            let q = b[i];
            let mut j = i + 1;
            while j < b.len() && b[j] != q {
                j += if b[j] == b'\\' && q == b'"' { 2 } else { 1 };
            }
            (Part::Text, (j + 1).min(b.len()))
        } else if b[i].is_ascii_digit() || (matches!(b[i], b'$' | b'%') && b.get(i + 1).is_some_and(|c| c.is_ascii_hexdigit())) {
            let mut j = i + 1;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            (Part::Number, j)
        } else {
            i += 1;
            continue;
        };
        // (A string's end can fall inside a letter of more than a byte.)
        let to = (to..=b.len()).find(|&t| line.is_char_boundary(t)).unwrap_or(b.len());
        push(Part::Plain, plain, i);
        push(part, i, to);
        i = to;
        plain = to;
    }
    push(Part::Plain, plain, b.len());
    out
}

/// Memory with nothing in it but one instruction.
struct Flat(Box<[u8; 0x10000]>);

impl gc_core::cpu::Bus for Flat {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[addr as usize]
    }
    fn write(&mut self, addr: u16, val: u8) {
        self.0[addr as usize] = val;
    }
    fn peek(&self, addr: u16) -> u8 {
        self.0[addr as usize]
    }
}

/// The cycles an instruction takes, by running it in the emulator's CPU: the least and the
/// most (a branch not taken and taken). None for what isn't one instruction.
pub fn cycles(code: &[u8]) -> Option<(u32, u32)> {
    const AT: u16 = 0x6000;
    if code.is_empty() || gc_core::cpu::decode(AT, |a| code.get((a - AT) as usize).copied().unwrap_or(0)).raw().len() != code.len() {
        return None;
    }
    let mut seen: Option<(u32, u32)> = None;
    // The conditions one way and the other, and a counter about to run out and not.
    for (flags, fill) in [(0, 1), (0, 2), (0xF0, 1), (0xF0, 2), (0x40, 1), (0x80, 1), (0x20, 1), (0x10, 1)] {
        let mut bus = Flat(vec![0; 0x10000].into_boxed_slice().try_into().unwrap());
        let mut cpu = gc_core::cpu::Cpu::new();
        cpu.reset(&mut bus);
        cpu.write_byte(&mut bus, gc_core::regs::PS1, flags);
        for r in 0..16 {
            cpu.set_r(r, fill);
        }
        bus.0[AT as usize..AT as usize + code.len()].copy_from_slice(code);
        cpu.pc = AT;
        let info = cpu.step(&mut bus);
        if info.unknown_opcode.is_some() {
            return None;
        }
        seen = Some(seen.map_or((info.cycles, info.cycles), |(a, b)| (a.min(info.cycles), b.max(info.cycles))));
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Project {
        let p = Project::new("x").with_json("project.json", &json!({ "variables": { "v_gold": { "name": "Gold", "kind": "number" }, "v_key": { "name": "Key", "kind": "flag" } } }));
        p.with_file("asm/b.s", Some(b"go:   ret\r\n.l:   br .l\r\nSIZE = 4\r\ntable: .db 1\r\n".to_vec())).with_file("asm/a.s", Some(b"; first\nstart: call go\n.l: jmp .l\n  mov r0, #SIZE\nother:\n  ; on the next line\n  ret\n.l: ret\n".to_vec()))
    }

    #[test]
    fn files_are_made_renamed_and_named() {
        let p = example();
        assert_eq!(files(&p), ["asm/a.s", "asm/b.s"]);
        assert_eq!(bad_name(&p, "A", None).unwrap(), "there is a file A already");
        assert!(bad_name(&p, "a", Some("asm/a.s")).is_none());
        assert!(bad_name(&p, "a b", None).is_some() && bad_name(&p, "", None).is_some() && bad_name(&p, "../a", None).is_some());
        assert_eq!(free_name(&p, "a"), "a2");
        let (q, path) = new_file(&p, "Go-2");
        assert_eq!(path, "asm/Go-2.s");
        assert!(routines(&q).iter().any(|r| r.name == "go_2" && r.file == path));
        // A label something else has gets a number.
        assert!(routines(&new_file(&p, "Go").0).iter().any(|r| r.name == "go_2"));
        assert!(routines(&new_file(&p, "r1").0).iter().any(|r| r.name == "r1_2"));
        let q = rename(&q, &path, "z.s");
        assert_eq!(files(&q), ["asm/a.s", "asm/b.s", "asm/z.s"]);
    }

    #[test]
    fn a_files_line_endings_are_kept() {
        let p = example();
        assert!(text(&p, "asm/b.s").unwrap().starts_with("go:   ret\n.l:"));
        assert_eq!(p.with_file("x", None).files["asm/b.s"], with_text(&p, "asm/b.s", &text(&p, "asm/b.s").unwrap()).files["asm/b.s"]);
        assert_eq!(with_text(&p, "asm/a.s", "a\nb\n").files["asm/a.s"].as_slice(), b"a\nb\n");
    }

    #[test]
    fn definitions_and_uses() {
        let p = example();
        assert_eq!(definition(&p, "go", "asm/a.s", 2), Some(("asm/b.s".into(), 1)));
        assert_eq!(definition(&p, "SIZE", "asm/a.s", 4), Some(("asm/b.s".into(), 3)));
        assert_eq!(definition(&p, ".l", "asm/a.s", 3), Some(("asm/a.s".into(), 3)));
        assert_eq!(definition(&p, ".l", "asm/a.s", 7), Some(("asm/a.s".into(), 8)));
        assert_eq!(definition(&p, "pad", "asm/a.s", 7), None);
        assert_eq!(uses(&p, "go", "asm/a.s", 1).iter().map(|u| (u.0.as_str(), u.1)).collect::<Vec<_>>(), [("asm/a.s", 2), ("asm/b.s", 1)]);
        assert_eq!(uses(&p, ".l", "asm/a.s", 3).len(), 1);
        assert_eq!(callable(&p).iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["start", "other", "go"]);
        assert_eq!(names(&p), [("VAR_v_gold".to_owned(), "Gold".to_owned()), ("FLAG_v_key".to_owned(), "Key".to_owned())]);
        assert_eq!(word_at("  mov r0, SIZE", 12).as_deref(), Some("SIZE"));
        assert!(about("VAR_v_gold").unwrap().contains("number variable"));
    }

    #[test]
    fn hooks_are_set_and_leave_nothing_behind() {
        let p = example();
        let q = set_hook(&p, None, "tick", Some("go"));
        assert_eq!(hook(&q, None, "tick").as_deref(), Some("go"));
        assert!(has_hooks(&q, None));
        let q = set_hook(&q, None, "tick", None);
        assert!(model::project_json(&q).get("assembly").is_none());
    }

    #[test]
    fn a_line_in_parts() {
        use Part::*;
        let line = "go:  mov r0, #$FF+x ; \"é\" 5";
        let v = parts(line);
        assert_eq!(v.iter().map(|x| x.1).collect::<String>(), line);
        assert_eq!(v.iter().filter(|x| x.0 != Plain).copied().collect::<Vec<_>>(), [(Label, "go"), (Instruction, "mov"), (Register, "r0"), (Number, "$FF"), (Comment, "; \"é\" 5")]);
        let v = parts("  .db \"a;é\", 12, VAR_x, 'b'");
        assert_eq!(v.iter().filter(|x| x.0 != Plain).copied().collect::<Vec<_>>(), [(Directive, ".db"), (Text, "\"a;é\""), (Number, "12"), (Engine, "VAR_x"), (Text, "'b'")]);
        assert_eq!(parts("N = 4")[0], (Label, "N"));
        assert_eq!(parts("\"open é").len(), 1);
    }

    #[test]
    fn an_instructions_cycles() {
        let one = |l: &str| cycles(&gc_asm::assemble_instr(l, 0x6000).unwrap());
        let (a, b) = one("nop").unwrap();
        assert!(a == b && a > 0);
        let (a, b) = one("br z, $6010").unwrap();
        assert!(a < b, "a branch costs more taken: {a} {b}");
        assert_eq!(cycles(&[]), None);
        assert_eq!(cycles(&[0xFF, 0xFF]), None, "two instructions");
    }
}
