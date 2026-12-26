//! The Particles view (phase 24, milestone 4): one particle effect, playing on the console's
//! screen over a scene of the project while its settings beside it are changed. The preview
//! runs `gc_studio::particles::Pool`, the engine's particles step for step, so it is what
//! the console draws. Under it, a frame that is a picture is drawn in the pixel editor. The
//! model is `gc_project::particles`.

use egui::{Color32, ComboBox, DragValue, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use gc_studio::particles::{EM_MAX, Effect, PA_MAX, Pool};
use serde_json::{Value, json};

use crate::assets::{Asset, Kind};
use crate::history::History;
use crate::images::Images;
use crate::model;
use crate::paint_ui::PaintUi;
use crate::particles::{self, Stage};
use crate::project::Project;

/// What a particle effect is called in the sidebar and dialogs.
pub const WHAT: &str = "particle effect";

pub struct ParticlesUi {
    pub id: String,
    /// The scene drawn behind it, by id (the start scene when None).
    pub behind: Option<String>,
    /// An emitter running, or a burst at a time.
    pub emitting: bool,
    /// Burst again once every particle has gone.
    pub again: bool,
    pub paused: bool,
    /// Where it bursts, on the screen.
    pub at: (u16, u16),
    pub pool: Pool,
    /// The frame chosen in the Shape section.
    pub frame: usize,
    pub paint: PaintUi,
    pub problem: Option<String>,
    /// Where the screen was last drawn, and its zoom (for tests).
    pub canvas: Option<(Rect, f32)>,
    /// The time ticks were last counted from, and the ticks since the last particle went.
    clock: Option<f64>,
    empty: u32,
    /// The scene behind, made once for each (project files, scene).
    stage: Option<((usize, Option<String>), Stage)>,
}

impl ParticlesUi {
    pub fn new(id: &str, v: &Value) -> Self {
        ParticlesUi {
            id: id.to_owned(),
            behind: None,
            emitting: particles::falls(v) || v["every"].is_number(),
            again: true,
            paused: false,
            at: (100, 80),
            pool: Pool::default(),
            frame: 0,
            paint: PaintUi::default(),
            problem: None,
            canvas: None,
            clock: None,
            empty: u32::MAX / 2, // it bursts as the view opens
            stage: None,
        }
    }

    /// Run the effect on by the ticks since the last frame.
    fn run(&mut self, now: f64, e: &Effect) {
        let from = self.clock.unwrap_or(now);
        // At most a quarter of a second at once: the window was away.
        let ticks = ((now - from) * 60.0).floor().clamp(0.0, 15.0);
        self.clock = Some(if (now - from) * 60.0 > 15.0 || self.clock.is_none() { now } else { from + ticks / 60.0 });
        if self.paused {
            return;
        }
        for _ in 0..ticks as u32 {
            self.tick(e);
        }
    }

    /// One of the console's ticks.
    pub fn tick(&mut self, e: &Effect) {
        let Some((_, stage)) = &self.stage else { return };
        let (fx, place) = (std::slice::from_ref(e), stage.place());
        // Fewer frames than a moment ago: the particles showing go on with the last.
        for p in &mut self.pool.p {
            p.frame = p.frame.min(e.frames.len() as u8 - 1);
        }
        let there = |em: &gc_studio::particles::Emitter| (em.x, em.y) == self.at;
        if self.emitting {
            if !self.pool.em.iter().flatten().any(there) {
                self.pool.stop(None);
                // One with a total starts again once it's done and its particles have gone.
                if e.count == 0 || self.empty > 20 {
                    self.pool.emit(fx, 0, self.at.0, self.at.1);
                }
            }
        } else {
            self.pool.stop(None);
            if self.again && self.empty > 20 {
                self.pool.burst(fx, 0, self.at.0, self.at.1, &place);
            }
        }
        self.pool.tick(fx, &place, false);
        self.empty = if self.pool.alive() == 0 && self.pool.em.iter().all(Option::is_none) { self.empty.saturating_add(1) } else { 0 };
    }

    /// Burst once more, now.
    fn burst(&mut self, e: &Effect) {
        if let Some((_, stage)) = &self.stage {
            self.pool.burst(std::slice::from_ref(e), 0, self.at.0, self.at.1, &stage.place());
            self.empty = 0;
        }
    }
}

/// The view. True when the effect was deleted.
pub fn show(ui: &mut Ui, h: &mut History, images: &mut Images, st: &mut ParticlesUi) -> bool {
    let p = h.present.clone();
    let Some(a) = particles::find(&p, &st.id) else {
        ui.label("This effect is missing.");
        return false;
    };
    let loaded = particles::of(&a.path, &a.v).and_then(|e| particles::pictures(&p, &e).map(|pics| (e, pics)));
    st.frame = st.frame.min(particles::frames(&a.v).len().saturating_sub(1));
    let mut deleted = false;
    let wide = (ui.available_width() * 0.4).clamp(300.0, 440.0);
    let panel = egui::Panel::right("particles-inspector").resizable(true).default_size(crate::panel_sizes::size(ui, "particles-inspector", wide));
    let shown = panel.min_size(300.0).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            deleted = inspector(ui, h, images, &p, &a, st, loaded.as_ref().ok().map(|l| &l.1[..]));
        });
    });
    crate::panel_sizes::note(ui, "particles-inspector", wide, &shown.response, false);
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            match &loaded {
                Ok((e, pics)) => screen(ui, images, &p, st, e, pics),
                Err(m) => {
                    crate::theme::message(ui, crate::theme::Tone::Error, format!("The effect can't be played: {m}"));
                }
            }
            if let Some(m) = st.problem.clone().or_else(|| st.paint.problem.clone()) {
                crate::theme::message(ui, crate::theme::Tone::Error, m);
            }
            drawing(ui, h, images, &p, &a, st);
        });
    });
    deleted
}

