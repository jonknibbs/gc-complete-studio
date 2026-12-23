//! Pictures converted by the compiler's own code (`gc_studio::source_pens`), so what the
//! editor's views show and what the headless tools read are the pens the cart will have. (The
//! editor's textures and colours are in its own `images.rs`.)

use std::sync::Arc;

use gc_studio::image::{Pens, Rgba};
use serde_json::Value;

use crate::project::Project;

/// A picture, or why it couldn't be made.
pub type Converted = Arc<Result<Picture, String>>;

/// A converted image: pens, and for Aseprite files each frame's width and height.
pub struct Picture {
    pub pens: Pens,
    pub frame: Option<(usize, usize)>,
}

/// The import settings of a background's or sprite's JSON, as the compiler reads them.
pub fn import_of(owner: &Value) -> gc_studio::image::Import {
    gc_studio::json::parse(&owner.to_string())
        .ok()
        .and_then(|v| gc_studio::project::import(&gc_studio::project::N::root(&v)).ok())
        .unwrap_or_default()
}

/// A background's or sprite's picture as pens.
pub fn convert_pens(p: &Project, owner: &Value) -> Result<Pens, String> {
    let path = owner["source"].as_str().unwrap_or("");
    let data = p.files.get(path).ok_or_else(|| format!("{path} is missing"))?;
    convert(path, data, owner).map(|x| x.pens)
}

pub fn convert(path: &str, data: &[u8], owner: &Value) -> Result<Picture, String> {
    let v = gc_studio::json::parse(&owner.to_string()).map_err(|e| e.to_string())?;
    let import = gc_studio::project::import(&gc_studio::project::N::root(&v))?;
    let (pens, fs) = gc_studio::source_pens(path, data, &import).map_err(|e| format!("{path}: {e}"))?;
    Ok(Picture { pens, frame: fs.map(|(w, h, _)| (w, h)) })
}

/// The frame a sprite stands in facing `dir` (animation `anim`, else `idle`, else the first),
/// as the compiler picks it: `all`, or `side` (mirrored for left unless there is `left`), with
/// `down` and `up` falling back to `side`. Returns the frame's JSON and whether it's mirrored.
pub fn standing_frame<'a>(sprite: &'a Value, dir: &str, anim: Option<&str>) -> Option<(&'a Value, bool)> {
    let anims = sprite["animations"].as_object()?;
    let a = anim.and_then(|n| anims.get(n)).or_else(|| anims.get("idle")).or_else(|| anims.values().next())?;
    let f = &a["facings"];
    let first = |k: &str| f[k].as_array().and_then(|v| v.first());
    let (frame, mirror) = if let Some(x) = first("all") {
        (x, false)
    } else if dir == "left" {
        first("left").map(|x| (x, false)).or_else(|| first("side").map(|x| (x, true)))?
    } else if dir != "right"
        && let Some(x) = first(dir)
    {
        (x, false)
    } else {
        (first("side")?, false)
    };
    Some((frame, mirror))
}

/// A frame's rectangle in its sprite's picture.
pub fn frame_rect(frame: &Value, pic: &Picture) -> (usize, usize, usize, usize) {
    crate::assets::frame_rect(frame, pic.frame)
}

/// A picture as its file has it, in colour: a PNG, or an Aseprite file's frames side by side
/// (as `gc_studio::source_pens` lays them out).
pub fn original(path: &str, data: &[u8]) -> Result<Rgba, String> {
    if !crate::assets::is_aseprite(path) {
        return gc_studio::image::decode_image(data);
    }
    let ase = gc_studio::aseprite::decode(data)?;
    let n = ase.frames.len();
    let mut strip = Rgba { w: ase.w * n, h: ase.h, px: vec![[0; 4]; ase.w * n * ase.h] };
    for (i, f) in ase.frames.iter().enumerate() {
        for y in 0..ase.h {
            strip.px[y * strip.w + i * ase.w..][..ase.w].copy_from_slice(&f.px[y * ase.w..][..ase.w]);
        }
    }
    Ok(strip)
}

/// A number that changes when `p` does (a texture's version).
pub fn hash_pens(p: &Pens) -> usize {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    p.hash(&mut h);
    h.finish() as usize
}
