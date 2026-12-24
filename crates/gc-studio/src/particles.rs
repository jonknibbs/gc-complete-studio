//! Particle effects (phase 24; docs/studio.md, Particles): the `particles/<name>.json` files,
//! the tables the engine's particle bank reads (engine/particles.s, `pa_fx` and `pa_frames`),
//! and the engine's particles worked out in Rust, step for step as the console does them, for
//! the editor's preview and the tests.

use crate::Files;
use crate::image::{Import, Pens};
use crate::project::{N, check_header, import, rect};

/// Particles at once (engine/ram.s PA_MAX).
pub const PA_MAX: usize = 16;
/// The particles' generator's seed at each scene's start (engine/ram.s PA_SEED).
pub const PA_SEED: u16 = 0xACE1;
/// The particle pool's RAM (engine/ram.s pa_pool), a record of P_SIZE bytes a particle.
pub const POOL: u16 = 0xF400;
pub const P_SIZE: u16 = 20;
/// Emitters at once (engine/ram.s EM_MAX), a record of EM_SIZE bytes each at pa_em.
pub const EM_MAX: usize = 4;
pub const EM_SIZE: u16 = 10;
/// The most frames the effects of a game have together (a frame is a byte in pa_fx), and the
/// most effects (EM_FX is one more than an effect's number).
pub const MAX_FRAMES: usize = 256;
pub const MAX_EFFECTS: usize = 254;
/// The particle bank's room for the engine's code (tests/layout.rs holds it to this); the
/// effects' tables have the rest.
pub const CODE_BYTES: usize = 2_560;
/// An effect's entry in pa_fx (PE_SIZE), and a frame's in pa_frames.
const FX_BYTES: usize = 25;
const FRAME_BYTES: usize = 8;

/// The 32 directions (0 up, clockwise): the speed across and down in 1/127ths
/// (engine/particles.s, pa_vx and pa_vy).
pub const VX: [i8; 32] = [
    0, 25, 49, 71, 90, 106, 117, 125, 127, 125, 117, 106, 90, 71, 49, 25, 0, -25, -49, -71, -90, -106, -117, -125,
    -127, -125, -117, -106, -90, -71, -49, -25,
];
pub const VY: [i8; 32] = [
    -127, -125, -117, -106, -90, -71, -49, -25, 0, 25, 49, 71, 90, 106, 117, 125, 127, 125, 117, 106, 90, 71, 49,
    25, 0, -25, -49, -71, -90, -106, -117, -125,
];

/// Where an effect's particles start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// The point, or the actor's middle.
    Point,
    /// Anywhere in a box this wide and high around it.
    Box(u8, u8),
    /// Anywhere along the top of the camera's view (weather), which they keep to: round from
    /// one side to the other as the camera moves, and gone below it.
    Top,
}

/// What a particle does at a wall (a solid cell of the scene's collision).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Walls {
    Pass = 0,
    Stop = 1,
    Bounce = 2,
}

/// A frame of an effect, centred on the particle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A picture up to 8x8, cut from the effect's `source`: x, y, w and h in a PNG.
    Rect(i32, i32, i32, i32),
    /// The same, a whole frame of an Aseprite file.
    SourceFrame(usize),
    /// A square of one shade (0 white to 3 black), 1-8 pixels, drawn by the engine.
    Square { shade: u8, size: u8 },
}

impl Effect {
    /// The box they start in: its top-left from the point (or the view's), and its size.
    pub fn start(&self) -> (i16, i16, u8, u8) {
        let (dx, dy) = (self.dx as i16, self.dy as i16);
        match self.from {
            From::Point => (dx, dy, 0, 0),
            From::Box(w, h) => (dx - (w / 2) as i16, dy - (h / 2) as i16, w, h),
            From::Top => (dx, dy, 200, 0),
        }
    }
}

