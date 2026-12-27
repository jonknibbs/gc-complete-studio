//! A CPU budget (phase 34, docs/cpu-budget.md): about how much of each frame a scene takes
//! while it is busy, and what takes it. The figures are the emulator's, measured by
//! `tests/cpu_budget.rs`, which holds the estimate to them.
//!
//! "Busy" is the scene as it is played: the player walking, every actor that fits on the
//! screen at once on it and moving as it does, every scenery picture in use, its emitters and
//! weather going and its biggest burst in the air, music on, and the scripts that run every tick
//! running. It leaves out what comes and goes: a recording
//! playing (`SAMPLE`), an effect, a HUD's values changing.

use crate::engine::FRAME_CYCLES;
use crate::hud::SceneHud;
use crate::json::Value;
use crate::particles::{Load, PA_MAX};
use crate::project::{MoveKind, Project, Scene, SceneKind, Script};

/// The share of a frame, in percent, past which a scene may slow down: a picture that isn't
/// done by the next vblank waits for the one after, and the average hides the frames with two
/// ticks in them. `cpuLimit` in project.json changes it.
pub const LIMIT_PERCENT: usize = 60;

/// Drawing an actor and putting back what it covered: each, and for each of its pixels.
const ACTOR: usize = 2_770;
const PIXEL: usize = 2;
/// What an actor saves in a scene drawn in slot order (platformers and shoot-'em-ups).
const UNSORTED: usize = 540;
/// An actor off the screen, standing.
const AWAY: usize = 1_000;
/// The camera moving, and what an actor on the screen saves while it does.
const SCROLL: usize = 5_500;
const SCROLL_ACTOR: usize = 500;
/// What an actor that walks by itself adds in a platformer: it falls too.
const FALLS: usize = 4_100;
/// Looking for the player (`notice`).
const NOTICE: usize = 1_830;
/// A trigger, with the player walking.
const TRIGGER: usize = 480;
/// A picture of scenery in front, over an actor.
const FRONT: usize = 830;
/// A HUD with nothing changing.
const HUD: usize = 1_500;
/// Music playing.
const MUSIC: usize = 2_500;
/// A script that runs every tick: itself, and each event of it.
const THREAD: usize = 720;
const EVENT: usize = 1_500;
/// Print text, every tick (its line drawn again).
const PRINT: usize = 16_300;
/// Printed text (a scene's name) with a character over its row: the row is drawn again.
const PRINTED: usize = 9_300;
/// Something launched, in the air: over drawing it.
const FLIES: usize = 1_400;
/// The most a thread's events take a tick: it runs 100 instructions, then waits its turn.
const THREAD_MOST: usize = 36_000;
/// A recording playing, on top of the scene.
pub const SAMPLE: usize = 32_000;

/// One thing a scene spends time on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// What it is, for people: "3 actors that patrol", "The camera moving".
    pub what: String,
    pub cycles: usize,
}

/// A scene's estimate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneCost {
    /// The scene's id, name and file.
    pub scene: String,
    pub name: String,
    pub file: String,
    /// Cycles a frame while it's busy, the sum of `parts`.
    pub cycles: usize,
    /// The dearest first.
    pub parts: Vec<Part>,
    /// Its scripts play a recording: `SAMPLE` more while it plays.
    pub sample: bool,
}

impl SceneCost {
    /// The share of a frame, in percent.
    pub fn percent(&self) -> usize {
        percent(self.cycles)
    }
}

/// Cycles as a share of a frame, in percent.
pub fn percent(cycles: usize) -> usize {
    (cycles * 100 + FRAME_CYCLES / 2) / FRAME_CYCLES
}

fn plural(n: usize, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

/// What moving as `m` adds to standing, a frame.
fn moving(m: MoveKind) -> usize {
    match m {
        MoveKind::Static => 0,
        MoveKind::Wander => 1_660,
        // Chasing a player that walks: it turns and is stopped by the others.
        MoveKind::Follow => 5_200,
        MoveKind::Flee => 2_500,
        MoveKind::Patrol => 3_380,
        MoveKind::Path => 4_970,
        MoveKind::Fly | MoveKind::Zigzag => FLIES,
        MoveKind::Platform => 2_500,
    }
}

fn moves(m: MoveKind) -> (&'static str, &'static str) {
    match m {
        MoveKind::Static => ("actor that stands", "actors that stand"),
        MoveKind::Wander => ("actor that wanders", "actors that wander"),
        MoveKind::Follow => ("actor that follows the player", "actors that follow the player"),
        MoveKind::Flee => ("actor that runs away", "actors that run away"),
        MoveKind::Patrol => ("actor that patrols", "actors that patrol"),
        MoveKind::Path => ("actor on a path", "actors on paths"),
        MoveKind::Fly | MoveKind::Zigzag => ("actor that flies", "actors that fly"),
        MoveKind::Platform => ("moving platform", "moving platforms"),
    }
}

fn ty(e: &Value) -> &str {
    match e.get("type") {
        Some(Value::Str(s)) => s,
        _ => "",
    }
}

fn list<'v>(e: &'v Value, key: &str) -> &'v [Value] {
    match e.get(key) {
        Some(Value::Arr(a)) => a,
        _ => &[],
    }
}