/// The console's screen with the effect playing over a scene, and what runs it.
fn screen(ui: &mut Ui, images: &mut Images, p: &Project, st: &mut ParticlesUi, e: &Effect, pics: &[gc_studio::image::Pens]) {
    let start = model::project_json(p)["start"]["scene"].as_str().map(str::to_owned);
    let behind = st.behind.clone().or(start).filter(|b| b.is_empty() || model::scene_by_id(p, b).is_some());
    let key = (std::sync::Arc::as_ptr(&p.files) as usize, behind.clone());
    if st.stage.as_ref().is_none_or(|(k, _)| *k != key) {
        st.stage = Some((key, Stage::new(p, behind.as_deref())));
    }
    st.run(ui.input(|i| i.time), e);
    ui.horizontal_wrapped(|ui| {
        if crate::theme::primary(ui, "Burst again").on_hover_text("One burst now, where the cross is").clicked() {
            st.burst(e);
        }
        let modes = [(false, "Bursts", "One burst at a time, as Particles burst makes"), (true, "Emitter", "Bursts one after another, as Start emitter or a scene's weather makes")];
        if crate::theme::segmented(ui, &mut st.emitting, &modes) {
            st.pool = Pool::default();
            st.empty = u32::MAX / 2;
        }
        if !st.emitting {
            ui.checkbox(&mut st.again, "Over and over").on_hover_text("Burst again each time the last particle has gone");
        }
        let (glyph, name) = if st.paused { (crate::icons::PLAY, "Go on") } else { (crate::icons::PAUSE, "Hold still") };
        if crate::theme::icon_text(ui, glyph, name).on_hover_text("Hold the particles still, to look at them").clicked() {
            st.paused = !st.paused;
        }
        crate::theme::keep_together(ui, 200.0);
        let l = ui.label("Behind it").id;
        let shown = behind.as_deref().and_then(|b| model::scene_by_id(p, b)).map_or("nothing".to_owned(), |s| s.name().to_owned());
        ComboBox::from_id_salt("particles-behind")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if ui.selectable_label(behind.as_deref() == Some(""), "nothing").clicked() {
                    st.behind = Some(String::new());
                }
                for s in model::scenes(p) {
                    if ui.selectable_label(behind.as_deref() == Some(s.id()), s.name()).clicked() {
                        st.behind = Some(s.id().to_owned());
                    }
                }
            })
            .response
            .labelled_by(l)
            .on_hover_text("A scene to try it over, from its top left. Its walls stop or bounce particles that mind them");
    });
    ui.add_space(4.0);
    let pens = st.stage.as_ref().unwrap().1.draw(&st.pool, pics);
    let z = ((ui.available_width() - 8.0) / 200.0).floor().clamp(1.0, 4.0);
    let (area, resp) = ui.allocate_exact_size(vec2(200.0 * z, 160.0 * z), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "The effect on the screen"));
    st.canvas = Some((area, z));
    let tex = images.texture(ui.ctx(), "particles-screen", crate::images::hash_pens(&pens), || crate::images::color_image(&pens, (0, 0, 200, 160), false, false));
    ui.painter().image(tex.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    let weather = e.from == gc_studio::particles::From::Top;
    if !weather {
        if let Some(at) = resp.interact_pointer_pos() {
            let to = |v: f32, most: f32| (v / z).clamp(0.0, most) as u16;
            let at = (to(at.x - area.min.x, 199.0), to(at.y - area.min.y, 159.0));
            if at != st.at {
                st.at = at;
                if !st.emitting && resp.clicked() {
                    st.burst(e);
                }
            }
        }
        // The point it bursts at.
        let c = area.min + vec2(st.at.0 as f32 + 0.5, st.at.1 as f32 + 0.5) * z;
        let line = Stroke::new(1.0, crate::theme::palette(ui).accent);
        ui.painter().line_segment([c - vec2(6.0, 0.0), c + vec2(6.0, 0.0)], line);
        ui.painter().line_segment([c - vec2(0.0, 6.0), c + vec2(0.0, 6.0)], line);
    }
    crate::theme::hint(resp, if weather { "It falls from the top of the screen, wherever it's started." } else { "Click or drag to move where it starts." });
    // What it takes as it plays, and at its most.
    let n = st.pool.alive();
    let pct = |n: usize| n * gc_studio::particles::CYCLES_EACH * 100 / gc_studio::engine::FRAME_CYCLES;
    ui.label(format!("{n} of {PA_MAX} particles, {} blits a frame, about {}% of a frame", particles::blits(n), pct(n)));
    let most = if st.emitting { e.kept_alive() } else { e.burst as usize };
    if most > PA_MAX {
        crate::theme::message(ui, crate::theme::Tone::Warning, format!("One emitter keeps up to {most} alive, and there is room for {PA_MAX}: some won't appear. A shorter life, a smaller burst or a longer time between bursts makes room."));
    } else {
        ui.weak(format!("At most {most} at once ({}% of a frame). A game has room for {PA_MAX} particles and {EM_MAX} emitters at a time.", pct(most)));
    }
    if !st.paused {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
}

/// Under the screen: the pixel editor for the frame chosen, when it's a picture of a PNG.
fn drawing(ui: &mut Ui, h: &mut History, images: &mut Images, p: &Project, a: &Asset, st: &mut ParticlesUi) {
    let fr = particles::frames(&a.v);
    let Some(f) = fr.get(st.frame).filter(|f| f["rect"].is_object()) else { return };
    let area = |f: &Value| {
        let g = |k: &str| f["rect"][k].as_i64().unwrap_or(0);
        (g("x"), g("y"), g("w"), g("h"))
    };
    ui.add_space(8.0);
    ui.separator();
    ui.strong(format!("Drawing frame {}", st.frame + 1));
    ui.weak("Shade 0 is see-through: the scene shows there.");
    // The frame before it, as an onion skin.
    let onions: Vec<_> = st.frame.checked_sub(1).and_then(|i| fr.get(i)).filter(|g| g["rect"].is_object()).map(|g| (area(g), (0, 0))).into_iter().collect();
    st.paint.on = true;
    let _ = p;
    crate::paint_ui::editor(ui, h, images, &mut st.paint, Kind::Particles, &a.v, area(f), &onions);
}

/// A change to the effect; `tag`: changes in a row under it are one undo.
fn set(h: &mut History, id: &str, tag: Option<&str>, f: impl FnOnce(&mut Value)) {
    let q = particles::update(&h.present, id, f);
    h.apply(q, tag.map(|t| format!("fx:{id}:{t}")).as_deref());
}

/// A whole-number property.
#[allow(clippy::too_many_arguments)]
fn num(ui: &mut Ui, h: &mut History, id: &str, v: &Value, key: &str, label: &str, range: std::ops::RangeInclusive<i64>, default: i64, suffix: &str, tip: &str) {
    let mut n = v[key].as_i64().unwrap_or(default);
    if crate::theme::row(ui, label, |ui| ui.add(DragValue::new(&mut n).range(range).suffix(suffix))).on_hover_text(tip).changed() {
        set(h, id, Some(key), |v| v[key] = n.into());
    }
}

/// A range `[least, most]`, or a number for both.
fn both(v: &Value, default: f64) -> (f64, f64) {
    match v.as_array() {
        Some(a) => (a[0].as_f64().unwrap_or(default), a.get(1).and_then(Value::as_f64).unwrap_or(default)),
        None => {
            let n = v.as_f64().unwrap_or(default);
            (n, n)
        }
    }
}

/// A property that is a range: its least and its most, the most never under the least.
#[allow(clippy::too_many_arguments)]
fn range(ui: &mut Ui, h: &mut History, id: &str, v: &Value, key: &str, label: &str, (lo, hi): (f64, f64), default: f64, whole: bool, tip: &str) {
    let (mut a, mut b) = both(&v[key], default);
    fn drag(n: &mut f64, (lo, hi): (f64, f64), whole: bool) -> DragValue<'_> {
        DragValue::new(n).range(lo..=hi).speed(if whole { 0.25 } else { 0.02 }).max_decimals(if whole { 0 } else { 2 })
    }
    ui.horizontal(|ui| {
        let ra = crate::theme::row(ui, label, |ui| ui.add(drag(&mut a, (lo, hi), whole))).on_hover_text(tip);
        let l = ui.weak("to").id;
        let rb = ui.add(drag(&mut b, (lo, hi), whole)).on_hover_text(tip).labelled_by(l);
        rb.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, format!("{label}, at most")));
        if ra.changed() || rb.changed() {
            if ra.changed() { b = b.max(a) } else { a = a.min(b) }
            let one = |n: f64| if whole { json!(n.round() as i64) } else { json!((n * 100.0).round() / 100.0) };
            set(h, id, Some(key), |v| v[key] = if a == b { one(a) } else { json!([one(a), one(b)]) });
        }
    });
}

