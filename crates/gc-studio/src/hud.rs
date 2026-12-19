//! The HUD (phase 27; docs/studio.md, HUD; docs/engine.md, HUD): `hud` in project.json (the
//! game's) and in a scene (`"game"`, `"none"` or its own), and the table the engine copies as
//! a scene starts (engine/hud.s, hud_set). Bars, icons and pictures are drawn by the engine
//! from strips made here (`Art`), which the compiler places in an image bank.

use crate::image::Pens;
use crate::project::{N, SceneKind};

/// Where a HUD is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Over the scene, like printed text.
    Over,
    /// In a band at the top or bottom of the screen that the world isn't drawn in.
    Top,
    Bottom,
}

/// A HUD: where, the band's height and paper, which scene types show the game's, and its
/// elements in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Hud {
    pub place: Place,
    /// The band's height in pixels (8-32, a multiple of 8); 0 over the scene.
    pub height: u8,
    /// The band's shade, 0 (white) to 3 (black).
    pub paper: u8,
    /// project.json's: the scene types that show it (all when empty).
    pub scenes: Vec<SceneKind>,
    pub elements: Vec<Element>,
}

/// A number's padding to its digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pad {
    /// The value, then spaces.
    None,
    Zero,
    Space,
}

/// Where a bar fills from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Left,
    Right,
    Bottom,
}

/// A bar's maximum: a number, or a variable.
#[derive(Debug, Clone, PartialEq)]
pub enum Max {
    Value(i32),
    Var(String),
}

/// A picture from a sprite: a frame of an animation (`idle`, or its first, when left out) in
/// its first facing set.
#[derive(Debug, Clone, PartialEq)]
pub struct PicRef {
    pub sprite: String,
    pub animation: Option<String>,
    pub frame: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Fixed words, with `{$var}` values in them as text.print takes them.
    Text(String),
    /// A variable in `digits` cells.
    Number { var: String, digits: u8, pad: Pad },
    /// A variable out of a maximum, as a bar `length` long and `thickness` thick: its `full`
    /// shade up to the value, its `empty` shade after, a dark border or none, in `segments`
    /// (0: a pixel's steps).
    Bar { var: String, max: Max, length: u8, thickness: u8, from: From, full: u8, empty: u8, border: bool, segments: u8 },
    /// A variable as icons, up to `max` of them `gap` pixels apart: `icon` for each one, `empty`
    /// (or nothing) for the rest; `half`: the variable counts half icons. `beside`: one icon,
    /// then the variable as a number of `digits` cells.
    Icons { var: String, max: u8, icon: PicRef, empty: Option<PicRef>, half: bool, gap: u8, beside: Option<(u8, Pad)> },
    Picture(PicRef),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub id: String,
    pub kind: Kind,
    /// Its first cell's top-left: in the band, or on the screen over the scene.
    pub x: i32,
    pub y: i32,
    pub light: bool,
    /// Shown from the start.
    pub shown: bool,
    /// Shown only while this condition holds (as `control.if` takes it), and where it is in
    /// its file.
    pub when: Option<(crate::json::Value, String)>,
}

/// A scene's `hud`.
#[derive(Debug, Clone, PartialEq)]
pub enum SceneHud {
    /// The game's, if the scene's type shows it (`"game"`, or left out).
    Game,
    None,
    Own(Hud),
}

/// The most elements the engine keeps (HUD_MAX), a text value's cells, and the bytes of text
/// and X_* bytes it keeps (HUD_TEXT).
pub const MAX_ELEMENTS: usize = 16;
pub const VALUE_CELLS: usize = 6;
pub const MAX_TEXT: usize = 144;
/// A cell's width and a row's height on the screen.
pub const CELL_W: i32 = 6;
pub const CELL_H: i32 = 8;

/// The scene type named in project files.
pub fn scene_kind(n: &N) -> Result<SceneKind, String> {
    match n.str()? {
        "topdown" => Ok(SceneKind::TopDown),
        "pointclick" => Ok(SceneKind::PointClick),
        "platformer" => Ok(SceneKind::Platformer),
        "shmup" => Ok(SceneKind::Shmup),
        s => Err(n.err(format!("\"{s}\" is not a scene type (topdown, pointclick, platformer or shmup)"))),
    }
}

