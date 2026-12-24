//! Guessing a scene's walls from its picture (phase 31; `docs/editor.md`, Guessing the
//! walls): plain rules, chosen by scoring them against the walls painted by hand for the
//! library's and the examples' scenes (`tests/editor/guess_walls.rs` holds the scores).
//!
//! In order, surest last:
//! 1. A cell is a wall when enough of its pixels are dark (the two dark shades), or belong to
//!    a small light shape shut in by a black outline (a sign, a barrel's lid).
//! 2. From above: a flat dark patch with an even edge and floor round it is a rug, open. What
//!    can't be reached from the rest of the floor is part of the wall. The top of something
//!    small and tall is open, for a character to walk behind it.
//! 3. From the side: a row of cells with nothing above or below is a one-way ledge; two rails
//!    with rungs between them, three cells or more, are a ladder.
//! 4. Layers marked Walls or Not walls, and the walls of the stamps on stamp layers.
//! 5. Doors and the other triggers, and where the player starts, are open.

use gc_studio::image::Pens;
use serde_json::Value;

use crate::layers::{self, CLEAR, Walls};
use crate::model::{self, LADDER, ONE_WAY, OPEN, WALL};
use crate::project::Project;
use crate::walls::{CellRect, Cells};

/// What a guess goes by.
#[derive(Clone, Debug, PartialEq)]
pub struct Clues {
    /// How little of a cell needs to be dark for a wall: 0 (nearly all of it) to 100 (a trace).
    pub eager: u8,
    /// Small shapes with a black outline are solid all through, and so is what they and the
    /// walls shut in.
    pub outlines: bool,
    /// Rugs are open, and the tops of small tall things (trees, pillars).
    pub tops: bool,
    /// Layers' marks and stamps' own walls.
    pub marks: bool,
}

impl Default for Clues {
    fn default() -> Self {
        Clues { eager: 50, outlines: true, tops: true, marks: true }
    }
}

impl Clues {
    /// The part of a cell's 64 pixels that makes it a wall.
    fn enough(&self) -> usize {
        // 45 pixels (70%) at 0, 26 (40%) at 50, 7 (10%) at 100.
        45 - (self.eager.min(100) as usize * 38) / 100
    }
}

/// The largest light shape, in pixels, that its black outline makes solid.
const SHAPE: usize = 400;

/// How a scene is looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Walls, seen from above.
    Above,
    /// Walls, one-way ledges and ladders, seen from the side.
    Side,
    /// Space: only what's marked is solid.
    Sky,
}

impl View {
    pub fn of(scene: &Value) -> View {
        match scene["type"].as_str() {
            Some("platformer") => View::Side,
            Some("shmup") => View::Sky,
            _ => View::Above,
        }
    }
}

/// The walls guessed for `scene` from its background's picture, its layers' marks and its
/// triggers. An error when the picture can't be read.
pub fn guess(p: &Project, scene: &Value, clues: &Clues) -> Result<Cells, String> {
    let bg = scene["background"].as_str().unwrap_or("");
    let bg = model::backgrounds(p).into_iter().find(|b| b["id"] == bg).ok_or("The scene has no background to guess from.")?;
    let pens = crate::images::convert_pens(p, &bg)?;
    let (cols, rows) = (pens.w / 8, pens.h / 8);
    let view = View::of(scene);
    let marked = if clues.marks { marks(p, &bg, &pens) } else { vec![] };
    let mut g = from_picture(&pens, &marked, view, clues);
    if clues.marks {
        for (x, y, c) in stamp_cells(p, &bg, (cols, rows), view == View::Side) {
            g.set(x, y, c);
        }
    }
    for r in ways(p, scene) {
        g.clear(r, OPEN);
    }
    Ok(g)
}