/// A particle effect (`particles/<name>.json`).
#[derive(Debug, Clone)]
pub struct Effect {
    pub file: String,
    pub id: String,
    /// The image its picture frames are cut from, and how it's converted.
    pub source: Option<String>,
    pub import: Import,
    /// Particles a burst makes.
    pub burst: u8,
    /// An emitter's: ticks from a burst to the next, and its bursts in all (0: for ever).
    pub every: u8,
    pub count: u16,
    /// Where they start, moved by dx and dy.
    pub from: From,
    pub dx: i8,
    pub dy: i8,
    /// 0-31 (0 up, 8 right), and the directions either side picked from (0-32).
    pub direction: u8,
    pub spread: u8,
    /// The slowest and fastest speeds, 8.8 pixels a tick.
    pub speed: (u16, u16),
    /// Added to the speed down each tick, 8.8.
    pub gravity: i16,
    /// 0: none, else the speed loses itself >> drag each tick.
    pub drag: u8,
    /// The shortest and longest lives, in ticks.
    pub life: (u8, u8),
    pub walls: Walls,
    /// Drawn behind the actors, not above them.
    pub behind: bool,
    /// Moves while the game is paused or the text box is open.
    pub run: bool,
    pub frames: Vec<Shape>,
    /// Ticks each frame shows.
    pub ticks: u8,
}

fn fixed(n: &N, lo: f64, hi: f64) -> Result<i32, String> {
    let v = n.num()?;
    if !(lo..=hi).contains(&v) {
        return Err(n.err(format!("{v} is outside {lo}..{hi}")));
    }
    Ok((v * 256.0).round() as i32)
}

/// A number, or a range `[least, most]`.
fn range<T>(n: &N, one: impl Fn(&N) -> Result<T, String>) -> Result<(T, T), String>
where
    T: PartialOrd + Copy,
{
    match n.arr() {
        Ok(a) if a.len() == 2 => {
            let (lo, hi) = (one(&a[0])?, one(&a[1])?);
            if hi < lo {
                return Err(n.err("the second number is the larger"));
            }
            Ok((lo, hi))
        }
        Ok(_) => Err(n.err("a range is two numbers, [least, most]")),
        Err(_) => {
            let v = one(n)?;
            Ok((v, v))
        }
    }
}

/// A picture frame: `rect` in a PNG, or `sourceFrame` in an Aseprite file, as a sprite's.
fn picture(f: &N, source: Option<&str>) -> Result<Shape, String> {
    if f.get("shade").is_some() || f.get("size").is_some() {
        return Err(f.err("a frame is a square (shade and size) or a picture, not both"));
    }
    let Some(source) = source else {
        return Err(f.err("a picture needs the image it is cut from (the effect's \"source\")"));
    };
    let aseprite = source.ends_with(".aseprite") || source.ends_with(".ase");
    match (f.get("rect"), f.opt_int_in("sourceFrame", 0, 65535)?) {
        (Some(r), None) if !aseprite => {
            let (x, y, w, h) = rect(&r)?;
            if w > 8 || h > 8 {
                return Err(r.err(format!("{w}x{h}: a particle is at most 8x8")));
            }
            Ok(Shape::Rect(x, y, w, h))
        }
        (None, Some(n)) if aseprite => Ok(Shape::SourceFrame(n as usize)),
        _ => Err(f.err("use \"sourceFrame\" with an Aseprite source and \"rect\" with a PNG")),
    }
}

