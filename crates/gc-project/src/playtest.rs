//! Headless play (phase 32, milestone 3; `docs/headless.md`, (d)): a project built and run in
//! the emulator with no window, driven by an input script, the way an agent checks that a door
//! opens or a coin counts. The console is Play's (`play.rs`): the user's BIOS dumps when
//! they're found, otherwise the open BIOS, and frame 0 is the game's first under either.
//!
//! An input script is a JSON list of steps, run in order:
//!
//! | Step | What |
//! |---|---|
//! | `{"wait": 60}` | run 60 frames, nothing pressed |
//! | `{"hold": ["right", "a"], "frames": 40}` | hold buttons for 40 frames, then let go |
//! | `{"press": "a"}` | a press: held 4 frames, let go for 4 (`press` takes a list too) |
//! | `{"tap": [96, 72]}` | the stylus on a pixel for 4 frames, then lifted for 4 |
//! | `{"until": "talks >= 1", "within": 600}` | run until the expression holds; the run fails if `within` frames pass first |
//! | `{"hold": ["right"], "until": "engine.scene == garden", "within": 400}` | hold buttons until the expression holds, then let go |
//! | `{"shot": "door.png"}` | a screenshot, 200x160 PNG |
//! | `{"watch": ["talks", "scene"]}` | the variables' values now (all of the game's with `[]`) |
//! | `{"actors": true}` | where the player and the scene's actors are now |
//!
//! Buttons: `up`, `down`, `left`, `right`, `a`, `b`, `c`, `d`, `pause`, `menu`. Expressions are
//! the editor's (`expr.rs`): the game's variables and constants by name, `engine.scene`
//! against a scene's name, and `player.x` and `player.y`.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::expr::{self, Place, Scope};
use crate::model;
use crate::play::{self, BiosChoice, Console, Watched};
use crate::project::Project;

/// Frames a press or a tap is held, and then let go.
pub const PRESS_FRAMES: u32 = 4;

/// How a run goes.
#[derive(Clone, Debug)]
pub struct Options {
    pub bios: BiosChoice,
    /// Catch the script trace (its last lines come back).
    pub trace: bool,
    /// Where a shot's relative file name goes.
    pub dir: PathBuf,
}

impl Default for Options {
    fn default() -> Self {
        Options { bios: BiosChoice::find(None), trace: false, dir: PathBuf::from(".") }
    }
}

/// A button's bit, by name.
pub fn button(name: &str) -> Result<u16, String> {
    use gc_core::button as b;
    Ok(match name.to_ascii_lowercase().as_str() {
        "up" => b::UP,
        "down" => b::DOWN,
        "left" => b::LEFT,
        "right" => b::RIGHT,
        "a" => b::A,
        "b" => b::B,
        "c" => b::C,
        "d" => b::D,
        "pause" => b::PAUSE,
        "menu" => b::MENU,
        n => return Err(format!("there's no button \"{n}\": up, down, left, right, a, b, c, d, pause or menu")),
    })
}

fn buttons(v: &Value) -> Result<u16, String> {
    match v {
        Value::String(s) => button(s),
        Value::Array(a) => a.iter().try_fold(0, |m, b| Ok(m | button(b.as_str().ok_or("buttons are names")?)?)),
        _ => Err("buttons are a name or a list of names".into()),
    }
}

/// A run in progress: the console, and what the build says is where.
struct Run {
    c: Console,
    p: Project,
    map: Value,
    frame: u32,
    shots: Vec<Value>,
    watches: Vec<Value>,
    places: Vec<Value>,
}

impl Run {
    fn frames(&mut self, n: u32, held: u16) {
        for _ in 0..n {
            self.c.step(held);
            self.frame += 1;
        }
    }

    fn var(&self, id: &str) -> Option<i64> {
        let here = self.c.scene_playing();
        let w: &Watched = self.c.watch.iter().find(|w| w.id == id && (w.scene.is_none() || w.scene.as_deref() == here))?;
        Some(self.c.read(w) as i64)
    }

    /// The game's variables (and the playing scene's) by name.
    fn values(&self, names: &[String]) -> Map<String, Value> {
        let here = self.c.scene_playing();
        let mut out = Map::new();
        for w in self.c.watch.iter().filter(|w| w.actor.is_none() && (w.scene.is_none() || w.scene.as_deref() == here)) {
            if names.is_empty() || names.iter().any(|n| n == &w.name || n == &w.id) {
                out.insert(w.name.clone(), self.c.read(w).into());
            }
        }
        if names.is_empty() || names.iter().any(|n| n == "scene") {
            out.insert("scene".into(), here.map_or(Value::Null, |s| s.into()));
        }
        out
    }