/// The cells of a scene that must be open: under its triggers (doors), and where the player
/// starts.
fn ways(p: &Project, scene: &Value) -> Vec<CellRect> {
    let cells = |x: i64, y: i64, w: i64, h: i64| (x.div_euclid(8), y.div_euclid(8), (x + w - 1).div_euclid(8) - x.div_euclid(8) + 1, (y + h - 1).div_euclid(8) - y.div_euclid(8) + 1);
    let mut out = vec![];
    for t in scene["triggers"].as_object().into_iter().flat_map(|o| o.values()) {
        let n = |k: &str| t["rect"][k].as_i64();
        if let (Some(x), Some(y), Some(w), Some(h)) = (n("x"), n("y"), n("w"), n("h")) {
            out.push(cells(x, y, w.max(1), h.max(1)));
        }
    }
    let j = model::project_json(p);
    let start = &j["start"];
    if start["scene"] == scene["id"]
        && let (Some(x), Some(y)) = (start["x"].as_i64(), start["y"].as_i64())
    {
        // The pixel above its feet: standing on the ground, it isn't in it.
        out.push(cells(x, y - 1, 1, 1));
    }
    out
}

/// What each pixel of the picture is marked by its layer (the top one drawn there): empty when
/// no layer is marked.
fn marks(p: &Project, bg: &Value, pens: &Pens) -> Vec<Walls> {
    let list = layers::list(bg);
    if !layers::is_layered(bg) || list.iter().all(|l| l.walls == Walls::Guess || l.hidden) {
        return vec![];
    }
    let mut out = vec![Walls::Guess; pens.px.len()];
    for l in list.iter().filter(|l| !l.hidden) {
        if let Ok(q) = layers::layer_pens(p, l, pens.w, pens.h) {
            for (m, _) in out.iter_mut().zip(&q.px).filter(|(_, v)| **v != CLEAR) {
                *m = l.walls;
            }
        }
    }
    out
}

/// The cells of the stamps on stamp layers that have walls of their own, open ones too. A
/// layer marked is what it's marked.
fn stamp_cells(p: &Project, bg: &Value, (cols, rows): (usize, usize), side: bool) -> Vec<(i64, i64, u8)> {
    let mut out = vec![];
    if !layers::is_layered(bg) {
        return out;
    }
    for l in layers::list(bg).iter().filter(|l| !l.hidden && l.walls == Walls::Guess) {
        for s in l.items() {
            let Some(c) = layers::placed_choice(p, s).filter(|c| !c.walls.is_empty() && !c.terrain) else { continue };
            for (r, row) in c.walls.iter().enumerate() {
                for (k, _) in row.chars().enumerate() {
                    out.push(((s.x + k as i64 * 8 + 4).div_euclid(8), (s.y + r as i64 * 8 + 4).div_euclid(8), OPEN));
                }
            }
            out.extend(crate::stamps::wall_marks(&c, (s.x, s.y), (cols, rows), side).into_iter().map(|(x, y, ch)| (x as i64, y as i64, ch as u8)));
        }
    }
    out
}

/// A grid of yes and no.
#[derive(Clone)]
struct Grid {
    w: usize,
    h: usize,
    on: Vec<bool>,
}

impl Grid {
    fn new(w: usize, h: usize, f: impl Fn(usize, usize) -> bool) -> Grid {
        Grid { w, h, on: (0..w * h).map(|i| f(i % w, i / w)).collect() }
    }

    fn at(&self, x: i64, y: i64) -> bool {
        x >= 0 && y >= 0 && x < self.w as i64 && y < self.h as i64 && self.on[y as usize * self.w + x as usize]
    }

    /// The places that are on, in groups joined by their sides.
    fn groups(&self) -> Vec<Vec<usize>> {
        let mut seen = vec![false; self.on.len()];
        let mut out = vec![];
        for start in 0..self.on.len() {
            if !self.on[start] || seen[start] {
                continue;
            }
            seen[start] = true;
            let mut group = vec![start];
            let mut k = 0;
            while k < group.len() {
                let (x, y) = (group[k] % self.w, group[k] / self.w);
                let near = [(x > 0).then(|| group[k] - 1), (x + 1 < self.w).then(|| group[k] + 1), (y > 0).then(|| group[k] - self.w), (y + 1 < self.h).then(|| group[k] + self.w)];
                for n in near.into_iter().flatten() {
                    if self.on[n] && !seen[n] {
                        seen[n] = true;
                        group.push(n);
                    }
                }
                k += 1;
            }
            out.push(group);
        }
        out
    }

