//! The headless mode's commands (phase 32, milestone 2; `docs/headless.md`): `gcs project`,
//! `gcs library` and `gcs check`. Each prints sentences for a person, or with `--json` one
//! JSON object for a program: `{"ok": true, ...}`, or `{"ok": false, "error": "..."}` with exit
//! code 1. Changes go through gc-project's operations (`gc_project::ops`), the editor's own
//! code, and are saved as the editor saves.

use std::path::Path;
use std::process::ExitCode;

use gc_project::project::{self, Project};
use gc_project::play::BiosChoice;
use gc_project::{journal, library, ops, playtest, report, starter};
use serde_json::{Value, json};

pub const USAGE: &str = "  gcs project new DIR [--starter KIND] [--name NAME]
                            a new game in DIR from New game's starters: room (default),
                            top-down, platformer, shmup or point-click
  gcs project show DIR      its scenes, actors, triggers and doors, assets, variables,
                            scripts and HUD, by id and name
  gcs project ops           every operation `do` runs, with its arguments
  gcs project do DIR OP [ARG=VALUE...]
                            change the project as the editor would (`ops` lists them); a
                            VALUE that reads as JSON is JSON, @FILE reads JSON from FILE,
                            anything else is text
  gcs project do DIR --ops FILE
                            a JSON list of {\"op\": ..., args} applied in order as one step:
                            the first that fails stops it, and nothing is written
  gcs project undo DIR      put the latest change back, from its snapshot (each change
                            keeps one, the last 50, in DIR/.gcstudio)
  gcs project restore DIR N back to before change N
  gcs project log DIR       every change made through these commands, numbered
  --force                   change a project an editor window has open with unsaved work
                            (refused without it), or undo over files changed since
  gcs library list [--kind KIND] [--tag TAG]
                            the studio library's and My library's assets, by key
  gcs library show KEY [--png OUT]
                            one asset: what it is, needs and holds; --png writes its picture
  gcs check DIR             the build's errors and warnings, with where and what to do, and
                            the budget (code, image banks, variables, actor slots...)
  gcs play DIR [--input STEPS] [--until EXPR [--within N]] [--frames N] [--shot FILE]
               [--bios open|dumps] [--trace]
                            build and play the game headless: STEPS is a JSON list (or a
                            file of one) of waits, holds (for frames, or until EXPR),
                            presses, taps, untils, shots,
                            watches and actors (docs/headless.md); then wait until EXPR
                            holds, run N frames, take a screenshot. Prints the variables,
                            where the actors are, and what the steps found.
                            Runs under the open BIOS; --bios dumps uses the console's
  gcs guide [PART]          the guide for agents, made from the operations, the events'
                            schema and the library; PART is one of start, operations,
                            events, expressions, limits, play or library
  gcs mcp                   the same as an MCP server on stdin and stdout, for an agent
                            (the book: \"Making games with an AI agent\")
  With --json, each of these prints one JSON object instead.";

/// What a command gives back: its JSON, and the lines a person reads.
pub struct Out {
    pub json: Value,
    pub text: String,
}

/// Run `gcs project|library|check|play|guide ...`; `args` from the command's name on.
pub fn main(args: &[String]) -> ExitCode {
    let json = args.iter().any(|a| a == "--json");
    let args: Vec<&str> = args.iter().map(String::as_str).filter(|a| *a != "--json").collect();
    let result = match run(&args) {
        Some(r) => r,
        None => {
            eprintln!("usage:\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(out) => {
            let ok = out.json["ok"] != false;
            if json {
                println!("{}", out.json);
            } else {
                println!("{}", out.text.trim_end());
            }
            if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(e) => {
            if json {
                println!("{}", json!({ "ok": false, "error": e }));
            } else {
                eprintln!("{e}");
            }
            ExitCode::FAILURE
        }
    }
}

fn guide(part: Option<&str>) -> Result<Out, String> {
    let text = gc_project::guide::guide(part)?;
    Ok(Out { json: json!({ "ok": true, "guide": text }), text })
}

/// A command's answer, or `None` when `args` isn't one (MCP's tools run them this way too).
pub fn run(args: &[&str]) -> Option<Result<Out, String>> {
    let force = args.contains(&"--force");
    let args: Vec<&str> = args.iter().copied().filter(|a| *a != "--force").collect();
    Some(match args.as_slice() {
        ["project", "new", dir, rest @ ..] => new(dir, rest),
        ["project", "show", dir] => read(dir).map(|p| show(&p)),
        ["project", "ops"] => Ok(list_ops()),
        ["project", "do", dir, "--ops", file] => do_list(dir, file, force),
        ["project", "do", dir, op, rest @ ..] => do_one(dir, op, rest, force),
        ["project", "undo", dir] => undo(dir, force),
        ["project", "restore", dir, n] => restore(dir, n, force),
        ["project", "log", dir] => log(dir),
        ["library", "list", rest @ ..] => library_list(rest),
        ["library", "show", key, rest @ ..] => library_show(key, rest),
        ["check", dir] => read(dir).map(|p| check(&p)),
        ["play", dir, rest @ ..] => read(dir).and_then(|p| play(&p, rest)),
        ["guide"] => guide(None),
        ["guide", part] => guide(Some(part)),
        _ => return None,
    })
}

/// The project in `dir`, with an error that says what to do when there isn't one.
pub fn read(dir: &str) -> Result<Project, String> {
    if !Path::new(dir).join("project.json").is_file() {
        return Err(format!("{dir} isn't a project: it has no project.json (`gcs project new {dir}` makes one)"));
    }
    project::read_folder(Path::new(dir))
}

/// Refuse to write `dir` while an editor window has it open with unsaved work (unless
/// `force`): the window would reload over it.
fn may_write(dir: &str, force: bool) -> Result<(), String> {
    if force {
        return Ok(());
    }
    match journal::instances_root().and_then(|r| journal::unsaved_in_window(&r, Path::new(dir))) {
        Some(_) => Err(format!("{dir} is open in the editor with unsaved changes: save them there first, or give --force (the editor then reloads this change over them, and its Undo brings them back)")),
        None => Ok(()),
    }
}

/// Write what changed between `before` and `after` as one journalled step (a snapshot, the
/// files, a line in `.gcstudio/journal.jsonl` for the editor), and say so: the files and
/// what was made, with the checks after it.
fn save(dir: &str, before: &Project, after: &Project, made: Value, what: &str, args: Value, force: bool) -> Result<Out, String> {
    may_write(dir, force)?;
    let changed = project::changed_paths(before, after);
    let made_list: Vec<String> = made.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null()).map(|(k, v)| format!("{k} {}", v.as_str().map_or(v.to_string(), str::to_owned))).collect();
    let note = if made_list.is_empty() { what.to_owned() } else { format!("{what} made {}", made_list.join(", ")) };
    let entry = journal::write(Path::new(dir), before, after, what, args, &note)?;
    let c = report::check(after);
    let mut text = format!("{note}: {}", if changed.is_empty() { "nothing changed".into() } else { format!("changed {}", changed.join(", ")) });
    if let Some(e) = &entry {
        text += &format!(" (step {}: `gcs project undo` takes it back)", e["step"]);
    }
    text += &problems_text(&c);
    let json = json!({ "ok": true, "made": made, "changed": changed, "step": entry.as_ref().map(|e| e["step"].clone()), "builds": c["ok"], "errors": c["errors"], "warnings": c["warnings"] });
    Ok(Out { json, text })
}

fn problems_text(c: &Value) -> String {
    let mut t = String::new();
    for (k, word) in [("errors", "error"), ("warnings", "warning")] {
        for d in c[k].as_array().into_iter().flatten() {
            let at = match d["path"].as_str() {
                Some(p) => format!("{}: {p}", d["file"].as_str().unwrap_or("")),
                None => d["file"].as_str().unwrap_or("").to_owned(),
            };
            t += &format!("\n{word}: {at}: {}", d["message"].as_str().unwrap_or(""));
            if let Some(f) = d["fix"].as_str() {
                t += &format!("\n  fix: {f}");
            }
        }
    }
    t
}

fn new(dir: &str, rest: &[&str]) -> Result<Out, String> {
    let mut starter = starter::Starter::Room;
    let mut name = None;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match *a {
            "--starter" => {
                let k = it.next().ok_or("--starter needs a kind")?;
                starter = match *k {
                    "room" => starter::Starter::Room,
                    "top-down" => starter::Starter::TopDown,
                    "platformer" => starter::Starter::Platformer,
                    "shmup" => starter::Starter::Shmup,
                    "point-click" => starter::Starter::PointClick,
                    k => return Err(format!("there's no starter \"{k}\": room, top-down, platformer, shmup or point-click")),
                };
            }
            "--name" => name = Some(it.next().ok_or("--name needs a name")?.to_string()),
            a => return Err(format!("`gcs project new` doesn't take {a}")),
        }
    }
    let path = Path::new(dir);
    if path.join("project.json").exists() {
        return Err(format!("{dir} already holds a project"));
    }
    if path.read_dir().is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!("{dir} isn't empty: a new game goes in a folder of its own"));
    }
    let name = name.unwrap_or_else(|| path.file_name().map_or("My game".into(), |n| n.to_string_lossy().into_owned()));
    let p = starter::new_game(&name, starter);
    std::fs::create_dir_all(path).map_err(|e| format!("{dir}: {e}"))?;
    project::save_to_folder(path, &p, None)?;
    journal::wrote_new(path, &p, &format!("made the game {name}"))?;
    let c = report::check(&p);
    let files: Vec<&String> = p.files.keys().collect();
    let text = format!("made {name} in {dir}: {} files{}", files.len(), problems_text(&c));
    Ok(Out { json: json!({ "ok": true, "name": name, "dir": dir, "files": files, "builds": c["ok"], "warnings": c["warnings"] }), text })
}

