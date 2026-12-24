//! Particle effects (`particles/*.json`, phase 24; docs/studio.md, Particles): new ones, their
//! frames (squares the engine draws, or pictures of their own sheet), where they are used,
//! copies, and the engine's particles run over a scene for the editor's preview
//! (`gc_studio::particles::Pool`, which is the console's tick for tick). Every function
//! returns a new project; the files keep the format of schemas/particles.schema.json.

use serde_json::{Value, json};

use crate::assets::{self, Asset, Kind};
use crate::events;
use crate::model;
use crate::project::Project;
use gc_studio::image::{GREYS, Pens};
use gc_studio::particles::{Effect, From, PA_MAX, Place, Pool, Shape};

/// The size of a cell in a sheet the editor makes: the largest a particle can be.
pub const CELL: usize = 8;

/// Every effect, in the files' order.
pub fn all(p: &Project) -> Vec<Asset> {
    assets::all(p, Kind::Particles)
}

pub fn find(p: &Project, id: &str) -> Option<Asset> {
    assets::find(p, Kind::Particles, id)
}

/// An effect's name, or `?id`.
pub fn name(p: &Project, id: &str) -> String {
    find(p, id).map_or_else(|| format!("?{id}"), |a| a.name().to_owned())
}

pub fn update(p: &Project, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    assets::update(p, Kind::Particles, id, f)
}

/// Whether an effect falls along the top of the view: the ones a scene's weather can be.
pub fn falls(v: &Value) -> bool {
    v["start"]["kind"] == "top"
}

/// A new effect called `name`: a small burst of dots flying every way.
pub fn add_effect(p: &Project, name: &str) -> (Project, String) {
    let id = model::new_id(p, "fx");
    let v = json!({
        "format": "gcs-particles", "version": 1, "id": id, "name": name,
        "shape": { "frames": [{ "shade": 3, "size": 3 }, { "shade": 2, "size": 2 }], "ticks": 6 },
        "burst": 6, "spread": 32, "speed": [0.5, 1.5], "life": [12, 20]
    });
    (p.with_json(&crate::music::file_for(p, "particles", name), &v), id)
}

/// The library's effect `key` in the game: its copy if there is one (off the shelf), else
/// added. The kits' effects.
pub fn library_effect(p: &Project, key: &str) -> Result<(Project, String), String> {
    match all(p).into_iter().find(|a| crate::library::key_from(&a.v).as_deref() == Some(key)) {
        Some(a) => {
            let id = a.id().to_owned();
            Ok((crate::shelf::add_to_game(p, &id), id))
        }
        None => crate::library::add(p, key),
    }
}

/// Where an effect is used, for people: scripts by place, and "Scene's weather".
pub fn uses(p: &Project, id: &str) -> Vec<String> {
    let mut places: Vec<String> = vec![];
    for s in model::scenes(p) {
        if s.scene["weather"] == id {
            places.push(format!("{}'s weather", s.name()));
        }
        if s.scene["landing"] == id {
            places.push(format!("{}'s landing", s.name()));
        }
    }
    for (place, _) in events::uses(p, id) {
        if !places.contains(&place) {
            places.push(place);
        }
    }
    places
}

/// Remove an effect, and its sheet if nothing else uses it. Refused while it's used.
pub fn delete(p: &Project, id: &str) -> Result<Project, String> {
    assets::delete(p, Kind::Particles, id)
}

/// Give a scene an effect of its own, or take it away: `weather` (one that falls from the
/// top) or `landing` (a platformer's, at the player's feet as they land).
pub fn set_of_scene(p: &Project, scene: &str, key: &str, effect: Option<&str>) -> Project {
    model::update_scene(p, scene, |s| match (effect, s.as_object_mut()) {
        (Some(e), Some(o)) => {
            o.insert(key.into(), e.into());
        }
        (None, Some(o)) => {
            o.remove(key);
        }
        _ => {}
    })
}

/// An effect as the build reads it.
pub fn load(p: &Project, id: &str) -> Result<Effect, String> {
    let a = find(p, id).ok_or("It's gone.")?;
    of(&a.path, &a.v)
}

/// An effect's JSON as the build reads it (`path`: its file, for errors).
pub fn of(path: &str, v: &Value) -> Result<Effect, String> {
    let v = gc_studio::json::parse(&v.to_string()).map_err(|e| e.to_string())?;
    gc_studio::particles::load(path, &gc_studio::project::N::root(&v))
}

