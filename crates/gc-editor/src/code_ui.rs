//! The code view (phase 15, milestone 2): a file of the game's own assembly, coloured, with
//! its line numbers and breakpoints; what the line at the cursor became (its address, bytes
//! and cycles) and what the name at the cursor is; go to a definition, find uses; the build's
//! problems on their lines; and the names a routine may use, listed at the side.
//! `gc_project::code` knows the assembly; the app (app.rs) keeps the breakpoints for Play.

use std::collections::BTreeSet;

use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::{Color32, FontId, Key, RichText, Sense, Ui, vec2};
use gc_project::code::{self, Part};

use crate::history::History;
use crate::icons;
use crate::theme::{self, Tone};

/// Lines to stop at, by file and line.
pub type Breaks = BTreeSet<(String, usize)>;

/// Find uses' answer: the name, and each line's file, number and text.
pub type Found = (String, Vec<(String, usize, String)>);

/// The code view's state: the file, where its cursor is, and what was found.
pub struct CodeUi {
    pub path: String,
    /// Put the cursor on this line (from 1) and show it.
    pub go: Option<usize>,
    /// The cursor: its line and character, both from 0.
    pub cursor: (usize, usize),
    /// What Find uses found.
    pub found: Option<Found>,
    filter: String,
    /// The text coloured last, and its colours' theme.
    coloured: Option<(String, bool, LayoutJob)>,
    /// The field had the keyboard last frame (Undo takes it away).
    typing: bool,
}

/// What the view asks of the app.
pub enum Action {
    /// A line of another file.
    Go(String, usize),
    Outside,
    Delete,
}

/// What the last build says of this file.
pub struct Built<'a> {
    pub build: Option<&'a Result<gc_studio::Build, gc_studio::Failed>>,
    /// The build is of the project as it is.
    pub fresh: bool,
}

impl CodeUi {
    pub fn new(path: &str) -> Self {
        CodeUi { path: path.to_owned(), go: None, cursor: (0, 0), found: None, filter: String::new(), coloured: None, typing: false }
    }

    /// The text field's id (tests type in it).
    pub fn field() -> egui::Id {
        egui::Id::unique("code-text")
    }
}

/// A piece's colour: each at least 4.5 to 1 on the field, as the theme's are.
fn colour(part: Part, dark: bool) -> Color32 {
    let p = if dark { &theme::DARK } else { &theme::LIGHT };
    match part {
        Part::Plain => p.text,
        Part::Comment => p.weak,
        Part::Text => p.warning,
        Part::Number => p.warning,
        Part::Label => p.accent,
        Part::Instruction => p.link,
        Part::Directive => p.danger,
        Part::Register => p.text,
        Part::Engine => p.success,
    }
}

fn job(text: &str, dark: bool) -> LayoutJob {
    let font = FontId::monospace(theme::size::BODY);
    let mut j = LayoutJob::default();
    let mut put = |t: &str, part: Part| {
        let italics = part == Part::Comment;
        j.append(t, 0.0, TextFormat { font_id: font.clone(), color: colour(part, dark), italics, ..Default::default() })
    };
    for l in text.split_inclusive('\n') {
        let line = l.trim_end_matches('\n');
        for (part, t) in code::parts(line) {
            put(t, part);
        }
        if line.len() < l.len() {
            put("\n", Part::Plain);
        }
    }
    j.wrap.max_width = f32::INFINITY;
    j
}

/// The problems a build found in `path`: the line, whether it stops the build, what it is.
pub fn problems(b: Option<&Result<gc_studio::Build, gc_studio::Failed>>, path: &str) -> Vec<(usize, bool, String)> {
    let (errors, warnings): (&[gc_studio::Diag], &[gc_studio::Diag]) = match b {
        Some(Ok(b)) => (&[], &b.warnings),
        Some(Err(f)) => (&f.errors, &f.warnings),
        None => (&[], &[]),
    };
    let of = |d: &gc_studio::Diag, stops: bool| (d.file == path).then(|| line_of(&d.message).map(|(n, m)| (n, stops, m.to_owned()))).flatten();
    errors.iter().filter_map(|d| of(d, true)).chain(warnings.iter().filter_map(|d| of(d, false))).collect()
}

/// "line 4: what" as the line and what.
pub fn line_of(message: &str) -> Option<(usize, &str)> {
    let (n, m) = message.strip_prefix("line ")?.split_once(": ")?;
    Some((n.parse().ok()?, m))
}