/// Load a `particles/<name>.json` file (format `gcs-particles`).
pub fn load(file: &str, n: &N) -> Result<Effect, String> {
    check_header(n, "gcs-particles")?;
    let source = n.opt_str("source")?.map(str::to_owned);
    let shape = n.req("shape")?;
    let frames = shape
        .req("frames")?
        .arr()?
        .iter()
        .map(|f| {
            if f.get("rect").is_some() || f.get("sourceFrame").is_some() {
                return picture(f, source.as_deref());
            }
            let shade = f.req("shade")?.int_in(0, 3)? as u8;
            let size = f.req("size")?.int_in(1, 8)? as u8;
            Ok(Shape::Square { shade, size })
        })
        .collect::<Result<Vec<_>, String>>()?;
    if frames.is_empty() {
        return Err(shape.err("an effect has a frame at least"));
    }
    let (from, dx, dy) = match n.get("start") {
        Some(f) => {
            let side = |k: &str| f.opt_int_in(k, 1, 255);
            let kind = f.opt_str("kind")?.unwrap_or("point");
            let (w, h) = (side("w")?, side("h")?);
            if kind != "box" && (w.is_some() || h.is_some()) {
                return Err(f.err("w and h are a box's (\"kind\": \"box\")"));
            }
            let from = match kind {
                "point" => From::Point,
                "box" => From::Box(w.unwrap_or(16) as u8, h.unwrap_or(16) as u8),
                "top" => From::Top,
                k => return Err(f.err(format!("kind \"{k}\" is point, box or top"))),
            };
            (from, f.opt_int_in("dx", -128, 127)?.unwrap_or(0) as i8, f.opt_int_in("dy", -128, 127)?.unwrap_or(0) as i8)
        }
        None => (From::Point, 0, 0),
    };
    let speed = match n.get("speed") {
        Some(s) => range(&s, |x| fixed(x, 0.0, 16.0).map(|v| v as u16))?,
        None => (256, 256),
    };
    let life = match n.get("life") {
        Some(l) => range(&l, |x| x.int_in(1, 255).map(|v| v as u8))?,
        None => (20, 20),
    };
    let walls = match n.opt_str("walls")? {
        None | Some("pass") => Walls::Pass,
        Some("stop") => Walls::Stop,
        Some("bounce") => Walls::Bounce,
        Some(w) => return Err(n.err(format!("walls \"{w}\" is pass, stop or bounce"))),
    };
    let behind = match n.opt_str("layer")? {
        None | Some("above") => false,
        Some("behind") => true,
        Some(l) => return Err(n.err(format!("layer \"{l}\" is above or behind"))),
    };
    let run = match n.opt_str("paused")? {
        None | Some("freeze") => false,
        Some("run") => true,
        Some(p) => return Err(n.err(format!("paused \"{p}\" is freeze or run"))),
    };
    Ok(Effect {
        file: file.to_owned(),
        id: n.req("id")?.str()?.to_owned(),
        source,
        import: import(n)?,
        burst: n.opt_int_in("burst", 1, PA_MAX as i64)?.unwrap_or(1) as u8,
        every: n.opt_int_in("every", 1, 255)?.unwrap_or(10) as u8,
        count: n.opt_int_in("count", 0, 65535)?.unwrap_or(0) as u16,
        from,
        dx,
        dy,
        direction: n.opt_int_in("direction", 0, 31)?.unwrap_or(0) as u8,
        spread: n.opt_int_in("spread", 0, 32)?.unwrap_or(0) as u8,
        speed,
        gravity: match n.get("gravity") {
            Some(g) => fixed(&g, -4.0, 4.0)? as i16,
            None => 0,
        },
        drag: n.opt_int_in("drag", 0, 8)?.unwrap_or(0) as u8,
        life,
        walls,
        behind,
        run,
        frames,
        ticks: shape.opt_int_in("ticks", 1, 255)?.unwrap_or(4) as u8,
    })
}

