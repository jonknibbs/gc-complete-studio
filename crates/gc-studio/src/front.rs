//! Scenery in front of characters (phase 30, milestone 2; docs/engine.md, Depth): a scene's
//! still props marked `front`, and the pieces of its background's layers marked `front`,
//! become pieces the engine draws again over the actors standing behind them.
//!
//! Each is first a shape in the scene (which pixels, and a foot line: the y where it meets
//! the ground). A piece's pixels are the scene's own picture's there (its background with its
//! props drawn in), so it shows exactly what the background shows. A piece is cut to at most
//! `MAX_SIDE` pixels each way, and drawn as one picture of up to three shades over see-through
//! pen 0, or two when it uses all four.

use crate::image::Pens;

/// The most pixels a piece is across or down; bigger shapes are cut.
pub const MAX_SIDE: usize = 128;
/// The most pieces on the screen at once (engine/ram.s, `FR_VIS`).
pub const MAX_VISIBLE: usize = 17;
/// The foot line of a piece always in front: past every actor's feet but one in front.
pub const FOOT_ALWAYS: i32 = 0xFFE;
/// The share of a frame (in hundredths) past which a scene's estimate of what its scenery in
/// front costs is warned about.
pub const WARN_PERCENT: usize = 30;

/// An estimate of the most cycles a frame the engine's `fr_over` takes with `actors` drawn
/// and `pictures` of scenery in front on the screen: each actor compared with each picture,
/// and blitted over once. From `crates/gc-studio/tests/depth.rs`, `what_scenery_in_front_costs`
/// (70 cycles an actor with none, about 300 more a picture compared, about 1,100 for a blit
/// over an actor), so on the high side: most actors aren't behind anything.
pub fn worst_cycles(pictures: usize, actors: usize) -> usize {
    if pictures == 0 {
        return 0;
    }
    actors * (70 + 300 * pictures + 1_100)
}

/// A shape in the scene: the pixels at `on[y * w + x]` of the rectangle at `x`, `y`.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub on: Vec<bool>,
    /// Where it meets the ground: the scene's y one past the row it stands on. Its bottom
    /// (`y + h`) unless given.
    pub foot: Option<i32>,
    /// In front of every actor not in front itself.
    pub always: bool,
}

impl Shape {
    /// Its bottom: one past its last row with a pixel.
    pub fn bottom(&self) -> i32 {
        let last = (0..self.h).rev().find(|&r| self.on[r * self.w..(r + 1) * self.w].iter().any(|&b| b));
        self.y + last.map_or(0, |r| r as i32 + 1)
    }
}

/// A piece for the engine: its rectangle in the scene, the foot line it's compared with
/// (its `key`, as the engine's actors' keys: the foot line times 16), and its pictures, each
/// with the pen map (DMPL) that draws its pens 1-3 as the background's shades.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub key: u16,
    pub pictures: Vec<(Pens, u8)>,
}

/// A still prop's shape: its frame's painted pixels (pens 1-3) where the prop draws it
/// (`props::frame_rect`), mirrored if `flip`, with its foot line if given.
pub fn prop_shape(frame: &Pens, origin: (i32, i32), at: (i32, i32), flip: bool, foot: Option<i32>) -> Shape {
    let (x, y, w, h) = crate::props::frame_rect((frame.w, frame.h), origin, at, flip);
    let (w, h) = (w as usize, h as usize);
    let on = (0..h).flat_map(|r| (0..w).map(move |c| (c, r))).map(|(c, r)| frame.at(if flip { w - 1 - c } else { c }, r) != 0).collect();
    Shape { x, y, w, h, on, foot, always: false }
}

/// A picture layer's shapes: its parts joined by painted pixels (alpha at least half).
pub fn painted_parts(img: &crate::image::Rgba) -> Vec<Shape> {
    let on: Vec<bool> = img.px.iter().map(|c| c[3] >= 128).collect();
    parts(&on, img.w, img.h)
}

/// A stamp's shape, placed at `at` (its top-left) in a stamp layer: the painted pixels of
/// its `variant` (its picture is `variants` of one size side by side), mirrored if `flip`.
pub fn stamp_shape(img: &crate::image::Rgba, variants: usize, variant: usize, flip: bool, at: (i32, i32), foot: Option<i32>) -> Shape {
    let variants = variants.max(1);
    let w = img.w / variants;
    let x0 = (variant % variants) * w;
    let on = (0..img.h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| img.px[y * img.w + x0 + if flip { w - 1 - x } else { x }][3] >= 128).collect();
    Shape { x: at.0, y: at.1, w, h: img.h, on, foot, always: false }
}