/// Each frame's picture as pens, squares too.
pub fn pictures(p: &Project, e: &Effect) -> Result<Vec<Pens>, String> {
    let pics = e.pictures(&p.mem_files())?;
    Ok(e.frames
        .iter()
        .zip(pics)
        .map(|(f, pic)| match (f, pic) {
            (_, Some(pic)) => pic,
            (Shape::Square { shade, size }, None) => {
                let mut s = Pens::new(*size as usize, *size as usize);
                s.px.fill(*shade);
                s
            }
            _ => Pens::new(1, 1),
        })
        .collect())
}

// --------------------------------------------------------------- frames

/// An effect's frames.
pub fn frames(v: &Value) -> Vec<Value> {
    v["shape"]["frames"].as_array().cloned().unwrap_or_default()
}

/// Whether a frame is a picture (not a square).
pub fn is_picture(f: &Value) -> bool {
    f["rect"].is_object() || f["sourceFrame"].is_number()
}

/// The greys of a sheet as a PNG, pen 0 see-through.
fn sheet_png(pens: &Pens) -> Vec<u8> {
    gc_studio::image::encode_png(pens, true)
}

/// The effect's sheet as pens and its path, or a new empty one's.
fn sheet(p: &Project, a: &Asset) -> Result<(Pens, String), String> {
    match a.v["source"].as_str() {
        Some(s) if assets::is_aseprite(s) => Err("Its frames are an Aseprite file's: draw them in Aseprite.".into()),
        Some(s) => Ok((crate::images::convert_pens(p, &a.v)?, s.to_owned())),
        None => {
            let stem = a.path.rsplit('/').next().unwrap_or("effect").trim_end_matches(".json").to_owned();
            let path = (1..).map(|n| if n == 1 { format!("particles/{stem}.png") } else { format!("particles/{stem}_{n}.png") }).find(|f| !p.files.contains_key(f)).unwrap();
            Ok((Pens::new(0, CELL), path))
        }
    }
}

/// The effect with its sheet `pens` at `path` and its frames `fr`. Sheets are kept in the
/// four greys, so drawing keeps them exactly.
fn with_sheet(p: &Project, a: &Asset, pens: &Pens, path: &str, fr: Vec<Value>) -> Project {
    let q = p.with_file(path, Some(sheet_png(pens)));
    update(&q, a.id(), |v| {
        v["source"] = path.into();
        v["import"] = json!({ "colourOrder": GREYS.map(|g| assets::hex([g, g, g])) });
        v["shape"]["frames"] = fr.into();
    })
}

/// `pens` with a cell added at its right, drawn with `pic` in its middle: the new cell's x.
fn add_cell(pens: &Pens, pic: Option<&Pens>) -> (Pens, usize) {
    let h = pens.h.max(CELL);
    let x0 = pens.w.next_multiple_of(CELL);
    let mut out = Pens::new(x0 + CELL, h);
    for y in 0..pens.h {
        for x in 0..pens.w {
            out.px[y * out.w + x] = pens.at(x, y);
        }
    }
    if let Some(pic) = pic {
        let (dx, dy) = ((CELL - pic.w.min(CELL)) / 2, (CELL - pic.h.min(CELL)) / 2);
        for y in 0..pic.h.min(CELL) {
            for x in 0..pic.w.min(CELL) {
                out.px[(y + dy) * out.w + x0 + dx + x] = pic.at(x, y);
            }
        }
    }
    (out, x0)
}

fn cell(x: usize) -> Value {
    json!({ "rect": { "x": x, "y": 0, "w": CELL, "h": CELL } })
}

/// Turn frame `i`, a square, into a picture to draw on: a cell of the effect's sheet (made
/// if it has none) with the square drawn in it.
pub fn draw_frame(p: &Project, id: &str, i: usize) -> Result<Project, String> {
    let a = find(p, id).ok_or("It's gone.")?;
    let mut fr = frames(&a.v);
    let f = fr.get(i).ok_or("The frame is gone.")?;
    if is_picture(f) {
        return Ok(p.clone());
    }
    let (sheet, path) = sheet(p, &a)?;
    let size = f["size"].as_u64().unwrap_or(1).clamp(1, CELL as u64) as usize;
    let mut sq = Pens::new(size, size);
    sq.px.fill(f["shade"].as_u64().unwrap_or(3).min(3) as u8);
    let (sheet, x) = add_cell(&sheet, Some(&sq));
    fr[i] = cell(x);
    Ok(with_sheet(p, &a, &sheet, &path, fr))
}