/// A HUD object: `place`, `height`, `paper`, `scenes` (project.json's only) and `elements`.
pub fn parse(n: &N, game: bool) -> Result<Hud, String> {
    let place = match n.opt_str("place")?.unwrap_or("top") {
        "over" => Place::Over,
        "top" => Place::Top,
        "bottom" => Place::Bottom,
        s => return Err(n.err(format!("place \"{s}\" is over, top or bottom"))),
    };
    let height = match place {
        Place::Over => 0,
        _ => {
            let h = n.opt_int_in("height", 8, 32)?.unwrap_or(16);
            if h % 8 != 0 {
                return Err(n.err(format!("the band's height {h} is not a multiple of 8")));
            }
            h as u8
        }
    };
    let paper = n.opt_int_in("paper", 0, 3)?.unwrap_or(0) as u8;
    let scenes = match n.get("scenes") {
        Some(s) if game => s.arr()?.iter().map(scene_kind).collect::<Result<_, _>>()?,
        Some(s) => return Err(s.err("a scene's own HUD has no \"scenes\"")),
        None => vec![],
    };
    let mut elements = vec![];
    if let Some(es) = n.get("elements") {
        for e in es.arr()? {
            elements.push(element(&e)?);
        }
    }
    Ok(Hud { place, height, paper, scenes, elements })
}

fn pad(e: &N, default: &str) -> Result<Pad, String> {
    match e.opt_str("pad")?.unwrap_or(default) {
        "zero" => Ok(Pad::Zero),
        "space" => Ok(Pad::Space),
        "none" => Ok(Pad::None),
        s => Err(e.err(format!("pad \"{s}\" is zero, space or none"))),
    }
}

/// A picture: a sprite's id, or `{ "sprite", "animation", "frame" }`.
fn pic_ref(n: &N) -> Result<PicRef, String> {
    if let Ok(s) = n.str() {
        return Ok(PicRef { sprite: s.to_owned(), animation: None, frame: 0 });
    }
    Ok(PicRef {
        sprite: n.req("sprite")?.str()?.to_owned(),
        animation: n.opt_str("animation")?.map(str::to_owned),
        frame: n.opt_int_in("frame", 0, 255)?.unwrap_or(0) as usize,
    })
}

fn element(e: &N) -> Result<Element, String> {
    let shade = |key: &str, default: u8| -> Result<u8, String> { Ok(e.opt_int_in(key, 0, 3)?.map_or(default, |v| v as u8)) };
    let kind = match e.req("kind")?.str()? {
        "text" => Kind::Text(e.req("text")?.str()?.to_owned()),
        "number" => Kind::Number { var: e.req("var")?.str()?.to_owned(), digits: e.opt_int_in("digits", 1, 6)?.unwrap_or(5) as u8, pad: pad(e, "zero")? },
        "bar" => {
            let m = e.req("max")?;
            let max = match m.str() {
                Ok(v) => Max::Var(v.to_owned()),
                Err(_) => Max::Value(m.int_in(1, 32767)? as i32),
            };
            Kind::Bar {
                var: e.req("var")?.str()?.to_owned(),
                max,
                length: e.opt_int_in("length", 2, 200)?.unwrap_or(48) as u8,
                thickness: e.opt_int_in("thickness", 1, 32)?.unwrap_or(6) as u8,
                from: match e.opt_str("from")?.unwrap_or("left") {
                    "left" => From::Left,
                    "right" => From::Right,
                    "bottom" => From::Bottom,
                    s => return Err(e.err(format!("from \"{s}\" is left, right or bottom"))),
                },
                full: shade("full", 3)?,
                empty: shade("empty", 1)?,
                border: e.opt_bool("border", true)?,
                segments: e.opt_int_in("segments", 0, 100)?.unwrap_or(0) as u8,
            }
        }
        "icons" => {
            let beside = e.opt_bool("beside", false)?;
            Kind::Icons {
                var: e.req("var")?.str()?.to_owned(),
                max: if beside { 1 } else { e.req("max")?.int_in(1, 100)? as u8 },
                icon: pic_ref(&e.req("icon")?)?,
                empty: e.get("empty").map(|n| pic_ref(&n)).transpose()?,
                half: e.opt_bool("half", false)?,
                gap: e.opt_int_in("gap", 0, 16)?.unwrap_or(1) as u8,
                beside: if beside { Some((e.opt_int_in("digits", 1, 6)?.unwrap_or(2) as u8, pad(e, "none")?)) } else { None },
            }
        }
        "picture" => Kind::Picture(pic_ref(&e.req("picture")?)?),
        s => return Err(e.err(format!("a HUD element's kind \"{s}\": text, number, bar, icons or picture"))),
    };
    let ink = e.opt_str("ink")?.unwrap_or("dark");
    if ink != "dark" && ink != "light" {
        return Err(e.err(format!("ink \"{ink}\" is dark or light")));
    }
    Ok(Element {
        id: e.req("id")?.str()?.to_owned(),
        kind,
        x: e.req("x")?.int_in(0, 199)? as i32,
        y: e.req("y")?.int_in(0, 159)? as i32,
        light: ink == "light",
        shown: e.opt_bool("shown", true)?,
        when: e.get("when").map(|w| (w.v.clone(), w.path.clone())),
    })
}