fn show(p: &Project) -> Out {
    let v = report::show(p);
    let mut t = format!("{}: starts in {} at {}, {}\n", v["name"].as_str().unwrap_or(""), v["start"]["scene"].as_str().unwrap_or("?"), v["start"]["x"], v["start"]["y"]);
    let name = |x: &Value| x["name"].as_str().unwrap_or("").to_owned();
    for s in v["scenes"].as_array().into_iter().flatten() {
        t += &format!("scene {} \"{}\" ({}, {}x{}{})\n", s["id"].as_str().unwrap_or(""), name(s), s["kind"].as_str().unwrap_or(""), s["size"][0], s["size"][1], if s["shelved"] == true { ", shelved" } else { "" });
        for a in s["actors"].as_array().into_iter().flatten() {
            t += &format!("  actor {} \"{}\" sprite {} at {}, {}\n", a["id"].as_str().unwrap_or(""), name(a), a["sprite"].as_str().unwrap_or(""), a["x"], a["y"]);
        }
        for tr in s["triggers"].as_array().into_iter().flatten() {
            let door = tr["door"]["to"].as_str().map_or(String::new(), |to| format!(", a door to {to}"));
            t += &format!("  trigger {} \"{}\"{door}\n", tr["id"].as_str().unwrap_or(""), name(tr));
        }
    }
    for (k, word) in [("sprites", "sprite"), ("backgrounds", "background"), ("music", "song"), ("sounds", "sound")] {
        for a in v[k].as_array().into_iter().flatten() {
            t += &format!("{word} {} \"{}\"{}\n", a["id"].as_str().unwrap_or(""), name(a), if a["shelved"] == true { " (shelved)" } else { "" });
        }
    }
    for x in v["variables"].as_array().into_iter().flatten() {
        t += &format!("variable {} \"{}\" ({})\n", x["id"].as_str().unwrap_or(""), name(x), x["kind"].as_str().unwrap_or(""));
    }
    for x in v["scripts"].as_array().into_iter().flatten() {
        t += &format!("script {} \"{}\"\n", x["id"].as_str().unwrap_or(""), name(x));
    }
    let mut json = v;
    json["ok"] = true.into();
    Out { json, text: t }
}

