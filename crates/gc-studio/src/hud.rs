//! The HUD (phase 27; docs/studio.md, HUD; docs/engine.md, HUD): `hud` in project.json (the
//! game's) and in a scene (`"game"`, `"none"` or its own), and the table the engine copies as
//! a scene starts (engine/hud.s, hud_set).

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

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Fixed words, with `{$var}` values in them as text.print takes them.
    Text(String),
    /// A variable in `digits` cells.
    Number { var: String, digits: u8, pad: Pad },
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
/// it keeps (HUD_TEXT).
pub const MAX_ELEMENTS: usize = 16;
pub const VALUE_CELLS: usize = 6;
pub const MAX_TEXT: usize = 112;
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

fn element(e: &N) -> Result<Element, String> {
    let kind = match e.req("kind")?.str()? {
        "text" => Kind::Text(e.req("text")?.str()?.to_owned()),
        "number" => Kind::Number {
            var: e.req("var")?.str()?.to_owned(),
            digits: e.opt_int_in("digits", 1, 6)?.unwrap_or(5) as u8,
            pad: match e.opt_str("pad")?.unwrap_or("zero") {
                "zero" => Pad::Zero,
                "space" => Pad::Space,
                "none" => Pad::None,
                s => return Err(e.err(format!("pad \"{s}\" is zero, space or none"))),
            },
        },
        s => return Err(e.err(format!("a HUD element's kind \"{s}\": text or number (bars, icons and pictures come later)"))),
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
}

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub cells: Cells,
    /// Its first cell's top-left on the screen.
    pub x: i32,
    pub y: i32,
    pub light: bool,
    pub shown: bool,
}

impl Record {
    pub fn width(&self) -> usize {
        match &self.cells {
            Cells::Text(t) => t.len(),
            Cells::Number { digits, .. } => *digits as usize,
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
/// each value (VALUE_CELLS cells, padded after), placed on the screen. `var` gives a
/// variable's index in `vars`, or an error. Checks each fits the screen, the band, and the
/// engine's limits.
pub fn records(h: &Hud, var: &dyn Fn(&str) -> Result<u8, String>) -> Result<Vec<Record>, String> {
    let y0 = band_y0(h);
    let mut out = vec![];
    for e in &h.elements {
        let at = |dx: usize| e.x + CELL_W * dx as i32;
        let mut recs = vec![];
        match &e.kind {
            Kind::Number { var: v, digits, pad } => recs.push(Record { cells: Cells::Number { var: var(v)?, digits: *digits, pad: *pad }, x: e.x, y: e.y, light: e.light, shown: e.shown }),
            Kind::Text(t) => {
                let mut col = 0;
                let mut rest = t.as_str();
                while !rest.is_empty() {
                    let (words, value, after) = match rest.find("{$") {
                        Some(i) => {
                            let end = rest[i..].find('}').ok_or_else(|| format!("element \"{}\": a {{$ with no }}", e.id))? + i;
                            (&rest[..i], Some(&rest[i + 2..end]), &rest[end + 1..])
                        }
                        None => (rest, None, ""),
                    };
                    if !words.is_empty() {
                        recs.push(Record { cells: Cells::Text(words.as_bytes().to_vec()), x: at(col), y: e.y, light: e.light, shown: e.shown });
                        col += words.len();
                    }
                    if let Some(v) = value {
                        recs.push(Record { cells: Cells::Number { var: var(v)?, digits: VALUE_CELLS as u8, pad: Pad::None }, x: at(col), y: e.y, light: e.light, shown: e.shown });
                        col += VALUE_CELLS;
                    }
                    rest = after;
                }
            }
        }
        for r in &recs {
            if !r.cells_ok() {
                return Err(format!("element \"{}\" has a character the font hasn't (letters, digits, spaces and !\"#$%&'()*+,-./:;<=>?@[\\]^_)", e.id));
            }
            if r.x + CELL_W * r.width() as i32 > 200 {
                return Err(format!("element \"{}\" runs off the screen's right edge", e.id));
            }
            let bottom = match h.place {
                Place::Over => 160,
                _ => h.height as i32,
            };
            if r.y + CELL_H > bottom {
                return Err(format!("element \"{}\" at y {} runs out of the {} (8 pixels tall, to {bottom})", e.id, r.y, if h.place == Place::Over { "screen" } else { "band" }));
            }
        }
        out.extend(recs.into_iter().map(|mut r| {
            r.y += y0;
            r
        }));
    }
    if out.len() > MAX_ELEMENTS {
        return Err(format!("the HUD has {} elements (each value in a text is one more); the engine keeps {MAX_ELEMENTS}", out.len()));
    }
    let text: usize = out.iter().filter_map(|r| if let Cells::Text(t) = &r.cells { Some(t.len()) } else { None }).sum();
    if text > MAX_TEXT {
        return Err(format!("the HUD's text takes {text} characters; the engine keeps {MAX_TEXT}"));
    }
    Ok(out)
}

impl Record {
    fn cells_ok(&self) -> bool {
        match &self.cells {
            Cells::Text(t) => t.iter().all(|&c| (32..96).contains(&c) || c.is_ascii_lowercase()),
            Cells::Number { .. } => true,
        }
    }
}

/// The table's assembly (engine/ram.s, The HUD): the header, the records (EL_SIZE bytes) and
/// the text. Returns the lines and their size in bytes.
pub fn table(h: &Hud, recs: &[Record]) -> (Vec<String>, usize) {
    let place = match h.place {
        Place::Over => 1,
        Place::Top => 2,
        Place::Bottom => 3,
    };
    let mut text: Vec<u8> = vec![];
    let mut lines = vec![];
    let tlen: usize = recs.iter().map(|r| if let Cells::Text(t) = &r.cells { t.len() } else { 0 }).sum();
    lines.push(format!("        .db {place}, {}, {}, {}, {tlen}", h.height, h.paper, recs.len()));
    for r in recs {
        let style = (r.light as u8) << 7;
        let flags = r.shown as u8;
        let (kind, var, len, style, off) = match &r.cells {
            Cells::Text(t) => {
                let off = text.len();
                text.extend(t.iter().map(u8::to_ascii_uppercase));
                (0, 0, t.len(), style, off)
            }
            Cells::Number { var, digits, pad } => {
                let p = match pad {
                    Pad::None => 0,
                    Pad::Zero => 1,
                    Pad::Space => 2,
                };
                (1, *var, *digits as usize, style | p, 0)
            }
        };
        lines.push(format!("        .db {kind}, {flags}, {}, {}, {var}, {len}, {style}, {off}, 0, 0", r.x, r.y));
    }
    if !text.is_empty() {
        lines.push(format!("        {}", crate::script::db_string(&text).trim_start()));
    }
    (lines, 5 + 10 * recs.len() + text.len())
}
