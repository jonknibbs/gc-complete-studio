//! `gcs mcp`: the headless mode as an MCP server (phase 32, milestone 4; `docs/headless.md`).
//! JSON-RPC 2.0 over stdin and stdout, one message a line, written by hand over `serde_json`:
//! `initialize`, `ping`, `tools/list` and `tools/call`. Its tools are the commands (a tool is a
//! command the CLI has, run through `headless`), one tool for each of `gc_project::ops`'s
//! operations, and play sessions: a console kept running between calls, so an agent can play
//! a little, look at the screen and play on.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};

use gc_project::playtest::{self, Session};
use gc_project::{library, ops};
use serde_json::{Map, Value, json};

use crate::headless::{self, Out};

/// The protocol version answered when the client asks for one this server doesn't know.
const PROTOCOL: &str = "2025-06-18";
/// Versions this server speaks: it answers with the client's when it's one of these.
const PROTOCOLS: &[&str] = &["2024-11-05", "2025-03-26", "2025-06-18"];
/// Play sessions kept at once: each holds a console.
const MAX_SESSIONS: usize = 8;

const INSTRUCTIONS: &str = "GC COMplete Studio makes Game.com games. Read the guide tool first \
(part \"start\", then the parts it names): it says how to make a game with these tools, what \
each operation, event and expression takes, the console's limits and how to play a game to \
check it. Change projects only through the operation tools, which do what the editor does; \
every one answers whether the game still builds. A person may have the same folder open in \
the editor and sees each change.";

/// The server's state: the play sessions.
#[derive(Default)]
pub struct Server {
    sessions: BTreeMap<String, Session>,
    next: u32,
}

/// Run the server until stdin closes.
pub fn main() -> std::process::ExitCode {
    let mut server = Server::default();
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = server.handle(&line)
            && writeln!(out, "{reply}").and_then(|_| out.flush()).is_err()
        {
            break;
        }
    }
    std::process::ExitCode::SUCCESS
}

impl Server {
    /// One message in, its answer out (none for a notification).
    pub fn handle(&mut self, line: &str) -> Option<Value> {
        let msg: Value = match serde_json::from_str(line) {
            Ok(m) => m,
            Err(e) => return Some(error(Value::Null, -32700, &format!("not JSON: {e}"))),
        };
        // A batch (2025-03-26 allows them): each answered, the answers as a list.
        if let Some(list) = msg.as_array() {
            let replies: Vec<Value> = list.iter().filter_map(|m| self.one(m)).collect();
            return (!replies.is_empty()).then(|| Value::Array(replies));
        }
        self.one(&msg)
    }

