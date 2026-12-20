//! Drawing walls faster (phase 28, `docs/editor.md`): a scene's collision grid as cells, the
//! Walls tool's shapes (a brush of 1, 2 or 4 cells, a line, a rectangle filled or outlined,
//! a fill of the area enclosed), and a rectangle of cells to select, copy, cut, paste, move
//! and flip, within a scene and between scenes, carrying the actors, triggers, areas and
//! collectables standing on them when asked. The walls are the same `collision` rows, so the
//! engine and the cart don't change.

use serde_json::{Value, json};

use crate::model::{self, LADDER, ONE_WAY, OPEN, WALL};
use crate::project::Project;

/// A grid of cells, `w` across and `h` down: `.` open, `#` wall, `-` one-way, `H` ladder.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Cells {
    pub w: usize,
    pub h: usize,
    pub c: Vec<u8>,
}

impl std::fmt::Debug for Cells {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Cells {}x{} {:#?}", self.w, self.h, self.rows())
    }
}

/// A rectangle of cells: left, top, columns, rows.
pub type CellRect = (i64, i64, i64, i64);

impl Cells {
    pub fn new(w: usize, h: usize) -> Cells {
        Cells { w, h, c: vec![OPEN; w * h] }
    }

    /// A scene's walls, `cols` by `rows` (open where its grid has none).
    pub fn of_scene(scene: &Value, cols: usize, rows: usize) -> Cells {
        let mut g = Cells::new(cols, rows);
        for y in 0..rows {
            for x in 0..cols {
                g.c[y * cols + x] = model::cell(scene, x, y);
            }
        }
        g
    }

    /// Cells from rows of text (each row as long as the first; a short one is open after).
    pub fn from_rows(rows: &[String]) -> Cells {
        let w = rows.iter().map(String::len).max().unwrap_or(0);
        let mut g = Cells::new(w, rows.len());
        for (y, r) in rows.iter().enumerate() {
            for (x, b) in r.bytes().enumerate() {
                g.c[y * w + x] = if matches!(b, WALL | ONE_WAY | LADDER) { b } else { OPEN };
            }
        }
        g
    }

    pub fn rows(&self) -> Vec<String> {
        self.c.chunks(self.w.max(1)).take(self.h).map(|r| String::from_utf8_lossy(r).into_owned()).collect()
    }

    pub fn at(&self, x: i64, y: i64) -> u8 {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 { OPEN } else { self.c[y as usize * self.w + x as usize] }
    }

    pub fn inside(&self, x: i64, y: i64) -> bool {
        x >= 0 && y >= 0 && x < self.w as i64 && y < self.h as i64
    }

    pub fn set(&mut self, x: i64, y: i64, v: u8) {
        if self.inside(x, y) {
            self.c[y as usize * self.w + x as usize] = v;
        }
    }

    /// The cells of rectangle `r` (open past the grid's edges).
    pub fn crop(&self, r: CellRect) -> Cells {
        let mut out = Cells::new(r.2.max(0) as usize, r.3.max(0) as usize);
        for y in 0..r.3 {
            for x in 0..r.2 {
                out.set(x, y, self.at(r.0 + x, r.1 + y));
            }
        }
        out
    }

    /// `src` put with its top-left at `x`, `y`, the cells off the grid left out.
    pub fn put(&mut self, src: &Cells, x: i64, y: i64) {
        for sy in 0..src.h as i64 {
            for sx in 0..src.w as i64 {
                self.set(x + sx, y + sy, src.at(sx, sy));
            }
        }
    }

    /// Every cell of rectangle `r` made `v`.
    pub fn clear(&mut self, r: CellRect, v: u8) {
        for y in r.1..r.1 + r.3 {
            for x in r.0..r.0 + r.2 {
                self.set(x, y, v);
            }
        }
    }

    /// Mirrored left to right.
    pub fn flipped_across(&self) -> Cells {
        let mut out = self.clone();
        for y in 0..self.h as i64 {
            for x in 0..self.w as i64 {
                out.set(self.w as i64 - 1 - x, y, self.at(x, y));
            }
        }
        out
    }

    /// Mirrored top to bottom.
    pub fn flipped_down(&self) -> Cells {
        let mut out = self.clone();
        for y in 0..self.h as i64 {
            for x in 0..self.w as i64 {
                out.set(x, self.h as i64 - 1 - y, self.at(x, y));
            }
        }
        out
    }

    /// Written into a scene as its `collision` rows.
    pub fn write(&self, scene: &mut Value) {
        scene["collision"] = json!(self.rows());
    }
}

/// The cells of a line from `a` to `b`, each touching the last by a side or a corner.
pub fn line(a: (i64, i64), b: (i64, i64)) -> Vec<(i64, i64)> {
    let (dx, dy) = ((b.0 - a.0).abs(), -(b.1 - a.1).abs());
    let (sx, sy) = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
    let (mut x, mut y, mut err) = (a.0, a.1, dx + dy);
    let mut out = vec![];
    loop {
        out.push((x, y));
        if (x, y) == b {
            return out;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// The rectangle with corners `a` and `b` (both inside it).
pub fn rect_of(a: (i64, i64), b: (i64, i64)) -> CellRect {
    (a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs() + 1, (a.1 - b.1).abs() + 1)
}

/// The cells of a rectangle: all of them, or its edge.
pub fn rect(r: CellRect, filled: bool) -> Vec<(i64, i64)> {
    let mut out = vec![];
    for y in r.1..r.1 + r.3 {
        for x in r.0..r.0 + r.2 {
            if filled || x == r.0 || y == r.1 || x == r.0 + r.2 - 1 || y == r.1 + r.3 - 1 {
                out.push((x, y));
            }
        }
    }
    out
}

/// The cells the brush of `size` (1, 2 or 4) covers at each of `cells`: a square with the
/// cell at its middle (up and left of it, for the even sizes).
pub fn brush(cells: &[(i64, i64)], size: i64) -> Vec<(i64, i64)> {
    let back = (size - 1) / 2;
    let mut out = vec![];
    for &(x, y) in cells {
        for j in 0..size {
            for i in 0..size {
                let c = (x - back + i, y - back + j);
                if !out.contains(&c) {
                    out.push(c);
                }
            }
        }
    }
    out
}

/// The area a fill at `at` reaches: the cells like it joined to it by their sides.
pub fn fill(g: &Cells, at: (i64, i64)) -> Vec<(i64, i64)> {
    if !g.inside(at.0, at.1) {
        return vec![];
    }
    let like = g.at(at.0, at.1);
    let mut seen = vec![false; g.w * g.h];
    let mut stack = vec![at];
    let mut out = vec![];
    while let Some((x, y)) = stack.pop() {
        if !g.inside(x, y) || g.at(x, y) != like || seen[y as usize * g.w + x as usize] {
            continue;
        }
        seen[y as usize * g.w + x as usize] = true;
        out.push((x, y));
        stack.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
    }
    out
}

/// Each of `cells` made `v`; whether any changed.
pub fn paint(g: &mut Cells, cells: &[(i64, i64)], v: u8) -> bool {
    let mut changed = false;
    for &(x, y) in cells {
        if g.inside(x, y) && g.at(x, y) != v {
            g.set(x, y, v);
            changed = true;
        }
    }
    changed
}

/// A scene with its walls changed by `f` (its grid fitted to `cols` by `rows` first).
pub fn update(p: &Project, sid: &str, cols: usize, rows: usize, f: impl FnOnce(&mut Cells)) -> Project {
    model::update_scene(p, sid, |s| {
        model::fit_collision(s, cols, rows);
        let mut g = Cells::of_scene(s, cols, rows);
        f(&mut g);
        g.write(s);
    })
}

// ------------------------------------------------------------------- what stands on them

/// The lists of a scene that hold things placed on it, and where each keeps its position.
const THINGS: [(&str, &str); 4] = [("actors", ""), ("triggers", "rect"), ("animatedAreas", ""), ("collectables", "")];

/// A thing standing on cells taken: which list it's in, its id there, itself, and its
/// position from the top-left of the cells, in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Thing {
    pub list: String,
    pub id: String,
    pub v: Value,
    pub dx: i64,
    pub dy: i64,
}

fn pos_of<'a>(list: &str, v: &'a Value) -> &'a Value {
    match THINGS.iter().find(|t| t.0 == list) {
        Some((_, "rect")) => &v["rect"],
        _ => v,
    }
}

