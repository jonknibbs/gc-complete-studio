//! Scenery in front of characters in the editor (phase 30, milestone 3; `docs/studio.md`,
//! Depth): the shapes of a scene's still props marked `front` and of its background's layers
//! marked `front`, with their foot lines, and the pieces the build cuts from them
//! (`gc_studio::front`), so the canvas and the walking preview draw them over the actors
//! behind them as the cart will. And the edits: a prop's or layer's `front`, and foot lines.

use std::sync::Arc;

use gc_studio::front::{Piece, Shape};
use gc_studio::image::Pens;
use serde_json::Value;

use crate::layers::{self, Front as LayerFront};
use crate::project::Project;

/// Where a shape comes from, so its foot line can be set there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A still prop, by its id.
    Prop(String),
    /// A stamp on a stamp layer of the scene's background: the layer's id and the item's
    /// place in it.
    Stamp { layer: String, index: usize },
    /// A part of a picture layer, named by its top-left (its own foot line in `pieces`).
    Part { layer: String, x: i64, y: i64 },
}

/// A scene's scenery in front.
#[derive(Debug, Clone, Default)]
pub struct Front {
    /// Each shape with where it comes from, in the order the build reads them.
    pub shapes: Vec<(Source, Shape)>,
    /// The pieces the cart draws (`gc_studio::front::pieces`).
    pub pieces: Vec<Piece>,
    /// Whether the scene sorts its actors by their feet (else every piece is in front of all).
    pub by_feet: bool,
}

impl Front {
    /// The foot line a shape is compared with: its own, else its bottom; past every actor's
    /// when it's always in front or the scene doesn't sort by feet.
    pub fn foot(&self, s: &Shape) -> i32 {
        if s.always || !self.by_feet { gc_studio::front::FOOT_ALWAYS } else { s.foot.unwrap_or_else(|| s.bottom()) }
    }
}

/// The scene's picture as the build bakes it: its background with its still props drawn in.
pub fn scene_picture(p: &Project, scene: &Value) -> Option<Pens> {
    let bg = crate::model::backgrounds(p).into_iter().find(|b| b["id"] == scene["background"])?;
    crate::props::baked(p, scene).or_else(|| crate::images::convert_pens(p, &bg).ok())
}

/// The shapes of a scene's scenery in front, from its props and its background's layers.
pub fn shapes(p: &Project, scene: &Value) -> Vec<(Source, Shape)> {
    let mut out = vec![];
    let sprites = crate::model::sprites(p);
    for pr in crate::props::list(scene) {
        if pr["front"] != true {
            continue;
        }
        let Some(s) = sprites.iter().find(|s| s["id"] == pr["sprite"]) else { continue };
        if crate::props::animated(s, &pr) {
            continue;
        }
        let Some(frame) = crate::props::frame_at(s, &pr, 0) else { continue };
        let Some((pens, origin)) = crate::props::frame_pens(p, s, &frame) else { continue };
        let (x, y) = crate::props::at(&pr);
        let foot = pr["footLine"].as_i64().map(|f| f as i32);
        let shape = gc_studio::front::prop_shape(&pens, origin, (x as i32, y as i32), pr["flip"] == true, foot);
        out.push((Source::Prop(pr["id"].as_str().unwrap_or("").to_owned()), shape));
    }
    let Some(bg) = crate::model::backgrounds(p).into_iter().find(|b| b["id"] == scene["background"]) else { return out };
    if !layers::is_layered(&bg) {
        return out;
    }
    let Ok((w, h)) = layers::size(p, &bg) else { return out };
    for l in layers::list(&bg) {
        if l.front == LayerFront::No || l.hidden {
            continue;
        }
        let always = l.front == LayerFront::Always;
        match &l.content {
            layers::Content::Stamps(items) => {
                for (i, it) in items.iter().enumerate() {
                    let Some(c) = layers::placed_choice(p, it) else { continue };
                    let shape = Shape { x: it.x as i32, y: it.y as i32, w: c.pens.w, h: c.pens.h, on: c.mask.clone(), foot: it.foot_line.map(|f| f as i32), always };
                    out.push((Source::Stamp { layer: l.id.clone(), index: i }, shape));
                }
            }
            layers::Content::Picture { .. } => {
                let Ok(pens) = layers::layer_pens(p, &l, w, h) else { continue };
                let on: Vec<bool> = pens.px.iter().map(|&v| v != layers::CLEAR).collect();
                let feet: Vec<(i32, i32, i32)> = l.pieces.iter().map(|&(x, y, f)| (x as i32, y as i32, f as i32)).collect();
                let mut parts = gc_studio::front::parts(&on, w, h);
                gc_studio::front::set_feet(&mut parts, &feet);
                for mut s in parts {
                    s.always = always;
                    out.push((Source::Part { layer: l.id.clone(), x: s.x as i64, y: s.y as i64 }, s));
                }
            }
        }
    }
    out
}