/// A frame added after `i`: a copy of it, on a cell of its own when it's a picture (so
/// drawing on one leaves the other alone).
pub fn add_frame(p: &Project, id: &str, i: usize) -> Result<Project, String> {
    let a = find(p, id).ok_or("It's gone.")?;
    let mut fr = frames(&a.v);
    let f = fr.get(i).cloned().ok_or("The frame is gone.")?;
    let aseprite = a.v["source"].as_str().is_some_and(assets::is_aseprite);
    if !is_picture(&f) || aseprite {
        fr.insert(i + 1, f);
        return Ok(update(p, id, |v| v["shape"]["frames"] = fr.into()));
    }
    let (sheet, path) = sheet(p, &a)?;
    let e = of(&a.path, &a.v)?;
    let pic = pictures(p, &e)?.swap_remove(i);
    let (sheet, x) = add_cell(&sheet, Some(&pic));
    fr.insert(i + 1, cell(x));
    Ok(with_sheet(p, &a, &sheet, &path, fr))
}

/// Frame `i` made a square of `shade` and `size` (a picture's cell stays in the sheet while
/// another frame shows it).
pub fn set_square(p: &Project, id: &str, i: usize, shade: u8, size: u8) -> Project {
    let q = update(p, id, |v| v["shape"]["frames"][i] = json!({ "shade": shade, "size": size }));
    drop_sheet(&q, id)
}

/// Remove frame `i` (the last one left stays).
pub fn remove_frame(p: &Project, id: &str, i: usize) -> Project {
    let q = update(p, id, |v| {
        if let Some(f) = v["shape"]["frames"].as_array_mut()
            && f.len() > 1
            && i < f.len()
        {
            f.remove(i);
        }
    });
    drop_sheet(&q, id)
}

/// The project without the effect's sheet, once none of its frames is cut from it.
fn drop_sheet(p: &Project, id: &str) -> Project {
    let Some(a) = find(p, id) else { return p.clone() };
    let Some(src) = a.v["source"].as_str().map(str::to_owned) else { return p.clone() };
    if frames(&a.v).iter().any(is_picture) {
        return p.clone();
    }
    let q = update(p, id, |v| {
        if let Some(o) = v.as_object_mut() {
            o.remove("source");
            o.remove("import");
        }
    });
    let shared = [Kind::Sprite, Kind::Background, Kind::Particles].iter().any(|&k| assets::all(&q, k).iter().any(|o| o.source() == src));
    if shared { q } else { q.with_file(&src, None) }
}

/// The effect's frames cut from an image: a PNG in cells of 8x8 (those with nothing drawn
/// left out; a PNG up to 8x8 is one frame), or every frame of an Aseprite file up to 8x8.
pub fn import_sheet(p: &Project, id: &str, file: &str, data: &[u8]) -> Result<Project, String> {
    let a = find(p, id).ok_or("It's gone.")?;
    let ext = assets::extension(file);
    let (pens, size) = gc_studio::source_pens(file, data, &Default::default())?;
    let fr: Vec<Value> = match size {
        Some((w, h, _)) if w > CELL || h > CELL => return Err(format!("{file}'s frames are {w}x{h}: a particle is 8x8 at most.")),
        Some((.., n)) => (0..n).map(|k| json!({ "sourceFrame": k })).collect(),
        None if ext != "png" => return Err("Particles come from a PNG or an Aseprite file (.aseprite, .ase).".into()),
        None => {
            let mut out = vec![];
            for y in (0..pens.h).step_by(CELL) {
                for x in (0..pens.w).step_by(CELL) {
                    let (w, h) = (CELL.min(pens.w - x), CELL.min(pens.h - y));
                    if (0..h).any(|j| (0..w).any(|i| pens.at(x + i, y + j) != 0)) {
                        out.push(json!({ "rect": { "x": x, "y": y, "w": w, "h": h } }));
                    }
                }
            }
            out
        }
    };
    if fr.is_empty() {
        return Err(format!("Nothing is drawn in {file}: shade 0 is see-through."));
    }
    if fr.len() > 32 {
        return Err(format!("{file} has {} frames in cells of 8x8: an effect takes 32 at most here.", fr.len()));
    }
    // The old sheet goes, unless something else uses it.
    let q = update(p, id, |v| v["shape"]["frames"] = json!([{ "shade": 3, "size": 1 }]));
    let q = drop_sheet(&q, id);
    let stem = a.path.rsplit('/').next().unwrap_or("effect").trim_end_matches(".json");
    let src = (1..).map(|n| if n == 1 { format!("particles/{stem}.{ext}") } else { format!("particles/{stem}_{n}.{ext}") }).find(|f| !q.files.contains_key(f)).unwrap();
    let q = q.with_file(&src, Some(data.to_vec()));
    Ok(update(&q, id, |v| {
        v["source"] = src.into();
        v["shape"]["frames"] = fr.into();
    }))
}