    /// Where actor slot `slot` is: its feet, as the project places actors (its hitbox's top
    /// left in RAM, less the sprite's hitbox offset), or None when the slot is empty.
    fn place(&self, slot: u16, sprite: Option<&str>) -> Option<(i64, i64)> {
        use gc_studio::engine::ram::{ACTOR_SIZE, ACTORS};
        let rec = ACTORS + ACTOR_SIZE * slot;
        if self.c.sys.peek(rec) & 1 == 0 {
            return None;
        }
        // A_X and A_Y (low bytes), A_XH and A_YH (A_EXT + 25, 26): engine/ram.s.
        let x = i64::from(self.c.sys.peek(rec + 0x800 + 25)) << 8 | i64::from(self.c.sys.peek(rec + 2));
        let y = i64::from(self.c.sys.peek(rec + 0x800 + 26)) << 8 | i64::from(self.c.sys.peek(rec + 4));
        let hb = sprite.and_then(|s| model::sprites(&self.p).into_iter().find(|v| v["id"] == s)).map(|v| v["hitbox"].clone()).unwrap_or_default();
        Some((x - hb["x"].as_i64().unwrap_or(0), y - hb["y"].as_i64().unwrap_or(0)))
    }

    fn player(&self) -> Option<(i64, i64)> {
        let pj = model::project_json(&self.p);
        self.place(0, pj["player"]["sprite"].as_str())
    }

    /// The player and the playing scene's actors that are there.
    fn actors(&self) -> Value {
        let mut out = vec![];
        if let Some((x, y)) = self.player() {
            out.push(json!({ "id": "$player", "name": "player", "x": x, "y": y }));
        }
        let Some(sid) = self.c.scene_playing() else { return json!(out) };
        let scene = model::scene_by_id(&self.p, sid).map(|s| s.scene).unwrap_or_default();
        for (k, id) in self.map["actors"][sid].as_array().into_iter().flatten().enumerate() {
            let id = id.as_str().unwrap_or("");
            let a = &scene["actors"][id];
            if let Some((x, y)) = self.place(k as u16 + 1, a["sprite"].as_str()) {
                out.push(json!({ "id": id, "name": a["name"], "x": x, "y": y }));
            }
        }
        json!(out)
    }

    /// An expression's value now (the trees `expr::parse` makes).
    fn eval(&self, v: &Value) -> Result<i64, String> {
        let num = |v: &Value| self.eval(v);
        if let Some(n) = v.as_i64() {
            return Ok(n);
        }
        if let Some(id) = v["var"].as_str() {
            return self.var(id).ok_or_else(|| format!("{id} isn't in RAM now (another scene's variable?)"));
        }
        if let Some(id) = v["const"].as_str() {
            if let Some(w) = self.scene_word(id) {
                return Ok(w);
            }
            return Ok(model::project_json(&self.p)["constants"][id]["value"].as_i64().unwrap_or(0));
        }
        if v["engine"] == "scene" {
            return Ok(self.c.scene_playing().and_then(|s| self.scene_word(s)).unwrap_or(-1));
        }
        if v["actor"] == "$player" {
            let (x, y) = self.player().ok_or("the player isn't there")?;
            return match v["prop"].as_str() {
                Some("x") => Ok(x),
                Some("y") => Ok(y),
                p => Err(format!("play until reads player.x and player.y, not player.{}", p.unwrap_or("?"))),
            };
        }
        let Some(op) = v["op"].as_str() else { return Err(format!("play until can't read {v} yet")) };
        let a: Vec<i64> = v["args"].as_array().into_iter().flatten().map(num).collect::<Result<_, _>>()?;
        let x = |i: usize| a.get(i).copied().unwrap_or(0);
        let b = |t: bool| i64::from(t);
        Ok(match op {
            "+" => x(0) + x(1),
            "-" => x(0) - x(1),
            "*" => x(0) * x(1),
            "/" if x(1) != 0 => x(0) / x(1),
            "%" if x(1) != 0 => x(0) % x(1),
            "/" | "%" => 0,
            "==" => b(x(0) == x(1)),
            "!=" => b(x(0) != x(1)),
            "<" => b(x(0) < x(1)),
            "<=" => b(x(0) <= x(1)),
            ">" => b(x(0) > x(1)),
            ">=" => b(x(0) >= x(1)),
            "and" => b(x(0) != 0 && x(1) != 0),
            "or" => b(x(0) != 0 || x(1) != 0),
            "not" => b(x(0) == 0),
            "neg" => -x(0),
            "min" => x(0).min(x(1)),
            "max" => x(0).max(x(1)),
            "abs" => x(0).abs(),
            o => return Err(format!("play until can't do \"{o}\"")),
        })
    }