/// Breakpoints in `path` kept on their lines as its text changes from `old` to `new`: those
/// after the lines changed move with them, those on lines gone go too.
pub fn shift(breaks: &mut Breaks, path: &str, old: &str, new: &str) {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    if a.len() == b.len() {
        return;
    }
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let end = a[same..].iter().rev().zip(b[same..].iter().rev()).take_while(|(x, y)| x == y).count();
    let mine: Vec<usize> = breaks.iter().filter(|(f, _)| f == path).map(|(_, l)| *l).collect();
    breaks.retain(|(f, _)| f != path);
    for l in mine {
        let to = if l <= same {
            l
        } else if l > a.len() - end {
            l + b.len() - a.len()
        } else if l <= b.len() - end {
            l
        } else {
            continue;
        };
        breaks.insert((path.to_owned(), to));
    }
}

/// The view of `st`'s file.
pub fn show(ui: &mut Ui, h: &mut History, st: &mut CodeUi, breaks: &mut Breaks, built: Built) -> Option<Action> {
    let mut action = None;
    let p = h.present.clone();
    let Some(text) = code::text(&p, &st.path) else {
        theme::message(ui, Tone::Error, "The file is gone.");
        return None;
    };
    let problems = problems(built.build, &st.path);
    let lines: Vec<&str> = text.lines().collect();
    ui.horizontal(|ui| {
        ui.heading(code::stem(&st.path));
        ui.weak(&st.path);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if theme::danger(ui, "Delete").on_hover_text("Delete this file (Undo brings it back)").clicked() {
                action = Some(Action::Delete);
            }
            if ui.button("Open in your own editor").on_hover_text("The program your system opens .s files with. What you save there comes back here").clicked() {
                action = Some(Action::Outside);
            }
        });
    });
    ui.add_space(theme::space::XS);

    // The keys, before the text field has them.
    let here = lines.get(st.cursor.0).copied().unwrap_or("");
    let at_byte = here.char_indices().nth(st.cursor.1).map_or(here.len(), |c| c.0);
    let word = code::word_at(here, at_byte);
    let none = egui::Modifiers::NONE;
    // (Shift first: a key asked for without it is taken with it too.)
    let mut find = ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, Key::F12));
    let mut define = ui.input_mut(|i| i.consume_key(none, Key::F12));
    if ui.input_mut(|i| i.consume_key(none, Key::F9)) {
        toggle(breaks, &st.path, st.cursor.0 + 1);
    }

    let mut insert = None;
    let side = egui::Panel::right("code-names").resizable(true).default_size(crate::panel_sizes::size(ui, "code-names", 250.0));
    let shown = side.min_size(160.0).max_size(420.0).show(ui, |ui| names(ui, &p, st, &mut insert));
    crate::panel_sizes::note(ui, "code-names", 250.0, &shown.response, false);

    egui::Panel::bottom("code-line").show(ui, |ui| {
        ui.add_space(theme::space::XS);
        about_line(ui, &p, st, word.as_deref(), &built, &problems, &mut define, &mut find);
        found(ui, st, &mut action);
    });

    if let Some(w) = word {
        let line = st.cursor.0 + 1;
        if define && let Some((file, l)) = code::definition(&p, &w, &st.path, line) {
            if file == st.path {
                st.go = Some(l);
            } else {
                action = Some(Action::Go(file, l));
            }
        }
        if find {
            st.found = Some((w.clone(), code::uses(&p, &w, &st.path, line)));
        }
    }

    let mut now = text.clone();
    let id = CodeUi::field();
    if let Some(name) = insert {
        // At the cursor, which goes after it.
        let at = char_at(&now, st.cursor);
        let byte = now.char_indices().nth(at).map_or(now.len(), |c| c.0);
        now.insert_str(byte, &name);
        put_cursor(ui, id, at + name.chars().count());
        st.cursor.1 += name.chars().count();
        ui.memory_mut(|m| m.request_focus(id));
    }
    if let Some(l) = st.go {
        st.cursor = (l.saturating_sub(1), 0);
        put_cursor(ui, id, char_at(&now, st.cursor));
        ui.memory_mut(|m| m.request_focus(id));
    }
    let row = ui.fonts_mut(|f| f.row_height(&FontId::monospace(theme::size::BODY)));
    let digits = lines.len().max(100).to_string().len() as f32;
    let gutter = 22.0 + digits * 8.0;
    egui::Frame::new().fill(theme::palette(ui).field).show(ui, |ui| {
        egui::ScrollArea::both().id_salt(("code", &st.path)).auto_shrink(false).show(ui, |ui| {
            let dark = ui.visuals().dark_mode;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let rows = now.split('\n').count();
                let (bar, _) = ui.allocate_exact_size(vec2(gutter, rows as f32 * row + 4.0), Sense::hover());
                // Behind the text: the lines with problems, then the cursor's line.
                let behind = ui.painter().add(egui::Shape::Noop);
                let kept = &mut st.coloured;
                let mut layouter = |ui: &Ui, t: &dyn egui::TextBuffer, _wrap: f32| {
                    let t = t.as_str();
                    if kept.as_ref().is_none_or(|(old, d, _)| old != t || *d != dark) {
                        *kept = Some((t.to_owned(), dark, job(t, dark)));
                    }
                    let j = kept.as_ref().unwrap().2.clone();
                    ui.fonts_mut(|f| f.layout_job(j))
                };
                let out = egui::TextEdit::multiline(&mut now)
                    .id(id)
                    .code_editor()
                    .frame(egui::Frame::NONE)
                    .margin(vec2(4.0, 2.0))
                    .desired_width(ui.available_width().max(200.0))
                    .desired_rows(rows)
                    .layouter(&mut layouter)
                    .show(ui);
                out.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MultilineTextInput, true, "The assembly"));
                let line_rect = |n: usize| out.galley.rows.get(n).map(|r| egui::Rect::from_min_size(egui::pos2(bar.left(), out.galley_pos.y + r.pos.y), vec2(gutter, row)));
                let pal = theme::palette(ui);
                let wide = ui.clip_rect().x_range();
                let mut marks = vec![];
                for (n, stops, _) in &problems {
                    if let Some(r) = line_rect(n - 1) {
                        let c = if *stops { pal.danger } else { pal.warning };
                        marks.push(egui::Shape::rect_filled(egui::Rect::from_x_y_ranges(wide, r.y_range()), 0.0, c.gamma_multiply(0.18)));
                    }
                }
                ui.painter().set(behind, egui::Shape::Vec(marks));
                // The numbers in view, each a button for its breakpoint.
                for n in 0..out.galley.rows.len() {
                    let Some(r) = line_rect(n).filter(|r| ui.is_rect_visible(*r)) else { continue };
                    let set = breaks.contains(&(st.path.clone(), n + 1));
                    let resp = ui.interact(r, id.with(("line", n)), Sense::click());
                    let name = format!("{} at line {}", if set { "Stops" } else { "Stop" }, n + 1);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, set, &name));
                    let problem = problems.iter().find(|x| x.0 == n + 1);
                    let c = match problem {
                        Some((_, true, _)) => pal.danger,
                        Some(_) => pal.warning,
                        None if n == st.cursor.0 => pal.text,
                        None => pal.weak,
                    };
                    let font = FontId::monospace(theme::size::SMALL);
                    ui.painter().text(r.right_center() - vec2(4.0, 0.0), egui::Align2::RIGHT_CENTER, (n + 1).to_string(), font, c);
                    let dot = egui::pos2(r.left() + 9.0, r.center().y);
                    if set {
                        ui.painter().circle_filled(dot, 4.5, pal.danger);
                    } else if resp.hovered() {
                        ui.painter().circle_stroke(dot, 4.5, egui::Stroke::new(1.0, pal.danger));
                    }
                    if resp.clicked() {
                        toggle(breaks, &st.path, n + 1);
                    }
                    let resp = theme::hint(resp, if set { "Click: Play no longer stops here (F9)" } else { "Click: Play stops here, before the line runs (F9)" });
                    if let Some((_, _, m)) = problem {
                        resp.on_hover_text(m);
                    }
                }
                if let Some(c) = out.cursor_range {
                    st.cursor = place(&now, c.primary.index.0);
                }
                if let Some(l) = st.go.take()
                    && let Some(r) = line_rect(l.saturating_sub(1))
                {
                    ui.scroll_to_rect(r.expand2(vec2(0.0, row * 4.0)), None);
                }
                // Undo and Redo take the keyboard from any field; this one goes on.
                if st.typing && !out.response.has_focus() && ui.memory(|m| m.focused().is_none()) && !ui.input(|i| i.pointer.any_down()) {
                    out.response.request_focus();
                }
                st.typing = out.response.has_focus();
            });
        });
    });
    if now != text {
        shift(breaks, &st.path, &text, &now);
        // Typing on one line is one step of Undo.
        h.apply(code::with_text(&p, &st.path, &now), Some(&format!("code:{}:{}", st.path, st.cursor.0)));
    }
    action
}