// --------------------------------------------------------------- the preview

/// A scene the preview runs in: its picture, its size and its walls.
pub struct Stage {
    pub pens: Pens,
    pub grid: Vec<u8>,
}

impl Stage {
    /// Scene `id`'s picture and walls, or an empty screen.
    pub fn new(p: &Project, id: Option<&str>) -> Stage {
        let blank = || Stage { pens: Pens::new(200, 160), grid: vec![0; 25 * 20] };
        let Some(s) = id.and_then(|id| model::scene_by_id(p, id)) else { return blank() };
        let bg = model::backgrounds(p).into_iter().find(|b| b["id"] == s.scene["background"]);
        let Some(pens) = crate::props::baked(p, &s.scene).or_else(|| bg.and_then(|b| crate::images::convert_pens(p, &b).ok())) else { return blank() };
        if pens.w < 200 || pens.h < 160 {
            return blank();
        }
        let rows: Vec<Vec<u8>> = s.scene["collision"].as_array().into_iter().flatten().filter_map(|r| r.as_str().map(|r| r.bytes().map(|c| (c == b'#') as u8).collect())).collect();
        let grid = (0..pens.h / 8).flat_map(|y| (0..pens.w / 8).map(move |x| (x, y))).map(|(x, y)| rows.get(y).and_then(|r| r.get(x)).copied().unwrap_or(0)).collect();
        Stage { pens, grid }
    }

    /// The scene as the particles see it, the view at its top left.
    pub fn place(&self) -> Place<'_> {
        Place { w: self.pens.w as u16, h: self.pens.h as u16, grid: &self.grid, view_x: 0, view_y: 0, view_h: 160 }
    }

    /// The screen: the scene's top left, with the particles of `pool` over it.
    pub fn draw(&self, pool: &Pool, pics: &[Pens]) -> Pens {
        let mut out = self.pens.crop(0, 0, 200, 160);
        draw(&mut out, pool, pics);
        out
    }
}

/// The particles of `pool` (all of one effect, its frames `pics`) over `out`, each centred
/// as the engine centres it, pen 0 of a picture see-through. A square of shade 0 is white.
fn draw(out: &mut Pens, pool: &Pool, pics: &[Pens]) {
    for a in pool.p.iter().filter(|a| a.life != 0) {
        let Some(pic) = pics.get(a.frame as usize) else { continue };
        let solid = pic.px.iter().all(|&v| v == 0); // only a white square is all pen 0
        let (x, y) = a.pos();
        let (x0, y0) = (x as i32 - (pic.w / 2) as i32, y as i32 - (pic.h / 2) as i32);
        for j in 0..pic.h {
            for i in 0..pic.w {
                let (px, py) = (x0 + i as i32, y0 + j as i32);
                let v = pic.at(i, j);
                if (v != 0 || solid) && px >= 0 && py >= 0 && (px as usize) < out.w && (py as usize) < out.h {
                    out.px[py as usize * out.w + px as usize] = v;
                }
            }
        }
    }
}

