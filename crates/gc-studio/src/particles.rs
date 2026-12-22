//! Particle effects (phase 24; docs/studio.md, Particles): the `particles/<name>.json` files,
//! the tables the engine's particle bank reads (engine/particles.s, `pa_fx` and `pa_frames`),
//! and the engine's particles worked out in Rust, step for step as the console does them, for
//! the editor's preview and the tests.

use crate::project::{N, check_header};

/// Particles at once (engine/ram.s PA_MAX).
pub const PA_MAX: usize = 16;
/// The particles' generator's seed at each scene's start (engine/ram.s PA_SEED).
pub const PA_SEED: u16 = 0xACE1;
/// The particle pool's RAM (engine/ram.s pa_pool), a record of P_SIZE bytes a particle.
pub const POOL: u16 = 0xF400;
pub const P_SIZE: u16 = 20;
/// The most frames the effects of a game have together (a frame is a byte in pa_fx).
pub const MAX_FRAMES: usize = 256;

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

/// What a particle does at a wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Walls {
    Pass = 0,
    Stop = 1,
    Bounce = 2,
}

/// A frame of an effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    /// A square of one shade (0 white to 3 black), 1-8 pixels, drawn by the engine.
    Square { shade: u8, size: u8 },
}

impl Shape {
    pub fn size(&self) -> (u8, u8) {
        match self {
            Shape::Square { size, .. } => (*size, *size),
        }
    }
}

/// A particle effect (`particles/<name>.json`).
#[derive(Debug, Clone)]
pub struct Effect {
    pub file: String,
    pub id: String,
    /// Particles a burst makes.
    pub burst: u8,
    /// Where they start, from the point or the actor's middle.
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

/// Load a `particles/<name>.json` file (format `gcs-particles`).
pub fn load(file: &str, n: &N) -> Result<Effect, String> {
    check_header(n, "gcs-particles")?;
    let shape = n.req("shape")?;
    let frames = shape
        .req("frames")?
        .arr()?
        .iter()
        .map(|f| {
            let shade = f.req("shade")?.int_in(0, 3)? as u8;
            let size = f.req("size")?.int_in(1, 8)? as u8;
            Ok(Shape::Square { shade, size })
        })
        .collect::<Result<Vec<_>, String>>()?;
    if frames.is_empty() {
        return Err(shape.err("an effect has a frame at least"));
    }
    let from = n.get("from");
    let (dx, dy) = match &from {
        Some(f) => {
            let kind = f.opt_str("kind")?.unwrap_or("point");
            if kind != "point" {
                return Err(f.err(format!("\"{kind}\": a burst starts at a point (box and top come with emitters)")));
            }
            (f.opt_int_in("dx", -128, 127)?.unwrap_or(0) as i8, f.opt_int_in("dy", -128, 127)?.unwrap_or(0) as i8)
        }
        None => (0, 0),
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
        burst: n.opt_int_in("burst", 1, PA_MAX as i64)?.unwrap_or(1) as u8,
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

/// The effects' table and their frames, for the particle bank (engine/particles.s, PE_* and
/// pa_frames): assembler lines.
pub fn tables(effects: &[Effect]) -> String {
    let mut s = String::from("pa_fx:\n");
    let mut first = 0usize;
    for e in effects {
        let flags = e.walls as u8 | if e.behind { 4 } else { 0 } | if e.run { 8 } else { 0 };
        s.push_str(&format!(
            "        .db {}, {}, {}, {}, {}  ; {}\n        .dw ${:04X}, ${:04X}, ${:04X}\n        .db {}, {}, {}, {}, {}, {}, {}\n",
            e.burst,
            e.dx as u8,
            e.dy as u8,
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
        ));
        first += e.frames.len();
    }
    s.push_str("pa_frames:\n");
    for e in effects {
        for f in &e.frames {
            let (w, h) = f.size();
            let (dx, dy) = (-((w / 2) as i8) as u8, -((h / 2) as i8) as u8);
            match f {
                Shape::Square { shade, .. } => {
                    s.push_str(&format!("        .db 0, ${:02X}, 0, {w}, {h}, {dx}, {dy}, 0\n", shade * 0x55))
                }
            }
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

/// The engine's particles: the pool and its generator.
#[derive(Debug, Clone)]
pub struct Pool {
    pub p: [Particle; PA_MAX],
    pub rng: u16,
    pub drop: u16,
}

impl Default for Pool {
    fn default() -> Self {
        Pool { p: [Particle::default(); PA_MAX], rng: PA_SEED, drop: 0 }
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
    pub fn burst(&mut self, effects: &[Effect], fx: usize, x: u16, y: u16) {
        let e = &effects[fx];
        let x = x.wrapping_add(e.dx as i16 as u16);
        let y = y.wrapping_add(e.dy as i16 as u16);
        for _ in 0..e.burst {
            let Some(i) = self.p.iter().position(|p| p.life == 0) else {
                self.drop = self.drop.wrapping_add(1);
                continue;
            };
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

    /// One tick (pa_tick) in a scene `w` by `h` pixels; `held`: the game is paused or the
    /// text box is open.
    pub fn tick(&mut self, effects: &[Effect], w: u16, h: u16, held: bool) {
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
            p.x = (p.x.wrapping_add(p.vx as i32 as u32)) & 0xFF_FFFF;
            p.y = (p.y.wrapping_add(p.vy as i32 as u32)) & 0xFF_FFFF;
            let (px, py) = p.pos();
            if px >= w || py >= h {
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
    }
}