fn pos_mut<'a>(list: &str, v: &'a mut Value) -> &'a mut Value {
    match THINGS.iter().find(|t| t.0 == list) {
        Some((_, "rect")) => &mut v["rect"],
        _ => v,
    }
}

/// The things of a scene whose position (an actor's origin, a trigger's top-left) is on the
/// cells of `r`.
pub fn things_on(scene: &Value, r: CellRect) -> Vec<Thing> {
    let mut out = vec![];
    for (list, _) in THINGS {
        for (id, v) in scene[list].as_object().into_iter().flatten() {
            let at = pos_of(list, v);
            let (x, y) = (at["x"].as_i64().unwrap_or(0), at["y"].as_i64().unwrap_or(0));
            let (dx, dy) = (x - r.0 * 8, y - r.1 * 8);
            if dx >= 0 && dy >= 0 && dx < r.2 * 8 && dy < r.3 * 8 {
                out.push(Thing { list: list.to_owned(), id: id.clone(), v: v.clone(), dx, dy });
            }
        }
    }
    out
}

/// Cells taken from a scene (copied, cut, a selection lifted to move, or a wall stamp) and
/// what stands on them: placed where `at` is, until a click puts them down.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Taken {
    pub cells: Cells,
    pub things: Vec<Thing>,
}

impl Taken {
    pub fn flipped_across(&self) -> Taken {
        let w = self.cells.w as i64 * 8;
        let things = self.things.iter().map(|t| Thing { dx: w - 1 - t.dx, ..t.clone() }).collect();
        Taken { cells: self.cells.flipped_across(), things }
    }

    pub fn flipped_down(&self) -> Taken {
        let h = self.cells.h as i64 * 8;
        let things = self.things.iter().map(|t| Thing { dy: h - 1 - t.dy, ..t.clone() }).collect();
        Taken { cells: self.cells.flipped_down(), things }
    }
}

/// The cells of `r` in a scene, with what stands on them when `carry`.
pub fn take(scene: &Value, cols: usize, rows: usize, r: CellRect, carry: bool) -> Taken {
    Taken { cells: Cells::of_scene(scene, cols, rows).crop(r), things: if carry { things_on(scene, r) } else { vec![] } }
}

/// The cells of `r` opened, and what stands on them removed when `carry`.
pub fn cut(p: &Project, sid: &str, cols: usize, rows: usize, r: CellRect, carry: bool) -> Project {
    let gone: Vec<Thing> = if carry { model::scene_by_id(p, sid).map_or(vec![], |s| things_on(&s.scene, r)) } else { vec![] };
    let q = update(p, sid, cols, rows, |g| g.clear(r, OPEN));
    model::update_scene(&q, sid, |s| {
        for t in &gone {
            if let Some(o) = s[t.list.as_str()].as_object_mut() {
                o.remove(&t.id);
            }
        }
    })
}

/// `t` put down in scene `sid` with its top-left at cell `at`: its cells, and copies of what
/// stood on them (fresh ids; an actor's scripts with fresh event ids).
pub fn put(p: &Project, sid: &str, cols: usize, rows: usize, t: &Taken, at: (i64, i64)) -> Project {
    let mut q = update(p, sid, cols, rows, |g| g.put(&t.cells, at.0, at.1));
    for th in &t.things {
        let (x, y) = (at.0 * 8 + th.dx, at.1 * 8 + th.dy);
        if th.list == "actors" {
            if let Some((next, _)) = crate::template::paste_actor(&q, sid, &th.v, (x, y)) {
                q = next;
            }
            continue;
        }
        let prefix = th.id.split_once('_').map_or(th.id.as_str(), |(a, _)| a);
        let id = model::new_id(&q, if prefix.is_empty() { "x" } else { prefix });
        let mut v = th.v.clone();
        let at = pos_mut(&th.list, &mut v);
        at["x"] = x.into();
        at["y"] = y.into();
        crate::template::fresh_events(&q, &mut v["scripts"]);
        q = model::update_scene(&q, sid, |s| {
            if !s[th.list.as_str()].is_object() {
                s[th.list.as_str()] = json!({});
            }
            s[th.list.as_str()][&id] = v;
        });
    }
    q
}

/// The cells of `from` moved to `to` (their top-left cells), what stands on them with them
/// when `carry`: one change.
pub fn move_cells(p: &Project, sid: &str, cols: usize, rows: usize, from: CellRect, to: (i64, i64), t: &Taken) -> Project {
    let q = update(p, sid, cols, rows, |g| {
        g.clear(from, OPEN);
        g.put(&t.cells, to.0, to.1);
    });
    model::update_scene(&q, sid, |s| {
        for th in &t.things {
            let v = &mut s[th.list.as_str()][&th.id];
            if v.is_object() {
                let at = pos_mut(&th.list, v);
                at["x"] = (to.0 * 8 + th.dx).into();
                at["y"] = (to.1 * 8 + th.dy).into();
            }
        }
    })
}

// ------------------------------------------------------------------------- the clipboard

/// What a copy puts on the system clipboard, then the cells' rows: a paste of it pastes the
/// cells kept in the editor (with what stood on them), or, from elsewhere, the rows.
pub const CLIP_TEXT: &str = "GC COMplete Studio walls";
const CLIP_ID: &str = "walls-clipboard";