fn list_ops() -> Out {
    let list: Vec<Value> = ops::OPS.iter().map(|o| json!({ "name": o.name, "about": o.about, "args": o.schema() })).collect();
    let mut t = String::new();
    for o in ops::OPS {
        t += &format!("{}: {}\n", o.name, o.about);
        for a in o.args {
            let choices = if a.choices.is_empty() { String::new() } else { format!(" ({})", a.choices.join(", ")) };
            t += &format!("    {}{}: {}{choices}\n", a.name, if a.required { "" } else { "?" }, a.about);
        }
    }
    Out { json: json!({ "ok": true, "ops": list }), text: t }
}

/// `KEY=VALUE` arguments as a JSON object: VALUE as JSON when it reads as JSON, @FILE's
/// JSON, or text.
pub fn parse_args(rest: &[&str]) -> Result<Value, String> {
    let mut o = serde_json::Map::new();
    for a in rest {
        let (k, v) = a.split_once('=').ok_or_else(|| format!("{a}: arguments are NAME=VALUE"))?;
        let v = match v.strip_prefix('@') {
            Some(file) => {
                let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
                serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?
            }
            None => serde_json::from_str::<Value>(v).ok().filter(|j| !j.is_string()).unwrap_or_else(|| v.into()),
        };
        o.insert(k.to_owned(), v);
    }
    Ok(Value::Object(o))
}

