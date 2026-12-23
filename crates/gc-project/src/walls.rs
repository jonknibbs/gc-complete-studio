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

/// The clipboard's text for `t`.
pub fn clip_text(t: &Taken) -> String {
    format!("{CLIP_TEXT}\n{}", t.cells.rows().join("\n"))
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