/// The clipboard's text for `t`.
pub fn clip_text(t: &Taken) -> String {
    format!("{CLIP_TEXT}\n{}", t.cells.rows().join("\n"))
}

/// Cells taken, kept for pasting (in this scene or another).
pub fn keep(ctx: &egui::Context, t: &Taken) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(CLIP_ID), t.clone()));
    ctx.copy_text(clip_text(t));
}

/// What a paste of `text` gives: the cells kept, when it's their text; rows of cells pasted
/// from elsewhere; or nothing.
pub fn pasted(ctx: &egui::Context, text: &str) -> Option<Taken> {
    let rows: Vec<String> = text.strip_prefix(CLIP_TEXT)?.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
    let kept = ctx.data(|d| d.get_temp::<Taken>(egui::Id::unique(CLIP_ID)));
    match kept {
        Some(t) if t.cells.rows() == rows => Some(t),
        _ if rows.iter().all(|r| r.bytes().all(|b| matches!(b, OPEN | WALL | ONE_WAY | LADDER))) && !rows.is_empty() => Some(Taken { cells: Cells::from_rows(&rows), things: vec![] }),
        _ => None,
    }
}

/// The cells kept, for a paste from the keys when no text came with it.
pub fn kept(ctx: &egui::Context) -> Option<Taken> {
    ctx.data(|d| d.get_temp::<Taken>(egui::Id::unique(CLIP_ID)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(rows: &[&str]) -> Cells {
        Cells::from_rows(&rows.iter().map(|r| r.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn shapes_cover_their_cells() {
        assert_eq!(line((0, 0), (3, 0)), vec![(0, 0), (1, 0), (2, 0), (3, 0)]);
        assert_eq!(line((0, 0), (2, 2)), vec![(0, 0), (1, 1), (2, 2)]);
        assert_eq!(line((3, 1), (0, 0)).len(), 4);
        assert_eq!(rect_of((3, 4), (1, 2)), (1, 2, 3, 3));
        assert_eq!(rect((0, 0, 3, 3), true).len(), 9);
        assert_eq!(rect((0, 0, 3, 3), false).len(), 8, "the edge, not the middle");
        assert_eq!(brush(&[(5, 5)], 1), vec![(5, 5)]);
        assert_eq!(brush(&[(5, 5)], 2), vec![(5, 5), (6, 5), (5, 6), (6, 6)]);
        let four = brush(&[(5, 5)], 4);
        assert_eq!(four.len(), 16);
        assert!(four.contains(&(4, 4)) && four.contains(&(7, 7)));
    }

    #[test]
    fn a_fill_takes_the_area_enclosed() {
        let g = grid(&["#####", "#..##", "#.#.#", "#####"]);
        let inside = fill(&g, (1, 1));
        assert_eq!(inside.len(), 3, "the three open cells joined by their sides: {inside:?}");
        assert!(!inside.contains(&(3, 2)), "a cell touching only by a corner is another area");
        assert_eq!(fill(&g, (0, 0)).len(), 16, "the walls, all joined");
        assert!(fill(&g, (9, 9)).is_empty());
    }

    #[test]
    fn cells_are_cropped_put_and_flipped() {
        let g = grid(&["#.-", "H.."]);
        assert_eq!(g.rows(), ["#.-", "H.."]);
        assert_eq!(g.flipped_across().rows(), ["-.#", "..H"]);
        assert_eq!(g.flipped_down().rows(), ["H..", "#.-"]);
        assert_eq!(g.crop((1, 0, 3, 2)).rows(), [".-.", "..."], "open past the edge");
        let mut big = Cells::new(4, 3);
        big.put(&g, 2, 2);
        assert_eq!(big.rows(), ["....", "....", "..#."], "cut at the edges");
    }

    #[test]
    fn wall_stamps_are_made_renamed_and_deleted() {
        let p = crate::template::blank_project("Walls");
        let cells = grid(&["#.#", "###"]);
        let (p, path) = make(&p, "Gate: big", &cells);
        assert_eq!(path, "walls/gate__big.json");
        let v = p.read_json(&path).unwrap();
        assert_eq!((v["format"].as_str(), v["version"].as_i64(), v["name"].as_str()), (Some("gcs-walls"), Some(1), Some("Gate: big")));
        assert_eq!(v["walls"], json!(["#.#", "###"]));
        // A second of the same name gets a file of its own.
        let (p, again) = make(&p, "Gate: big", &cells);
        assert_eq!(again, "walls/gate__big_2.json");
        let p = rename(&p, &path, " Gate ");
        let names: Vec<String> = in_game(&p).into_iter().map(|w| w.name).collect();
        assert_eq!(names, ["Gate", "Gate: big"]);
        assert_eq!(in_game(&p)[0].cells, cells);
        assert_eq!(in_game(&rename(&p, &path, "  ")), in_game(&p), "an empty name changes nothing");
        let p = remove(&p, &path);
        assert_eq!(in_game(&p).len(), 1);
    }

    #[test]
    fn the_presets_fit_the_scene_type() {
        let top: Vec<String> = presets(false).into_iter().map(|w| w.name).collect();
        assert_eq!(top, ["Room outline", "Doorway across", "Doorway down", "Platform", "Stairs"]);
        let plat = presets(true);
        assert!(plat.iter().any(|w| w.name == "Ladder" && w.cells.rows() == ["H"; 6]));
        assert!(plat.iter().any(|w| w.name == "One-way ledge" && w.cells.rows() == ["------"]));
        let room = &plat[0].cells;
        assert_eq!((room.w, room.h), (model::GRID_W, model::GRID_H), "a one-screen room");
        assert_eq!(room.rows()[1], format!("#{}#", ".".repeat(23)));
    }

    #[test]
    fn what_stands_on_cells_goes_with_them() {
        let mut p = crate::template::blank_project("Walls");
        let sc = "sc_start";
        let (q, a) = model::add_actor(&p, sc, model::sprites(&p)[0]["id"].as_str().unwrap(), 20, 20);
        let (q, t) = model::add_trigger(&q, sc, 100, 100, 16, 16);
        p = q;
        let s = model::scene_by_id(&p, sc).unwrap().scene;
        let on = things_on(&s, (2, 2, 2, 2));
        assert_eq!(on.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), [a.as_str()], "the actor at (20, 20), on cells 2-3");
        assert_eq!((on[0].dx, on[0].dy), (4, 4));
        // Moved: the walls and the actor; the trigger stays.
        let p = update(&p, sc, 25, 20, |g| g.set(2, 2, WALL));
        let tk = take(&model::scene_by_id(&p, sc).unwrap().scene, 25, 20, (2, 2, 2, 2), true);
        let p = move_cells(&p, sc, 25, 20, (2, 2, 2, 2), (10, 5), &tk);
        let s = model::scene_by_id(&p, sc).unwrap().scene;
        assert_eq!((model::cell(&s, 2, 2), model::cell(&s, 10, 5)), (OPEN, WALL));
        assert_eq!((s["actors"][&a]["x"].as_i64(), s["actors"][&a]["y"].as_i64()), (Some(84), Some(44)));
        assert_eq!(s["triggers"][&t]["rect"]["x"], 100);
        // Pasted: a copy, with an id of its own.
        let p = put(&p, sc, 25, 20, &tk, (0, 10));
        let s = model::scene_by_id(&p, sc).unwrap().scene;
        assert_eq!(s["actors"].as_object().unwrap().len(), 2);
        assert_eq!(model::cell(&s, 0, 10), WALL);
        // Cut: the cells opened and the actor gone.
        let p = cut(&p, sc, 25, 20, (10, 5, 2, 2), true);
        let s = model::scene_by_id(&p, sc).unwrap().scene;
        assert!(s["actors"].get(&a).is_none());
        assert_eq!(model::cell(&s, 10, 5), OPEN);
        // Flipped: the things mirrored inside the cells.
        let f = tk.flipped_across();
        assert_eq!((f.things[0].dx, f.things[0].dy), (11, 4));
    }
}

// ----------------------------------------------------------------------------- the tool

/// The Walls tool's shapes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// Paints the cells it's dragged over, in a size: on a cell of the kind picked, rubs out.
    Brush,
    Line,
    /// Filled, or its edge.
    Rect,
    /// The area enclosed: the cells like the one clicked, joined to it by their sides.
    Fill,
    /// A rectangle of cells, to copy, cut, move, flip or delete.
    Select,
    /// A wall stamp from the palette, put down where it's clicked, again and again.
    Stamp,
}

/// Each shape: its name, key and icon, and what it does. The pixel editor's keys.
pub const SHAPES: [(Shape, &str, egui::Key, &str, &str); 6] = [
    (Shape::Brush, "Brush", crate::keys::paint::PENCIL, crate::icons::BRUSH, "click or drag to paint cells; on a cell of the kind picked, it rubs them out"),
    (Shape::Line, "Line", crate::keys::paint::LINE, crate::icons::LINE, "drag from one end to the other"),
    (Shape::Rect, "Rectangle", crate::keys::paint::RECT, crate::icons::SQUARE, "drag from corner to corner; filled, or its edge (press U again)"),
    (Shape::Fill, "Fill", crate::keys::paint::FILL, crate::icons::FILL, "click inside an area to fill it: the cells like it, joined by their sides"),
    (Shape::Select, "Select walls", crate::keys::paint::SELECT, crate::icons::SELECTION, "drag a rectangle; then Ctrl+C, Ctrl+X, Ctrl+V, Delete, or drag it to move it"),
    (Shape::Stamp, "Wall stamps", egui::Key::K, crate::icons::STAMP, "pick one below, then click to put it down, as often as you like"),
];

/// The kinds of cell the tool paints: name, what it is, icon. One-way and ladder cells are
/// for platformers.
pub const KINDS: [(u8, &str, &str, &str); 4] = [
    (WALL, "Wall", "Solid: nothing passes through", crate::icons::WALL),
    (ONE_WAY, "One-way", "A platform the player jumps up through and stands on", crate::icons::ARROW_UP),
    (LADDER, "Ladder", "Climbed with Up and Down; the player can stand on its top", crate::icons::LADDER),
    (OPEN, "Rub out", "Open cells: the shapes rub walls out (E)", crate::icons::ERASER),
];

/// The brush's sizes, in cells.
pub const SIZES: [i64; 3] = [1, 2, 4];

/// The walls' colours on a canvas.
pub const WALL_FILL: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(220, 40, 40, 90);
pub const ONE_WAY_EDGE: egui::Color32 = egui::Color32::from_rgb(240, 160, 30);
pub const ONE_WAY_FILL: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(240, 160, 30, 40);
pub const LADDER_LINE: egui::Color32 = egui::Color32::from_rgb(60, 200, 90);
const SELECTED: egui::Color32 = egui::Color32::from_rgb(90, 170, 255);

/// Cells taken and following the pointer until a click puts them down: pasted, or a
/// selection being moved (`from`, its place before).
#[derive(Debug, Clone)]
pub struct Float {
    pub taken: Taken,
    /// The cell its top-left is over.
    pub at: (i64, i64),
    /// The cell of it the pointer holds.
    grab: (i64, i64),
    from: Option<CellRect>,
    /// A wall stamp: put down again at each click, until Esc.
    again: bool,
}

#[derive(Debug, Clone)]
enum Drag {
    Paint { paint: u8, last: (i64, i64) },
    Shape { from: (i64, i64), to: (i64, i64) },
    Select { from: (i64, i64), to: (i64, i64) },
    Move,
}

/// The Walls tool's choices and what it's doing.
#[derive(Debug, Clone)]
pub struct WallTool {
    pub shape: Shape,
    pub filled: bool,
    /// The brush's and line's size in cells (1, 2 or 4).
    pub size: i64,
    /// The kind of cell painted (`OPEN` rubs out).
    pub kind: u8,
    /// Whether the actors, triggers, areas and collectables standing on cells copied, cut or
    /// moved go with them.
    pub carry: bool,
    pub sel: Option<CellRect>,
    pub float: Option<Float>,
    drag: Option<Drag>,
    strokes: u32,
}

impl Default for WallTool {
    fn default() -> Self {
        WallTool { shape: Shape::Brush, filled: true, size: 1, kind: WALL, carry: false, sel: None, float: None, drag: None, strokes: 0 }
    }
}

impl WallTool {
    /// The help line for the status bar.
    pub fn help(&self, platformer: bool) -> String {
        let (_, name, _, _, what) = SHAPES.iter().find(|s| s.0 == self.shape).unwrap();
        let kinds = if platformer { "Pick Wall, One-way, Ladder or Rub out" } else { "Pick Wall or Rub out" };
        if self.float.as_ref().is_some_and(|f| f.again) {
            return "Click to put the wall stamp down, as often as you like; Esc when done.".into();
        }
        if self.float.is_some() {
            return "Click to put the cells down; Esc to drop them. Flip them across or down above first.".into();
        }
        format!("{name}: {what}. {kinds} above; B, L, U, G, M and K pick the shapes.")
    }

    /// Ready to put `t` down, following the pointer, its middle held.
    pub fn hold(&mut self, t: Taken, at: (i64, i64)) {
        let grab = (t.cells.w as i64 / 2, t.cells.h as i64 / 2);
        self.float = Some(Float { at: (at.0 - grab.0, at.1 - grab.1), grab, taken: t, from: None, again: false });
        self.shape = Shape::Select;
    }

    /// Another shape: a wall stamp held is dropped.
    pub fn set_shape(&mut self, s: Shape) {
        if s != Shape::Stamp && self.float.as_ref().is_some_and(|f| f.again) {
            self.float = None;
        }
        self.shape = s;
    }

    /// A wall stamp to put down, following the pointer, put down at each click until Esc.
    pub fn hold_stamp(&mut self, cells: Cells, at: (i64, i64)) {
        let grab = (cells.w as i64 / 2, cells.h as i64 / 2);
        self.float = Some(Float { at: (at.0 - grab.0, at.1 - grab.1), grab, taken: Taken { cells, things: vec![] }, from: None, again: true });
        self.shape = Shape::Stamp;
        self.sel = None;
    }
}

/// The kinds a scene's Walls tool paints.
pub fn kinds(platformer: bool) -> Vec<(u8, &'static str, &'static str, &'static str)> {
    KINDS.into_iter().filter(|k| platformer || matches!(k.0, WALL | OPEN)).collect()
}

/// The tool's bar: the kind of cell, the shape, the brush size or filled, and with cells
/// selected or held, Flip across, Flip down and whether what stands on them goes too.
pub fn toolbar(ui: &mut egui::Ui, t: &mut WallTool, h: &mut crate::history::History, sid: &str, cols: usize, rows: usize, platformer: bool) {
    if !platformer && !matches!(t.kind, WALL | OPEN) {
        t.kind = WALL;
    }
    for (k, name, tip, glyph) in kinds(platformer) {
        if crate::theme::icon_toggle(ui, t.kind == k, glyph, name, &format!("{name}: {tip}")).clicked() {
            t.kind = k;
        }
    }
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
    for (s, name, key, glyph, what) in SHAPES {
        if crate::theme::icon_toggle(ui, t.shape == s, glyph, name, &format!("{name} ({}): {what}", key.name())).clicked() {
            t.set_shape(s);
        }
    }
    match t.shape {
        Shape::Brush | Shape::Line => {
            for n in SIZES {
                let name = format!("{n} cell{}", if n == 1 { "" } else { "s" });
                let r = ui.add(egui::Button::selectable(t.size == n, n.to_string()).min_size(egui::vec2(24.0, 28.0)));
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, t.size == n, format!("Size {name}")));
                if r.on_hover_text(format!("Size: {name} across ([ and ])")).clicked() {
                    t.size = n;
                }
            }
        }
        Shape::Rect => {
            let r = ui.add(egui::Button::selectable(t.filled, "Filled"));
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, t.filled, "Filled"));
            if r.on_hover_text("Filled, or only its edge (U)").clicked() {
                t.filled = !t.filled;
            }
        }
        _ => {}
    }
    // Selecting's (and a held stamp's) actions, always there, greyed while they don't apply,
    // so the toolbar never changes its size, nor moves the canvas, under a drag.
    if !matches!(t.shape, Shape::Select | Shape::Stamp) && t.float.is_none() {
        return;
    }
    ui.add_space(6.0);
    let held = t.float.is_some();
    ui.add_enabled_ui(t.sel.is_some() || held, |ui| {
        if crate::theme::icon_button(ui, crate::icons::FLIP, "Flip across: mirror the cells left to right").clicked() {
            flip(t, h, sid, cols, rows, true);
        }
        if crate::theme::icon_button(ui, crate::icons::FLIP_VERTICAL, "Flip down: mirror the cells top to bottom").clicked() {
            flip(t, h, sid, cols, rows, false);
        }
    });
    if t.shape == Shape::Stamp {
        return;
    }
    ui.checkbox(&mut t.carry, "With what's on them")
        .on_hover_text("Copy, cut and move the actors, doors and triggers, areas and collectables standing on the cells too");
    if ui.add_enabled(t.sel.is_some() && !held, egui::Button::new("Make a wall stamp")).on_hover_text("Keep the cells selected as a wall stamp of the game's, to put down in any of its scenes").clicked()
        && let Some(r) = t.sel
    {
        let p = h.present.clone();
        if let Some(s) = model::scene_by_id(&p, sid) {
            let cells = Cells::of_scene(&s.scene, cols, rows).crop(r);
            let name = (1..).map(|n| format!("Wall stamp {n}")).find(|n| !in_game(&p).iter().any(|w| &w.name == n)).unwrap();
            let (q, _) = make(&p, &name, &cells);
            h.apply(q, None);
            t.shape = Shape::Stamp;
            t.sel = None;
        }
    }
}

