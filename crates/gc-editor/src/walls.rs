//! Drawing walls faster (phase 28, `docs/editor.md`): a scene's collision grid as cells, the
//! Walls tool's shapes (a brush of 1, 2 or 4 cells, a line, a rectangle filled or outlined,
//! a fill of the area enclosed), and a rectangle of cells to select, copy, cut, paste, move
//! and flip, within a scene and between scenes, carrying the actors, triggers, areas and
//! collectables standing on them when asked. The walls are the same `collision` rows, so the
//! engine and the cart don't change.

use serde_json::Value;

use crate::model::{self, LADDER, ONE_WAY, OPEN, WALL};
pub use gc_project::walls::*;

const CLIP_ID: &str = "walls-clipboard";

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

/// Each shape: its name, key and icon, and what it does. The pixel editor's keys.
pub const SHAPES: [(Shape, &str, egui::Key, &str, &str); 6] = [
    (Shape::Brush, "Brush", crate::keys::paint::PENCIL, crate::icons::BRUSH, "click or drag to paint cells; on a cell of the kind picked, it rubs them out"),
    (Shape::Line, "Line", crate::keys::paint::LINE, crate::icons::LINE, "drag from one end to the other"),
    (Shape::Rect, "Rectangle", crate::keys::paint::RECT, crate::icons::SQUARE, "drag from corner to corner; filled, or its edge (press U again)"),
    (Shape::Fill, "Fill", crate::keys::paint::FILL, crate::icons::FILL, "click inside an area to fill it: the cells like it, joined by their sides"),
    (Shape::Select, "Select walls", crate::keys::paint::SELECT, crate::icons::SELECTION, "drag a rectangle; then Ctrl+C, Ctrl+X, Ctrl+V, Delete, or drag it to move it"),
    (Shape::Stamp, "Wall stamps", egui::Key::K, crate::icons::STAMP, "pick one below, then click to put it down, as often as you like"),
];

/// The walls' colours on a canvas.
pub const WALL_FILL: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(220, 40, 40, 90);
pub const ONE_WAY_EDGE: egui::Color32 = egui::Color32::from_rgb(240, 160, 30);
pub const ONE_WAY_FILL: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(240, 160, 30, 40);
pub const LADDER_LINE: egui::Color32 = egui::Color32::from_rgb(60, 200, 90);
const SELECTED: egui::Color32 = egui::Color32::from_rgb(90, 170, 255);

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
    crate::guess_ui::button(ui, t);
    if t.guess.is_some() {
        return;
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
    if t.guess.is_some() {
        crate::guess_ui::keys(ui, t, h, sid, scene);
        return;
    }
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
    let Some(r) = t.sel.filter(|_| t.guess.is_none()) else { return false };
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
    let hover = resp.hover_pos().map(cell_at);
    if t.guess.is_some() {
        crate::guess_ui::canvas(ui, resp, painter, t, &p, scene, panning, hover, cell_at, cell_rect);
        return;
    }
    let grid = Cells::of_scene(scene, cols, rows);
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
    /// A guess being looked at, before it's applied (phase 31).
    pub guess: Option<Box<crate::guess_ui::Guessing>>,
    drag: Option<Drag>,
    strokes: u32,
}

impl Default for WallTool {
    fn default() -> Self {
        WallTool { shape: Shape::Brush, filled: true, size: 1, kind: WALL, carry: false, sel: None, float: None, guess: None, drag: None, strokes: 0 }
    }
}

impl WallTool {
    /// The help line for the status bar.
    pub fn help(&self, platformer: bool) -> String {
        let (_, name, _, _, what) = SHAPES.iter().find(|s| s.0 == self.shape).unwrap();
        if self.guess.is_some() {
            return "The walls guessed: click or drag over cells to change them, then Apply (Enter), or Cancel (Esc).".into();
        }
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