impl Effect {
    /// Its frames' pictures, converted as a build converts them (None: a square).
    pub fn pictures(&self, files: &dyn Files) -> Result<Vec<Option<Pens>>, String> {
        let source = match &self.source {
            Some(s) if self.frames.iter().any(|f| !matches!(f, Shape::Square { .. })) => s,
            _ => return Ok(vec![None; self.frames.len()]),
        };
        let data = files.read(source).map_err(|e| format!("{source}: {e}"))?;
        let (px, size) = crate::source_pens(source, &data, &self.import).map_err(|e| format!("{source}: {e}"))?;
        let one = |(i, f): (usize, &Shape)| {
            let (x, y, w, h) = match (*f, size) {
                (Shape::Square { .. }, _) => return Ok(None),
                (Shape::Rect(x, y, w, h), _) => (x, y, w, h),
                (Shape::SourceFrame(n), Some((w, h, count))) if n < count => {
                    if w > 8 || h > 8 {
                        return Err(format!("{source}: its frames are {w}x{h}; a particle is at most 8x8"));
                    }
                    ((n * w) as i32, 0, w as i32, h as i32)
                }
                (Shape::SourceFrame(n), _) => return Err(format!("/shape/frames[{i}]: {source} has no frame {n}")),
            };
            if x < 0 || y < 0 || (x + w) as usize > px.w || (y + h) as usize > px.h {
                return Err(format!("/shape/frames[{i}]: rect is outside the {}x{} image", px.w, px.h));
            }
            Ok(Some(px.crop(x as usize, y as usize, w as usize, h as usize)))
        };
        self.frames.iter().enumerate().map(one).collect()
    }

    /// The most ticks one of its particles lives: its life, or for weather the slowest fall
    /// through the view, if that's shorter.
    pub fn longest(&self) -> u8 {
        if self.from != From::Top {
            return self.life.1;
        }
        let fall = |speed: u16, dir: usize| {
            let (mut v, mut y) = (scale(speed, VY[dir & 31]), (self.dy as i32) << 8);
            for t in 1..self.life.1 {
                if self.drag != 0 {
                    v = v.wrapping_sub(v >> self.drag);
                }
                v = v.wrapping_add(self.gravity);
                y += v as i32;
                if y >= 160 << 8 {
                    return t;
                }
            }
            self.life.1
        };
        let (d, s) = (self.direction as usize + 32, self.spread as usize);
        (d - s..=d + s).flat_map(|dir| [fall(self.speed.0, dir), fall(self.speed.1, dir)]).max().unwrap_or(self.life.1)
    }

    /// The most particles one emitter of it keeps alive at once (the pool may hold fewer).
    pub fn kept_alive(&self) -> usize {
        let bursts = (self.longest() as usize).div_ceil(self.every as usize);
        self.burst as usize * if self.count == 0 { bursts } else { bursts.min(self.count as usize) }
    }
}

/// About what a particle costs the CPU a frame, moved, restored and drawn, whatever its size
/// (docs/cpu-costs.md; `tests/particles.rs`, `the_builds_estimate_of_a_scenes_particles`).
pub const CYCLES_EACH: usize = 4_200;
/// About where a scene starts to slow down: 60% of a frame busy (docs/cpu-costs.md).
pub const SLOW_CYCLES: usize = 55_000;

/// What a scene's scripts and weather can start: an estimate, on the high side for emitters
/// (each is counted as if none were stopped) and for one burst at a time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Load {
    /// Emitters it can have at once, the weather among them (the engine keeps EM_MAX).
    pub emitters: usize,
    /// Particles the EM_MAX of those that make the most keep alive.
    pub emitted: usize,
    /// The most particles one burst makes.
    pub burst: usize,
}

impl Load {
    /// Of these emitters' effects and these bursts'.
    pub fn of(emitters: &[&Effect], bursts: &[&Effect]) -> Load {
        let mut kept: Vec<usize> = emitters.iter().map(|e| e.kept_alive()).collect();
        kept.sort_by_key(|&n| std::cmp::Reverse(n));
        Load {
            emitters: emitters.len(),
            emitted: kept.iter().take(EM_MAX).sum(),
            burst: bursts.iter().map(|e| e.burst as usize).max().unwrap_or(0),
        }
    }

    /// The most particles it asks for at once (more than PA_MAX: some are dropped).
    pub fn particles(&self) -> usize {
        self.emitted + self.burst
    }

    /// The cycles a frame they take, as many as the pool holds.
    pub fn cycles(&self) -> usize {
        self.particles().min(PA_MAX) * CYCLES_EACH
    }
}