/// A choice of words.
#[allow(clippy::too_many_arguments)]
fn choice(ui: &mut Ui, h: &mut History, id: &str, v: &Value, key: &str, label: &str, choices: &[(&str, &str)], tip: &str) {
    let cur = v[key].as_str().unwrap_or(choices[0].0).to_owned();
    crate::theme::row(ui, label, |ui| {
        ComboBox::from_id_salt(("fx", key))
            .selected_text(choices.iter().find(|c| c.0 == cur).map_or(cur.as_str(), |c| c.1))
            .show_ui(ui, |ui| {
                for (k, name) in choices {
                    if ui.selectable_label(*k == cur, *name).clicked() {
                        set(h, id, None, |v| v[key] = (*k).into());
                    }
                }
            })
            .response
    })
    .on_hover_text(tip);
}

const SHADES: [&str; 4] = ["White", "Light", "Dark", "Black"];

/// The settings, grouped. True when Delete was pressed and it went.
fn inspector(ui: &mut Ui, h: &mut History, images: &mut Images, p: &Project, a: &Asset, st: &mut ParticlesUi, pics: Option<&[gc_studio::image::Pens]>) -> bool {
    let (id, v) = (a.id().to_owned(), &a.v);
    ui.heading(a.name());
    let mut name = a.name().to_owned();
    let r = crate::theme::row(ui, "Name", |ui| ui.add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY)));
    crate::keys::rename_target(&r, 0);
    if r.changed() {
        set(h, &id, Some("name"), |v| v["name"] = name.into());
    }
    let uses = particles::uses(p, &id);
    if uses.is_empty() {
        ui.weak(if particles::falls(v) {
            "Nothing uses it yet. Give it to a scene: Weather, in the scene's settings."
        } else {
            "Nothing uses it yet. In a script, + Event, Particles, Particles burst makes one; Start emitter keeps it going."
        });
    } else {
        ui.weak(format!("Used by {}.", uses.join(", ")));
    }
    ui.add_space(4.0);
    crate::theme::section(ui, "Shape", true, |ui| shape(ui, h, images, p, a, st, pics));
    crate::theme::section(ui, "How many", true, |ui| {
        num(ui, h, &id, v, "burst", "In a burst", 1..=PA_MAX as i64, 1, "", "Particles each burst makes");
        num(ui, h, &id, v, "every", "A burst every", 1..=255, 10, " ticks", "An emitter's: the time from one burst to the next. 60 ticks are a second");
        let count = v["count"].as_i64().unwrap_or(0);
        let mut ever = count == 0;
        if ui.checkbox(&mut ever, "An emitter goes on until it's stopped").changed() {
            set(h, &id, None, |v| v["count"] = if ever { 0 } else { 10 }.into());
        }
        if count != 0 {
            num(ui, h, &id, v, "count", "Bursts in all", 1..=65535, 10, "", "An emitter stops by itself after this many");
        }
    });
    crate::theme::section(ui, "Where from", true, |ui| start(ui, h, &id, v));
    crate::theme::section(ui, "Motion", true, |ui| {
        direction(ui, h, &id, v);
        range(ui, h, &id, v, "speed", "Speed", (0.0, 16.0), 1.0, false, "Pixels a tick: each particle picks one between the two");
        let mut g = v["gravity"].as_f64().unwrap_or(0.0);
        let r = crate::theme::row(ui, "Gravity", |ui| ui.add(DragValue::new(&mut g).range(-4.0..=4.0).speed(0.005).max_decimals(3)));
        if r.on_hover_text("Added to the speed down each tick: 0.1 falls like a spark. Below 0 they rise, like smoke").changed() {
            set(h, &id, Some("gravity"), |v| v["gravity"] = json!((g * 1000.0).round() / 1000.0));
        }
        let drag = v["drag"].as_i64().unwrap_or(0).clamp(0, 8);
        const DRAGS: [(i64, &str); 5] = [(0, "None"), (6, "A little"), (5, "Some"), (4, "A lot"), (2, "Nearly stops them")];
        crate::theme::row(ui, "Slowed by air", |ui| {
            ComboBox::from_id_salt("fx-drag")
                .selected_text(DRAGS.iter().find(|d| d.0 == drag).map_or(format!("1/{} a tick", 1 << drag), |d| d.1.to_owned()))
                .show_ui(ui, |ui| {
                    for (n, name) in DRAGS {
                        if ui.selectable_label(n == drag, name).clicked() {
                            set(h, &id, None, |v| v["drag"] = n.into());
                        }
                    }
                })
                .response
        });
        choice(ui, h, &id, v, "walls", "At walls", &[("pass", "Pass through"), ("stop", "Stop there and go"), ("bounce", "Bounce")], "The scene's painted walls");
    });
    crate::theme::section(ui, "Life", true, |ui| {
        range(ui, h, &id, v, "life", "Lives for", (1.0, 255.0), 20.0, true, "Ticks before a particle goes (60 are a second): each picks one between the two");
        choice(ui, h, &id, v, "layer", "Drawn", &[("above", "Above the actors"), ("behind", "Behind the actors")], "Over the player and the actors, or under them");
        choice(ui, h, &id, v, "paused", "While paused", &[("freeze", "Holds still"), ("run", "Goes on")], "While the game is paused or the text box is open");
    });
    ui.separator();
    if crate::theme::danger(ui, "Delete").clicked() {
        match particles::delete(p, &id) {
            Ok(q) => {
                h.apply(q, None);
                return true;
            }
            Err(e) => st.problem = Some(e),
        }
    }
    false
}