    fn one(&mut self, msg: &Value) -> Option<Value> {
        if !msg.is_object() {
            return Some(error(Value::Null, -32600, "a message is a JSON object"));
        }
        let method = msg["method"].as_str();
        let id = msg.get("id").cloned();
        let Some(method) = method else {
            // A response to something this server never asks: nothing to do.
            return id.map(|id| error(id, -32600, "a request needs a method"));
        };
        let id = id?; // a notification (initialized, cancelled...) has no answer
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let result = match method {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or(PROTOCOL);
                let version = if PROTOCOLS.contains(&asked) { asked } else { PROTOCOL };
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "gcs", "title": "GC COMplete Studio", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": INSTRUCTIONS,
                })
            }
            "ping" => json!({}),
            "tools/list" => json!({ "tools": tools() }),
            "tools/call" => {
                let name = params["name"].as_str().unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                if !tools().iter().any(|t| t["name"] == name) {
                    return Some(error(id, -32602, &format!("there's no tool {name}")));
                }
                self.call(name, &args)
            }
            _ => return Some(error(id, -32601, &format!("this server doesn't do {method}"))),
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }

    /// A tool's answer: its JSON as text (and as structured content), pictures as images, and
    /// `isError` when it failed.
    pub fn call(&mut self, name: &str, args: &Value) -> Value {
        match self.run(name, args) {
            Ok((out, images)) => {
                let mut content = vec![json!({ "type": "text", "text": out.json.to_string() })];
                content.extend(images.iter().map(|png| json!({ "type": "image", "data": base64(png), "mimeType": "image/png" })));
                let failed = out.json["ok"] == false;
                json!({ "content": content, "structuredContent": out.json, "isError": failed })
            }
            Err(e) => json!({ "content": [{ "type": "text", "text": json!({ "ok": false, "error": e }).to_string() }], "isError": true }),
        }
    }

    fn run(&mut self, name: &str, a: &Value) -> Result<(Out, Vec<Vec<u8>>), String> {
        let s = |k: &str| a[k].as_str();
        let need = |k: &str| a[k].as_str().ok_or_else(|| format!("{name} needs {k}"));
        let cli = |args: &[&str]| headless::run(args).unwrap_or_else(|| Err(format!("{name}: {args:?} isn't a command")));
        let none = vec![];
        let force = a["force"] == true;
        Ok(match name {
            "guide" => (cli(&["guide", s("part").unwrap_or("start")])?, none),
            "project_new" => {
                let mut v = vec!["project", "new", need("dir")?];
                if let Some(k) = s("starter") {
                    v.extend(["--starter", k]);
                }
                if let Some(n) = s("name") {
                    v.extend(["--name", n]);
                }
                (cli(&v)?, none)
            }
            "project_show" => (cli(&["project", "show", need("dir")?])?, none),
            "project_log" => (headless::log(need("dir")?)?, none),
            "project_undo" => (headless::undo(need("dir")?, force)?, none),
            "project_restore" => {
                let n = a["step"].as_u64().ok_or("project_restore needs step, a number from project_log")?;
                (headless::restore(need("dir")?, &n.to_string(), force)?, none)
            }
            "check" => (cli(&["check", need("dir")?])?, none),
            "do_ops" => {
                let list = a["ops"].as_array().ok_or("do_ops needs ops, a list of {\"op\": ..., args}")?;
                (headless::do_list_value(need("dir")?, list, force)?, none)
            }
            "library_list" => {
                let mut v = vec!["library", "list"];
                if let Some(k) = s("kind") {
                    v.extend(["--kind", k]);
                }
                if let Some(t) = s("tag") {
                    v.extend(["--tag", t]);
                }
                (cli(&v)?, none)
            }
            "library_show" => {
                let key = need("key")?;
                let out = cli(&["library", "show", key])?;
                let pic = library::asset(key).and_then(|x| headless::library_picture(&x).ok());
                (out, pic.into_iter().collect())
            }
            "play" => {
                let p = headless::read(need("dir")?)?;
                let opts = options(a)?;
                let steps = a["steps"].as_array().cloned().unwrap_or_default();
                let out = headless::play_steps(&p, &steps, &opts)?;
                let shots = shot_pictures(&out.json, 0);
                (out, shots)
            }
            "play_start" => {
                if self.sessions.len() >= MAX_SESSIONS {
                    return Err(format!("{MAX_SESSIONS} games are playing already: play_stop one"));
                }
                let p = headless::read(need("dir")?)?;
                let session = Session::start(&p, &options(a)?)?;
                self.next += 1;
                let id = format!("play{}", self.next);
                let mut r = session.report();
                let png = session.screen();
                self.sessions.insert(id.clone(), session);
                r["ok"] = true.into();
                r["session"] = id.into();
                (Out { text: String::new(), json: r }, vec![png])
            }
            "play_step" => {
                let id = need("session")?;
                let session = self.sessions.get_mut(id).ok_or_else(|| format!("there's no play session {id} (play_start starts one)"))?;
                let shots_before = session.report()["shots"].as_array().map_or(0, Vec::len);
                let mut failed = Value::Null;
                for (i, st) in a["steps"].as_array().into_iter().flatten().enumerate() {
                    if let Err(e) = session.step(st) {
                        failed = json!({ "step": i + 1, "what": st, "why": e });
                        break;
                    }
                }
                let mut r = session.report();
                r["ok"] = failed.is_null().into();
                r["failed"] = failed;
                r["session"] = id.into();
                let shots = shot_pictures(&r, shots_before);
                (Out { text: String::new(), json: r }, shots)
            }
            "play_look" => {
                let id = need("session")?;
                let session = self.sessions.get(id).ok_or_else(|| format!("there's no play session {id} (play_start starts one)"))?;
                let mut r = session.report();
                r["ok"] = true.into();
                r["session"] = id.into();
                (Out { text: String::new(), json: r }, vec![session.screen()])
            }
            "play_stop" => {
                let id = need("session")?;
                self.sessions.remove(id).ok_or_else(|| format!("there's no play session {id}"))?;
                (Out { text: String::new(), json: json!({ "ok": true, "stopped": id }) }, none)
            }
            op => {
                let op = ops::find(&op.replace('_', "-")).ok_or_else(|| format!("there's no tool {name}"))?;
                let dir = need("dir")?.to_owned();
                let mut args = a.as_object().cloned().unwrap_or_default();
                args.remove("dir");
                args.remove("force");
                (headless::do_value(&dir, op.name, &Value::Object(args), force)?, none)
            }
        })
    }
}