/// An effect playing over and over on a small clear picture `w` x `h`, `tick` ticks in: a
/// thumbnail. Bursts and emitters from its middle (rising ones lower), weather settled.
pub fn thumbnail(e: &Effect, pics: &[Pens], w: usize, h: usize, tick: u64) -> Pens {
    let mut out = Pens { w, h, px: vec![crate::layers::CLEAR; w * h] };
    let grid = vec![0; (w / 8 + 1) * (h / 8 + 1)];
    let place = Place { w: w as u16, h: h as u16, grid: &grid, view_x: 0, view_y: 0, view_h: h.min(255) as u8 };
    let weather = e.from == From::Top;
    if weather {
        // It falls over a whole screen: that screen, folded into the picture.
        let grid = vec![0; 26 * 21];
        let place = Place { w: 200, h: 160, grid: &grid, view_x: 0, view_y: 0, view_h: 160 };
        let mut pool = Pool::default();
        pool.emit(std::slice::from_ref(e), 0, 0, 0);
        for _ in 0..e.longest() as u64 + tick % 960 {
            pool.tick(std::slice::from_ref(e), &place, false);
        }
        let mut screen = Pens { w: 200, h: 160, px: vec![crate::layers::CLEAR; 200 * 160] };
        draw(&mut screen, &pool, pics);
        for (i, &v) in screen.px.iter().enumerate().filter(|(_, v)| **v != crate::layers::CLEAR) {
            out.px[(i / 200 % h) * w + i % 200 % w] = v;
        }
        return out;
    }
    let fx = std::slice::from_ref(e);
    let mut pool = Pool::default();
    // One burst each round, or long-lived emitters running on.
    let (at, long) = ((w as u16 / 2, h as u16 * if e.gravity < 0 { 3 } else { 2 } / 4), e.longest() as u64);
    let round = long + 20;
    let runs = e.kept_alive() > e.burst as usize && e.count == 0 && e.gravity <= 0 && e.burst < 5;
    let t = if runs { long + tick % (round * 4) } else { 1 + tick % round };
    if runs {
        pool.emit(fx, 0, at.0, at.1);
    } else {
        pool.burst(fx, 0, at.0, at.1, &place);
    }
    for _ in 0..t {
        pool.tick(fx, &place, false);
    }
    draw(&mut out, &pool, pics);
    out
}