    /// A scene's word in `playing` (how `engine.scene` tells scenes apart).
    fn scene_word(&self, id: &str) -> Option<i64> {
        self.c.playing.as_ref()?.scenes.iter().find(|(_, s)| s == id).map(|(w, _)| i64::from(*w))
    }

    fn step(&mut self, s: &Value, opts: &Options) -> Result<(), String> {
        let o = s.as_object().ok_or("a step is an object")?;
        if let Some(n) = o.get("wait") {
            self.frames(n.as_u64().ok_or("wait is a number of frames")? as u32, 0);
        } else if let Some(b) = o.get("hold")
            && !o.contains_key("until")
        {
            let n = o.get("frames").and_then(Value::as_u64).ok_or("hold needs frames, or an until")? as u32;
            self.frames(n, buttons(b)?);
        } else if let Some(b) = o.get("press") {
            self.frames(PRESS_FRAMES, buttons(b)?);
            self.frames(PRESS_FRAMES, 0);
        } else if let Some(t) = o.get("tap") {
            let xy: Vec<u32> = t.as_array().into_iter().flatten().filter_map(|v| v.as_u64().map(|n| n as u32)).collect();
            let [x, y] = xy[..] else { return Err("tap is a pixel, [x, y]".into()) };
            if x >= 200 || y >= 160 {
                return Err("tap is on the 200x160 screen".into());
            }
            self.c.sys.input_mut().set_stylus_pixel(x, y);
            self.frames(PRESS_FRAMES, 0);
            self.c.sys.input_mut().stylus = None;
            self.frames(PRESS_FRAMES, 0);
        } else if let Some(text) = o.get("until") {
            let text = text.as_str().ok_or("until is an expression, as text")?;
            let tree = expr::parse(text, &Scope::new(&self.p, &Place::default())).map_err(|e| format!("\"{text}\": {e}"))?;
            let within = o.get("within").and_then(Value::as_u64).unwrap_or(600) as u32;
            // Held while waiting (walk right until in the garden), let go once it holds.
            let held = match o.get("hold") {
                Some(b) => buttons(b)?,
                None => 0,
            };
            for _ in 0..=within {
                if self.eval(&tree)? != 0 {
                    return Ok(());
                }
                self.frames(1, held);
            }
            return Err(format!("\"{text}\" didn't hold within {within} frames"));
        } else if let Some(f) = o.get("shot") {
            let f = f.as_str().ok_or("shot is a file name")?;
            let path = if Path::new(f).is_absolute() { PathBuf::from(f) } else { opts.dir.join(f) };
            if let Some(d) = path.parent() {
                std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
            }
            std::fs::write(&path, self.c.screenshot()).map_err(|e| format!("{}: {e}", path.display()))?;
            self.shots.push(json!({ "file": path.to_string_lossy(), "frame": self.frame }));
        } else if let Some(names) = o.get("watch") {
            let names: Vec<String> = names.as_array().ok_or("watch is a list of names")?.iter().filter_map(|n| n.as_str().map(str::to_owned)).collect();
            self.watches.push(json!({ "frame": self.frame, "values": self.values(&names) }));
        } else if o.contains_key("actors") {
            self.places.push(json!({ "frame": self.frame, "scene": self.c.scene_playing(), "actors": self.actors() }));
        } else {
            return Err(format!("there's no step {s}: wait, hold, press, tap, until, shot, watch or actors"));
        }
        Ok(())
    }
}

/// A game playing headless, kept between calls (MCP's play sessions): steps run on it one at
/// a time, and it can be looked at whenever.
pub struct Session {
    run: Run,
    opts: Options,
}

