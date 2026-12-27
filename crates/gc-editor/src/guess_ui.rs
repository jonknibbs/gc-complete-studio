//! Guess the walls in the window (phase 31, `docs/editor.md`): part of the Walls tool, over
//! the scene and over the background's picture. The guess is shown over the picture before
//! anything changes: its choices in a bar, its cells clicked to fix them, then applied as one
//! undo step. The guessing itself is `gc_project::guess`.

use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

use egui::{Color32, Pos2, Rect, Stroke, StrokeKind, Ui};
use serde_json::Value;

use crate::guess::{self, Clues, View};
use crate::history::History;
use crate::model::{self, OPEN, WALL};
use crate::project::Project;
use crate::walls::{CellRect, Cells, WallTool, draw_cell, line, update};

/// A guess being looked at.
#[derive(Debug, Clone)]
pub struct Guessing {
    pub clues: Clues,
    /// Cells already painted stay as they are.
    pub keep: bool,
    /// Only these cells (what was selected when it began); none: the whole scene.
    pub area: Option<CellRect>,
    /// Begin with the walls kept with the background rather than guess.
    pub from_kept: bool,
    /// Keep the walls with the background when they're applied.
    pub for_others: bool,
    /// Cells changed by hand.
    fixes: BTreeMap<(i64, i64), u8>,
    /// The cell painted by the drag under way, and where it last was.
    drag: Option<(u8, (i64, i64))>,
    /// The last guess made, and what it was made from.
    made: Option<(u64, Result<Cells, String>)>,
}

impl Guessing {
    fn new(area: Option<CellRect>) -> Guessing {
        Guessing { clues: Clues::default(), keep: true, area, from_kept: true, for_others: false, fixes: BTreeMap::new(), drag: None, made: None }
    }

    /// The scene's walls as they'd be applied, worked out again only when what they come from
    /// changed.
    fn walls(&mut self, p: &Project, scene: &Value) -> Result<Cells, String> {
        let bg = scene["background"].as_str().unwrap_or("");
        let v = model::backgrounds(p).into_iter().find(|b| b["id"] == bg).unwrap_or(Value::Null);
        let mut key = std::hash::DefaultHasher::new();
        (scene.to_string(), v.to_string(), format!("{:?}", self.clues), self.from_kept).hash(&mut key);
        v["source"].as_str().and_then(|s| p.files.get(s)).map(|d| (d.as_ptr() as usize, d.len())).hash(&mut key);
        let key = key.finish();
        if self.made.as_ref().is_none_or(|(k, _)| *k != key) {
            let kept = guess::kept(p, bg).filter(|_| self.from_kept).map(|g| guess::for_kind(g, View::of(scene) == View::Side));
            self.made = Some((key, kept.map_or_else(|| guess::guess(p, scene, &self.clues), Ok)));
        }
        let g = self.made.as_ref().unwrap().1.clone()?;
        let now = Cells::of_scene(scene, g.w, g.h);
        let mut out = guess::over(&now, &g, self.area, self.keep);
        for (&(x, y), &c) in &self.fixes {
            out.set(x, y, c);
        }
        Ok(out)
    }
}

impl WallTool {
    /// Begins a guess, of the cells selected or the whole scene.
    pub fn start_guess(&mut self) {
        self.guess = Some(Box::new(Guessing::new(self.sel)));
        self.float = None;
    }
}

/// The Walls toolbar's button.
pub fn button(ui: &mut Ui, t: &mut WallTool) {
    let on = t.guess.is_some();
    let r = ui.add(egui::Button::selectable(on, "Guess the walls"));
    if r.on_hover_text("Work out the walls from the picture, of the whole scene or of the cells selected, to look at and fix before they're painted").clicked() {
        if on {
            t.guess = None;
        } else {
            t.start_guess();
        }
    }
}

/// Paints the guess as the scene's walls: one undo step.
fn apply(t: &mut WallTool, h: &mut History, sid: &str, scene: &Value) {
    let Some(g) = &mut t.guess else { return };
    let p = h.present.clone();
    let Ok(cells) = g.walls(&p, scene) else { return };
    let mut q = update(&p, sid, cells.w, cells.h, |c| *c = cells.clone());
    if g.for_others {
        q = guess::keep(&q, scene["background"].as_str().unwrap_or(""), Some(&cells));
    }
    h.apply(q, None);
    t.guess = None;
}

/// While a guess is shown: Enter applies it, Esc drops it.
pub fn keys(ui: &mut Ui, t: &mut WallTool, h: &mut History, sid: &str, scene: &Value) {
    let (enter, esc) = ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::Enter), i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)));
    if esc {
        t.guess = None;
    } else if enter {
        apply(t, h, sid, scene);
    }
}