/// The blits a frame `n` particles take: each drawn once, and restored where it was.
pub fn blits(n: usize) -> usize {
    2 * n.min(PA_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> (Project, String) {
        add_effect(&crate::template::blank_project("Fx"), "Spark")
    }

    fn build(p: &Project) -> gc_studio::Build {
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors))
    }

    #[test]
    fn a_new_effect_loads_and_is_found() {
        let (p, id) = game();
        let e = load(&p, &id).unwrap();
        assert_eq!((e.burst, e.frames.len(), e.spread), (6, 2, 32));
        assert_eq!((find(&p, &id).unwrap().path.as_str(), name(&p, &id).as_str()), ("particles/spark.json", "Spark"));
        build(&p);
    }

    #[test]
    fn frames_are_drawn_on_added_and_removed_with_their_sheet() {
        let (p, id) = game();
        let p = draw_frame(&p, &id, 0).unwrap();
        assert!(p.files.contains_key("particles/spark.png"));
        let pics = |p: &Project| pictures(p, &load(p, &id).unwrap()).unwrap();
        // The square is there to draw over: 3x3 in the middle of an 8x8 cell.
        assert_eq!((pics(&p)[0].w, pics(&p)[0].px.iter().filter(|&&v| v == 3).count()), (8, 9));
        // The copy after it is a cell of its own.
        let p = add_frame(&p, &id, 0).unwrap();
        let fr = frames(&find(&p, &id).unwrap().v);
        assert_eq!((fr.len(), fr[1]["rect"]["x"].as_u64()), (3, Some(8)));
        let v = find(&p, &id).unwrap().v;
        let mut sheet = crate::images::convert_pens(&p, &v).unwrap();
        sheet.px[8] = 2;
        let p = crate::paint::save(&p, Kind::Particles, &id, &sheet).unwrap();
        assert_eq!((pics(&p)[0].at(0, 0), pics(&p)[1].at(0, 0)), (0, 2), "one drawn on, the other left alone");
        build(&p);
        // The last picture gone, so is the sheet.
        let p = set_square(&remove_frame(&p, &id, 0), &id, 0, 1, 2);
        assert!(!p.files.contains_key("particles/spark.png"));
        assert!(find(&p, &id).unwrap().v["source"].is_null());
        let p = remove_frame(&remove_frame(&p, &id, 0), &id, 0);
        assert_eq!(frames(&find(&p, &id).unwrap().v).len(), 1, "the last frame stays");
    }

    #[test]
    fn a_sheet_is_cut_in_cells_and_what_is_too_big_says_so() {
        let (p, id) = game();
        let mut pens = Pens::new(24, 8);
        pens.px[0] = 3; // the first cell and the last are drawn
        pens.px[20] = 2;
        let q = import_sheet(&p, &id, "dots.png", &sheet_png(&pens)).unwrap();
        let fr = frames(&find(&q, &id).unwrap().v);
        assert_eq!(fr.iter().map(|f| f["rect"]["x"].as_u64().unwrap()).collect::<Vec<_>>(), [0, 16]);
        build(&q);
        assert!(import_sheet(&p, &id, "none.png", &sheet_png(&Pens::new(8, 8))).unwrap_err().contains("Nothing is drawn"));
        assert!(import_sheet(&p, &id, "photo.jpg", b"x").is_err());
    }

    #[test]
    fn an_effect_in_use_is_kept_and_deleted_with_its_sheet_when_not() {
        let (p, id) = game();
        let p = draw_frame(&p, &id, 0).unwrap();
        let scene = model::scenes(&p)[0].id().to_owned();
        let rainy = update(&p, &id, |v| v["start"] = json!({ "kind": "top" }));
        let rainy = set_of_scene(&rainy, &scene, "weather", Some(&id));
        assert!(uses(&rainy, &id)[0].ends_with("'s weather"), "{:?}", uses(&rainy, &id));
        assert!(delete(&rainy, &id).is_err());
        let q = delete(&set_of_scene(&rainy, &scene, "weather", None), &id).unwrap();
        assert!(q.files.keys().all(|f| !f.starts_with("particles/")));
    }

    /// Every preset of the library goes in a game, builds with no complaint about the pool or
    /// the frame, shows in its thumbnail, and is weather if it falls.
    #[test]
    fn the_librarys_effects_build_within_the_budget_and_show() {
        let all: Vec<_> = crate::library::assets().into_iter().filter(|a| !a.mine && a.kind == "particles").collect();
        let names: Vec<_> = all.iter().map(|a| a.name.as_str()).collect();
        for n in ["Spark", "Hit", "Explosion", "Dust", "Smoke", "Fire", "Sparkle", "Splash", "Confetti", "Rain", "Snow", "Falling leaves"] {
            assert!(names.contains(&n), "no {n} in {names:?}");
        }
        for a in &all {
            let p = crate::template::blank_project("Fx");
            let scene = model::scenes(&p)[0].id().to_owned();
            let (p, id) = library_effect(&p, &a.id).unwrap();
            let e = load(&p, &id).unwrap();
            let weather = a.tags.iter().any(|t| t == "weather");
            assert_eq!(e.from == From::Top, weather, "{}", a.name);
            let p = if weather {
                set_of_scene(&p, &scene, "weather", Some(&id))
            } else {
                let path = model::scene_by_id(&p, &scene).unwrap().path;
                let ty = if e.every != 10 { "particles.emit" } else { "particles.burst" };
                events::insert(&p, &path, "/scripts/init", None, json!({ "id": "e_fx", "type": ty, "effect": id, "x": 100, "y": 80 }))
            };
            let b = build(&p);
            assert!(b.warnings.iter().all(|w| !w.message.contains("particle")), "{}: {:?}", a.name, b.warnings);
            assert!((1..=PA_MAX).contains(&b.usage.particles), "{}: {}", a.name, b.usage.particles);
            let pics = pictures(&p, &e).unwrap();
            let seen = |t| thumbnail(&e, &pics, 48, 48, t).px.iter().filter(|&&v| v != crate::layers::CLEAR).count();
            assert!(seen(if weather { 60 } else { 7 }) >= 4, "{}: {}", a.name, seen(7));
            // Added again, the kits use the game's copy.
            assert_eq!(library_effect(&p, &a.id).unwrap().1, id);
        }
    }

    #[test]
    fn the_stage_draws_particles_over_the_scene() {
        let (p, id) = game();
        let e = load(&p, &id).unwrap();
        let pics = pictures(&p, &e).unwrap();
        let st = Stage::new(&p, Some(model::scenes(&p)[0].id()));
        let mut pool = Pool::default();
        assert_eq!(st.draw(&pool, &pics), st.pens.crop(0, 0, 200, 160));
        pool.burst(std::slice::from_ref(&e), 0, 100, 80, &st.place());
        assert_eq!(pool.alive(), 6);
        assert_ne!(st.draw(&pool, &pics), st.pens.crop(0, 0, 200, 160));
    }
}