    /// A group's left, top, right and bottom, inclusive.
    fn bounds(&self, group: &[usize]) -> (i64, i64, i64, i64) {
        group.iter().fold((i64::MAX, i64::MAX, 0, 0), |b, &i| {
            let (x, y) = ((i % self.w) as i64, (i / self.w) as i64);
            (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y))
        })
    }
}

/// The walls a picture's pixels suggest. `marks`: what each pixel's layer says (empty: none).
pub fn from_picture(pens: &Pens, marks: &[Walls], view: View, clues: &Clues) -> Cells {
    let (w, cols, rows) = (pens.w, pens.w / 8, pens.h / 8);
    let mark = |i: usize| marks.get(i).copied().unwrap_or_default();
    // Pixels that count towards a wall, and those marked solid.
    let mut solid: Vec<bool> = (0..pens.px.len())
        .map(|i| match mark(i) {
            Walls::Solid => true,
            Walls::Open => false,
            Walls::Guess => view != View::Sky && pens.px[i] >= 2,
        })
        .collect();
    if clues.outlines && view != View::Sky {
        let light = Grid::new(w, pens.h, |x, y| pens.px[y * w + x] <= 2 && mark(y * w + x) == Walls::Guess);
        // Shut in by black, not open to the ground of a layer that's walked over.
        let on_ground = |i: usize| {
            let (x, y) = (i % w, i / w);
            [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < pens.h, i + w)].into_iter().any(|(inside, n)| inside && mark(n) == Walls::Open && pens.px[n] <= 2)
        };
        for g in light.groups().into_iter().filter(|g| g.len() <= SHAPE && !g.iter().any(|&i| on_ground(i))) {
            for i in g {
                solid[i] = true;
            }
        }
    }
    let count = |cx: usize, cy: usize, f: &dyn Fn(usize) -> bool| (0..64).filter(|k| f((cy * 8 + k / 8) * w + cx * 8 + k % 8)).count();
    let enough = clues.enough();
    let mut wall = Grid::new(cols, rows, |x, y| count(x, y, &|i| solid[i]) >= enough);
    let sure = Grid::new(cols, rows, |x, y| count(x, y, &|i| mark(i) == Walls::Solid) >= enough);
    let mut out = Cells::new(cols, rows);
    match view {
        View::Sky => {}
        View::Above => {
            if clues.tops {
                open_rugs(&mut wall, &sure, |x, y| (count(x, y, &|i| pens.px[i] == 2), count(x, y, &|i| pens.px[i] == 3)));
            }
            if clues.outlines {
                fill_pockets(&mut wall);
            }
            if clues.tops {
                open_tops(&mut wall, &sure);
            }
        }
        View::Side => {
            let pixel = |x: usize, y: usize| pens.px[y * w + x];
            let ladder = ladders(pixel, cols, rows);
            // Ladders aren't walls, and a line drawn along the top of a cell can be a ledge.
            for (i, l) in ladder.on.iter().enumerate() {
                wall.on[i] &= !l;
            }
            let line = |x: usize, y: usize| (0..4).filter(|r| (0..8).all(|k| solid[(y * 8 + r) * w + x * 8 + k])).count() >= 2;
            let thin = Grid::new(cols, rows, |x, y| {
                let (cx, cy) = (x as i64, y as i64);
                let below = y + 1 == rows || wall.at(cx, cy + 1);
                !ladder.at(cx, cy) && !sure.at(cx, cy) && !wall.at(cx, cy - 1) && if wall.at(cx, cy) { !below } else { line(x, y) }
            });
            for y in 0..rows {
                let mut x = 0;
                while x < cols {
                    let end = (x..cols).find(|&e| !thin.on[y * cols + e] && !ladder.on[y * cols + e]).unwrap_or(cols);
                    if end - x >= 3 {
                        for e in (x..end).filter(|e| thin.on[y * cols + e]) {
                            out.set(e as i64, y as i64, ONE_WAY);
                        }
                    }
                    x = end + 1;
                }
            }
            for (i, _) in ladder.on.iter().enumerate().filter(|(_, l)| **l) {
                out.c[i] = LADDER;
            }
        }
    }
    for (i, c) in out.c.iter_mut().enumerate() {
        if *c == OPEN && wall.on[i] {
            *c = WALL;
        }
    }
    out
}