/// The cells held, or else those selected, mirrored.
fn flip(t: &mut WallTool, h: &mut crate::history::History, sid: &str, cols: usize, rows: usize, across: bool) {
    if let Some(f) = &mut t.float {
        f.taken = if across { f.taken.flipped_across() } else { f.taken.flipped_down() };
    } else if let Some(r) = t.sel {
        let p = h.present.clone();
        h.apply(
            update(&p, sid, cols, rows, |g| {
                let c = g.crop(r);
                g.put(&if across { c.flipped_across() } else { c.flipped_down() }, r.0, r.1);
            }),
            None,
        );
    }
}

/// The tool's keys (while nothing is typed in): its shapes, the brush's size, E for rubbing
/// out, Esc, and copy, cut and paste. `hover`: the cell under the pointer, where a paste goes.
#[allow(clippy::too_many_arguments)]
pub fn keys(ui: &mut egui::Ui, t: &mut WallTool, h: &mut crate::history::History, sid: &str, scene: &Value, cols: usize, rows: usize, hover: Option<(i64, i64)>) {
    let mut acts = vec![];
    ui.input_mut(|i| {
        for (s, _, key, _, _) in SHAPES {
            if i.consume_key(egui::Modifiers::NONE, key) {
                if s == Shape::Rect && t.shape == Shape::Rect {
                    t.filled = !t.filled;
                }
                t.set_shape(s);
            }
        }
        if i.consume_key(egui::Modifiers::NONE, crate::keys::paint::ERASER) {
            t.kind = if t.kind == OPEN { WALL } else { OPEN };
        }
        let k = SIZES.iter().position(|&n| n == t.size).unwrap_or(0);
        if i.consume_key(egui::Modifiers::NONE, egui::Key::OpenBracket) {
            t.size = SIZES[k.saturating_sub(1)];
        }
        if i.consume_key(egui::Modifiers::NONE, egui::Key::CloseBracket) {
            t.size = SIZES[(k + 1).min(SIZES.len() - 1)];
        }
        if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
            if t.float.is_some() {
                t.float = None;
            } else {
                t.sel = None;
            }
        }
        for e in &i.events {
            match e {
                egui::Event::Copy => acts.push((false, None)),
                egui::Event::Cut => acts.push((true, None)),
                egui::Event::Paste(text) => acts.push((false, Some(text.clone()))),
                _ => {}
            }
        }
    });
    let p = h.present.clone();
    for (cutting, paste) in acts {
        match paste {
            Some(text) => {
                if let Some(taken) = pasted(ui.ctx(), &text) {
                    let at = hover.or(t.sel.map(|r| (r.0 + taken.cells.w as i64 / 2, r.1 + taken.cells.h as i64 / 2))).unwrap_or((cols as i64 / 2, rows as i64 / 2));
                    t.hold(taken, at);
                }
            }
            None => {
                let Some(r) = t.sel else { continue };
                keep(ui.ctx(), &take(scene, cols, rows, r, t.carry));
                if cutting {
                    h.apply(cut(&p, sid, cols, rows, r, t.carry), None);
                }
            }
        }
    }
}

