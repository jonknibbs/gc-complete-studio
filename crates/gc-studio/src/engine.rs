//! The engine (`engine/*.s`), embedded so the compiler works from anywhere, plus the binary
//! assets its sources include. Formats: docs/engine.md.

/// Engine sources every game includes.
pub const SOURCES: &[(&str, &str)] = &[
    ("engine.s", include_str!("../../../engine/engine.s")),
    ("vm.s", include_str!("../../../engine/vm.s")),
    ("save.s", include_str!("../../../engine/save.s")),
    ("menu.s", include_str!("../../../engine/menu.s")),
    ("hud.s", include_str!("../../../engine/hud.s")),
    ("sound.s", include_str!("../../../engine/sound.s")),
    ("ram.s", include_str!("../../../engine/ram.s")),
    ("text.s", include_str!("../../../engine/text.s")),
    ("motion.s", include_str!("../../../engine/motion.s")),
    ("link.s", include_str!("../../../engine/link.s")),
    ("particles.s", include_str!("../../../engine/particles.s")),
    ("user.s", include_str!("../../../engine/user.s")),
];

/// Binary files the engine sources include: the font and the text box patterns.
pub fn assets() -> Vec<(&'static str, Vec<u8>)> {
    vec![("font.bin", crate::font::engine_font()), ("textbox.bin", textbox())]
}

/// RAM addresses (engine/ram.s).
pub mod ram {
    pub const ACTORS: u16 = 0xE100;
    pub const ACTOR_SIZE: u16 = 32;
    /// An actor's 4 variables (words) in its record.
    pub const A_VARS: u16 = 24;
    pub const MAX_ACTORS: usize = 16;
    pub const VARS: u16 = 0xE500;
    pub const MAX_VARS: usize = 256;
    pub const FLAGS: u16 = 0xE700;
    pub const MAX_FLAGS: usize = 1024;
    pub const MAX_THREADS: usize = 8;
    /// A thread's record: its size, its owner (actor index, $FF the scene) and its bank.
    pub const THREAD_SIZE: u16 = 42;
    pub const T_OWNER: u16 = 1;
    pub const T_BANK: u16 = 40;
    pub const STACK_DEPTH: usize = 16;
    /// Objects (docs/engine.md, Objects): the most a world has, and a place's bytes.
    pub const OBJ_MAX: usize = 64;
    pub const OBJ_SIZE: u16 = 4;
    /// An object's room when it is out of the world.
    pub const OB_GONE: u8 = 0xFE;
}

/// The CPU's cycles in a frame of the LCD: 5.5296 MHz at 59.73 Hz.
pub const FRAME_CYCLES: usize = 92_578;

/// The text box (engine/text.s): rows 108-159, all 200 columns (rows 0-51 at the top).
pub const BOX_Y: usize = 108;
pub const BOX_H: usize = 52;
/// Lines and characters per line in the text box.
pub const TEXT_LINES: usize = 3;
pub const TEXT_COLS: usize = 31;
/// With 3 or 4 options a choice shows two a line, the second's cursor at this column.
pub const GRID_COL: usize = 16;
/// Printed text (text.print, engine/text.s PRINT): columns 6 pixels apart and rows 12 apart,
/// over the whole screen.
pub const PT_COLS: usize = 33;
pub const PT_ROWS: usize = 13;
pub const PT_COL_W: usize = 6;
pub const PT_ROW_H: usize = 12;

/// Pixel of the empty text box at screen column `x`, row `BOX_Y + r`: a 2-pixel frame
/// inset 2 pixels from the sides and the top, and 2 from the bottom edge.
pub fn textbox_pixel(x: usize, r: usize) -> u8 {
    let frame_rows = (2..BOX_H - 2).contains(&r);
    match x {
        0..=1 | 198..=199 => 0,
        2..=3 | 196..=197 => {
            if frame_rows {
                3
            } else {
                0
            }
        }
        _ => {
            if (2..4).contains(&r) || (BOX_H - 4..BOX_H - 2).contains(&r) {
                3
            } else {
                0
            }
        }
    }
}

/// Where the text box's first character is drawn, in the box (engine/text.s, TEXT_X and
/// TEXT_Y - BOX_Y), and the rows from one line to the next.
pub const TEXT_X: usize = 8;
pub const TEXT_TOP: usize = 8;
pub const LINE_H: usize = 12;