/// The frames: chosen, added, removed, a square's shade and size, or drawn.
fn shape(ui: &mut Ui, h: &mut History, images: &mut Images, p: &Project, a: &Asset, st: &mut ParticlesUi, pics: Option<&[gc_studio::image::Pens]>) {
    let (id, fr) = (a.id().to_owned(), particles::frames(&a.v));
    let mut done: Option<Result<Project, String>> = None;
    ui.weak("What each one looks like as it goes: its frames in turn, the last to the end.");
    ui.horizontal_wrapped(|ui| {
        for (i, f) in fr.iter().enumerate() {
            let (rect, r) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
            let on = st.frame == i;
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Frame {}", i + 1)));
            ui.painter().rect_filled(rect, 3.0, Color32::from_gray(128));
            if let Some(pic) = pics.and_then(|x| x.get(i)) {
                let white = pic.px.iter().all(|&v| v == 0) && !particles::is_picture(f);
                let t = images.texture(ui.ctx(), &format!("fx-frame:{id}:{i}"), crate::images::hash_pens(pic).wrapping_mul(2) | white as usize, || crate::images::color_image(pic, (0, 0, pic.w, pic.h), false, !white));
                crate::library_ui::paint_fit(ui, &t, [pic.w, pic.h], rect.shrink(2.0), 4.0);
            }
            if on {
                ui.painter().rect_stroke(rect, 3.0, Stroke::new(2.0, crate::theme::palette(ui).accent), egui::StrokeKind::Inside);
            }
            if r.clicked() {
                st.frame = i;
            }
        }
        if ui.button("+ Frame").on_hover_text("A copy of the chosen one after it").clicked() {
            done = Some(particles::add_frame(p, &id, st.frame).inspect(|_| st.frame += 1));
        }
    });
    let Some(f) = fr.get(st.frame.min(fr.len().saturating_sub(1))) else { return };
    if particles::is_picture(f) {
        ui.horizontal_wrapped(|ui| {
            if f["rect"].is_object() {
                ui.label("A picture: draw it under the screen.");
            } else {
                ui.label("A frame of an Aseprite file: drawn in Aseprite.");
            }
            if ui.button("Make it a square").clicked() {
                done = Some(Ok(particles::set_square(p, &id, st.frame, 3, 2)));
            }
        });
    } else {
        let (shade, mut size) = (f["shade"].as_u64().unwrap_or(3).min(3) as usize, f["size"].as_u64().unwrap_or(1));
        crate::theme::row(ui, "Shade", |ui| {
            ComboBox::from_id_salt("fx-shade")
                .selected_text(SHADES[shade])
                .show_ui(ui, |ui| {
                    for (k, name) in SHADES.iter().enumerate() {
                        if ui.selectable_label(k == shade, *name).clicked() {
                            done = Some(Ok(particles::set_square(p, &id, st.frame, k as u8, size as u8)));
                        }
                    }
                })
                .response
        });
        if crate::theme::row(ui, "Size", |ui| ui.add(DragValue::new(&mut size).range(1..=8).suffix(" pixels"))).changed() {
            h.apply(particles::set_square(p, &id, st.frame, shade as u8, size as u8), Some(&format!("fx:{id}:size:{}", st.frame)));
        }
    }
    ui.horizontal_wrapped(|ui| {
        if !particles::is_picture(f) && ui.button("Draw it").on_hover_text("Turn the square into a picture up to 8x8, to draw on under the screen").clicked() {
            done = Some(particles::draw_frame(p, &id, st.frame));
        }
        if ui.add_enabled(fr.len() > 1, egui::Button::new("Remove frame")).clicked() {
            done = Some(Ok(particles::remove_frame(p, &id, st.frame)));
        }
        if ui.button("Import a sheet...").on_hover_text("A PNG, cut in cells of 8x8, or an Aseprite file up to 8x8, in place of these frames").clicked()
            && let Some(file) = crate::assets_ui::pick_file("A particle sheet", &["png", "aseprite", "ase"])
        {
            done = Some(file.and_then(|(name, data)| particles::import_sheet(p, &id, &name, &data)));
        }
    });
    let mut ticks = a.v["shape"]["ticks"].as_i64().unwrap_or(4);
    if crate::theme::row(ui, "Each frame for", |ui| ui.add(DragValue::new(&mut ticks).range(1..=255).suffix(" ticks"))).changed() {
        set(h, &id, Some("ticks"), |v| v["shape"]["ticks"] = ticks.into());
    }
    match done {
        Some(Ok(q)) => {
            h.apply(q, None);
            st.problem = None;
        }
        Some(Err(e)) => st.problem = Some(e),
        None => {}
    }
}