fn toggle(breaks: &mut Breaks, path: &str, line: usize) {
    let at = (path.to_owned(), line);
    if !breaks.remove(&at) {
        breaks.insert(at);
    }
}

/// A character's line and place in it, from 0.
fn place(text: &str, at: usize) -> (usize, usize) {
    let (mut line, mut col) = (0, 0);
    for c in text.chars().take(at) {
        (line, col) = if c == '\n' { (line + 1, 0) } else { (line, col + 1) };
    }
    (line, col)
}

/// The character at a line and place in it.
fn char_at(text: &str, (line, col): (usize, usize)) -> usize {
    let mut at = 0;
    for (n, l) in text.split('\n').enumerate() {
        let len = l.chars().count();
        if n == line {
            return at + col.min(len);
        }
        at += len + 1;
    }
    text.chars().count()
}

fn put_cursor(ui: &Ui, id: egui::Id, at: usize) {
    let mut s = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    s.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(at))));
    s.store(ui.ctx(), id);
}

/// Under the text: the cursor's line, what it became, its problem, and the name there.
#[allow(clippy::too_many_arguments)]
fn about_line(ui: &mut Ui, p: &crate::project::Project, st: &CodeUi, word: Option<&str>, built: &Built, problems: &[(usize, bool, String)], define: &mut bool, find: &mut bool) {
    let line = st.cursor.0 + 1;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("Line {line}")).family(egui::FontFamily::Name(theme::SEMIBOLD.into())));
        if let (true, Some(Ok(b))) = (built.fresh, built.build) {
            let mine: Vec<_> = b.lines.iter().filter(|l| *l.file == st.path && l.line as usize == line).collect();
            if let Some(first) = mine.first() {
                let bytes: Vec<u8> = mine.iter().flat_map(|l| rom(&b.rom, l)).collect();
                ui.monospace(format!("${:02X}:{:04X}", first.bank, first.addr)).on_hover_text("Where it is in the cart: its bank, and its address when the bank is in");
                let hex: Vec<String> = bytes.iter().take(8).map(|b| format!("{b:02X}")).collect();
                let more = if bytes.len() > 8 { "..." } else { "" };
                ui.monospace(format!("{}{more}", hex.join(" "))).on_hover_text(crate::model::count(bytes.len(), "byte", "bytes"));
                let each: Vec<(u32, u32)> = mine.iter().filter(|l| l.code).filter_map(|l| code::cycles(&rom(&b.rom, l))).collect();
                if !each.is_empty() {
                    let (a, z) = each.iter().fold((0, 0), |t, c| (t.0 + c.0, t.1 + c.1));
                    ui.label(if a == z { format!("{a} cycles") } else { format!("{a} or {z} cycles") }).on_hover_text("A branch takes longer when it is taken");
                }
            }
        }
    });
    for (_, stops, m) in problems.iter().filter(|x| x.0 == line) {
        theme::message(ui, if *stops { Tone::Error } else { Tone::Warning }, m);
    }
    if let Some(w) = word {
        let at = code::definition(p, w, &st.path, line);
        let about = code::about(w);
        if at.is_some() || about.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(w);
                if let Some(a) = about {
                    let named = code::names(p).into_iter().find(|n| n.0 == w).map_or(String::new(), |n| format!("{}: ", n.1));
                    ui.weak(format!("{named}{}", a.split_once("id: ").map_or(a, |x| x.1)));
                }
                if let Some((f, l)) = &at {
                    let own = *f == st.path && *l == line;
                    if !own && ui.small_button("Go to its definition").on_hover_text(format!("{f}, line {l} (F12)")).clicked() {
                        *define = true;
                    }
                    if ui.small_button("Find its uses").on_hover_text("Every line that names it (Shift+F12)").clicked() {
                        *find = true;
                    }
                }
            });
            // Who else calls it.
            let calls = crate::events::uses(p, w);
            if at.is_some() && !calls.is_empty() {
                ui.weak(format!("Called by {}.", calls.iter().take(3).map(|c| c.0.as_str()).collect::<Vec<_>>().join("; ")));
            }
        }
    }
    ui.add_space(theme::space::XS);
}