/// A scene's `hud`: left out or `"game"`, `"none"`, or a HUD of its own.
pub fn scene(n: &N) -> Result<SceneHud, String> {
    let Some(h) = n.get("hud") else { return Ok(SceneHud::Game) };
    match h.str() {
        Ok("game") => Ok(SceneHud::Game),
        Ok("none") => Ok(SceneHud::None),
        Ok(s) => Err(h.err(format!("hud \"{s}\" is \"game\", \"none\" or a HUD of the scene's own"))),
        Err(_) => Ok(SceneHud::Own(parse(&h, false)?)),
    }
}

/// The HUD a scene of type `kind` shows: its own, the game's if it shows on that type, or none.
pub fn of_scene<'a>(game: Option<&'a Hud>, scene: &'a SceneHud, kind: SceneKind) -> Option<&'a Hud> {
    match scene {
        SceneHud::Own(h) => Some(h),
        SceneHud::None => None,
        SceneHud::Game => game.filter(|g| g.scenes.is_empty() || g.scenes.contains(&kind)),
    }
}

/// An element as the engine keeps it (engine/ram.s, E_*): what it draws, where on the
/// screen, its cells.
#[derive(Debug, Clone, PartialEq)]
pub enum Cells {
    Text(Vec<u8>),
    /// A variable's index in `vars`, its cells and padding.
    Number { var: u8, digits: u8, pad: Pad },
    Art(Art),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtKind {
    Bar,
    Icons,
    Picture,
}

/// A maximum as the engine keeps it: a number, or a variable's index in `vars`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RMax {
    Value(i16),
    Var(u8),
}

/// A bar, icons or a picture as the engine draws it (engine/hud.s, fill_of and art_draw):
/// from where it fills from, its full strip up to its split, its empty strip after. Each
/// strip is the element's size on the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Art {
    pub kind: ArtKind,
    pub var: u8,
    pub max: RMax,
    pub from: From,
    /// The split: `off` pixels, then `step` pixels a unit, `units` units at the maximum
    /// (`half_w`: two units an icon, the second that many pixels into it).
    pub units: u8,
    pub step: u8,
    pub off: u8,
    pub half_w: Option<u8>,
    pub full: Pens,
    pub empty: Pens,
    /// The compiler's: its sheet's index among the images placed in image banks.
    pub image: Option<usize>,
}

impl Art {
    pub fn w(&self) -> usize {
        self.full.w
    }
    pub fn h(&self) -> usize {
        self.full.h
    }