/// The cycles a list of events takes to go through once, and the ticks it waits on the way
/// (the least, where an If or a choice has more than one way through; the dearest way).
fn once(events: &[Value]) -> (usize, usize) {
    let (mut cycles, mut ticks) = (0, 0);
    for e in events {
        match ty(e) {
            "comment" => {}
            _ if matches!(e.get("disabled"), Some(Value::Bool(true))) => {}
            "control.wait" => ticks += number(e.get("ticks")).unwrap_or(30).max(1),
            // It waits for the player, or for something to happen: not a cost every tick.
            "text.show" | "text.choice" | "text.number" | "control.menu" | "control.wait_until" | "actor.move_to" | "actor.wait_signal" | "input.wait" => ticks += 30,
            t => {
                cycles += if t == "text.print" { PRINT } else { EVENT };
                let ways: Vec<_> = ["then", "else", "body"].iter().map(|k| once(list(e, k))).collect();
                cycles += ways.iter().map(|w| w.0).max().unwrap_or(0);
                ticks += if t == "control.loop" { ways[2].1 } else { 0 };
            }
        }
    }
    (cycles, ticks)
}

fn number(v: Option<&Value>) -> Option<usize> {
    match v {
        Some(Value::Num(n)) if *n >= 0.0 => Some(*n as usize),
        _ => None,
    }
}

/// A script that starts over each time it ends, a frame.
fn every_tick(events: &[Value]) -> usize {
    let (cycles, ticks) = once(events);
    THREAD + (cycles / ticks.max(1)).min(THREAD_MOST)
}

/// The loops of a script that never end (Repeat with no count), a frame.
fn endless(events: &[Value]) -> usize {
    events
        .iter()
        .map(|e| {
            if ty(e) == "control.loop" && e.get("count").is_none() {
                every_tick(list(e, "body"))
            } else {
                ["then", "else", "body"].iter().map(|k| endless(list(e, k))).max().unwrap_or(0)
            }
        })
        .max()
        .unwrap_or(0)
}

fn events(s: &Option<Script>) -> &[Value] {
    match s {
        Some(Script { events: Value::Arr(a), .. }) => a,
        _ => &[],
    }
}

/// An actor or animated area: where it is, how it moves and what it takes.
struct Thing {
    x: i32,
    y: i32,
    movement: MoveKind,
    area: bool,
    logic: usize,
    draw: usize,
}

