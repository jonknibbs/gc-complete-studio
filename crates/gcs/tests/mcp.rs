//! `gcs mcp` (phase 32, milestone 4) run as a client runs it: JSON-RPC over its stdin and
//! stdout, one message a line, through a whole session of making and playing a game.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Client {
    child: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
    next: u64,
}

impl Client {
    fn start() -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_gcs")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let to = child.stdin.take().unwrap();
        let from = BufReader::new(child.stdout.take().unwrap());
        Client { child, to, from, next: 0 }
    }

    fn send(&mut self, msg: &Value) {
        writeln!(self.to, "{msg}").unwrap();
        self.to.flush().unwrap();
    }

    fn line(&mut self) -> Value {
        let mut l = String::new();
        self.from.read_line(&mut l).unwrap();
        serde_json::from_str(&l).unwrap_or_else(|e| panic!("not JSON ({e}): {l}"))
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let r = self.line();
        assert_eq!(r["id"], id, "{r}");
        assert_eq!(r["jsonrpc"], "2.0");
        r
    }

    /// A tool's answer: its JSON (from the text content) and its images, decoded.
    fn call(&mut self, name: &str, args: Value) -> (Value, Vec<Vec<u8>>, bool) {
        let r = self.request("tools/call", json!({ "name": name, "arguments": args }));
        let res = &r["result"];
        let content = res["content"].as_array().unwrap_or_else(|| panic!("{name}: {r}"));
        let v: Value = serde_json::from_str(content[0]["text"].as_str().unwrap()).unwrap();
        let images = content[1..].iter().map(|c| {
            assert_eq!(c["type"], "image");
            assert_eq!(c["mimeType"], "image/png");
            unbase64(c["data"].as_str().unwrap())
        }).collect();
        (v, images, res["isError"] == true)
    }

    fn ok(&mut self, name: &str, args: Value) -> (Value, Vec<Vec<u8>>) {
        let (v, images, failed) = self.call(name, args);
        assert!(!failed && v["ok"] != false, "{name}: {v}");
        (v, images)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn unbase64(s: &str) -> Vec<u8> {
    let val = |c: u8| -> u32 {
        match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a' + 26) as u32,
            b'0'..=b'9' => (c - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("not base64: {c}"),
        }
    };
    let mut out = vec![];
    for q in s.as_bytes().chunks(4) {
        let n = q.iter().filter(|c| **c != b'=').fold((0u32, 0), |(n, k), c| (n | val(*c) << (18 - 6 * k), k + 1));
        let bytes = [(n.0 >> 16) as u8, (n.0 >> 8) as u8, n.0 as u8];
        out.extend_from_slice(&bytes[..n.1 - 1]);
    }
    out
}

/// A PNG's width and height, from its header.
fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[1..4], b"PNG");
    (u32::from_be_bytes(png[16..20].try_into().unwrap()), u32::from_be_bytes(png[20..24].try_into().unwrap()))
}