    /// The split for value `v` out of `max`, as fill_of works it out: none when either is 0
    /// or less, the value at most the maximum, both halved until the maximum is under 256.
    pub fn split(&self, v: i16, max: i16) -> u8 {
        if self.kind == ArtKind::Picture {
            return self.w() as u8;
        }
        let mut units = 0u16;
        if max > 0 && v > 0 {
            let (mut v, mut m) = (v.min(max) as u16, max as u16);
            while m > 255 {
                v >>= 1;
                m >>= 1;
            }
            units = v * self.units as u16 / m;
        }
        let px = match self.half_w {
            Some(hw) => (units >> 1) * self.step as u16 + (units & 1) * hw as u16,
            None => units * self.step as u16,
        };
        (px + self.off as u16) as u8
    }

    /// The pen at (x, y) in the element with split `split`: its full strip's or its empty
    /// strip's.
    pub fn pen(&self, x: usize, y: usize, split: u8) -> u8 {
        let p = match self.from {
            From::Left => x,
            From::Right => self.w() - 1 - x,
            From::Bottom => self.h() - 1 - y,
        };
        if p < split as usize { self.full.at(x, y) } else { self.empty.at(x, y) }
    }

    /// The picture placed in an image bank: the full strip above the empty one (a picture's
    /// alone).
    pub fn sheet(&self) -> Pens {
        if self.kind == ArtKind::Picture {
            return self.full.clone();
        }
        let mut p = Pens::new(self.w(), 2 * self.h());
        p.px[..self.full.px.len()].copy_from_slice(&self.full.px);
        p.px[self.full.px.len()..].copy_from_slice(&self.empty.px);
        p
    }
}

/// A bar's strips: along where it fills from (p from that end), its border (shade 3) around,
/// then its full shade (in segments, `step` pixels apart, centred, the gaps and what's left
/// its empty shade) or its empty shade.
fn bar(var: u8, max: RMax, (length, thickness): (u8, u8), from: From, (full, empty): (u8, u8), border: bool, segments: u8) -> Result<Art, String> {
    let (l, t, b) = (length as usize, thickness as usize, border as usize);
    if t <= 2 * b || l <= 2 * b {
        return Err(format!("a bar with a border is at least 3 pixels long and thick (this one is {l} by {t})"));
    }
    let inner = l - 2 * b;
    let (units, step, off, seg_w) = if segments == 0 {
        (inner, 1, b, 1)
    } else {
        let s = segments as usize;
        let step = (inner + 1) / s;
        if step < 2 {
            return Err(format!("a bar {l} pixels long has room for {} segments, not {s}", inner.div_ceil(2)));
        }
        let used = s * step - 1;
        (s, step, b + (inner - used) / 2, step - 1)
    };
    let (w, h) = if from == From::Bottom { (t, l) } else { (l, t) };
    let mut strips = [Pens::new(w, h), Pens::new(w, h)];
    for (k, strip) in strips.iter_mut().enumerate() {
        for y in 0..h {
            for x in 0..w {
                let (p, c) = match from {
                    From::Left => (x, y),
                    From::Right => (w - 1 - x, y),
                    From::Bottom => (h - 1 - y, x),
                };
                let edge = border && (p == 0 || p == l - 1 || c == 0 || c == t - 1);
                let q = p as isize - off as isize;
                let filled = k == 0 && q >= 0 && (q as usize) < units * step && (q as usize) % step < seg_w;
                strip.px[y * w + x] = if edge {
                    3
                } else if filled {
                    full
                } else {
                    empty
                };
            }
        }
    }
    let [full, empty] = strips;
    Ok(Art { kind: ArtKind::Bar, var, max, from, units: units as u8, step: step as u8, off: off as u8, half_w: None, full, empty, image: None })
}