/// Where a picture frame is in the cart: its image bank, its place there and its size.
pub type PlacedFrame = (u8, u8, u8, u8, u8);

/// Why the effects don't fit the particle bank, if they don't.
pub fn too_many(effects: &[Effect]) -> Option<String> {
    let frames: usize = effects.iter().map(|e| e.frames.len()).sum();
    let bytes = effects.len() * FX_BYTES + frames * FRAME_BYTES;
    let room = crate::DATA_BANK_SIZE - CODE_BYTES;
    if effects.len() > MAX_EFFECTS {
        Some(format!("{} particle effects; a game has at most {MAX_EFFECTS}", effects.len()))
    } else if frames > MAX_FRAMES {
        Some(format!("the particle effects have {frames} frames; a game has at most {MAX_FRAMES}"))
    } else {
        (bytes > room).then(|| format!("the particle effects take {bytes} bytes ({FX_BYTES} each, and {FRAME_BYTES} a frame); there is room for {room}"))
    }
}

/// The effects' table and their frames, for the particle bank (engine/particles.s, PE_* and
/// pa_frames): assembler lines. `placed` has each effect's frames, None for a square.
pub fn tables(effects: &[Effect], placed: &[Vec<Option<PlacedFrame>>]) -> String {
    let mut s = String::from("pa_fx:\n");
    let mut first = 0usize;
    for e in effects {
        let flags = e.walls as u8 | if e.behind { 4 } else { 0 } | if e.run { 8 } else { 0 } | if e.from == From::Top { 16 } else { 0 };
        let (dx, dy, w, h) = e.start();
        s.push_str(&format!(
            "        .db {}, {}, {}  ; {}\n        .dw ${:04X}, ${:04X}, ${:04X}\n        .db {}, {}, {}, {}, {}, {}, {}\n        .dw ${:04X}, ${:04X}\n        .db {w}, {h}, {}\n        .dw {}\n",
            e.burst,
            e.direction,
            e.spread,
            e.id,
            e.speed.0,
            e.speed.1 - e.speed.0,
            e.gravity as u16,
            e.drag,
            e.life.0,
            e.life.1 - e.life.0,
            flags,
            e.frames.len(),
            e.ticks,
            first,
            dx as u16,
            dy as u16,
            e.every,
            e.count,
        ));
        first += e.frames.len();
    }
    s.push_str("pa_frames:\n");
    for (e, at) in effects.iter().zip(placed) {
        for (f, at) in e.frames.iter().zip(at) {
            let (bank, x, y, w, h) = match (f, at) {
                (_, Some(at)) => *at,
                (Shape::Square { shade, size }, _) => (0, shade * 0x55, 0, *size, *size),
                _ => unreachable!("every picture is placed"),
            };
            let (dx, dy) = (-((w / 2) as i8) as u8, -((h / 2) as i8) as u8);
            s.push_str(&format!("        .db {bank}, {x}, {y}, {w}, {h}, {dx}, {dy}, 0\n"));
        }
    }
    s
}

/// A particle, as the engine keeps it (engine/ram.s, P_*).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Particle {
    pub life: u8,
    pub fx: u8,
    /// World pixel << 8 | fraction (24 bits kept).
    pub x: u32,
    pub y: u32,
    pub vx: i16,
    pub vy: i16,
    pub frame: u8,
    pub ft: u8,
}

impl Particle {
    /// The world pixel it is at.
    pub fn pos(&self) -> (u16, u16) {
        ((self.x >> 8) as u16, (self.y >> 8) as u16)
    }

    /// Its record's bytes, P_LIFE to P_FT (the rectangles after them are the drawing's).
    pub fn bytes(&self) -> [u8; 14] {
        let (x, y, vx, vy) = (self.x.to_be_bytes(), self.y.to_be_bytes(), self.vx.to_be_bytes(), self.vy.to_be_bytes());
        [self.life, self.fx, x[1], x[2], x[3], y[1], y[2], y[3], vx[0], vx[1], vy[0], vy[1], self.frame, self.ft]
    }
}