/// The guess's choices under the toolbar, with Apply and Cancel.
pub fn bar(ui: &mut Ui, t: &mut WallTool, h: &mut History, sid: &str, scene: &Value) {
    let Some(g) = &mut t.guess else { return };
    let p = h.present.clone();
    let view = View::of(scene);
    let bg = scene["background"].as_str().unwrap_or("").to_owned();
    let kept = guess::kept(&p, &bg).is_some();
    let made = g.walls(&p, scene);
    let (mut done, mut cancel) = (false, false);
    ui.horizontal_wrapped(|ui| {
        if kept {
            ui.checkbox(&mut g.from_kept, "Use the picture's kept walls").on_hover_text("Begin with the walls kept with this background, rather than guess them again");
        }
        ui.add_enabled_ui(!(kept && g.from_kept), |ui| {
            let l = ui.label("Eagerness").id;
            ui.add(egui::Slider::new(&mut g.clues.eager, 0..=100).show_value(false))
                .labelled_by(l)
                .on_hover_text("Further right, paler and thinner things become walls");
            ui.checkbox(&mut g.clues.outlines, "Outlined shapes are solid").on_hover_text("A small shape with a black outline is solid all through, and so is a space nothing can get to");
            if view == View::Above {
                ui.checkbox(&mut g.clues.tops, "Rugs and tops are open").on_hover_text("Rugs are walked on, and characters go behind the tops of trees and pillars");
            }
            ui.checkbox(&mut g.clues.marks, "Use layers and stamps").on_hover_text("Layers marked Walls or Not walls (in the background's Layers), and the walls that stamps on stamp layers bring");
        });
        let any = Cells::of_scene(scene, model::scene_size(&p, scene).0 / 8, model::scene_size(&p, scene).1 / 8).c.iter().any(|&c| c != OPEN);
        if any {
            ui.label("Walls already painted:");
            crate::theme::segmented(ui, &mut g.keep, &[(true, "Keep", "They stay, and the guess fills in round them"), (false, "Replace", "The guess decides every cell")]);
        }
        ui.checkbox(&mut g.for_others, "Keep with the picture").on_hover_text("Scenes given this background from now on begin with these walls");
        cancel = ui.button("Cancel").on_hover_text("Leave the walls as they are (Esc)").clicked();
        done = ui.add_enabled(made.is_ok(), crate::theme::primary_button(ui, "Apply")).on_hover_text("Paint these walls; Undo takes them back (Enter)").clicked();
    });
    match &made {
        Err(e) => {
            crate::theme::message(ui, crate::theme::Tone::Error, e.clone());
        }
        Ok(cells) => {
            let now = Cells::of_scene(scene, cells.w, cells.h);
            let n = now.c.iter().zip(&cells.c).filter(|(a, b)| a != b).count();
            let part = if g.area.is_some() { " in the cells selected" } else { "" };
            let what = if n == 0 { format!("Nothing would change{part}.") } else { format!("{} would change{part}.", model::count(n, "cell", "cells")) };
            let hint = if view == View::Sky { " In a shoot-'em-up only layers marked Walls, and stamps with walls, are solid." } else { " Click or drag over cells to fix them." };
            ui.weak(what + hint);
        }
    }
    if cancel {
        t.guess = None;
    } else if done {
        apply(t, h, sid, scene);
    }
}

/// The guess over the picture: every wall as it would be, those that would change outlined,
/// and the pointer's presses fixing cells: a wall opened, an open cell given the kind picked.
#[allow(clippy::too_many_arguments)]
pub fn canvas(ui: &Ui, resp: &egui::Response, painter: &egui::Painter, t: &mut WallTool, p: &Project, scene: &Value, panning: bool, hover: Option<(i64, i64)>, cell_at: &dyn Fn(Pos2) -> (i64, i64), cell_rect: &dyn Fn(CellRect) -> Rect) {
    let kind = if t.kind == OPEN { WALL } else { t.kind };
    let Some(g) = &mut t.guess else { return };
    let Ok(mut cells) = g.walls(p, scene) else { return };
    let pressed = !panning && (resp.drag_started() || (resp.clicked() && g.drag.is_none()));
    if pressed && let Some(c) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()).map(cell_at) {
        if cells.inside(c.0, c.1) {
            let v = if cells.at(c.0, c.1) == OPEN { kind } else { OPEN };
            g.fixes.insert(c, v);
            g.drag = resp.drag_started().then_some((v, c));
        }
    } else if resp.dragged()
        && !panning
        && let (Some((v, last)), Some(c)) = (g.drag, resp.interact_pointer_pos().map(cell_at))
    {
        for at in line(last, c) {
            if cells.inside(at.0, at.1) {
                g.fixes.insert(at, v);
            }
        }
        g.drag = Some((v, c));
    }
    if resp.drag_stopped() {
        g.drag = None;
    }
    for (&(x, y), &c) in &g.fixes {
        cells.set(x, y, c);
    }
    let now = Cells::of_scene(scene, cells.w, cells.h);
    for y in 0..cells.h as i64 {
        for x in 0..cells.w as i64 {
            let r = cell_rect((x, y, 1, 1));
            if !painter.clip_rect().intersects(r) {
                continue;
            }
            draw_cell(painter, r, cells.at(x, y), 0.8);
            if cells.at(x, y) != now.at(x, y) {
                painter.rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0, Color32::from_white_alpha(170)), StrokeKind::Inside);
            }
        }
    }
    if let Some(a) = g.area {
        painter.rect_stroke(cell_rect(a), 0.0, Stroke::new(2.0, Color32::from_rgb(90, 170, 255)), StrokeKind::Outside);
    }
    if let Some((x, y)) = hover.filter(|&(x, y)| cells.inside(x, y)) {
        painter.rect_stroke(cell_rect((x, y, 1, 1)), 0.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
    }
}