/// Icons' strips: `max` pictures `gap` pixels apart (each followed by its gap), the full
/// picture in one, the empty picture (or nothing) in the other.
fn icons(var: u8, max: u8, icon: &Pens, empty: Option<&Pens>, half: bool, gap: u8) -> Result<Art, String> {
    if let Some(e) = empty
        && (e.w, e.h) != (icon.w, icon.h)
    {
        return Err(format!("the empty picture is {}x{}, the icon {}x{}: they are the same size", e.w, e.h, icon.w, icon.h));
    }
    let step = icon.w + gap as usize;
    let (w, h) = (max as usize * step, icon.h);
    let mut strips = [Pens::new(w, h), Pens::new(w, h)];
    for i in 0..max as usize {
        for (k, pic) in [Some(icon), empty].into_iter().enumerate() {
            let Some(pic) = pic else { continue };
            for y in 0..h {
                for x in 0..pic.w {
                    strips[k].px[y * w + i * step + x] = pic.at(x, y);
                }
            }
        }
    }
    if step > 255 {
        return Err("its icons are too wide".into());
    }
    let [full, empty] = strips;
    let units = if half { 2 * max as usize } else { max as usize };
    if units > 255 {
        return Err(format!("{max} half icons are too many"));
    }
    let rmax = RMax::Value(units as i16);
    Ok(Art { kind: ArtKind::Icons, var, max: rmax, from: From::Left, units: units as u8, step: step as u8, off: 0, half_w: half.then_some(icon.w.div_ceil(2) as u8), full, empty, image: None })
}

fn picture(p: Pens) -> Art {
    Art { kind: ArtKind::Picture, var: 0, max: RMax::Value(1), from: From::Left, units: 0, step: 0, off: 0, half_w: None, empty: p.clone(), full: p, image: None }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub cells: Cells,
    /// Its first cell's top-left on the screen.
    pub x: i32,
    pub y: i32,
    pub light: bool,
    /// Shown from the start: an element with a condition starts hidden, and its scene's
    /// script shows it while the condition holds.
    pub shown: bool,
    /// The element it is (or is part of).
    pub element: String,
}

impl Record {
    /// Its size on the screen in pixels.
    pub fn size(&self) -> (i32, i32) {
        match &self.cells {
            Cells::Text(t) => (CELL_W * t.len() as i32, CELL_H),
            Cells::Number { digits, .. } => (CELL_W * *digits as i32, CELL_H),
            Cells::Art(a) => (a.w() as i32, a.h() as i32),
        }
    }
}

/// The band's top row on the screen (0 over the scene or at the top).
pub fn band_y0(h: &Hud) -> i32 {
    match h.place {
        Place::Bottom => 160 - h.height as i32,
        _ => 0,
    }
}