/// An emitter, as the engine keeps it (engine/ram.s, EM_*), but for its actor: whoever runs
/// the model moves it (`x`, `y`) to where the actor's middle is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Emitter {
    pub fx: u8,
    pub x: u16,
    pub y: u16,
    /// Ticks to its next burst.
    pub timer: u8,
    /// Bursts left (0: for ever).
    pub left: u16,
}

/// The scene the particles are in: its size in pixels, its collision grid (a cell each 8
/// pixels, 1 solid), and the camera's view of it (its left, its top and its height).
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    pub w: u16,
    pub h: u16,
    pub grid: &'a [u8],
    pub view_x: u16,
    pub view_y: u16,
    pub view_h: u8,
}

impl Place<'_> {
    /// Whether the cell at a pixel is solid (pa_solid); outside the scene nothing is.
    fn solid(&self, (x, y): (u16, u16)) -> bool {
        x < self.w && y < self.h && self.grid.get((y / 8) as usize * (self.w / 8) as usize + (x / 8) as usize) == Some(&1)
    }
}

/// The engine's particles: the pool, the emitters and the generator.
#[derive(Debug, Clone)]
pub struct Pool {
    pub p: [Particle; PA_MAX],
    pub em: [Option<Emitter>; EM_MAX],
    pub rng: u16,
    pub drop: u16,
}

impl Default for Pool {
    fn default() -> Self {
        Pool { p: [Particle::default(); PA_MAX], em: [None; EM_MAX], rng: PA_SEED, drop: 0 }
    }
}

/// rr2 (unsigned) * t (signed) >> 7, as pa_scale.
fn scale(speed: u16, t: i8) -> i16 {
    let m = t.unsigned_abs() as u32;
    let v = ((speed as u32 * m) >> 7) as u16;
    if t < 0 { v.wrapping_neg() as i16 } else { v as i16 }
}

impl Pool {
    /// The particles alive.
    pub fn alive(&self) -> usize {
        self.p.iter().filter(|p| p.life != 0).count()
    }

    /// The next random byte (pa_rand).
    fn rand(&mut self) -> u8 {
        let c = self.rng & 1;
        self.rng >>= 1;
        if c != 0 {
            self.rng ^= 0xB400;
        }
        self.rng as u8
    }

    /// A burst of effect `fx` at world (x, y) (pa_burst).
    pub fn burst(&mut self, effects: &[Effect], fx: usize, x: u16, y: u16, at: &Place) {
        let e = &effects[fx];
        let (x, y) = if e.from == From::Top { (at.view_x, at.view_y) } else { (x, y) };
        let (dx, dy, w, h) = e.start();
        let (x0, y0) = (x.wrapping_add(dx as u16), y.wrapping_add(dy as u16));
        for _ in 0..e.burst {
            let Some(i) = self.p.iter().position(|p| p.life == 0) else {
                self.drop = self.drop.wrapping_add(1);
                continue;
            };
            let (mut x, mut y) = (x0, y0);
            if (w, h) != (0, 0) {
                x = x.wrapping_add((self.rand() as u16 * w as u16) >> 8);
                y = y.wrapping_add((self.rand() as u16 * h as u16) >> 8);
            }
            let r = self.rand() as u16;
            let life = e.life.0.wrapping_add(((r * (e.life.1 - e.life.0) as u16 + r) >> 8) as u8);
            let r = self.rand() as u16;
            let n = 2 * e.spread as u16 + 1;
            let dir = (e.direction as u16 + ((r * n) >> 8)).wrapping_sub(e.spread as u16) & 31;
            let r = self.rand() as u32;
            let span = (e.speed.1 - e.speed.0) as u32;
            let speed = e.speed.0.wrapping_add(((r * (span >> 8)) + ((r * (span & 0xFF)) >> 8)) as u16);
            self.p[i] = Particle {
                life,
                fx: fx as u8,
                x: (x as u32) << 8,
                y: (y as u32) << 8,
                vx: scale(speed, VX[dir as usize]),
                vy: scale(speed, VY[dir as usize]),
                frame: 0,
                ft: e.ticks,
            };
        }
    }