fn do_one(dir: &str, op: &str, rest: &[&str], force: bool) -> Result<Out, String> {
    do_value(dir, op, &parse_args(rest)?, force)
}

fn do_list(dir: &str, file: &str, force: bool) -> Result<Out, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let list: Value = serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
    let list = list.as_array().ok_or_else(|| format!("{file}: a list of operations, [{{\"op\": ...}}, ...]"))?;
    do_list_value(dir, list, force)
}

/// One operation with its arguments as JSON (MCP's operation tools).
pub fn do_value(dir: &str, op: &str, args: &Value, force: bool) -> Result<Out, String> {
    let p = read(dir)?;
    may_write(dir, force)?;
    let (q, made) = ops::apply(&p, op, args)?;
    save(dir, &p, &q, made, op, args.clone(), force)
}

/// A list of operations as one step (`--ops`, MCP's `do_ops`).
pub fn do_list_value(dir: &str, list: &[Value], force: bool) -> Result<Out, String> {
    let p = read(dir)?;
    may_write(dir, force)?;
    let (q, made) = ops::apply_all(&p, list)?;
    let names: Vec<&str> = list.iter().filter_map(|o| o["op"].as_str()).collect();
    let mut out = save(dir, &p, &q, json!({}), &names.join(", "), Value::Array(list.to_vec()), force)?;
    out.json["made"] = made;
    Ok(out)
}

/// `gcs project undo`: the latest step put back.
pub fn undo(dir: &str, force: bool) -> Result<Out, String> {
    read(dir)?;
    may_write(dir, force)?;
    let e = journal::undo(Path::new(dir), force)?;
    Ok(Out { text: format!("{}: step {}", e["note"].as_str().unwrap_or(""), e["step"]), json: json!({ "ok": true, "undone": e }) })
}

/// `gcs project restore DIR N`: back to before step N.
pub fn restore(dir: &str, n: &str, force: bool) -> Result<Out, String> {
    let n: u64 = n.parse().map_err(|_| format!("{n}: restore takes a step's number (`gcs project log` lists them)"))?;
    read(dir)?;
    may_write(dir, force)?;
    let done = journal::restore(Path::new(dir), n, force)?;
    let text = done.iter().map(|e| e["note"].as_str().unwrap_or("").to_owned()).collect::<Vec<_>>().join("\n");
    Ok(Out { text, json: json!({ "ok": true, "undone": done }) })
}