/// The engine's records for a HUD: text with values split into its words and a number for
/// each value (VALUE_CELLS cells, padded after), icons beside a number into a picture and a
/// number, placed on the screen. `var` gives a variable's index in `vars`, or an error;
/// `pic` a picture's pens. Checks each fits the screen, the band, and the engine's limits.
pub fn records(h: &Hud, var: &dyn Fn(&str) -> Result<u8, String>, pic: &dyn Fn(&PicRef) -> Result<Pens, String>) -> Result<Vec<Record>, String> {
    let y0 = band_y0(h);
    let mut out = vec![];
    for e in &h.elements {
        let at = |dx: usize| e.x + CELL_W * dx as i32;
        let mut recs = vec![];
        let rec = |cells: Cells, x: i32, y: i32| Record { cells, x, y, light: e.light, shown: e.shown && e.when.is_none(), element: e.id.clone() };
        let el = |m: String| format!("element \"{}\": {m}", e.id);
        match &e.kind {
            Kind::Number { var: v, digits, pad } => recs.push(rec(Cells::Number { var: var(v)?, digits: *digits, pad: *pad }, e.x, e.y)),
            Kind::Text(t) => {
                let mut col = 0;
                let mut rest = t.as_str();
                while !rest.is_empty() {
                    let (words, value, after) = match rest.find("{$") {
                        Some(i) => {
                            let end = rest[i..].find('}').ok_or_else(|| el("a {$ with no }".into()))? + i;
                            (&rest[..i], Some(&rest[i + 2..end]), &rest[end + 1..])
                        }
                        None => (rest, None, ""),
                    };
                    if !words.is_empty() {
                        recs.push(rec(Cells::Text(words.as_bytes().to_vec()), at(col), e.y));
                        col += words.len();
                    }
                    if let Some(v) = value {
                        recs.push(rec(Cells::Number { var: var(v)?, digits: VALUE_CELLS as u8, pad: Pad::None }, at(col), e.y));
                        col += VALUE_CELLS;
                    }
                    rest = after;
                }
            }
            Kind::Bar { var: v, max, length, thickness, from, full, empty, border, segments } => {
                let max = match max {
                    Max::Value(n) => RMax::Value(*n as i16),
                    Max::Var(m) => RMax::Var(var(m)?),
                };
                recs.push(rec(Cells::Art(bar(var(v)?, max, (*length, *thickness), *from, (*full, *empty), *border, *segments).map_err(el)?), e.x, e.y));
            }
            Kind::Icons { var: v, max, icon, empty, half, gap, beside } => {
                let icon = pic(icon).map_err(el)?;
                match beside {
                    Some((digits, pad)) => {
                        let nx = e.x + icon.w as i32 + 2;
                        let ny = e.y + (icon.h as i32 - CELL_H).max(0) / 2;
                        recs.push(rec(Cells::Art(picture(icon)), e.x, e.y));
                        recs.push(rec(Cells::Number { var: var(v)?, digits: *digits, pad: *pad }, nx, ny));
                    }
                    None => {
                        let empty = empty.as_ref().map(pic).transpose().map_err(el)?;
                        recs.push(rec(Cells::Art(icons(var(v)?, *max, &icon, empty.as_ref(), *half, *gap).map_err(el)?), e.x, e.y));
                    }
                }
            }
            Kind::Picture(p) => recs.push(rec(Cells::Art(picture(pic(p).map_err(el)?)), e.x, e.y)),
        }
        for r in &recs {
            if !r.cells_ok() {
                return Err(el("a character the font hasn't (letters, digits, spaces and !\"#$%&'()*+,-./:;<=>?@[\\]^_)".into()));
            }
            let (w, ht) = r.size();
            if r.x + w > 200 {
                return Err(el(format!("{w} pixels wide from x {}, it runs off the screen's right edge", r.x)));
            }
            let bottom = match h.place {
                Place::Over => 160,
                _ => h.height as i32,
            };
            if r.y + ht > bottom {
                return Err(el(format!("{ht} pixels tall from y {}, it runs out of the {} (to {bottom})", r.y, if h.place == Place::Over { "screen" } else { "band" })));
            }
        }
        out.extend(recs.into_iter().map(|mut r| {
            r.y += y0;
            r
        }));
    }
    for (i, a) in out.iter().enumerate() {
        let (aw, ah) = a.size();
        let over = |b: &&Record| {
            let (bw, bh) = b.size();
            b.element != a.element && a.x < b.x + bw && b.x < a.x + aw && a.y < b.y + bh && b.y < a.y + ah
        };
        if let Some(b) = out[i + 1..].iter().find(over) {
            return Err(format!("elements \"{}\" and \"{}\" are over each other", a.element, b.element));
        }
    }
    let mut seen: Vec<&str> = vec![];
    for e in &h.elements {
        if seen.contains(&e.id.as_str()) {
            return Err(format!("two elements are called \"{}\"", e.id));
        }
        seen.push(&e.id);
    }
    if out.len() > MAX_ELEMENTS {
        return Err(format!("the HUD has {} elements (each value in a text, and a number beside icons, is one more); the engine keeps {MAX_ELEMENTS}", out.len()));
    }
    let bytes = bytes(&out);
    if bytes > MAX_TEXT {
        return Err(format!("the HUD's text, bars, icons and pictures take {bytes} bytes; the engine keeps {MAX_TEXT} (a character is 1, a picture 7, a bar or icons 13)"));
    }
    Ok(out)
}

/// The bytes of text and X_* bytes the engine keeps for these records (HUD_TEXT).
pub fn bytes(recs: &[Record]) -> usize {
    recs.iter().map(Record::table_bytes).sum()
}

/// About the most cycles a picture takes to draw the HUD again when every element that can
/// change does at once (numbers, bars and icons; text and pictures change only when shown or
/// hidden), from `tests/hud_cost.rs`'s measures with the emulator's DMA timing on: a number
/// about 1,100 a digit and 700 more, a bar or icons about 4,200, and over the scene the
/// background under each restored first, about 1,500 more.
pub fn worst_cycles(h: &Hud, recs: &[Record]) -> usize {
    let over = if h.place == Place::Over { 1_500 } else { 0 };
    recs.iter()
        .map(|r| match &r.cells {
            Cells::Number { digits, .. } => 700 + 1_100 * *digits as usize + over,
            Cells::Art(a) if a.kind != ArtKind::Picture => 4_200 + over,
            _ => 0,
        })
        .sum()
}