/// Gives the shapes whose top-left is one of `feet`'s (x, y) that foot line: a picture
/// layer's own foot lines for its parts (`pieces` in a background's layer).
pub fn set_feet(shapes: &mut [Shape], feet: &[(i32, i32, i32)]) {
    for s in shapes {
        if let Some(&(_, _, f)) = feet.iter().find(|&&(x, y, _)| (x, y) == (s.x, s.y)) {
            s.foot = Some(f);
        }
    }
}

/// A piece's pixels as they show: its pictures' pens through their pen maps, `None` where
/// it has none.
pub fn shades(p: &Piece) -> Vec<Option<u8>> {
    let mut out = vec![None; p.w * p.h];
    for (pic, dmpl) in &p.pictures {
        for (i, &pen) in pic.px.iter().enumerate() {
            if pen != 0 {
                out[i] = Some((dmpl >> (2 * pen)) & 3);
            }
        }
    }
    out
}

/// The parts of `on` (a `w` x `h` mask) joined by their pixels, a pixel touching the eight
/// round it, each as a shape at its own rectangle.
pub fn parts(on: &[bool], w: usize, h: usize) -> Vec<Shape> {
    let mut seen = vec![false; w * h];
    let mut out = vec![];
    for start in 0..w * h {
        if !on[start] || seen[start] {
            continue;
        }
        let mut stack = vec![start];
        let mut cells = vec![];
        seen[start] = true;
        while let Some(i) = stack.pop() {
            cells.push(i);
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if on[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        let x0 = cells.iter().map(|i| i % w).min().unwrap();
        let x1 = cells.iter().map(|i| i % w).max().unwrap();
        let y0 = cells.iter().map(|i| i / w).min().unwrap();
        let y1 = cells.iter().map(|i| i / w).max().unwrap();
        let (sw, sh) = (x1 - x0 + 1, y1 - y0 + 1);
        let mut m = vec![false; sw * sh];
        for i in cells {
            m[(i / w - y0) * sw + i % w - x0] = true;
        }
        out.push(Shape { x: x0 as i32, y: y0 as i32, w: sw, h: sh, on: m, foot: None, always: false });
    }
    out
}

/// A pixel of a piece: its x and y in the scene, and its shade.
type Pixel = (usize, usize, u8);

/// The pieces of `shapes` in a scene whose picture is `bg`. In a scene that sorts its actors
/// by their feet (`by_feet`) each stands in front of those whose feet are above its foot
/// line; in the others every piece is always in front. Pieces with the same foot line are
/// joined where the two fit in one of `MAX_SIDE` each way (a layer's pieces always in front,
/// or a row of treetops cut by the scene's bottom edge), so fewer show on the screen.
pub fn pieces(bg: &Pens, shapes: &[Shape], by_feet: bool) -> Vec<Piece> {
    // Each piece's key and pixels (scene x, y, shade), before they become pictures.
    let mut cut: Vec<(u16, Vec<Pixel>)> = vec![];
    for s in shapes {
        let foot = if s.always || !by_feet { FOOT_ALWAYS } else { s.foot.unwrap_or_else(|| s.bottom()).clamp(1, FOOT_ALWAYS) };
        let key = (foot as u16) << 4;
        // Cut into tiles of MAX_SIDE, each trimmed to its pixels inside the scene.
        for ty in (0..s.h).step_by(MAX_SIDE) {
            for tx in (0..s.w).step_by(MAX_SIDE) {
                let mut px: Vec<(usize, usize, u8)> = vec![];
                for y in ty..(ty + MAX_SIDE).min(s.h) {
                    for x in tx..(tx + MAX_SIDE).min(s.w) {
                        let (wx, wy) = (s.x + x as i32, s.y + y as i32);
                        if s.on[y * s.w + x] && wx >= 0 && wy >= 0 && (wx as usize) < bg.w && (wy as usize) < bg.h {
                            px.push((wx as usize, wy as usize, bg.at(wx as usize, wy as usize)));
                        }
                    }
                }
                if !px.is_empty() {
                    cut.push((key, px));
                }
            }
        }
    }
    let bounds = |px: &[(usize, usize, u8)]| {
        let x0 = px.iter().map(|p| p.0).min().unwrap();
        let y0 = px.iter().map(|p| p.1).min().unwrap();
        (x0, y0, px.iter().map(|p| p.0).max().unwrap() + 1, px.iter().map(|p| p.1).max().unwrap() + 1)
    };
    // Joined: each into the first before it with its key whose rectangle it fits in with.
    let mut joined: Vec<(u16, Vec<Pixel>)> = vec![];
    for (key, px) in cut {
        let (a0, b0, a1, b1) = bounds(&px);
        let into = joined.iter_mut().find(|(k, q)| {
            let (c0, d0, c1, d1) = bounds(q);
            *k == key && a1.max(c1) - a0.min(c0) <= MAX_SIDE && b1.max(d1) - b0.min(d0) <= MAX_SIDE
        });
        match into {
            Some((_, q)) => q.extend(px),
            None => joined.push((key, px)),
        }
    }
    joined
        .into_iter()
        .map(|(key, px)| {
            let (x0, y0, x1, y1) = bounds(&px);
            let (w, h) = (x1 - x0, y1 - y0);
            Piece { x: x0 as i32, y: y0 as i32, w, h, key, pictures: pictures(&px, x0, y0, w, h) }
        })
        .collect()
}

/// A piece's pixels (scene x, y and shade) as pictures over see-through pen 0: one with each
/// shade it uses as a pen of its own, or, with all four, the three most used in one and the
/// fourth in a second. Each with its pen map.
fn pictures(px: &[(usize, usize, u8)], x0: usize, y0: usize, w: usize, h: usize) -> Vec<(Pens, u8)> {
    let mut count = [0usize; 4];
    for p in px {
        count[p.2 as usize & 3] += 1;
    }
    let mut used: Vec<u8> = (0..4).filter(|&s| count[s as usize] > 0).collect();
    used.sort_by_key(|&s| (std::cmp::Reverse(count[s as usize]), s));
    let groups: Vec<Vec<u8>> = if used.len() <= 3 { vec![used] } else { vec![used[..3].to_vec(), used[3..].to_vec()] };
    groups
        .into_iter()
        .map(|shades| {
            let mut pic = Pens::new(w, h);
            for &(x, y, s) in px {
                if let Some(i) = shades.iter().position(|&t| t == s) {
                    pic.px[(y - y0) * w + x - x0] = i as u8 + 1;
                }
            }
            let dmpl = shades.iter().enumerate().fold(0u8, |m, (i, &s)| m | (s << (2 * (i + 1))));
            (pic, dmpl)
        })
        .collect()
}

/// The most pieces whose rectangles a screen (`view_w` x `view_h`) shows at once in a scene
/// `scene_w` x `scene_h`, the camera anywhere (in steps of 8 pixels, and at its far edges).
pub fn most_on_screen(pieces: &[Piece], (scene_w, scene_h): (usize, usize), (view_w, view_h): (usize, usize)) -> usize {
    let steps = |scene: usize, view: usize| {
        let last = scene.saturating_sub(view);
        let mut v: Vec<i32> = (0..=last).step_by(8).map(|v| v as i32).collect();
        if v.last() != Some(&(last as i32)) {
            v.push(last as i32);
        }
        v
    };
    let mut most = 0;
    for cy in steps(scene_h, view_h) {
        for cx in steps(scene_w, view_w) {
            // A step of 8 can miss a piece by up to 7 pixels: count those that near.
            let n = pieces
                .iter()
                .filter(|p| p.x < cx + view_w as i32 + 8 && p.x + p.w as i32 > cx - 8 && p.y < cy + view_h as i32 + 8 && p.y + p.h as i32 > cy - 8)
                .map(|p| p.pictures.len())
                .sum();
            most = most.max(n);
        }
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(rows: &[&str]) -> (Vec<bool>, usize, usize) {
        let w = rows[0].len();
        (rows.iter().flat_map(|r| r.chars().map(|c| c == '#')).collect(), w, rows.len())
    }

    #[test]
    fn parts_are_joined_by_their_pixels_corners_too() {
        let (on, w, h) = mask(&["##....", ".#..#.", "..#.##", "......"]);
        let p = parts(&on, w, h);
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].x, p[0].y, p[0].w, p[0].h), (0, 0, 3, 3), "the diagonal joins");
        assert_eq!(p[0].bottom(), 3);
        assert_eq!((p[1].x, p[1].y, p[1].w, p[1].h), (4, 1, 2, 2));
    }

    #[test]
    fn a_piece_takes_the_pictures_shades_and_its_foot_line() {
        let bg = Pens { w: 8, h: 4, px: vec![0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 0, 0, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0] };
        // Three shades: one picture, pens 1-3 drawn as them, pen 0 see-through.
        let s = Shape { x: 1, y: 2, w: 2, h: 1, on: vec![true, true], foot: None, always: false };
        let p = pieces(&bg, std::slice::from_ref(&s), true);
        assert_eq!((p[0].x, p[0].y, p[0].w, p[0].h, p[0].key), (1, 2, 2, 1, 3 << 4), "its bottom is its foot line");
        assert_eq!(p[0].pictures.len(), 1);
        let (pic, dmpl) = &p[0].pictures[0];
        let shade = |pen: u8| (dmpl >> (2 * pen)) & 3;
        assert_eq!(pic.px.iter().map(|&pen| shade(pen)).collect::<Vec<_>>(), vec![1, 2]);
        // All four shades: two pictures, which together give every pixel its shade.
        let all = Shape { x: 0, y: 0, w: 4, h: 1, on: vec![true; 4], foot: Some(20), always: false };
        let p = pieces(&bg, &[all], true);
        assert_eq!(p[0].key, 20 << 4);
        assert_eq!(p[0].pictures.len(), 2);
        let mut got = [None; 4];
        for (pic, dmpl) in &p[0].pictures {
            for (x, &pen) in pic.px.iter().enumerate() {
                if pen != 0 {
                    assert!(got[x].is_none(), "one picture a pixel");
                    got[x] = Some((dmpl >> (2 * pen)) & 3);
                }
            }
        }
        assert_eq!(got, [Some(0), Some(1), Some(2), Some(3)]);
        // Out of a scene that doesn't sort by feet, or marked always: always in front.
        assert_eq!(pieces(&bg, std::slice::from_ref(&s), false)[0].key, (FOOT_ALWAYS as u16) << 4);
        assert_eq!(pieces(&bg, &[Shape { always: true, ..s }], true)[0].key, (FOOT_ALWAYS as u16) << 4);
    }

    #[test]
    fn pieces_with_the_same_foot_line_are_joined_where_they_fit() {
        let bg = Pens { w: 400, h: 160, px: vec![2; 400 * 160] };
        let at = |x: i32, y: i32, foot: Option<i32>| Shape { x, y, w: 10, h: 10, on: vec![true; 100], foot, always: false };
        // Two with the same foot line 50 apart: one piece; a third 150 on: too far, its own.
        let p = pieces(&bg, &[at(0, 0, Some(40)), at(50, 5, Some(40)), at(200, 0, Some(40))], true);
        assert_eq!(p.iter().map(|p| (p.x, p.y, p.w, p.h)).collect::<Vec<_>>(), vec![(0, 0, 60, 15), (200, 0, 10, 10)]);
        // Different foot lines: never.
        assert_eq!(pieces(&bg, &[at(0, 0, Some(40)), at(20, 0, Some(41))], true).len(), 2);
        // Out of a scene sorted by feet, all of them are always in front: one.
        assert_eq!(pieces(&bg, &[at(0, 0, Some(40)), at(20, 0, Some(41))], false).len(), 1);
    }

    #[test]
    fn big_shapes_are_cut_and_counted_on_the_screen() {
        let bg = Pens { w: 400, h: 160, px: vec![1; 400 * 160] };
        let s = Shape { x: 0, y: 0, w: 300, h: 20, on: vec![true; 300 * 20], foot: None, always: false };
        let p = pieces(&bg, &[s], true);
        assert_eq!(p.iter().map(|p| (p.x, p.w)).collect::<Vec<_>>(), vec![(0, 128), (128, 128), (256, 44)]);
        assert!(p.iter().all(|p| p.key == 20 << 4), "the same foot line");
        assert_eq!(most_on_screen(&p, (400, 160), (200, 160)), 3);
        assert_eq!(most_on_screen(&p[..1], (400, 160), (200, 160)), 1);
    }
}