/// `gcs project log`: the journal, and the steps that can still be undone.
pub fn log(dir: &str) -> Result<Out, String> {
    read(dir)?;
    let lines = journal::log(Path::new(dir));
    let kept = journal::snapshots(Path::new(dir));
    let text = lines.iter().map(|e| format!("{} {}{}", e["step"], e["note"].as_str().unwrap_or(""), if e["step"].as_u64().is_some_and(|n| kept.contains(&n)) { "" } else { " (can't be undone)" })).collect::<Vec<_>>().join("\n");
    Ok(Out { text, json: json!({ "ok": true, "steps": lines, "undoable": kept }) })
}

fn asset_json(a: &library::Asset) -> Value {
    json!({
        "key": a.id, "name": a.name, "kind": a.kind, "category": a.category, "tags": a.tags,
        "about": a.about, "needs": a.needs, "mine": a.mine,
        "variables": a.variables.iter().map(|v| json!({ "name": v.name, "kind": v.kind })).collect::<Vec<_>>(),
    })
}

fn library_list(rest: &[&str]) -> Result<Out, String> {
    let (mut kind, mut tag) = (None, None);
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match *a {
            "--kind" => kind = Some(*it.next().ok_or("--kind needs a kind")?),
            "--tag" => tag = Some(*it.next().ok_or("--tag needs a tag")?),
            a => return Err(format!("`gcs library list` doesn't take {a}")),
        }
    }
    let assets: Vec<library::Asset> = library::assets()
        .into_iter()
        .filter(|a| kind.is_none_or(|k| a.kind == k))
        .filter(|a| tag.is_none_or(|t| a.tags.iter().any(|x| x == t)))
        .collect();
    let text = assets.iter().map(|a| format!("{} \"{}\" ({}{})", a.id, a.name, a.kind, if a.tags.is_empty() { String::new() } else { format!(": {}", a.tags.join(", ")) })).collect::<Vec<_>>().join("\n");
    Ok(Out { json: json!({ "ok": true, "assets": assets.iter().map(asset_json).collect::<Vec<_>>() }), text })
}

fn library_show(key: &str, rest: &[&str]) -> Result<Out, String> {
    let a = library::asset(key).ok_or_else(|| format!("the library has no {key} (`gcs library list` lists it)"))?;
    let png = match rest {
        [] => None,
        ["--png", out] => Some(*out),
        _ => return Err("`gcs library show KEY` takes --png OUT".into()),
    };
    let pictures = library::pictures(&a);
    let mut json = asset_json(&a);
    json["ok"] = true.into();
    json["files"] = json!(a.files.iter().map(|f| &f.1).collect::<Vec<_>>());
    json["pictures"] = json!(pictures);
    let mut text = format!("{} \"{}\": a {}{}", a.id, a.name, a.kind, a.about.as_deref().map_or(String::new(), |t| format!(". {t}")));
    if !a.needs.is_empty() {
        text += &format!("\nneeds {}", a.needs.join(", "));
    }
    if let Some(out) = png {
        let data = library_picture(&a)?;
        if let Some(d) = Path::new(out).parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        std::fs::write(out, &data).map_err(|e| format!("{out}: {e}"))?;
        json["png"] = out.into();
        text += &format!("\nwrote {out}");
    }
    Ok(Out { json, text })
}

/// An asset's picture as a PNG; a scene template's is its background's, one of what it needs.
pub fn library_picture(a: &library::Asset) -> Result<Vec<u8>, String> {
    let key = &a.id;
    let shown = std::iter::once(a.clone()).chain(a.needs.iter().filter_map(|k| library::asset(k))).find(|x| !library::pictures(x).is_empty());
    let shown = shown.ok_or_else(|| format!("{key} has no picture"))?;
    let first = library::pictures(&shown).into_iter().next().unwrap_or_default();
    library::project_of(&shown).files.get(&first).map(|b| b.to_vec()).ok_or_else(|| format!("{key}: {first} is missing"))
}

fn check(p: &Project) -> Out {
    let c = report::check(p);
    let mut text = if c["ok"] == true { format!("builds. {}", c["summary"].as_str().unwrap_or("").trim()) } else { "doesn't build".into() };
    text += &problems_text(&c);
    for s in c["actor_slots"].as_array().into_iter().flatten() {
        if s["used"].as_u64() > Some(12) {
            text += &format!("\nnote: {} uses {} of {} actor slots", s["scene"].as_str().unwrap_or(""), s["used"], s["limit"]);
        }
    }
    Out { json: c, text }
}