impl Session {
    /// Build `p` and start it: the console booted and the game at its first frame. The
    /// build's errors are an `Err`.
    pub fn start(p: &Project, opts: &Options) -> Result<Session, String> {
        let b = gc_studio::build(&p.mem_files()).map_err(|f| {
            let msgs: Vec<String> = f.errors.iter().map(|d| format!("{}: {}", d.file, d.message)).collect();
            format!("it doesn't build: {}", msgs.join("; "))
        })?;
        let mut c = Console::new(&opts.bios, &b.rom)?;
        c.watch = play::watch_list(&b.map, p);
        c.playing = play::playing(&b.map);
        c.trace = play::trace(&b.map).map(|mut t| {
            t.on = opts.trace;
            t
        });
        while !c.launched() {
            c.launch_step();
        }
        let map: Value = serde_json::from_str(&b.map).unwrap_or_default();
        let run = Run { c, p: p.clone(), map, frame: 0, shots: vec![], watches: vec![], places: vec![] };
        Ok(Session { run, opts: opts.clone() })
    }

    /// Run one step (see the module's table).
    pub fn step(&mut self, s: &Value) -> Result<(), String> {
        self.run.step(s, &self.opts)
    }

    /// The screen now, as a PNG.
    pub fn screen(&self) -> Vec<u8> {
        self.run.c.screenshot()
    }

    /// What the run found so far, as JSON (`play`'s answer, without `ok` and `failed`).
    pub fn report(&self) -> Value {
        let run = &self.run;
        let trace: Vec<Value> = run.c.trace.as_ref().filter(|t| t.on).map_or(vec![], |t| {
            t.log.iter().rev().take(40).rev().map(|l| json!({ "frame": l.frame.saturating_sub(run.c.frames - run.frame), "thread": l.thread, "events": l.events })).collect()
        });
        json!({
            "bios": if self.opts.bios == BiosChoice::Open { "open" } else { "dumps" },
            "frames": run.frame,
            "scene": run.c.scene_playing(),
            "variables": run.values(&[]),
            "actors": run.actors(),
            "shots": run.shots,
            "watches": run.watches,
            "places": run.places,
            "trace": trace,
        })
    }
}