/// A play tool's `bios` and `trace`. A shot's relative file goes in the temp folder's
/// `gcs-play`, never in a project (where it would become one of its files).
fn options(a: &Value) -> Result<playtest::Options, String> {
    let mut o = playtest::Options { dir: std::env::temp_dir().join("gcs-play"), ..Default::default() };
    if let Some(b) = a["bios"].as_str() {
        o.bios = headless::bios(b)?;
    }
    o.trace = a["trace"] == true;
    Ok(o)
}

/// The pictures of the shots a run took, from the `from`th on.
fn shot_pictures(r: &Value, from: usize) -> Vec<Vec<u8>> {
    r["shots"].as_array().into_iter().flatten().skip(from).filter_map(|s| std::fs::read(s["file"].as_str()?).ok()).collect()
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// An object schema from `(name, type, description, required)`.
fn schema(props: &[(&str, &str, &str, bool)]) -> Value {
    let mut p = Map::new();
    for (name, ty, about, _) in props {
        let mut s = if *ty == "any" { json!({}) } else { json!({ "type": ty }) };
        s["description"] = (*about).into();
        p.insert((*name).into(), s);
    }
    let required: Vec<&str> = props.iter().filter(|x| x.3).map(|x| x.0).collect();
    json!({ "type": "object", "properties": p, "required": required })
}

const DIR: (&str, &str, &str, bool) = ("dir", "string", "the project's folder (the one holding project.json)", true);
const STEPS: &str = "the input script: a JSON list of steps, run in order (the guide's part \"play\"): {\"wait\": N}, {\"hold\": [buttons], \"frames\": N}, {\"hold\": [buttons], \"until\": \"EXPR\", \"within\": N} (held until it holds: walk through a door and stop), {\"press\": \"a\"}, {\"tap\": [x, y]}, {\"until\": \"EXPR\", \"within\": N}, {\"shot\": \"FILE.png\"}, {\"watch\": [names]}, {\"actors\": true}";
const BIOS: (&str, &str, &str, bool) = ("bios", "string", "\"open\" (the open BIOS, about a second to start) or \"dumps\" (the console's own, when its dumps are found); the default is the dumps when found", false);
const FORCE: (&str, &str, &str, bool) = ("force", "boolean", "change it even though an editor window has it open with unsaved work (refused otherwise: ask the person to save first), or undo over files changed since", false);
const TRACE: (&str, &str, &str, bool) = ("trace", "boolean", "keep the script trace: the last events each script ran", false);

/// Every tool, with its schema: the commands, the play sessions, then one for each operation.
pub fn tools() -> Vec<Value> {
    let t = |name: &str, about: &str, props: &[(&str, &str, &str, bool)]| json!({ "name": name, "description": about, "inputSchema": schema(props) });
    let mut v = vec![
        t("guide", "How to make a game with these tools, in parts: start (read it first), operations, events, expressions, limits, play, library.", &[("part", "string", "start, operations, events, expressions, limits, play or library; start when left out", false)]),
        t("project_new", "A new game in an empty folder, from New game's starters. Answers with its files and whether it builds.", &[DIR, ("starter", "string", "room (the default), top-down, platformer, shmup or point-click", false), ("name", "string", "the game's name; the folder's when left out", false)]),
        t("project_show", "The project: its scenes with their actors, triggers and doors, the assets, variables, scripts and HUD, by id and name. Read it before changing things.", &[DIR]),
        t("project_log", "Every change made to the project through these tools, numbered, and which can still be undone.", &[DIR]),
        t("project_undo", "Put the latest change back, from its snapshot.", &[DIR, FORCE]),
        t("project_restore", "Go back to before change N (from project_log), undoing it and every change after it.", &[DIR, ("step", "integer", "the change to go back to before", true), FORCE]),
        t("check", "Build the game without writing it: errors and warnings, each with its file, its path in the file and a fix where one is known, and the budget.", &[DIR]),
        t("do_ops", "Several operations as one step: each {\"op\": NAME, ...its arguments}, applied in order; the first that fails stops it and nothing is written.", &[DIR, ("ops", "array", "the operations, [{\"op\": \"add-scene\", \"name\": \"Cave\"}, ...]", true), FORCE]),
        t("library_list", "The studio library's and My library's assets, by key: sprites, backgrounds, scene templates, objects, songs, sounds.", &[("kind", "string", "only this kind (sprite, background, scene, object, song, sound...)", false), ("tag", "string", "only assets with this tag", false)]),
        t("library_show", "One library asset: what it is, what it needs and holds, and its picture.", &[("key", "string", "the asset's key, from library_list", true)]),
        t("play", "Build the game and play it headless through an input script, in one go: the variables, where the actors are and what the steps found, with each shot's picture.", &[DIR, ("steps", "array", STEPS, true), BIOS, TRACE]),
        t("play_start", "Build the game and start it in a console kept running: answers with a session id and the first frame's picture. Then play_step, play_look and play_stop.", &[DIR, BIOS, TRACE]),
        t("play_step", "Run steps on a playing game (the same steps as play's), from where it is.", &[("session", "string", "from play_start", true), ("steps", "array", STEPS, true)]),
        t("play_look", "The playing game's screen now, with its variables and where the actors are.", &[("session", "string", "from play_start", true)]),
        t("play_stop", "Stop a playing game and free its console.", &[("session", "string", "from play_start", true)]),
    ];
    for o in ops::OPS {
        let mut s = o.schema();
        s["properties"]["dir"] = json!({ "type": "string", "description": DIR.2 });
        s["properties"]["force"] = json!({ "type": "boolean", "description": FORCE.2 });
        let mut req = vec![json!("dir")];
        req.extend(s["required"].as_array().cloned().unwrap_or_default());
        s["required"] = req.into();
        v.push(json!({ "name": o.name.replace('-', "_"), "description": format!("{} (Changes the project and answers whether it still builds.)", o.about), "inputSchema": s }));
    }
    v
}

/// Standard base64, with padding.
pub fn base64(data: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_is_the_standard_one() {
        for (data, want) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64(data.as_bytes()), want);
        }
    }

    #[test]
    fn every_operation_is_a_tool_and_names_are_unique() {
        let t = tools();
        let names: Vec<&str> = t.iter().map(|x| x["name"].as_str().unwrap()).collect();
        let mut sorted = names.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len(), "{names:?}");
        for o in ops::OPS {
            assert!(names.contains(&o.name.replace('-', "_").as_str()), "{}", o.name);
        }
        for x in &t {
            let n = x["name"].as_str().unwrap();
            assert!(n.len() <= 64 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "{n}");
            assert_eq!(x["inputSchema"]["type"], "object");
        }
    }
}