    /// Start an emitter of effect `fx` at world (x, y) (pa_emit): one already there starts
    /// again, and with none free nothing does. Its first burst is at the next tick.
    pub fn emit(&mut self, effects: &[Effect], fx: usize, x: u16, y: u16) {
        let same = |e: &Option<Emitter>| e.is_some_and(|e| (e.fx as usize, e.x, e.y) == (fx, x, y));
        if let Some(i) = self.em.iter().position(same).or_else(|| self.em.iter().position(Option::is_none)) {
            self.em[i] = Some(Emitter { fx: fx as u8, x, y, timer: 1, left: effects[fx].count });
        }
    }

    /// Stop the emitters of effect `fx`, or all (pa_stop).
    pub fn stop(&mut self, fx: Option<usize>) {
        for e in &mut self.em {
            if e.is_some_and(|e| fx.is_none_or(|fx| fx == e.fx as usize)) {
                *e = None;
            }
        }
    }

    /// One tick (pa_tick); `held`: the game is paused or the text box is open.
    pub fn tick(&mut self, effects: &[Effect], at: &Place, held: bool) {
        for p in &mut self.p {
            if p.life == 0 {
                continue;
            }
            let e = &effects[p.fx as usize];
            if held && !e.run {
                continue;
            }
            p.life -= 1;
            if p.life == 0 {
                continue;
            }
            if e.drag != 0 {
                p.vx = p.vx.wrapping_sub(p.vx >> e.drag);
                p.vy = p.vy.wrapping_sub(p.vy >> e.drag);
            }
            p.vy = p.vy.wrapping_add(e.gravity);
            let add = |a: u32, v: i16| a.wrapping_add(v as i32 as u32) & 0xFF_FFFF;
            p.x = add(p.x, p.vx);
            if e.walls == Walls::Bounce && at.solid(p.pos()) {
                p.vx = p.vx.wrapping_neg();
                p.x = add(p.x, p.vx);
            }
            if e.from == From::Top {
                let across = p.pos().0.wrapping_sub(at.view_x) as i16;
                if across < 0 {
                    p.x = p.x.wrapping_add(200 << 8) & 0xFF_FFFF;
                } else if across >= 200 {
                    p.x = p.x.wrapping_sub(200 << 8) & 0xFF_FFFF;
                }
            }
            p.y = add(p.y, p.vy);
            if e.walls != Walls::Pass && at.solid(p.pos()) {
                if e.walls == Walls::Stop {
                    p.life = 0;
                    continue;
                }
                p.vy = p.vy.wrapping_neg();
                p.y = add(p.y, p.vy);
            }
            let (px, py) = p.pos();
            let below = e.from == From::Top && py.wrapping_sub(at.view_y) as i16 >= at.view_h as i16;
            if below || px >= at.w || py >= at.h {
                p.life = 0;
                continue;
            }
            p.ft -= 1;
            if p.ft == 0 {
                if (p.frame as usize) + 1 < e.frames.len() {
                    p.frame += 1;
                }
                p.ft = e.ticks;
            }
        }
        for i in 0..EM_MAX {
            let Some(mut em) = self.em[i] else { continue };
            let e = &effects[em.fx as usize];
            if held && !e.run {
                continue;
            }
            em.timer -= 1;
            if em.timer == 0 {
                em.timer = e.every;
                self.burst(effects, em.fx as usize, em.x, em.y, at);
                if em.left == 1 {
                    self.em[i] = None;
                    continue;
                }
                em.left = em.left.saturating_sub(1);
            }
            self.em[i] = Some(em);
        }
    }
}