/// The most cycles a frame scene `s` is estimated to take while it's busy. `size` is the
/// scene's in pixels, `fronts` its pictures of scenery in front, `load` its particles.
pub fn scene(p: &Project, s: &Scene, size: (usize, usize), fronts: usize, load: &Load) -> SceneCost {
    let sorted = matches!(s.kind, SceneKind::TopDown | SceneKind::PointClick);
    let pixels = |id: &str| {
        let Some(sp) = p.sprites.iter().find(|x| x.id == id) else { return 256 };
        let rects = sp.anims.iter().flat_map(|a| a.facings.values().flatten()).filter_map(|f| f.rect);
        rects.map(|r| (r.2 * r.3) as usize).max().unwrap_or((sp.hitbox.2 * sp.hitbox.3).max(64) as usize)
    };
    let draw = |id: &str| (ACTOR + PIXEL * pixels(id)).saturating_sub(if sorted { 0 } else { UNSORTED });
    let mut things = vec![];
    let mut scripts = 0;
    for a in &s.actors {
        let notices = a.notice.map_or(0, |n| NOTICE + moving(n.movement).saturating_sub(moving(a.movement)));
        scripts += a.update.as_ref().map_or(0, |_| every_tick(events(&a.update))) + endless(events(&a.init));
        let falls = s.kind == SceneKind::Platformer && (a.movement.walks() || a.notice.is_some_and(|n| n.movement.walks()));
        let logic = moving(a.movement) + notices + if falls { FALLS } else { 0 };
        things.push(Thing { x: a.x, y: a.y, movement: a.movement, area: false, logic, draw: if a.visible { draw(&a.sprite) } else { 0 } });
    }
    for a in &s.areas {
        things.push(Thing { x: a.x, y: a.y, movement: MoveKind::Static, area: true, logic: 0, draw: draw(&a.sprite) });
    }
    for o in p.objects.iter().filter(|o| o.scene == s.id) {
        things.push(Thing { x: o.x, y: o.y, movement: MoveKind::Static, area: false, logic: 0, draw: draw(&o.sprite) });
    }
    // The screen with the most to draw: its left edge at some thing, its top at some other.
    let (sw, sh) = (200, 160);
    let (mut best, mut seen) = (0, vec![false; things.len()]);
    for l in things.iter().map(|t| t.x) {
        for t in things.iter().map(|t| t.y) {
            let on: Vec<bool> = things.iter().map(|a| (l..l + sw).contains(&a.x) && (t..t + sh).contains(&a.y)).collect();
            let sum = things.iter().zip(&on).filter(|a| *a.1).map(|a| a.0.draw).sum();
            if sum > best {
                (best, seen) = (sum, on);
            }
        }
    }
    let mut parts = vec![];
    let mut add = |what: String, cycles: usize| {
        if cycles > 0 {
            parts.push(Part { what, cycles });
        }
    };
    let base = match s.kind {
        SceneKind::PointClick => 6_700,
        SceneKind::TopDown => 13_100,
        SceneKind::Platformer => 16_200,
        SceneKind::Shmup => 12_700,
    };
    add(if s.kind == SceneKind::PointClick { "The engine".into() } else { "The engine, with the player moving".into() }, base);
    let scrolls = s.kind != SceneKind::PointClick && (size.0 > 200 || size.1 > 160);
    if scrolls {
        add("The camera moving".into(), SCROLL);
    }
    // Alike together: how they move, or an area.
    let mut kinds: Vec<(MoveKind, bool, usize, usize)> = vec![];
    for (t, on) in things.iter().zip(&seen) {
        let cycles = t.logic + if *on { t.draw.saturating_sub(if scrolls { SCROLL_ACTOR } else { 0 }) } else { AWAY };
        match kinds.iter_mut().find(|k| (k.0, k.1) == (t.movement, t.area)) {
            Some(k) => (k.2, k.3) = (k.2 + 1, k.3 + cycles),
            None => kinds.push((t.movement, t.area, 1, cycles)),
        }
    }
    for (m, area, n, cycles) in kinds {
        let (one, more) = if area { ("animated area", "animated areas") } else { moves(m) };
        add(plural(n, one, more), cycles);
    }
    if s.kind == SceneKind::Shmup && p.shot.is_some() {
        add("The player's shots".into(), 2 * (ACTOR - UNSORTED + FLIES));
    }
    let shown = seen.iter().filter(|o| **o).count() + 1;
    add(plural(fronts, "picture in front of characters", "pictures in front of characters"), FRONT * fronts.min(shown));
    add(plural(load.particles().min(PA_MAX), "particle at once", "particles at once"), load.cycles());
    add(plural(s.triggers.len(), "trigger", "triggers"), if s.kind == SceneKind::PointClick { 0 } else { TRIGGER * s.triggers.len() });
    if s.update.is_some() {
        scripts += every_tick(events(&s.update));
    }
    scripts += endless(events(&s.init));
    add("Scripts that run every tick".into(), scripts);
    // What the scripts launch: about half of it in the air at once.
    let (mut launched, mut printed) = (vec![], vec![]);
    for sc in s.scripts() {
        crate::events_of(&sc.events, "actor.launch", &mut launched);
        crate::events_of(&sc.events, "text.print", &mut printed);
    }
    let shots = launched.len().div_ceil(2);
    let one = launched.iter().map(|e| if let Some(Value::Str(id)) = e.get("sprite") { draw(id) } else { ACTOR }).max().unwrap_or(0) + FLIES;
    add(plural(shots, "thing launched", "things launched"), if shots > 0 { shots * one } else { 0 });
    if s.show_name.is_some() || !printed.is_empty() && scripts < PRINT {
        add("Text printed on the scene".into(), PRINTED);
    }
    let hud = match &s.hud {
        SceneHud::Own(_) => true,
        SceneHud::Game => p.hud.as_ref().is_some_and(|h| h.scenes.is_empty() || h.scenes.contains(&s.kind)),
        SceneHud::None => false,
    };
    add("The HUD".into(), if hud { HUD } else { 0 });
    add("Music".into(), if p.sounds.iter().any(|x| x.effect.is_none()) { MUSIC } else { 0 });
    parts.sort_by_key(|p| std::cmp::Reverse(p.cycles));
    let mut played = vec![];
    for sc in s.scripts() {
        crate::events_of(&sc.events, "sound.effect", &mut played);
    }
    let sample = played.iter().any(|e| matches!(e.get("sound"), Some(Value::Str(id)) if p.sounds.iter().any(|x| x.id == *id && x.sample.is_some())));
    SceneCost { scene: s.id.clone(), name: s.name.clone(), file: s.file.clone(), cycles: parts.iter().map(|p| p.cycles).sum(), parts, sample }
}

/// "The HUD" as it stands inside a sentence.
fn lower(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect())
}

/// The warning for a scene past `limit` percent, naming the dearest things after the engine.
pub fn warning(c: &SceneCost, limit: usize) -> Option<String> {
    if c.percent() <= limit {
        return None;
    }
    let dear: Vec<String> =
        c.parts.iter().filter(|p| !p.what.starts_with("The engine")).take(3).map(|p| format!("{} ({}%)", lower(&p.what), percent(p.cycles))).collect();
    Some(format!(
        "with everything going, about {}% of each frame is busy here: past about {limit}% the game may slow down, to 30 pictures a second. The most goes on {}. Fewer of them, or fewer on the screen at once, makes it quicker",
        c.percent(),
        dear.join(", ")
    ))
}