/// Where they start: a point, a box round it or the top of the view, and moved by how much.
fn start(ui: &mut Ui, h: &mut History, id: &str, v: &Value) {
    let s = &v["start"];
    let kind = s["kind"].as_str().unwrap_or("point").to_owned();
    const KINDS: [(&str, &str); 3] = [("point", "The point it's started at"), ("box", "Anywhere in a box round it"), ("top", "Along the top of the screen (weather)")];
    crate::theme::row(ui, "Start", |ui| {
        ComboBox::from_id_salt("fx-start")
            .selected_text(KINDS.iter().find(|k| k.0 == kind).map_or(kind.as_str(), |k| k.1))
            .show_ui(ui, |ui| {
                for (k, label) in KINDS {
                    if ui.selectable_label(k == kind, label).clicked() && k != kind {
                        set(h, id, None, |v| {
                            let old = v["start"].take();
                            v["start"] = json!({ "kind": k, "dx": old["dx"].as_i64().unwrap_or(0), "dy": old["dy"].as_i64().unwrap_or(0) });
                            if k == "box" {
                                (v["start"]["w"], v["start"]["h"]) = (16.into(), 16.into());
                            }
                            // Weather comes down: one that went up is turned round, and given
                            // the time to get there.
                            if k == "top" && (v["direction"].as_i64().unwrap_or(0) - 16).abs() > 8 {
                                (v["direction"], v["spread"]) = (16.into(), 1.into());
                                v["life"] = 255.into();
                            }
                        });
                    }
                }
            })
            .response
    });
    let mut part = |ui: &mut Ui, key: &str, label: &str, range: std::ops::RangeInclusive<i64>, default: i64, tip: &str| {
        let mut n = s[key].as_i64().unwrap_or(default);
        if crate::theme::row(ui, label, |ui| ui.add(DragValue::new(&mut n).range(range).suffix(" pixels"))).on_hover_text(tip).changed() {
            set(h, id, Some(&format!("start:{key}")), |v| v["start"][key] = n.into());
        }
    };
    if kind == "box" {
        part(ui, "w", "Box width", 1..=255, 16, "Pixels across");
        part(ui, "h", "Box height", 1..=255, 16, "Pixels down");
    }
    part(ui, "dx", "Moved right", -128..=127, 0, "Pixels right of the point, or of the actor's middle (below 0: left)");
    part(ui, "dy", "Moved down", -128..=127, 0, "Pixels below the point, or the actor's middle (below 0: above)");
}