/// Build `p` and play it headless through `steps`: what happened, as JSON. `ok` is false when
/// a step failed (an `until` that never held), with the step and why; the build's errors are an
/// `Err`, as is a script that isn't one.
pub fn play(p: &Project, steps: &[Value], opts: &Options) -> Result<Value, String> {
    let mut s = Session::start(p, opts)?;
    let mut failed = Value::Null;
    for (i, st) in steps.iter().enumerate() {
        if let Err(e) = s.step(st) {
            failed = json!({ "step": i + 1, "what": st, "why": e });
            break;
        }
    }
    let mut r = s.report();
    r["ok"] = failed.is_null().into();
    r["failed"] = failed;
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops;
    use crate::template::blank_project;

    fn open() -> Options {
        Options { bios: BiosChoice::Open, trace: false, dir: std::env::temp_dir() }
    }

    #[test]
    fn the_player_stands_where_the_game_starts_it_and_walks() {
        let p = blank_project("T");
        let pj = model::project_json(&p);
        let (sx, sy) = (pj["start"]["x"].as_i64().unwrap(), pj["start"]["y"].as_i64().unwrap());
        let r = play(&p, &[json!({ "actors": true }), json!({ "hold": ["right"], "frames": 30 }), json!({ "actors": true })], &open()).unwrap();
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["scene"], "sc_start");
        let first = &r["places"][0]["actors"][0];
        assert_eq!((first["x"].as_i64().unwrap(), first["y"].as_i64().unwrap()), (sx, sy), "at the start: {first}");
        let later = &r["places"][1]["actors"][0];
        assert!(later["x"].as_i64().unwrap() > sx + 10, "walked right: {later}");
        assert_eq!(later["y"].as_i64().unwrap(), sy);
        assert_eq!(r["frames"], 30);
    }

    /// Talking to a character who counts: `until` sees the count, `watch` reads it, and an
    /// `until` that can't hold fails the run, saying which step.
    #[test]
    fn until_and_watch_follow_the_game() {
        let p = blank_project("T");
        let (p, _) = ops::apply(&p, "add-variable", &json!({ "name": "talks" })).unwrap();
        let start = model::project_json(&p)["start"].clone();
        let (x, y) = (start["x"].as_i64().unwrap() + 20, start["y"].as_i64().unwrap());
        let (p, made) = ops::apply(&p, "add-actor", &json!({ "scene": "Start", "sprite": "Old man", "x": x, "y": y, "direction": "left" })).unwrap();
        let a = made["actor"].as_str().unwrap().to_owned();
        let (p, _) = ops::apply(&p, "set-script", &json!({ "scene": "Start", "actor": a, "slot": "interact", "events": [
            { "type": "var.add", "var": "v_1", "value": 1 }
        ]})).unwrap();
        assert!(model::project_json(&p)["variables"]["v_1"]["name"] == "talks");
        let steps = [
            // Up against him (actors are solid), facing him.
            json!({ "hold": ["right"], "frames": 20 }),
            json!({ "press": "a" }),
            json!({ "until": "talks >= 1", "within": 60 }),
            json!({ "watch": ["talks"] }),
            json!({ "actors": true }),
            json!({ "until": "talks >= 5", "within": 30 }),
        ];
        let r = play(&p, &steps, &open()).unwrap();
        assert_eq!(r["watches"][0]["values"]["talks"], 1, "{r}");
        assert!(r["places"][0]["actors"].as_array().unwrap().iter().any(|v| v["id"] == a.as_str() && v["x"] == x && v["y"] == y), "{}", r["places"]);
        assert_eq!(r["ok"], false);
        assert_eq!(r["failed"]["step"], 6);
        assert!(r["failed"]["why"].as_str().unwrap().contains("within 30 frames"));
    }

    #[test]
    fn a_door_takes_the_player_to_the_other_scene() {
        let p = blank_project("T");
        let (p, _) = ops::apply(&p, "add-scene", &json!({ "name": "Garden" })).unwrap();
        let (p, _) = ops::apply(&p, "add-door", &json!({ "scene": "Start", "to": "Garden" })).unwrap();
        // The blank room's door is in its right wall, level with the start.
        let r = play(&p, &[json!({ "hold": ["right"], "frames": 240 }), json!({ "until": "engine.scene == garden", "within": 120 }), json!({ "shot": "gc-playtest-garden.png" })], &open()).unwrap();
        assert_eq!(r["ok"], true, "{r}");
        // Held only until through: the player stands where the door brings them.
        let held = play(&p, &[json!({ "hold": ["right"], "until": "engine.scene == garden", "within": 400 }), json!({ "wait": 4 }), json!({ "actors": true })], &open()).unwrap();
        assert_eq!(held["ok"], true, "{held}");
        assert!(held["frames"].as_u64().unwrap() < 240, "{held}");
        assert!(held["places"][0]["actors"][0]["x"].as_i64().unwrap() < 40, "just inside the door back, on the left: {held}");
        assert_eq!(r["scene"], json!(model::scenes(&p).iter().find(|s| s.name() == "Garden").unwrap().id()));
        let shot = r["shots"][0]["file"].as_str().unwrap();
        assert_eq!(model::png_size(&std::fs::read(shot).unwrap()), Some((200, 160)));
        let _ = std::fs::remove_file(shot);
    }

    /// The same walk under the console's own BIOS, when its dumps are found: frame 0 is the
    /// game's first under either, so a script means the same.
    #[test]
    fn the_consoles_bios_plays_the_same_script() {
        let BiosChoice::Dumps(dir) = BiosChoice::find(None) else {
            eprintln!("note: no BIOS dumps found (GC_ROM_DIR); the open BIOS's run stands alone");
            return;
        };
        let p = blank_project("T");
        let steps = [json!({ "hold": ["right"], "frames": 30 }), json!({ "actors": true })];
        let dumps = play(&p, &steps, &Options { bios: BiosChoice::Dumps(dir), ..open() }).unwrap();
        let open = play(&p, &steps, &open()).unwrap();
        assert_eq!(dumps["bios"], "dumps");
        assert_eq!(dumps["places"][0]["actors"][0], open["places"][0]["actors"][0], "the player in the same place");
    }

    #[test]
    fn mistakes_in_a_script_say_what_they_are() {
        let p = blank_project("T");
        let r = play(&p, &[json!({ "press": "x" })], &open()).unwrap();
        assert!(r["failed"]["why"].as_str().unwrap().contains("no button \"x\""));
        let r = play(&p, &[json!({ "jump": 1 })], &open()).unwrap();
        assert!(r["failed"]["why"].as_str().unwrap().contains("wait, hold"));
        let r = play(&p, &[json!({ "hold": ["right"] })], &open()).unwrap();
        assert!(r["failed"]["why"].as_str().unwrap().contains("hold needs frames"));
        let r = play(&p, &[json!({ "until": "gold > 1" })], &open()).unwrap();
        assert!(r["failed"]["why"].as_str().unwrap().contains("gold"));
        let broken = model::update_project_json(&p, |j| j["player"]["sprite"] = "sp_no".into());
        assert!(play(&broken, &[], &open()).unwrap_err().contains("doesn't build"));
    }
}