#[test]
fn the_handshake_and_the_tool_list() {
    let mut c = Client::start();
    let r = c.request("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }));
    assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
    assert!(r["result"]["capabilities"]["tools"].is_object());
    assert!(r["result"]["instructions"].as_str().unwrap().contains("guide"));
    // A notification has no answer: the next line is ping's.
    c.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    assert_eq!(c.request("ping", json!({}))["result"], json!({}));
    let tools = c.request("tools/list", json!({}))["result"]["tools"].clone();
    let names: Vec<&str> = tools.as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    for n in ["guide", "project_new", "project_show", "check", "do_ops", "library_list", "library_show", "play", "play_start", "play_step", "play_look", "play_stop", "add_scene", "add_door", "set_script"] {
        assert!(names.contains(&n), "{n} in {names:?}");
    }
    let door = tools.as_array().unwrap().iter().find(|t| t["name"] == "add_door").unwrap();
    assert!(door["inputSchema"]["required"].as_array().unwrap().contains(&json!("dir")));
    // An unknown version gets the server's; unknown methods and tools are errors.
    let r = c.request("initialize", json!({ "protocolVersion": "1999-01-01" }));
    assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(c.request("resources/list", json!({}))["error"]["code"], -32601);
    assert_eq!(c.request("tools/call", json!({ "name": "fly" }))["error"]["code"], -32602);
    c.send(&json!("not a request"));
    assert_eq!(c.line()["error"]["code"], -32600);
    writeln!(c.to, "{{not json").unwrap();
    c.to.flush().unwrap();
    assert_eq!(c.line()["error"]["code"], -32700);
}

/// The phase's done-when through MCP: a two-room game made with the operation tools, played
/// in a session kept between calls, looked at, and a mistake answered with what to do.
#[test]
fn a_game_made_and_played_through_mcp() {
    let root = std::env::temp_dir().join(format!("gcs-mcp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("quest");
    let d = dir.to_str().unwrap();
    let mut c = Client::start();
    c.request("initialize", json!({ "protocolVersion": "2025-03-26" }));
    let (g, _) = c.ok("guide", json!({}));
    assert!(g["guide"].as_str().unwrap().contains("# Making a Game.com game"));
    let (made, _) = c.ok("project_new", json!({ "dir": d, "name": "Quest" }));
    assert_eq!(made["builds"], true);
    let (v, _) = c.ok("add_scene", json!({ "dir": d, "name": "Garden" }));
    assert!(v["made"]["scene"].is_string());
    let (v, _) = c.ok("do_ops", json!({ "dir": d, "ops": [
        { "op": "add-door", "scene": "Start", "to": "Garden" },
        { "op": "add-actor", "scene": "Garden", "sprite": "Old man", "name": "Gardener", "speech": "Lovely day." },
    ]}));
    assert_eq!(v["builds"], true, "{v}");
    let (shown, _) = c.ok("project_show", json!({ "dir": d }));
    assert_eq!(shown["scenes"].as_array().unwrap().len(), 2);
    let (chk, _) = c.ok("check", json!({ "dir": d }));
    assert_eq!(chk["ok"], true);

    // A mistake: an error with what there is, not a crash.
    let (v, _, failed) = c.call("add_actor", json!({ "dir": d, "scene": "Moon", "sprite": "Old man" }));
    assert!(failed);
    assert!(v["error"].as_str().unwrap().contains("Garden"), "{v}");

    // A library asset comes with its picture.
    let (_, pics) = c.ok("library_show", json!({ "key": "sprites/characters/old_man" }));
    assert_eq!(pics.len(), 1);
    assert_eq!(&pics[0][1..4], b"PNG");

    // A session: started, stepped twice, looked at, stopped.
    let (s, first) = c.ok("play_start", json!({ "dir": d, "bios": "open" }));
    let session = s["session"].as_str().unwrap().to_owned();
    assert_eq!(png_size(&first[0]), (200, 160));
    assert_eq!(s["scene"], "sc_start");
    let (v, _) = c.ok("play_step", json!({ "session": session, "steps": [{ "hold": ["right"], "frames": 120 }] }));
    assert_eq!(v["frames"], 120);
    let (v, shots) = c.ok("play_step", json!({ "session": session, "steps": [
        { "hold": ["right"], "frames": 120 },
        { "until": "engine.scene == garden", "within": 120 },
        { "shot": "mcp-garden.png" },
    ]}));
    assert_ne!(v["scene"], "sc_start", "through the door: {v}");
    assert_eq!(shots.len(), 1);
    let (look, screen) = c.ok("play_look", json!({ "session": session }));
    assert_eq!(look["scene"], v["scene"]);
    assert_eq!(screen[0], shots[0], "nothing ran between the shot and the look");
    let (v, _, failed) = c.call("play_step", json!({ "session": session, "steps": [{ "until": "engine.scene == start", "within": 10 }] }));
    assert!(failed && v["failed"]["step"] == 1, "{v}");
    c.ok("play_stop", json!({ "session": session }));
    let (v, _, failed) = c.call("play_look", json!({ "session": session }));
    assert!(failed && v["error"].as_str().unwrap().contains("play_start"));

    // And in one go.
    let (v, shots) = c.ok("play", json!({ "dir": d, "steps": [{ "wait": 10 }, { "shot": "mcp-start.png" }] }));
    assert_eq!(v["bios"], "open", "the default");
    assert_eq!(v["frames"], 10);
    assert_eq!(png_size(&shots[0]), (200, 160));
    let _ = std::fs::remove_dir_all(&root);
    for f in ["mcp-garden.png", "mcp-start.png"] {
        let _ = std::fs::remove_file(std::env::temp_dir().join("gcs-play").join(f));
    }
}