/// The way they go: a dial to turn, with its spread either side, and the two in words.
fn direction(ui: &mut Ui, h: &mut History, id: &str, v: &Value) {
    let (dir, spread) = (v["direction"].as_i64().unwrap_or(0), v["spread"].as_i64().unwrap_or(0));
    let ray = |d: f32| {
        let a = d / 32.0 * std::f32::consts::TAU;
        vec2(a.sin(), -a.cos())
    };
    crate::theme::row(ui, "Direction", |ui| -> Response {
        let (rect, r) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::click_and_drag());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("Direction, {}", way(dir, spread))));
        let (pal, c, radius) = (crate::theme::palette(ui), rect.center(), 30.0);
        ui.painter().circle(c, radius, pal.field, Stroke::new(1.0, pal.weak));
        for k in 0..=2 * spread.min(16) * 2 {
            let d = dir as f32 - spread.min(16) as f32 + k as f32 / 2.0;
            ui.painter().line_segment([c, c + ray(d) * (radius - 2.0)], Stroke::new(1.5, pal.selection));
        }
        ui.painter().arrow(c, ray(dir as f32) * (radius - 3.0), Stroke::new(2.0, pal.accent));
        if let Some(at) = r.interact_pointer_pos().filter(|at| (*at - c).length() > 3.0) {
            let to = at - c;
            let turn = (to.x.atan2(-to.y) / std::f32::consts::TAU * 32.0).round() as i64;
            let d = turn.rem_euclid(32);
            if d != dir {
                set(h, id, Some("direction"), |v| v["direction"] = d.into());
            }
        }
        r.on_hover_text("Click or drag to turn it: the arrow is the way they go")
    });
    let mut n = spread;
    let r = crate::theme::row(ui, "Spread", |ui| ui.add(egui::Slider::new(&mut n, 0..=32).show_value(false)));
    if r.on_hover_text("How far to either side of the arrow they go: all the way is every direction").changed() {
        set(h, id, Some("spread"), |v| v["spread"] = n.into());
    }
    ui.weak(cap(&way(dir, n)));
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The direction and spread in words: "up", "right and a little to either side".
pub fn way(dir: i64, spread: i64) -> String {
    const WAYS: [&str; 8] = ["up", "up and right", "right", "down and right", "down", "down and left", "left", "up and left"];
    let to = WAYS[((dir + 2).rem_euclid(32) / 4) as usize];
    match spread {
        16.. => "every way".into(),
        0 => format!("{to}, all together"),
        1..=4 => format!("{to}, a little to either side"),
        _ => format!("{to}, wide to either side"),
    }
}