/// Printed text (`text.print`) as the engine draws it: its first cell column and a strip of
/// `PT_COL_W` pixels a character by 8 rows, ink pen 3 on pen 0. A value (`{$id}`) shows as 0,
/// and centred text (`column` None) is placed as the engine places it, `(PT_COLS - len) / 2`.
/// The error is the compiler's when the text isn't one line the font has.
pub fn printed(text: &str, column: Option<usize>) -> Result<(usize, crate::image::Pens), String> {
    let (bytes, _) = crate::script::layout_width(text, 1, usize::MAX)?;
    let n = bytes.len().min(PT_COLS);
    let col = column.unwrap_or((PT_COLS - n) / 2).min(PT_COLS);
    let n = n.min(PT_COLS - col);
    let w = (n * PT_COL_W).max(1);
    let mut p = crate::image::Pens::new(w, 8);
    for (i, &b) in bytes.iter().take(n).enumerate() {
        let ch = if b == 1 { '0' } else { crate::font::engine_char(b as char) };
        for (gy, row) in crate::font::glyph(ch).iter().enumerate() {
            for (gx, px) in row.bytes().enumerate() {
                if px == b'#' {
                    p.px[gy * w + i * PT_COL_W + gx] = 3;
                }
            }
        }
    }
    Ok((col, p))
}

/// Printed text in a panel (`"box": true`; engine/text.s, `pt_panel`): the cell codes of a
/// panel's left and right edges. Its cells are drawn 6 x 12 pixels from the panel sheet
/// (`panel_sheet`), filling a row's 12 pixels, so panel rows one under another join up.
pub const PANEL_LEFT: u8 = 2;
pub const PANEL_RIGHT: u8 = 3;
/// A panel cell's pens: see-through, the paper, and the ink and edges.
pub const PANEL_CLEAR: u8 = 0;
pub const PANEL_PAPER: u8 = 1;
pub const PANEL_INK: u8 = 3;
/// A panel cell's size, and the panel sheet's: four styles (no edge, a top edge, a bottom
/// edge, both) of 66 cells (the font's 64 characters, then the left and right edges), 32
/// across.
pub const PANEL_W: usize = 6;
pub const PANEL_H: usize = 12;
pub const PANEL_STYLE_H: usize = 3 * PANEL_H;

/// The pixels of cell `code` (a character, or `PANEL_LEFT` or `PANEL_RIGHT`) in a panel row
/// with a `top` edge, a `bottom` edge, both or neither: the paper with the character's glyph
/// at rows 2-8, a line along the top and the bottom (above row 11, which is left clear), and
/// at the panel's ends a line down its side, its corners rounded.
pub fn panel_cell(code: u8, top: bool, bottom: bool) -> [[u8; PANEL_W]; PANEL_H] {
    let mut c = [[PANEL_PAPER; PANEL_W]; PANEL_H];
    // Its across: (the see-through columns, the side line's column) at the ends.
    let side = match code {
        PANEL_LEFT => Some((0..1, 1)),
        PANEL_RIGHT => Some((4..6, 3)),
        _ => None,
    };
    if let Some((clear, line)) = &side {
        for row in c.iter_mut() {
            for x in clear.clone() {
                row[x] = PANEL_CLEAR;
            }
            row[*line] = PANEL_INK;
        }
    } else {
        let ch = crate::font::engine_char(code as char);
        for (gy, line) in crate::font::glyph(ch).iter().enumerate() {
            for (gx, px) in line.bytes().enumerate() {
                if px == b'#' {
                    c[2 + gy][gx] = PANEL_INK;
                }
            }
        }
    }
    // The edges: a line across, its corner rounded (the side line's pixel there clear).
    for (on, y) in [(top, 0), (bottom, PANEL_H - 2)] {
        if !on {
            continue;
        }
        for (x, px) in c[y].iter_mut().enumerate() {
            *px = match &side {
                Some((clear, line)) if clear.contains(&x) || x == *line => PANEL_CLEAR,
                _ => PANEL_INK,
            };
        }
    }
    if bottom {
        c[PANEL_H - 1] = [PANEL_CLEAR; PANEL_W];
    }
    c
}