/// A number that changes when what `of_scene` finds could.
fn version(p: &Project, scene: &Value) -> usize {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    crate::props::baked_version(p, scene).hash(&mut h);
    scene["type"].to_string().hash(&mut h);
    h.finish() as usize
}

thread_local! {
    static CACHE: std::cell::RefCell<Vec<(String, usize, Arc<Front>)>> = const { std::cell::RefCell::new(vec![]) };
}

/// A scene's scenery in front, worked out again only when it could have changed.
pub fn of_scene(p: &Project, scene: &Value) -> Arc<Front> {
    let id = scene["id"].as_str().unwrap_or("").to_owned();
    let v = version(p, scene);
    if let Some(f) = CACHE.with(|c| c.borrow().iter().find(|(i, ver, _)| *i == id && *ver == v).map(|e| e.2.clone())) {
        return f;
    }
    let shapes = shapes(p, scene);
    let by_feet = crate::depth::by_feet(scene["type"].as_str().unwrap_or(""));
    let pieces = match (shapes.is_empty(), scene_picture(p, scene)) {
        (false, Some(bg)) => gc_studio::front::pieces(&bg, &shapes.iter().map(|(_, s)| s.clone()).collect::<Vec<_>>(), by_feet),
        _ => vec![],
    };
    let f = Arc::new(Front { shapes, pieces, by_feet });
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.retain(|(i, _, _)| *i != id);
        c.push((id, v, f.clone()));
        if c.len() > 16 {
            c.remove(0);
        }
    });
    f
}

/// A piece as it shows: its pixels in their shades, see-through elsewhere.
pub fn piece_image(pc: &Piece) -> egui::ColorImage {
    let px = gc_studio::front::shades(pc).into_iter().map(|s| s.map_or(egui::Color32::TRANSPARENT, crate::images::shade)).collect();
    egui::ColorImage { size: [pc.w, pc.h], pixels: px, source_size: egui::vec2(pc.w as f32, pc.h as f32) }
}

/// A piece's pixels in one colour, see-through elsewhere: Show depth's tint.
pub fn piece_mask(pc: &Piece, c: egui::Color32) -> egui::ColorImage {
    let px = gc_studio::front::shades(pc).into_iter().map(|s| if s.is_some() { c } else { egui::Color32::TRANSPARENT }).collect();
    egui::ColorImage { size: [pc.w, pc.h], pixels: px, source_size: egui::vec2(pc.w as f32, pc.h as f32) }
}

/// The scene's background asset's id.
fn background_of(scene: &Value) -> Option<String> {
    scene["background"].as_str().map(str::to_owned)
}

/// Sets the foot line of what a shape comes from (`None`: back to its bottom). A picture
/// layer's part is named by its top-left.
pub fn set_foot(p: &Project, scene_id: &str, scene: &Value, src: &Source, foot: Option<i64>) -> Result<Project, String> {
    match src {
        Source::Prop(id) => Ok(crate::props::update(p, scene_id, id, |v| match foot {
            Some(f) => {
                v["footLine"] = f.into();
            }
            None => {
                if let Some(o) = v.as_object_mut() {
                    o.remove("footLine");
                }
            }
        })),
        Source::Stamp { layer, index } => {
            let bg = background_of(scene).ok_or("The scene has no background.")?;
            let l = layers::list(&crate::model::backgrounds(p).into_iter().find(|b| b["id"] == bg.as_str()).ok_or("The background is gone.")?)
                .into_iter()
                .find(|l| &l.id == layer)
                .ok_or("The layer is gone.")?;
            let mut items = l.items().to_vec();
            let it = items.get_mut(*index).ok_or("The stamp is gone.")?;
            it.foot_line = foot;
            layers::set_items(p, &bg, layer, items)
        }
        Source::Part { layer, x, y } => {
            let bg = background_of(scene).ok_or("The scene has no background.")?;
            layers::update(p, &bg, layer, |l| {
                l.pieces.retain(|&(px, py, _)| (px, py) != (*x, *y));
                if let Some(f) = foot {
                    l.pieces.push((*x, *y, f));
                }
            })
        }
    }
}

/// Sets whether a background's layer stands in front of characters.
pub fn set_layer_front(p: &Project, bg: &str, layer: &str, front: LayerFront) -> Result<Project, String> {
    layers::update(p, bg, layer, |l| l.front = front)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layers_part_keeps_its_foot_line_by_its_top_left() {
        let s = Shape { x: 3, y: 4, w: 2, h: 2, on: vec![true; 4], foot: None, always: false };
        let f = Front { shapes: vec![], pieces: vec![], by_feet: true };
        assert_eq!(f.foot(&s), 6, "its bottom");
        assert_eq!(f.foot(&Shape { foot: Some(9), ..s.clone() }), 9);
        assert_eq!(f.foot(&Shape { always: true, ..s.clone() }), gc_studio::front::FOOT_ALWAYS);
        assert_eq!(Front { by_feet: false, ..f }.foot(&s), gc_studio::front::FOOT_ALWAYS);
    }
}