/// A list of the game's effects to choose from (`weather`: those that fall from the top, or
/// the rest), then the library's the game hasn't got, added as they're chosen. What was
/// chosen: the project with it, and its id.
pub fn pick(ui: &mut Ui, p: &Project, cur: &str, weather: bool) -> Option<(Project, String)> {
    let mut out = None;
    for a in particles::all(p).iter().filter(|a| !weather || particles::falls(&a.v)) {
        if ui.selectable_label(a.id() == cur, a.name()).clicked() {
            out = Some((p.clone(), a.id().to_owned()));
        }
    }
    let theirs: Vec<_> = crate::library::assets()
        .into_iter()
        .filter(|a| a.kind == "particles" && !crate::library::has_copy(p, &a.id))
        .filter(|a| crate::library::json(a).is_some_and(|v| particles::falls(&v) == weather))
        .collect();
    if !theirs.is_empty() {
        ui.separator();
        ui.weak("From the library");
        for a in theirs {
            if ui.selectable_label(false, &a.name).clicked() {
                out = particles::library_effect(p, &a.id).ok();
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ways_are_said_in_words() {
        assert_eq!(way(0, 0), "up, all together");
        assert_eq!(way(31, 3), "up, a little to either side");
        assert_eq!(way(16, 8), "down, wide to either side");
        assert_eq!(way(24, 32), "every way");
    }

    #[test]
    fn the_preview_bursts_again_and_an_emitter_runs() {
        let (p, id) = particles::add_effect(&crate::template::blank_project("Fx"), "Spark");
        let e = particles::load(&p, &id).unwrap();
        let mut st = ParticlesUi::new(&id, &particles::find(&p, &id).unwrap().v);
        st.stage = Some(((0, None), Stage::new(&p, None)));
        st.tick(&e);
        assert_eq!((st.emitting, st.pool.alive()), (false, 6));
        // Gone after its longest life, then again.
        let alive: Vec<usize> = (0..100).map(|_| { st.tick(&e); st.pool.alive() }).collect();
        assert!(alive.contains(&0) && alive.iter().skip_while(|&&n| n > 0).any(|&n| n == 6), "{alive:?}");
        st.emitting = true;
        (0..40).for_each(|_| st.tick(&e));
        assert!(st.pool.em[0].is_some() && st.pool.alive() > 6);
    }
}