/// Deletes the cells selected (and what stands on them, when it goes with them): whether
/// there were any.
pub fn delete(t: &mut WallTool, h: &mut crate::history::History, sid: &str, cols: usize, rows: usize) -> bool {
    let Some(r) = t.sel else { return false };
    let p = h.present.clone();
    h.apply(cut(&p, sid, cols, rows, r, t.carry), None);
    true
}

/// The tool on a canvas: the pointer's presses and drags, and what it shows (the cells under
/// it, a shape being drawn, the selection, cells held). `cell_at` gives the cell under a
/// point on the screen (outside the grid too); `cell_rect` a rectangle of cells on the screen.
#[allow(clippy::too_many_arguments)]
pub fn canvas(
    ui: &egui::Ui,
    resp: &egui::Response,
    painter: &egui::Painter,
    t: &mut WallTool,
    h: &mut crate::history::History,
    sid: &str,
    scene: &Value,
    cols: usize,
    rows: usize,
    panning: bool,
    cell_at: &dyn Fn(egui::Pos2) -> (i64, i64),
    cell_rect: &dyn Fn(CellRect) -> egui::Rect,
) {
    let p = h.present.clone();
    let clamp = |c: (i64, i64)| (c.0.clamp(0, cols as i64 - 1), c.1.clamp(0, rows as i64 - 1));
    let grid = Cells::of_scene(scene, cols, rows);
    let hover = resp.hover_pos().map(cell_at);
    if let (Some(f), Some(c)) = (&mut t.float, hover)
        && !matches!(t.drag, Some(Drag::Move))
    {
        f.at = (c.0 - f.grab.0, c.1 - f.grab.1);
    }
    let pressed = !panning && (resp.drag_started() || (resp.clicked() && t.drag.is_none()));
    let down_at = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos());
    if pressed && let Some(pos) = down_at {
        let c = clamp(cell_at(pos));
        t.strokes += 1;
        if let Some(f) = t.float.take() {
            // Cells held go down where they are; a wall stamp stays held for the next.
            h.apply(put(&p, sid, cols, rows, &f.taken, f.at), None);
            if f.again {
                t.float = Some(f);
            } else {
                t.sel = Some((f.at.0, f.at.1, f.taken.cells.w as i64, f.taken.cells.h as i64));
            }
        } else {
            match t.shape {
                Shape::Brush => {
                    let paint = if t.kind != OPEN && grid.at(c.0, c.1) == t.kind { OPEN } else { t.kind };
                    let cells = brush(&[c], t.size);
                    h.apply(update(&p, sid, cols, rows, |g| {
                        paint_cells(g, &cells, paint, t.kind);
                    }), Some(&format!("walls:{}", t.strokes)));
                    t.drag = Some(Drag::Paint { paint, last: c });
                }
                Shape::Line | Shape::Rect => t.drag = Some(Drag::Shape { from: c, to: c }),
                Shape::Fill => {
                    let cells = fill(&grid, c);
                    h.apply(update(&p, sid, cols, rows, |g| {
                        paint(g, &cells, t.kind);
                    }), None);
                }
                // Nothing held: pick a wall stamp first.
                Shape::Stamp => {}
                Shape::Select => match t.sel {
                    Some(r) if c.0 >= r.0 && c.1 >= r.1 && c.0 < r.0 + r.2 && c.1 < r.1 + r.3 => {
                        // Lifted, to move.
                        t.float = Some(Float { taken: take(scene, cols, rows, r, t.carry), at: (r.0, r.1), grab: (c.0 - r.0, c.1 - r.1), from: Some(r), again: false });
                        t.drag = Some(Drag::Move);
                    }
                    _ => {
                        t.sel = None;
                        t.drag = Some(Drag::Select { from: c, to: c });
                    }
                },
            }
        }
    }
    if resp.dragged()
        && !panning
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let c = cell_at(pos);
        match &mut t.drag {
            Some(Drag::Paint { paint, last }) => {
                let c = clamp(c);
                if c != *last {
                    let cells = brush(&line(*last, c), t.size);
                    let (paint, kind) = (*paint, t.kind);
                    *last = c;
                    let mut g = grid.clone();
                    if paint_cells(&mut g, &cells, paint, kind) {
                        h.apply(update(&p, sid, cols, rows, |g| {
                            paint_cells(g, &cells, paint, kind);
                        }), Some(&format!("walls:{}", t.strokes)));
                    }
                }
            }
            Some(Drag::Shape { to, .. } | Drag::Select { to, .. }) => *to = clamp(c),
            Some(Drag::Move) => {
                if let Some(f) = &mut t.float {
                    f.at = (c.0 - f.grab.0, c.1 - f.grab.1);
                }
            }
            None => {}
        }
    }
    if resp.drag_stopped() || (resp.clicked() && t.drag.is_some()) {
        match t.drag.take() {
            Some(Drag::Shape { from, to }) => {
                let cells = shape_cells(t, from, to);
                let kind = t.kind;
                h.apply(update(&p, sid, cols, rows, |g| {
                    paint(g, &cells, kind);
                }), None);
            }
            Some(Drag::Select { from, to }) => {
                // A click without a drag selects nothing.
                t.sel = (from != to || resp.drag_stopped()).then(|| rect_of(from, to));
            }
            Some(Drag::Move) => {
                if let Some(f) = t.float.take() {
                    let from = f.from.unwrap_or((f.at.0, f.at.1, 0, 0));
                    if (from.0, from.1) != f.at {
                        h.apply(move_cells(&p, sid, cols, rows, from, f.at, &f.taken), None);
                    }
                    t.sel = Some((f.at.0, f.at.1, from.2, from.3));
                }
            }
            _ => {}
        }
    }

    // What it shows: the shape being drawn, or the brush under the pointer; the selection;
    // the cells held.
    let ghost = |cells: &[(i64, i64)], kind: u8| {
        for &(x, y) in cells {
            if x >= 0 && y >= 0 && x < cols as i64 && y < rows as i64 {
                draw_cell(painter, cell_rect((x, y, 1, 1)), kind, 0.6);
            }
        }
    };
    match &t.drag {
        Some(Drag::Shape { from, to }) => ghost(&shape_cells(t, *from, *to), t.kind),
        Some(Drag::Select { from, to }) => outline(painter, cell_rect(rect_of(*from, *to))),
        _ if t.float.is_none() && t.shape == Shape::Brush && t.drag.is_none() => {
            if let Some(c) = hover {
                let cells = brush(&[clamp(c)], t.size);
                ghost(&cells, t.kind);
                for &(x, y) in &cells {
                    painter.rect_stroke(cell_rect((x, y, 1, 1)), 0.0, egui::Stroke::new(1.0, egui::Color32::from_white_alpha(160)), egui::StrokeKind::Inside);
                }
            }
        }
        _ => {}
    }
    if let (Some(r), None) = (t.sel, &t.float) {
        outline(painter, cell_rect(r));
    }
    if let Some(f) = &t.float {
        if let Some(r) = f.from {
            painter.rect_filled(cell_rect(r), 0.0, egui::Color32::from_black_alpha(90));
        }
        let c = &f.taken.cells;
        for y in 0..c.h as i64 {
            for x in 0..c.w as i64 {
                let r = cell_rect((f.at.0 + x, f.at.1 + y, 1, 1));
                painter.rect_filled(r, 0.0, egui::Color32::from_black_alpha(70));
                draw_cell(painter, r, c.at(x, y), 1.0);
            }
        }
        for th in &f.taken.things {
            let r = cell_rect((f.at.0, f.at.1, 1, 1));
            let z = r.width() / 8.0;
            let at = r.min + egui::vec2(th.dx as f32 * z, th.dy as f32 * z);
            painter.circle_filled(at, 3.0, SELECTED);
        }
        outline(painter, cell_rect((f.at.0, f.at.1, c.w as i64, c.h as i64)));
    }
}