/// A line's bytes in the cart.
fn rom(rom: &[u8], l: &gc_asm::LineAt) -> Vec<u8> {
    let at = l.bank as usize * 0x2000 + (l.addr as usize & 0x1FFF);
    (at..at + l.len as usize).map(|i| rom[i % rom.len()]).collect()
}

/// Find uses' lines, each a link.
fn found(ui: &mut Ui, st: &mut CodeUi, action: &mut Option<Action>) {
    let Some((name, list)) = st.found.clone() else { return };
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(format!("{name}: {}", crate::model::count(list.len(), "line", "lines")));
        if theme::icon_button(ui, icons::CLOSE, "Close the uses").clicked() {
            st.found = None;
        }
    });
    egui::ScrollArea::vertical().id_salt("code-uses").max_height(110.0).show(ui, |ui| {
        for (f, l, t) in &list {
            if ui.link(RichText::new(format!("{} {l}:  {t}", code::stem(f))).monospace()).clicked() {
                if *f == st.path {
                    st.go = Some(*l);
                } else {
                    *action = Some(Action::Go(f.clone(), *l));
                }
            }
        }
    });
}

/// At the side: the file's labels (a click goes there), then the names of the game's things
/// and of the engine's a routine may use (a click puts one at the cursor).
fn names(ui: &mut Ui, p: &crate::project::Project, st: &mut CodeUi, insert: &mut Option<String>) {
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        theme::group_label(ui, "In this file");
        for r in code::routines(p).iter().filter(|r| r.file == st.path) {
            if ui.link(RichText::new(&r.name).monospace()).on_hover_text(format!("Line {}", r.line)).clicked() {
                st.go = Some(r.line);
            }
        }
        ui.add_space(theme::space::S);
        theme::group_label(ui, "Names to use");
        ui.weak("Click one to put it at the cursor.");
        let r = ui.add(egui::TextEdit::singleline(&mut st.filter).hint_text("Find").desired_width(f32::INFINITY));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SearchInput, true, "Find a name"));
        let f = st.filter.trim().to_lowercase();
        let fits = |a: &str, b: &str| f.is_empty() || a.to_lowercase().contains(&f) || b.to_lowercase().contains(&f);
        let mine = code::names(p);
        let engine: Vec<(String, String)> = gc_studio::asm::PUBLIC
            .iter()
            // (The game's own are listed one by one.)
            .filter(|(n, _)| !["VAR_*", "FLAG_*", "SCENE_*", "SOUND_*", "MUSIC_*"].contains(n))
            .map(|(n, a)| ((*n).to_owned(), (*a).to_owned()))
            .collect();
        for (title, list) in [("The game's", mine), ("The engine's", engine)] {
            let list: Vec<_> = list.into_iter().filter(|(n, a)| fits(n, a)).collect();
            if list.is_empty() {
                continue;
            }
            theme::section(ui, title, true, |ui| {
                for (n, about) in list {
                    let r = ui.link(RichText::new(&n).monospace()).on_hover_text(&about);
                    if r.clicked() {
                        *insert = Some(n.trim_end_matches('*').to_owned());
                    }
                    ui.label(RichText::new(about).size(theme::size::SMALL).color(theme::palette(ui).weak));
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakpoints_stay_on_their_lines() {
        let at = |old: &str, new: &str, l: &[usize]| {
            let mut b: Breaks = l.iter().map(|l| ("f".to_owned(), *l)).chain([("g".to_owned(), 3)]).collect();
            shift(&mut b, "f", old, new);
            assert!(b.remove(&("g".to_owned(), 3)), "another file's stay");
            b.into_iter().map(|x| x.1).collect::<Vec<_>>()
        };
        assert_eq!(at("a\nb\nc", "a\nx\ny\nb\nc", &[1, 2, 3]), [1, 4, 5], "lines put in");
        assert_eq!(at("a\nb\nc\nd", "a\nd", &[1, 2, 3, 4]), [1, 2], "lines taken out");
        assert_eq!(at("a\nb", "a\nbb", &[2]), [2], "a line changed");
        assert_eq!(at("a\nb", "", &[1, 2]), [0; 0]);
    }

    #[test]
    fn places_and_characters() {
        let t = "é1\n\nab";
        for (at, p) in [(0, (0, 0)), (2, (0, 2)), (3, (1, 0)), (4, (2, 0)), (6, (2, 2))] {
            assert_eq!(place(t, at), p);
            assert_eq!(char_at(t, p), at);
        }
        assert_eq!(char_at(t, (0, 9)), 2);
        assert_eq!(line_of("line 12: no: such"), Some((12, "no: such")));
        assert_eq!(line_of("other"), None);
    }

    #[test]
    fn colours_keep_the_text() {
        let t = "; é\n\ngo: mov r0, #1\n";
        assert_eq!(job(t, true).text, t);
    }
}