/// The panel sheet the compiler puts in an image bank when the game has a panel: 192 x 144
/// pens, style `s` (1: a top edge, 2: a bottom edge) from row 36 s, cell `i` (0-63: the
/// characters from ' ', 64 and 65: the left and right edges) at 6 (i % 32), 12 (i / 32).
pub fn panel_sheet() -> crate::image::Pens {
    let mut p = crate::image::Pens::new(32 * PANEL_W, 4 * PANEL_STYLE_H);
    for s in 0..4 {
        for i in 0..66u8 {
            let code = match i {
                64 => PANEL_LEFT,
                65 => PANEL_RIGHT,
                _ => 32 + i,
            };
            let cell = panel_cell(code, s & 1 != 0, s & 2 != 0);
            let (x0, y0) = (PANEL_W * (i as usize % 32), PANEL_STYLE_H * s + PANEL_H * (i as usize / 32));
            for (y, row) in cell.iter().enumerate() {
                for (x, &v) in row.iter().enumerate() {
                    p.px[(y0 + y) * p.w + x0 + x] = v;
                }
            }
        }
    }
    p
}

/// A row of cells in a panel as the engine draws it, from its first cell: 6 x 12 pens a
/// cell, `PANEL_CLEAR` where a cell is empty (0).
pub fn panel_strip(cells: &[u8], top: bool, bottom: bool) -> crate::image::Pens {
    let mut p = crate::image::Pens::new((cells.len() * PANEL_W).max(1), PANEL_H);
    for (i, &code) in cells.iter().enumerate().filter(|(_, c)| **c != 0) {
        for (y, row) in panel_cell(code, top, bottom).iter().enumerate() {
            for (x, &v) in row.iter().enumerate() {
                p.px[y * p.w + i * PANEL_W + x] = v;
            }
        }
    }
    p
}

/// Printed text in a panel, as the engine draws a `text.print` with `"box": true`: its first
/// cell column (the panel's left edge) and its cells, the text between the edges, a value
/// shown as 0. Centred text is placed with its edges counted.
pub fn printed_panel(text: &str, column: Option<usize>) -> Result<(usize, crate::image::Pens), String> {
    let (bytes, _) = crate::script::layout_width(text, 1, usize::MAX)?;
    let n = bytes.len().min(PT_COLS - 2);
    let mut cells = vec![PANEL_LEFT];
    cells.extend(bytes.iter().take(n).map(|&b| if b == 1 { b'0' } else { b }));
    cells.push(PANEL_RIGHT);
    let col = column.unwrap_or((PT_COLS - cells.len()) / 2).min(PT_COLS);
    cells.truncate(PT_COLS - col);
    Ok((col, panel_strip(&cells, true, true)))
}

/// A menu in a panel as the engine draws it (engine/menu.s, `mn_panel`): each row from its
/// first option's to its last's, as (row, its first cell's column, its cells, a top edge, a
/// bottom edge). The options are where `layout` puts them, with the cursor `>` at `start`;
/// the panel reaches from the cell before the cursors to the cell after the widest option,
/// and the empty cells in it are spaces.
pub fn menu_panel(layout: &crate::script::MenuLayout, texts: &[&str], start: usize) -> Vec<(usize, usize, Vec<u8>, bool, bool)> {
    if texts.is_empty() {
        return vec![];
    }
    let mut grid: std::collections::BTreeMap<usize, [u8; PT_COLS]> = std::collections::BTreeMap::new();
    let mut right = 0;
    for (k, t) in texts.iter().enumerate() {
        let (c, r) = layout.slot(k);
        let row = grid.entry(r).or_insert([0; PT_COLS]);
        let line: Vec<u8> = std::iter::once(if k == start { b'>' } else { 0 }).chain(std::iter::once(b' ')).chain(t.bytes()).collect();
        for (i, b) in line.into_iter().enumerate() {
            if c + i < PT_COLS {
                row[c + i] = b;
            }
        }
        right = right.max(c + 2 + t.len());
    }
    let (first, last) = (layout.row, layout.slot(texts.len() - 1).1);
    let left = layout.column.saturating_sub(1);
    let right = right.min(PT_COLS - 1);
    (first..=last)
        .map(|r| {
            let mut row = grid.get(&r).copied().unwrap_or([0; PT_COLS]);
            for (c, cell) in row.iter_mut().enumerate().take(right + 1).skip(left) {
                *cell = match c {
                    _ if c == left => PANEL_LEFT,
                    _ if c == right => PANEL_RIGHT,
                    _ if *cell == 0 => b' ',
                    _ => *cell,
                };
            }
            (r, left, row[left..=right].to_vec(), r == first, r == last)
        })
        .collect()
}