/// The cells a line or rectangle from `from` to `to` covers.
fn shape_cells(t: &WallTool, from: (i64, i64), to: (i64, i64)) -> Vec<(i64, i64)> {
    match t.shape {
        Shape::Line => brush(&line(from, to), t.size),
        _ => rect(rect_of(from, to), t.filled),
    }
}

/// The brush's paint: rubbing out (on a cell of the kind picked) takes only that kind.
fn paint_cells(g: &mut Cells, cells: &[(i64, i64)], paint: u8, kind: u8) -> bool {
    if paint == OPEN && kind != OPEN {
        let only: Vec<(i64, i64)> = cells.iter().copied().filter(|&(x, y)| g.at(x, y) == kind).collect();
        self::paint(g, &only, OPEN)
    } else {
        self::paint(g, cells, paint)
    }
}

fn outline(painter: &egui::Painter, r: egui::Rect) {
    painter.rect_stroke(r, 0.0, egui::Stroke::new(2.0, SELECTED), egui::StrokeKind::Outside);
}

/// A cell of `kind` drawn in `r` (open: nothing), at `alpha` of its colours.
pub fn draw_cell(painter: &egui::Painter, r: egui::Rect, kind: u8, alpha: f32) {
    let z = r.width() / 8.0;
    match kind {
        WALL => {
            painter.rect_filled(r, 0.0, WALL_FILL.gamma_multiply(alpha * 1.6));
        }
        ONE_WAY => {
            painter.rect_filled(r, 0.0, ONE_WAY_FILL.gamma_multiply(alpha * 1.6));
            painter.rect_filled(egui::Rect::from_min_size(r.min, egui::vec2(r.width(), 2.0 * z)), 0.0, ONE_WAY_EDGE.gamma_multiply(alpha));
        }
        LADDER => {
            let s = egui::Stroke::new(z.max(1.0), LADDER_LINE.gamma_multiply(alpha));
            for rx in [1.0, 6.0] {
                painter.line_segment([r.min + egui::vec2(rx * z, 0.0), r.min + egui::vec2(rx * z, 8.0 * z)], s);
            }
            for ry in [2.0, 6.0] {
                painter.line_segment([r.min + egui::vec2(z, ry * z), r.min + egui::vec2(7.0 * z, ry * z)], s);
            }
        }
        _ => {}
    }
}