impl Record {
    fn cells_ok(&self) -> bool {
        match &self.cells {
            Cells::Text(t) => t.iter().all(|&c| (32..96).contains(&c) || c.is_ascii_lowercase()),
            _ => true,
        }
    }

    /// The bytes it takes in hud_text: its text, or its X_* bytes.
    fn table_bytes(&self) -> usize {
        match &self.cells {
            Cells::Text(t) => t.len(),
            Cells::Number { .. } => 0,
            Cells::Art(a) if a.kind == ArtKind::Picture => 7,
            Cells::Art(_) => 13,
        }
    }
}

/// The table's assembly (engine/ram.s, The HUD): the header, the records (EL_SIZE bytes) and
/// each record's element's id (`ids`: its number, for HUDSHOW and HUDHIDE), then the text with
/// the X_* bytes. `placed` gives an image's bank and its place on it. Returns the lines and
/// their size in bytes.
pub fn table(h: &Hud, recs: &[Record], placed: &dyn Fn(usize) -> (u8, u8, u8), ids: &dyn Fn(&str) -> u8) -> (Vec<String>, usize) {
    let place = match h.place {
        Place::Over => 1,
        Place::Top => 2,
        Place::Bottom => 3,
    };
    let mut text: Vec<u8> = vec![];
    let mut lines = vec![];
    let tlen: usize = recs.iter().map(Record::table_bytes).sum();
    lines.push(format!("        .db {place}, {}, {}, {}, {tlen}", h.height, h.paper, recs.len()));
    for r in recs {
        let style = (r.light as u8) << 7;
        let flags = r.shown as u8;
        let off = text.len();
        let (kind, var, len, style, last) = match &r.cells {
            Cells::Text(t) => {
                text.extend(t.iter().map(u8::to_ascii_uppercase));
                (0, 0, t.len(), style, 0)
            }
            Cells::Number { var, digits, pad } => {
                let p = match pad {
                    Pad::None => 0,
                    Pad::Zero => 1,
                    Pad::Space => 2,
                };
                (1, *var, *digits as usize, style | p, 0)
            }
            Cells::Art(a) => {
                let (bank, x, y) = placed(a.image.expect("the art's sheet is placed"));
                let (w, ht) = (a.w() as u8, a.h() as u8);
                let ey = if a.kind == ArtKind::Picture { y } else { y + ht };
                text.extend([bank, x, y, x, ey, w, ht]);
                let mut style = match a.from {
                    From::Left => 0,
                    From::Right => 1,
                    From::Bottom => 2,
                };
                if a.kind == ArtKind::Picture {
                    (4, 0, 0, style, w)
                } else {
                    let (hi, lo) = match a.max {
                        RMax::Value(v) => ((v >> 8) as u8, v as u8),
                        RMax::Var(i) => {
                            style |= 8;
                            (0, i)
                        }
                    };
                    if a.half_w.is_some() {
                        style |= 4;
                    }
                    text.extend([a.units, a.step, a.half_w.unwrap_or(0), a.off, hi, lo]);
                    (if a.kind == ArtKind::Bar { 2 } else { 3 }, a.var, 0, style, 0)
                }
            }
        };
        lines.push(format!("        .db {kind}, {flags}, {}, {}, {var}, {len}, {style}, {off}, 0, {last}", r.x, r.y));
    }
    if !recs.is_empty() {
        lines.push(format!("        .db {}", recs.iter().map(|r| ids(&r.element).to_string()).collect::<Vec<_>>().join(", ")));
    }
    for chunk in text.chunks(16) {
        lines.push(format!("        .db {}", chunk.iter().map(u8::to_string).collect::<Vec<_>>().join(", ")));
    }
    (lines, 5 + 11 * recs.len() + text.len())
}