/// Opens rugs: rectangles of six cells or more of the second-darkest shade alone, with floor
/// beyond their border on the two long sides. `shades` counts a cell's pixels of the two dark
/// shades.
fn open_rugs(wall: &mut Grid, sure: &Grid, shades: impl Fn(usize, usize) -> (usize, usize)) {
    let flat = Grid::new(wall.w, wall.h, |x, y| {
        let (dark, black) = shades(x, y);
        wall.at(x as i64, y as i64) && !sure.at(x as i64, y as i64) && dark >= 23 && black == 0
    });
    let before = wall.clone();
    for g in flat.groups() {
        let (x0, y0, x1, y1) = flat.bounds(&g);
        let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
        if g.len() < 6 || (g.len() as i64) * 100 < 95 * w * h {
            continue;
        }
        let floor = |cells: &mut dyn Iterator<Item = (i64, i64)>, n: i64| cells.filter(|&(x, y)| !before.at(x, y)).count() as i64 * 10 >= 6 * n;
        let clear = if h >= w {
            [x0 - 2, x1 + 2].into_iter().all(|x| floor(&mut (y0..=y1).map(|y| (x, y)), h))
        } else {
            [y0 - 2, y1 + 2].into_iter().all(|y| floor(&mut (x0..=x1).map(|x| (x, y)), w))
        };
        if clear {
            for y in (y0 - 1).max(0)..=(y1 + 1).min(wall.h as i64 - 1) {
                for x in (x0 - 1).max(0)..=(x1 + 1).min(wall.w as i64 - 1) {
                    if !sure.at(x, y) {
                        wall.on[y as usize * wall.w + x as usize] = false;
                    }
                }
            }
        }
    }
}

/// Walls in the open cells that can't be reached from the largest open space, unless they are
/// half its size or more (another room).
fn fill_pockets(wall: &mut Grid) {
    let open = Grid { on: wall.on.iter().map(|w| !w).collect(), ..*wall };
    let groups = open.groups();
    let most = groups.iter().map(Vec::len).max().unwrap_or(0);
    for g in groups.into_iter().filter(|g| g.len() * 2 < most) {
        for i in g {
            wall.on[i] = true;
        }
    }
}

/// Opens the tops of things up to five cells each way, leaving a foot of one cell (two when
/// it's three tall or more).
fn open_tops(wall: &mut Grid, sure: &Grid) {
    for g in wall.groups() {
        let (x0, y0, x1, y1) = wall.bounds(&g);
        let h = y1 - y0 + 1;
        if !(2..=5).contains(&h) || x1 - x0 >= 5 {
            continue;
        }
        let foot = if h < 3 { 1 } else { 2 };
        for i in g {
            if ((i / wall.w) as i64) <= y1 - foot && !sure.on[i] {
                wall.on[i] = false;
            }
        }
    }
}