// --------------------------------------------------------------------------- wall stamps

/// The folder of a game's wall stamps (`walls/<name>.json`, `gcs-walls`), and of My
/// library's. They're the editor's: the cart only ever gets the cells they put down.
pub const DIR: &str = "walls";

/// A wall stamp: its name, its cells, and the game's file it's kept in (None: a preset, My
/// library's or a picture stamp's walls).
#[derive(Debug, Clone, PartialEq)]
pub struct WallStamp {
    pub name: String,
    pub cells: Cells,
    pub path: Option<String>,
}

fn stamp(name: &str, rows: &[&str]) -> WallStamp {
    WallStamp { name: name.into(), cells: Cells::from_rows(&rows.iter().map(|r| r.to_string()).collect::<Vec<_>>()), path: None }
}

/// The presets to start from: a one-screen room's outline, doorway gaps, a platform and
/// stairs; in platformers a one-way ledge and a ladder too.
pub fn presets(platformer: bool) -> Vec<WallStamp> {
    let edge = |x: usize, y: usize| x == 0 || y == 0 || x == model::GRID_W - 1 || y == model::GRID_H - 1;
    let room: Vec<String> = (0..model::GRID_H).map(|y| (0..model::GRID_W).map(|x| if edge(x, y) { '#' } else { '.' }).collect()).collect();
    let mut out = vec![
        WallStamp { name: "Room outline".into(), cells: Cells::from_rows(&room), path: None },
        stamp("Doorway across", &["....", "...."]),
        stamp("Doorway down", &["..", "..", "..", ".."]),
        stamp("Platform", &["######"]),
        stamp("Stairs", &["...#", "..##", ".###", "####"]),
    ];
    if platformer {
        out.push(stamp("One-way ledge", &["------"]));
        out.push(stamp("Ladder", &["H", "H", "H", "H", "H", "H"]));
    }
    out
}

fn read(files: &Project, path: &str) -> Option<WallStamp> {
    let v = files.read_json(path)?;
    let rows: Vec<String> = v["walls"].as_array()?.iter().filter_map(|r| r.as_str().map(str::to_owned)).collect();
    if rows.is_empty() {
        return None;
    }
    let name = v["name"].as_str().map_or_else(|| crate::stamps::name_of(path.trim_end_matches(".json")), str::to_owned);
    Some(WallStamp { name, cells: Cells::from_rows(&rows), path: Some(path.to_owned()) })
}

/// The game's wall stamps.
pub fn in_game(p: &Project) -> Vec<WallStamp> {
    p.files_in(DIR).iter().filter(|f| f.ends_with(".json")).filter_map(|f| read(p, f)).collect()
}

/// My library's wall stamps.
pub fn mine() -> Vec<WallStamp> {
    let files = crate::library::my_files();
    files.files_in(DIR).iter().filter(|f| f.ends_with(".json")).filter_map(|f| read(&files, f)).map(|w| WallStamp { path: None, ..w }).collect()
}