/// `gcs play`: the steps given, then `--until`, `--frames` and `--shot`, in that order.
fn play(p: &Project, rest: &[&str]) -> Result<Out, String> {
    let mut steps: Vec<Value> = vec![];
    let (mut until, mut within, mut frames, mut shot) = (None, None, None, None);
    let mut opts = playtest::Options::default();
    let mut it = rest.iter();
    let number = |v: Option<&&str>, what: &str| -> Result<u64, String> { v.and_then(|n| n.parse().ok()).ok_or_else(|| format!("{what} needs a number")) };
    while let Some(a) = it.next() {
        match *a {
            "--input" => {
                let v = it.next().ok_or("--input needs steps: a JSON list, or a file of one")?;
                let text = if v.trim_start().starts_with('[') { v.to_string() } else { std::fs::read_to_string(v).map_err(|e| format!("{v}: {e}"))? };
                let list: Value = serde_json::from_str(&text).map_err(|e| format!("--input: {e}"))?;
                steps.extend(list.as_array().ok_or("--input is a JSON list of steps")?.iter().cloned());
            }
            "--until" => until = Some(it.next().ok_or("--until needs an expression")?.to_string()),
            "--within" => within = Some(number(it.next(), "--within")?),
            "--frames" => frames = Some(number(it.next(), "--frames")?),
            "--shot" => shot = Some(it.next().ok_or("--shot needs a file")?.to_string()),
            "--trace" => opts.trace = true,
            "--bios" => opts.bios = bios(it.next().copied().unwrap_or(""))?,
            a => return Err(format!("`gcs play` doesn't take {a}")),
        }
    }
    if let Some(u) = until {
        steps.push(json!({ "until": u, "within": within.unwrap_or(600) }));
    }
    if let Some(n) = frames {
        steps.push(json!({ "wait": n }));
    }
    if let Some(f) = shot {
        steps.push(json!({ "shot": f }));
    }
    play_steps(p, &steps, &opts)
}

/// `--bios`'s word as a BIOS: `open`, or `dumps` (an error when none are found).
pub fn bios(word: &str) -> Result<BiosChoice, String> {
    match word {
        "open" => Ok(BiosChoice::Open),
        "dumps" => gc_project::play::default_bios_dir().map(BiosChoice::Dumps).ok_or_else(|| "no BIOS dumps were found (set GC_ROM_DIR)".into()),
        _ => Err("the BIOS is open or dumps".into()),
    }
}

/// Play `p` through `steps` (`gcs play`, MCP's `play`).
pub fn play_steps(p: &Project, steps: &[Value], opts: &playtest::Options) -> Result<Out, String> {
    let r = playtest::play(p, steps, opts)?;
    Ok(Out { text: played_text(&r), json: r })
}

/// What a run found, in sentences.
pub fn played_text(r: &Value) -> String {
    let mut text = format!("played {} frames under the {} BIOS; in {}", r["frames"], if r["bios"] == "open" { "open" } else { "console's" }, r["scene"].as_str().unwrap_or("no scene"));
    if let Some(f) = r["failed"].as_object() {
        text += &format!("\nfailed at step {}: {}", f["step"], f["why"].as_str().unwrap_or(""));
    }
    let vars: Vec<String> = r["variables"].as_object().into_iter().flatten().filter(|(k, _)| *k != "scene").map(|(k, v)| format!("{k} {v}")).collect();
    if !vars.is_empty() {
        text += &format!("\nvariables: {}", vars.join(", "));
    }
    for a in r["actors"].as_array().into_iter().flatten() {
        text += &format!("\n{} at {}, {}", a["name"].as_str().unwrap_or(""), a["x"], a["y"]);
    }
    for s in r["shots"].as_array().into_iter().flatten() {
        text += &format!("\nwrote {}", s["file"].as_str().unwrap_or(""));
    }
    text
}