/// The cells of ladders: three or more down a column, each with the same two rails and one to
/// four rungs from one to the other, open between them.
fn ladders(pixel: impl Fn(usize, usize) -> u8, cols: usize, rows: usize) -> Grid {
    let mut out = Grid::new(cols, rows, |_, _| false);
    for x in 0..cols {
        for left in 0..5 {
            for right in left + 3..8 {
                let is = |y: usize| {
                    let (mut rails, mut rungs, mut gaps) = (0, 0, 0);
                    for r in y * 8..y * 8 + 8 {
                        let rail = pixel(x * 8 + left, r);
                        if pixel(x * 8 + right, r) != rail {
                            continue;
                        }
                        rails += 1;
                        let same = (left + 1..right).filter(|k| pixel(x * 8 + k, r) == rail).count();
                        rungs += (same == right - left - 1) as usize;
                        gaps += (same == 0) as usize;
                    }
                    rails >= 7 && (1..=4).contains(&rungs) && gaps >= 3
                };
                let mut y = 0;
                while y < rows {
                    let end = (y..rows).find(|&e| !is(e)).unwrap_or(rows);
                    if end - y >= 3 {
                        for e in y..end {
                            out.on[e * cols + x] = true;
                        }
                    }
                    y = end + 1;
                }
            }
        }
    }
    out
}

/// `guess` put over a scene's walls `now`: inside `area` (none: everywhere), the cells already
/// painted kept or replaced.
pub fn over(now: &Cells, guess: &Cells, area: Option<CellRect>, keep: bool) -> Cells {
    let mut out = now.clone();
    let r = area.unwrap_or((0, 0, now.w as i64, now.h as i64));
    for y in r.1.max(0)..(r.1 + r.3).min(now.h as i64) {
        for x in r.0.max(0)..(r.0 + r.2).min(now.w as i64) {
            if !keep || now.at(x, y) == OPEN {
                out.set(x, y, guess.at(x, y));
            }
        }
    }
    out
}

/// How a guess compares with walls painted by hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Score {
    pub cells: usize,
    pub right: usize,
    /// Not open by hand, open in the guess.
    pub missed: usize,
    /// Open by hand, not in the guess.
    pub added: usize,
}

impl Score {
    pub fn of(guess: &Cells, hand: &Cells) -> Score {
        let pairs = || guess.c.iter().zip(&hand.c);
        Score {
            cells: hand.c.len(),
            right: pairs().filter(|(g, h)| g == h).count(),
            missed: pairs().filter(|(g, h)| **g == OPEN && **h != OPEN).count(),
            added: pairs().filter(|(g, h)| **g != OPEN && **h == OPEN).count(),
        }
    }

    /// Cells right, in tenths of a percent.
    pub fn permille(&self) -> usize {
        self.right * 1000 / self.cells.max(1)
    }

    pub fn plus(self, o: Score) -> Score {
        Score { cells: self.cells + o.cells, right: self.right + o.right, missed: self.missed + o.missed, added: self.added + o.added }
    }
}

// ------------------------------------------------------------- the walls kept with a background

/// The walls kept with a background, when they fit its size: what a scene that starts using
/// it begins with.
pub fn kept(p: &Project, bg: &str) -> Option<Cells> {
    let v = model::backgrounds(p).into_iter().find(|b| b["id"] == bg)?;
    let rows: Vec<String> = v["walls"].as_array()?.iter().filter_map(|r| r.as_str().map(str::to_owned)).collect();
    let (w, h) = model::background_value_size(p, &v)?;
    let g = Cells::from_rows(&rows);
    ((g.w, g.h) == (w / 8, h / 8)).then_some(g)
}

/// The walls kept with background `bg` (none: taken away).
pub fn keep(p: &Project, bg: &str, cells: Option<&Cells>) -> Project {
    let Some(a) = crate::assets::find(p, crate::assets::Kind::Background, bg) else { return p.clone() };
    let mut v = a.v.clone();
    match (cells, v.as_object_mut()) {
        (Some(g), _) => v["walls"] = serde_json::json!(g.rows()),
        (None, Some(o)) => {
            o.remove("walls");
        }
        _ => {}
    }
    p.with_json(&a.path, &v)
}

/// The cells of a scene of `kind` from those kept: one-way and ladder cells only in a
/// platformer.
pub fn for_kind(mut g: Cells, side: bool) -> Cells {
    if !side {
        for c in g.c.iter_mut().filter(|c| matches!(**c, ONE_WAY | LADDER)) {
            *c = OPEN;
        }
    }
    g
}