/// The game's picture stamps that carry walls, as their walls.
pub fn of_pictures(p: &Project) -> Vec<WallStamp> {
    crate::stamps::in_game(p)
        .into_iter()
        .filter(|c| !c.terrain && c.walls.iter().any(|r| r.bytes().any(|b| b != OPEN)))
        .map(|c| WallStamp { name: c.name.clone(), cells: Cells::from_rows(&c.walls), path: None })
        .collect()
}

/// The file of a wall stamp named `name`.
fn file_of(cells: &Cells, name: &str) -> Vec<u8> {
    let mut t = serde_json::to_string_pretty(&json!({ "format": "gcs-walls", "version": 1, "name": name, "walls": cells.rows() })).expect("JSON values serialise");
    t.push('\n');
    t.into_bytes()
}

/// A new wall stamp of the game's: `name`, `cells`. Its path.
pub fn make(p: &Project, name: &str, cells: &Cells) -> (Project, String) {
    let stem: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let stem = if stem.trim_matches('_').is_empty() { "walls".to_owned() } else { stem };
    let path = (1..).map(|n| if n == 1 { format!("{DIR}/{stem}.json") } else { format!("{DIR}/{stem}_{n}.json") }).find(|f| !p.files.contains_key(f)).unwrap();
    (p.with_file(&path, Some(file_of(cells, name))), path)
}

/// The game's wall stamp at `path` renamed.
pub fn rename(p: &Project, path: &str, name: &str) -> Project {
    match read(p, path) {
        Some(w) if !name.trim().is_empty() => p.with_file(path, Some(file_of(&w.cells, name.trim()))),
        _ => p.clone(),
    }
}

/// The game's wall stamp at `path` deleted.
pub fn remove(p: &Project, path: &str) -> Project {
    p.with_file(path, None)
}

/// The game's wall stamp at `path` saved to My library (replacing one of its name there).
pub fn save_mine(p: &Project, path: &str) -> Result<String, String> {
    let dir = crate::library::my_library_dir().ok_or("Choose My library's folder first (the Library view).")?;
    let w = read(p, path).ok_or("The wall stamp is gone.")?;
    let file = dir.join(path);
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(&file, file_of(&w.cells, &w.name)).map_err(|e| format!("{}: {e}", file.display()))?;
    crate::library::reload_my_library();
    Ok(w.name)
}

/// A wall stamp's cells drawn small, filling `r` at most, centred.
fn mini(painter: &egui::Painter, r: egui::Rect, cells: &Cells) {
    let px = (r.width() / cells.w as f32).min(r.height() / cells.h as f32).min(6.0);
    let size = egui::vec2(cells.w as f32 * px, cells.h as f32 * px);
    let at = egui::Rect::from_center_size(r.center(), size);
    painter.rect_filled(at.expand(1.0), 0.0, egui::Color32::from_black_alpha(60));
    for y in 0..cells.h as i64 {
        for x in 0..cells.w as i64 {
            let col = match cells.at(x, y) {
                WALL => egui::Color32::from_rgb(220, 60, 60),
                ONE_WAY => ONE_WAY_EDGE,
                LADDER => LADDER_LINE,
                _ => continue,
            };
            let c = egui::Rect::from_min_size(at.min + egui::vec2(x as f32 * px, y as f32 * px), egui::vec2(px, px));
            painter.rect_filled(c, 0.0, col);
        }
    }
}

/// The wall stamps to put down, by where they come from: the presets, the game's (each with
/// a menu to rename, save to My library or delete), its picture stamps' walls, My
/// library's. A click holds one, to put down with clicks on the scene. `problem`: a message.
pub fn palette(ui: &mut egui::Ui, t: &mut WallTool, h: &mut crate::history::History, platformer: bool, at: (i64, i64), problem: &mut Option<String>) {
    let p = h.present.clone();
    let fits = |w: &WallStamp| platformer || !w.cells.c.iter().any(|&b| matches!(b, ONE_WAY | LADDER));
    let sets = [
        ("In the game", in_game(&p)),
        ("Presets", presets(platformer)),
        ("Picture stamps' walls", of_pictures(&p)),
        ("My library", mine()),
    ];
    let held = t.float.as_ref().filter(|f| f.again).map(|f| f.taken.cells.clone());
    for (heading, set) in sets {
        let set: Vec<WallStamp> = set.into_iter().filter(fits).collect();
        if set.is_empty() {
            continue;
        }
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(heading).size(crate::theme::size::SMALL).color(crate::theme::palette(ui).weak));
            ui.horizontal(|ui| {
            for w in set {
                let on = held.as_ref() == Some(&w.cells);
                let (rect, r) = ui.allocate_exact_size(egui::vec2(84.0, 72.0), egui::Sense::click());
                let pal = crate::theme::palette(ui);
                if on || r.hovered() {
                    ui.painter().rect_filled(rect, 4.0, if on { pal.selection } else { ui.visuals().widgets.hovered.weak_bg_fill });
                }
                mini(ui.painter(), egui::Rect::from_min_max(rect.min + egui::vec2(6.0, 4.0), egui::pos2(rect.max.x - 6.0, rect.max.y - 30.0)), &w.cells);
                let name = ui.painter().layout(w.name.clone(), egui::FontId::proportional(crate::theme::size::SMALL), ui.visuals().text_color(), rect.width() - 4.0);
                let name_at = egui::pos2(rect.center().x - name.size().x / 2.0, rect.max.y - 28.0);
                ui.painter().with_clip_rect(rect).galley(name_at, name, ui.visuals().text_color());
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Wall stamp {}", w.name)));
                let r = r.on_hover_text(format!("{}: {} by {} cells. Click, then click on the scene to put it down; Esc when done.", w.name, w.cells.w, w.cells.h));
                if r.clicked() {
                    t.hold_stamp(w.cells.clone(), at);
                }
                if let Some(path) = w.path.clone() {
                    r.context_menu(|ui| {
                        let id = egui::Id::unique(("wall-stamp-name", &path));
                        let mut name = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| w.name.clone());
                        let e = ui.add(egui::TextEdit::singleline(&mut name).desired_width(140.0));
                        e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Wall stamp's name"));
                        if e.changed() {
                            ui.data_mut(|d| d.insert_temp(id, name.clone()));
                        }
                        if e.lost_focus() || ui.button("Rename").clicked() {
                            h.apply(rename(&p, &path, &name), None);
                            ui.data_mut(|d| d.remove::<String>(id));
                        }
                        if ui.button("Save to My library").clicked() {
                            match save_mine(&p, &path) {
                                Ok(_) => *problem = None,
                                Err(e) => *problem = Some(e),
                            }
                            ui.close();
                        }
                        if ui.button("Delete").clicked() {
                            h.apply(remove(&p, &path), None);
                            ui.close();
                        }
                    });
                }
            }
            });
        });
        ui.add_space(10.0);
    }
}