/// A page of text as the engine draws it in the text box: 200 x `BOX_H` pens, laid out by
/// `script::layout` (its error if the page doesn't fit), lowercase drawn as capitals. A value
/// (`{$id}`) shows as 0. The editor shows this under what an actor says.
pub fn textbox_page(text: &str) -> Result<crate::image::Pens, String> {
    let (bytes, _) = crate::script::layout(text, TEXT_LINES)?;
    let mut p = crate::image::Pens::new(200, BOX_H);
    for r in 0..BOX_H {
        for x in 0..200 {
            p.px[r * 200 + x] = textbox_pixel(x, r);
        }
    }
    for (line, l) in bytes.split(|&b| b == b'\n').enumerate() {
        let chars = l.iter().map(|&b| if b == 1 { '0' } else { crate::font::engine_char(b as char) });
        for (col, ch) in chars.enumerate() {
            for (gy, row) in crate::font::glyph(ch).iter().enumerate() {
                for (gx, px) in row.bytes().enumerate() {
                    if px == b'#' {
                        p.px[(TEXT_TOP + line * LINE_H + gy) * 200 + TEXT_X + col * crate::font::ADVANCE + gx] = crate::font::INK;
                    }
                }
            }
        }
    }
    Ok(p)
}

/// The engine's box column patterns: blank, edge and inside (13 VRAM bytes each).
pub fn textbox() -> Vec<u8> {
    [0, 2, 10]
        .iter()
        .flat_map(|&x| {
            (0..BOX_H / 4).map(move |b| (0..4).fold(0u8, |acc, k| acc | textbox_pixel(x, 4 * b + k) << (6 - 2 * k)))
        })
        .collect()
}

/// The HUD as the engine draws it (engine/hud.s) onto `screen`, 200x160 pens: a band's paper,
/// then each shown element's cells, 6 pixels apart, the font's ink pen 3 for dark ink and 0
/// for light; in a band each cell's other pixels are the paper, over the scene they are left
/// as they were. A bar, icons or a picture: its full strip to its split, its empty strip after,
/// pen 0 the paper in a band and left as it was over the scene. `value` gives a variable's
/// value by its index in `vars`.
pub fn hud_onto(screen: &mut crate::image::Pens, h: &crate::hud::Hud, recs: &[crate::hud::Record], value: &dyn Fn(u8) -> i16) {
    use crate::hud::{CELL_W, Cells, Pad, Place, RMax, band_y0};
    let band = h.place != Place::Over;
    if band {
        let y0 = band_y0(h) as usize;
        for y in y0..y0 + h.height as usize {
            screen.px[y * screen.w..][..screen.w].fill(h.paper);
        }
    }
    for r in recs.iter().filter(|r| r.shown) {
        let cells: Vec<u8> = match &r.cells {
            Cells::Art(a) => {
                let max = match a.max {
                    RMax::Value(v) => v,
                    RMax::Var(i) => value(i),
                };
                let split = a.split(value(a.var), max);
                for y in 0..a.h() {
                    for x in 0..a.w() {
                        let pen = a.pen(x, y, split);
                        let at = (r.y as usize + y) * screen.w + r.x as usize + x;
                        if pen != 0 {
                            screen.px[at] = pen;
                        } else if band {
                            screen.px[at] = h.paper;
                        }
                    }
                }
                continue;
            }
            Cells::Text(t) => t.clone(),
            Cells::Number { var, digits, pad } => {
                let n = *digits as usize;
                let s = value(*var).to_string().into_bytes();
                let mut c = match pad {
                    Pad::Zero if s.len() < n => [vec![b'0'; n - s.len()], s].concat(),
                    Pad::Space if s.len() < n => [vec![b' '; n - s.len()], s].concat(),
                    _ => s,
                };
                c.resize(n, b' ');
                c
            }
        };
        let ink = if r.light { 0 } else { 3 };
        for (i, &b) in cells.iter().enumerate() {
            let x0 = r.x as usize + i * CELL_W as usize;
            let g = crate::font::glyph(crate::font::engine_char(b as char));
            for cy in 0..8 {
                for cx in 0..CELL_W as usize {
                    let on = cy < g.len() && g[cy].as_bytes().get(cx) == Some(&b'#');
                    let at = (r.y as usize + cy) * screen.w + x0 + cx;
                    if on {
                        screen.px[at] = ink;
                    } else if band {
                        screen.px[at] = h.paper;
                    }
                }
            }
        }
    }
}