/// A scene given background `bg`: its grid fitted, and with no walls yet, those kept with the
/// background.
pub fn set_background(p: &Project, sid: &str, bg: &str) -> Project {
    let (w, h) = model::background_size(p, bg);
    let kept = kept(p, bg);
    model::update_scene(p, sid, |s| {
        s["background"] = bg.into();
        model::fit_collision(s, w / 8, h / 8);
        if let Some(g) = kept.filter(|_| Cells::of_scene(s, w / 8, h / 8).c.iter().all(|&c| c == OPEN)) {
            for_kind(g, s["type"] == "platformer").write(s);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture from text, a character a pixel, each one drawn `n` pixels wide and tall.
    fn picture(rows: &[&str], n: usize) -> Pens {
        let (w, h) = (rows[0].len() * n, rows.len() * n);
        let mut p = Pens::new(w, h);
        for y in 0..h {
            for x in 0..w {
                p.px[y * w + x] = rows[y / n].as_bytes()[x / n] - b'0';
            }
        }
        p
    }

    fn rows(pens: &Pens, marks: &[Walls], view: View, clues: &Clues) -> Vec<String> {
        from_picture(pens, marks, view, clues).rows()
    }

    #[test]
    fn dark_is_solid_and_eagerness_says_how_dark() {
        // The left half of the middle cell is dark: half of it.
        let mut p = picture(&["030"], 8);
        for y in 0..8 {
            for x in 12..16 {
                p.px[y * 24 + x] = 0;
            }
        }
        let at = |eager| rows(&p, &[], View::Above, &Clues { eager, outlines: false, ..Default::default() });
        assert_eq!(at(50), [".#."]);
        assert_eq!(at(0), ["..."]);
    }

    #[test]
    fn a_small_outlined_shape_is_solid_all_through() {
        // A light sign in a black outline 2 pixels wide, over three cells each way.
        let mut p = Pens::new(56, 40);
        for y in 8..32 {
            for x in 16..40 {
                if !(18..38).contains(&x) || !(10..30).contains(&y) {
                    p.px[y * 56 + x] = 3;
                }
            }
        }
        let clues = Clues { tops: false, ..Default::default() };
        assert_eq!(rows(&p, &[], View::Above, &clues), [".......", "..###..", "..###..", "..###..", "......."]);
        assert_eq!(rows(&p, &[], View::Above, &Clues { outlines: false, ..clues }), [".......", "..#.#..", ".......", "..#.#..", "......."]);
        // Three tall: a foot of two rows stays, for a character to walk behind the top.
        assert_eq!(rows(&p, &[], View::Above, &Clues::default()), [".......", ".......", "..###..", "..###..", "......."]);
    }

    #[test]
    fn a_rug_is_open_and_what_cant_be_reached_is_solid() {
        let p = picture(&["33333333", "30033333", "30000000", "30000000", "30022200", "30022200", "30000000", "30000000"], 8);
        assert_eq!(rows(&p, &[], View::Above, &Clues::default()), ["########", "#..#####", "#.......", "#.......", "#.......", "#.......", "#.......", "#......."]);
        // Shut in.
        let p = picture(&["33333333", "30033333", "33333333", "00000000", "00000000"], 8);
        assert_eq!(rows(&p, &[], View::Above, &Clues::default()), ["########", "########", "########", "........", "........"]);
    }

    #[test]
    fn a_platformers_thin_rows_are_ledges_and_rungs_a_ladder() {
        let mut p = picture(&["00000000", "00333000", "00000000", "00000000", "00000000", "33333333"], 8);
        for y in 8..40 {
            for x in 49..55 {
                if x == 49 || x == 54 || y % 4 == 2 {
                    p.px[y * 64 + x] = 3;
                }
            }
        }
        assert_eq!(rows(&p, &[], View::Side, &Clues::default()), ["........", "..---.H.", "......H.", "......H.", "......H.", "########"]);
        // From above there are neither.
        assert!(!rows(&p, &[], View::Above, &Clues::default()).concat().contains(['-', 'H']));
    }

    #[test]
    fn a_layers_mark_decides() {
        let p = picture(&["030", "020"], 8);
        let all = |m| vec![m; 24 * 16];
        assert_eq!(rows(&p, &all(Walls::Open), View::Above, &Clues::default()), ["...", "..."]);
        assert_eq!(rows(&p, &all(Walls::Solid), View::Above, &Clues::default()), ["###", "###"]);
        // In space only what's marked is solid.
        assert_eq!(rows(&p, &[], View::Sky, &Clues::default()), ["...", "..."]);
        assert_eq!(rows(&p, &all(Walls::Solid), View::Sky, &Clues::default()), ["###", "###"]);
    }

    #[test]
    fn a_guess_goes_over_the_walls_painted_or_round_them() {
        let now = Cells::from_rows(&["#..".into(), "...".into()]);
        let g = Cells::from_rows(&["..#".into(), "###".into()]);
        assert_eq!(over(&now, &g, None, true).rows(), ["#.#", "###"]);
        assert_eq!(over(&now, &g, None, false).rows(), ["..#", "###"]);
        assert_eq!(over(&now, &g, Some((1, 1, 1, 1)), false).rows(), ["#..", ".#."]);
    }

    #[test]
    fn stamps_doors_and_kept_walls() {
        let (p, id) = crate::library::add(&crate::template::blank_project("T"), "scenes/village").unwrap();
        let s = model::scene_by_id(&p, &id).unwrap().scene;
        let bg = s["background"].as_str().unwrap().to_owned();
        // A rock on a stamp layer brings its own wall, wherever it is put; an open mark drops it.
        let (q, layer) = layers::add(&p, &bg, None, true).unwrap();
        let rock = crate::stamps::find(&q, "stamps/rock.png").unwrap();
        let q = crate::stamps::bring(&q, &rock);
        let clear = guess(&q, &s, &Clues::default()).unwrap();
        let k = clear.c.iter().position(|&c| c == OPEN).unwrap();
        let (x, y) = ((k % clear.w) as i64, (k / clear.w) as i64);
        let item = layers::Placed { stamp: "stamps/rock.png".into(), x: x * 8, y: y * 8, flip: false, variant: 0, foot_line: None };
        let q = layers::settle(&q, &layers::set_items(&q, &bg, &layer, vec![item]).unwrap());
        assert_eq!(guess(&q, &s, &Clues::default()).unwrap().at(x, y), WALL);
        // A door there opens it.
        let mut door = s.clone();
        door["triggers"]["t_door"] = serde_json::json!({ "rect": { "x": x * 8, "y": y * 8, "w": 8, "h": 8 } });
        assert_eq!(guess(&q, &door, &Clues::default()).unwrap().at(x, y), OPEN);
        // Kept with the background: a new scene on it starts with them, one with walls keeps its own.
        let g = guess(&q, &s, &Clues::default()).unwrap();
        let q = keep(&q, &bg, Some(&g));
        let (q, new) = model::add_scene_on(&q, "New", Some(&bg));
        assert_eq!(Cells::of_scene(&model::scene_by_id(&q, &new).unwrap().scene, g.w, g.h), g);
        let (q, bare) = model::add_scene_on(&keep(&q, &bg, None), "Bare", Some(&bg));
        let bare_now = |q: &Project| Cells::of_scene(&model::scene_by_id(q, &bare).unwrap().scene, g.w, g.h);
        assert!(bare_now(&q).c.iter().all(|&c| c == OPEN));
        let q = set_background(&keep(&q, &bg, Some(&g)), &bare, &bg);
        assert_eq!(bare_now(&q), g);
        let painted = crate::walls::update(&q, &bare, g.w, g.h, |c| c.clear((1, 0, 24, 20), OPEN));
        assert_ne!(bare_now(&painted), g);
        assert_eq!(bare_now(&set_background(&painted, &bare, &bg)), bare_now(&painted));
    }
}
