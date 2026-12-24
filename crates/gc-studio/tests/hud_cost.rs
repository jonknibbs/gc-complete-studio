//! Phase 27, milestone 0 (a) and (b): what a HUD drawn over the scene costs, measured in the
//! emulator with its DMA timing model on (`System::set_dma_timing`: a blit charges a machine
//! cycle a pixel, paid by the CPU running at half speed until it is). Hardware numbers wait
//! for the calibration ROM (`docs/calibration.md`), so these compare the choices rather than
//! promise a frame rate.
//!
//! Two examples, as the plan asks: `examples/scroller`, whose camera moves every frame (so
//! each frame redraws the whole screen and, over the scene, every HUD element), and
//! `examples/shmup`, one busy screen whose saucers fly through the top rows. Each plays as it
//! is, then with a HUD's worth of printed text over the scene: a line of text (a score and
//! lives, 18 characters), then that and a second line with a bar made of 10 characters and
//! "x 12" (32 characters). Printed text is the engine's over-the-scene drawing today, so it
//! is the over-the-scene HUD's cost. Each frame the engine draws, the CPU's cycles from
//! `frame` to `wait_vblank` (logic excluded) are its drawing, and each DMA call's DMDX and
//! DMDY give its blits and pixels. Since milestone 1 the scroller plays with the same line
//! in a HUD band at the top too, and since milestone 2 with a bar in that band that changes
//! every tick. The results are in `docs/engine.md`, HUD.

mod common;

use gc_core::button;
use gc_studio::{Build, MemFiles, build};

/// A machine cycle's share of a 59.73 Hz frame at 5.5296 MHz.
const FRAME_CYCLES: f64 = 5_529_600.0 / 59.73;

/// What the pictures measured cost, each from the engine's `frame` to the next.
#[derive(Debug, Default)]
struct Cost {
    pictures: u32,
    /// Drawing cycles (`frame` to `wait_vblank`): the mean and the worst.
    draw_mean: f64,
    draw_max: u64,
    /// A picture's blits, pixels, and characters of printed text (8x5 blits).
    blits: f64,
    pixels: f64,
    glyphs: f64,
    /// Vblanks from one picture to the next: 1 keeps up with the screen.
    vblanks: f64,
    /// Cycles from one blit to the next: the median between two characters, and between
    /// two blits that aren't (the background's, restores and actors').
    per_glyph: u64,
    per_blit: u64,
}

/// The example as it was before phase 27: since milestone 5 the shmup has a HUD of its own, a
/// band at the top, which is taken out so that "as it is" stays the measure with no HUD.
fn files(example: &str) -> MemFiles {
    let mut f = files_with_hud(example);
    let mut j: serde_json::Value = serde_json::from_slice(&f.0["project.json"]).unwrap();
    if j.as_object_mut().unwrap().remove("hud").is_some() {
        f.0.insert("project.json".into(), serde_json::to_vec_pretty(&j).unwrap());
    }
    f
}

/// The example's files, its HUD included.
fn files_with_hud(example: &str) -> MemFiles {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(example);
    let mut f = MemFiles::default();
    fn walk(root: &std::path::Path, dir: &std::path::Path, f: &mut MemFiles) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, f);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                f.0.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    walk(&dir, &dir, &mut f);
    f
}

/// The example with `events` first in its scene's own init script (the last `"init": [` of
/// the scene file: the actors' come before it).
fn with_init(example: &str, scene: &str, events: &str) -> MemFiles {
    let mut f = files(example);
    if events.is_empty() {
        return f;
    }
    let text = String::from_utf8(f.0[scene].clone()).unwrap();
    let at = text.rfind("\"init\": [").expect("the scene's init") + "\"init\": [".len();
    let text = format!("{}{events},{}", &text[..at], &text[at..]);
    f.0.insert(scene.into(), text.into_bytes());
    f
}

/// The example with the same score and lives in a HUD (docs/engine.md, HUD): a band 16
/// pixels tall at the top that the camera never covers.
fn with_band(example: &str) -> MemFiles {
    with_band_and(example, "")
}

/// The same, and `more` elements in the band.
fn with_band_and(example: &str, more: &str) -> MemFiles {
    let mut f = files(example);
    let text = String::from_utf8(f.0["project.json"].clone()).unwrap();
    let at = text.rfind('}').unwrap();
    let hud = format!(
        r#", "hud": {{ "place": "top", "height": 16, "paper": 0, "elements": [
      {{ "id": "h1", "kind": "text", "text": "SCORE 00000", "x": 0, "y": 4 }},
      {{ "id": "h2", "kind": "text", "text": "LIVES 3", "x": 156, "y": 4 }} {more} ] }}"#
    );
    f.0.insert("project.json".into(), format!("{}{hud}{}", text[..at].trim_end(), &text[at..]).into_bytes());
    f
}

/// A score and lives on row 0; with `bar`, a second row with a bar of 10 characters and "x 12".
fn hud(ink: &str, bar: bool) -> String {
    let p = |id: &str, text: &str, row: u8, col: u8| {
        format!(r#"{{ "id": "{id}", "type": "text.print", "text": "{text}", "row": {row}, "column": {col}, "ink": "{ink}" }}"#)
    };
    let mut v = vec![p("e_h1", "SCORE 00000", 0, 0), p("e_h2", "LIVES 3", 0, 26)];
    if bar {
        v.push(p("e_h3", "##########", 1, 0));
        v.push(p("e_h4", "x 12", 1, 29));
    }
    v.join(", ")
}

/// Play `b` with DMA timing: `setup` first, then `frames` vblanks with `buttons(i)` held,
/// measuring each picture the engine draws (with `full`, only those that redraw the whole
/// screen, as every one does while the camera moves). A blit is a call of `dma_go`, its size
/// in DMDX and DMDY.
fn measure(b: &Build, setup: impl FnOnce(&mut gc_core::System), frames: u32, full: bool, buttons: impl Fn(u32) -> u16) -> Cost {
    let mut sys = common::launch(&b.rom, |sys| sys.set_dma_timing(true));
    setup(&mut sys);
    let (frame_pc, wait_pc, dma_pc) = (b.label("frame").unwrap(), b.label("wait_vblank").unwrap(), b.label("dma_go").unwrap());
    let mut c = Cost::default();
    // The picture being drawn: when it began, its drawing's cycles, blits, pixels, glyphs.
    let mut cur: Option<(u64, u64, u32, u64, u32)> = None;
    let (mut draw_sum, mut blits, mut pixels, mut glyphs, mut period) = (0u64, 0u64, 0u64, 0u64, 0u64);
    // The last blit (when, a character?), and the gaps between blits of each sort.
    let (mut last, mut glyph_gaps, mut blit_gaps) = (None::<(u64, bool)>, vec![], vec![]);
    let first = sys.frame();
    while sys.frame() < first + frames as u64 {
        sys.input_mut().buttons = buttons((sys.frame() - first) as u32);
        sys.step();
        let pc = sys.cpu().pc;
        if pc == dma_pc
            && let Some(p) = &mut cur
        {
            let (w, h) = (sys.peek(gc_core::regs::DMDX) as u64 + 1, sys.peek(gc_core::regs::DMDY) as u64 + 1);
            p.2 += 1;
            p.3 += w * h;
            // A character: 5 pixels of its 6-pixel cell across, 8 down (DMA x is screen y).
            let glyph = (w, h) == (8, 5);
            p.4 += glyph as u32;
            if let Some((t, g)) = last
                && g == glyph
            {
                (if glyph { &mut glyph_gaps } else { &mut blit_gaps }).push(sys.cycles() - t);
            }
            last = Some((sys.cycles(), glyph));
        } else if pc == wait_pc
            && let Some(p) = &mut cur
            && p.1 == 0
        {
            p.1 = sys.cycles() - p.0;
        } else if pc == frame_pc {
            last = None;
            let now = sys.cycles();
            if let Some((t0, draw, n, px, g)) = cur.take()
                && draw > 0
                && (!full || px >= 20_000)
            {
                c.pictures += 1;
                draw_sum += draw;
                c.draw_max = c.draw_max.max(draw);
                (blits, pixels, glyphs, period) = (blits + n as u64, pixels + px, glyphs + g as u64, period + (now - t0));
            }
            cur = Some((now, 0, 0, 0, 0));
        }
    }
    let n = c.pictures.max(1) as f64;
    c.draw_mean = draw_sum as f64 / n;
    (c.blits, c.pixels, c.glyphs) = (blits as f64 / n, pixels as f64 / n, glyphs as f64 / n);
    c.vblanks = period as f64 / n / FRAME_CYCLES;
    let median = |mut v: Vec<u64>| {
        v.sort();
        v.get(v.len() / 2).copied().unwrap_or(0)
    };
    (c.per_glyph, c.per_blit) = (median(glyph_gaps), median(blit_gaps));
    c
}

fn report(name: &str, c: &Cost) {
    eprintln!(
        "{name:<36} {:>4} pictures: draw {:>6.0} mean {:>6} worst cycles ({:>4.1}% / {:>4.1}% of a vblank); {:>5.1} blits {:>6.0} px {:>4.1} glyphs; a picture every {:.2} vblanks; {} cycles a character, {} a blit",
        c.pictures,
        c.draw_mean,
        c.draw_max,
        100.0 * c.draw_mean / FRAME_CYCLES,
        100.0 * c.draw_max as f64 / FRAME_CYCLES,
        c.blits,
        c.pixels,
        c.glyphs,
        c.vblanks,
        c.per_glyph,
        c.per_blit
    );
}

/// The scroller, walking right: the vblanks in which the camera moves.
fn scroller(events: &str) -> Cost {
    scroller_of(&with_init("scroller", "scenes/trail.json", events))
}

fn scroller_of(f: &MemFiles) -> Cost {
    let b = build(f).unwrap_or_else(|f| panic!("{:?}", f.errors));
    // Right, jumping the trail's steps as its own test does.
    // The trail's patrols send the player back to the start now and then, so only the
    // vblanks in which the camera moved count.
    let c = measure(&b, close_intro, 900, true, |i| button::RIGHT | if i % 40 < 12 { button::A } else { 0 });
    assert!(c.pictures > 150, "it scrolled for {} pictures", c.pictures);
    c
}

/// Both examples open with a line of text that A closes.
fn close_intro(sys: &mut gc_core::System) {
    for f in 0..40 {
        sys.input_mut().buttons = if (20..23).contains(&f) { button::A } else { 0 };
        sys.run_frame();
    }
}

/// The shmup, sweeping and firing for 10 seconds once its intro is closed.
fn shmup(events: &str) -> Cost {
    shmup_of(&with_init("shmup", "scenes/space.json", events))
}

fn shmup_of(f: &MemFiles) -> Cost {
    let b = build(f).unwrap_or_else(|f| panic!("{:?}", f.errors));
    measure(&b, close_intro, 600, false, |i| button::A | if (i / 90) % 2 == 0 { button::LEFT } else { button::RIGHT })
}

#[test]
fn a_hud_over_a_scrolling_scene() {
    let none = scroller("");
    let line = scroller(&hud("dark", false));
    let two = scroller(&hud("dark", true));
    report("scroller", &none);
    report("scroller + a line (18 characters)", &line);
    report("scroller + two lines (32 characters)", &two);
    let per = (two.draw_mean - none.draw_mean) / (two.glyphs - none.glyphs);
    eprintln!("scroller: {per:.0} cycles of drawing a character drawn again");
    // While the camera moves, every picture redraws the screen and every printed character,
    // spaces too.
    assert_eq!((none.glyphs, line.glyphs.round(), two.glyphs.round()), (0.0, 18.0, 32.0));
    assert!(two.draw_mean > line.draw_mean && line.draw_mean > none.draw_mean);
    // The finding: a line of text over the scene halves how often the scroller draws. A band
    // the camera never covers draws nothing while it scrolls (`docs/engine.md`, HUD (a)).
    assert!(none.vblanks < 1.5 && line.vblanks > 1.8, "{none:?} {line:?}");
    // The same line in a band (phase 27, milestone 1): nothing of it is drawn while the
    // camera moves, and the view is 16 rows shorter. Looking at the HUD each picture costs
    // about a thousand cycles.
    let band = scroller_of(&with_band("scroller"));
    report("scroller + a band (18 characters)", &band);
    assert!(band.vblanks < 1.5, "{band:?}");
    assert!(band.pixels < none.pixels - 3_000.0, "the view is shorter: {band:?}");
    assert!(band.draw_mean < none.draw_mean + 2_000.0, "{band:?}");
}

#[test]
fn a_bar_that_changes_every_tick() {
    // The scroller's band and a script that adds one to a variable each tick, back to 0 after
    // 59; then the same with a bar of it in the band, 60 pixels inside its border: a pixel's
    // change each tick.
    let bar = r#", { "id": "h3", "kind": "bar", "var": "v_falls", "max": 60, "length": 62, "thickness": 6, "x": 76, "y": 5 }"#;
    let tick = r#"{ "id": "t1", "type": "control.loop", "body": [
        { "id": "t2", "type": "control.wait", "ticks": 1 },
        { "id": "t3", "type": "var.add", "var": "v_falls", "value": 1 },
        { "id": "t4", "type": "control.if", "condition": { "op": ">=", "args": [{ "var": "v_falls" }, 60] },
          "then": [{ "id": "t5", "type": "var.set", "var": "v_falls", "value": 0 }] } ] }"#;
    let ticking = |more: &str| {
        let mut f = with_band_and("scroller", more);
        let text = String::from_utf8(f.0["scenes/trail.json"].clone()).unwrap();
        let at = text.rfind("\"init\": [").unwrap() + "\"init\": [".len();
        f.0.insert("scenes/trail.json".into(), format!("{}{tick},{}", &text[..at], &text[at..]).into_bytes());
        scroller_of(&f)
    };
    let band = ticking("");
    let moving = ticking(bar);
    report("scroller + a band, a variable each tick", &band);
    report("  and a bar of it", &moving);
    let per = moving.draw_mean - band.draw_mean;
    eprintln!("a bar drawn again: {per:.0} cycles a picture, {:.1} blits", moving.blits - band.blits);
    // Two blits each picture (the full strip to the fill, the empty one after), and about
    // 4,000 cycles in all: as with a character, the engine's work around a blit (looking at
    // the elements, the blits' registers) costs far more than its few hundred pixels.
    assert!(moving.blits - band.blits > 1.5 && moving.blits - band.blits < 2.5, "{band:?} {moving:?}");
    assert!(per < 5_000.0, "{band:?} {moving:?}");
}

/// The build's estimate of a HUD's worst picture (`Usage::hud_worst_cycles`) against the
/// same measured: in the scroller's band, two numbers and a bar whose variable changes every
/// tick, so each picture draws all three again.
#[test]
fn the_builds_estimate_of_the_worst_picture() {
    let more = r#", { "id": "n1", "kind": "number", "var": "v_falls", "digits": 5, "x": 70, "y": 0 },
      { "id": "n2", "kind": "number", "var": "v_falls", "digits": 3, "x": 70, "y": 8 },
      { "id": "h3", "kind": "bar", "var": "v_falls", "max": 60, "length": 62, "thickness": 6, "x": 92, "y": 9 }"#;
    let tick = r#"{ "id": "t1", "type": "control.loop", "body": [
        { "id": "t2", "type": "control.wait", "ticks": 1 },
        { "id": "t3", "type": "var.add", "var": "v_falls", "value": 1 },
        { "id": "t4", "type": "control.if", "condition": { "op": ">=", "args": [{ "var": "v_falls" }, 60] },
          "then": [{ "id": "t5", "type": "var.set", "var": "v_falls", "value": 0 }] } ] }"#;
    let ticking = |more: &str| {
        let mut f = with_band_and("scroller", more);
        let text = String::from_utf8(f.0["scenes/trail.json"].clone()).unwrap();
        let at = text.rfind("\"init\": [").unwrap() + "\"init\": [".len();
        f.0.insert("scenes/trail.json".into(), format!("{}{tick},{}", &text[..at], &text[at..]).into_bytes());
        f
    };
    let (plain, busy) = (ticking(""), ticking(more));
    let estimate = build(&busy).unwrap().usage.hud_worst_cycles as f64;
    let measured = scroller_of(&busy).draw_mean - scroller_of(&plain).draw_mean;
    eprintln!("a band's worst picture: {measured:.0} cycles measured, {estimate:.0} estimated");
    assert!((measured - estimate).abs() < 0.35 * estimate, "measured {measured:.0}, estimated {estimate:.0}");
}

#[test]
fn a_hud_over_a_busy_screen() {
    let none = shmup("");
    let line = shmup(&hud("light", false));
    let two = shmup(&hud("light", true));
    report("shmup", &none);
    report("shmup + a line (18 characters)", &line);
    report("shmup + two lines (32 characters)", &two);
    let per = (two.draw_mean - none.draw_mean) / (two.glyphs - none.glyphs);
    eprintln!("shmup: {per:.0} cycles of drawing a character drawn again");
    // A still screen draws text again only where actors pass through its rows.
    assert!(line.glyphs > 0.0 && line.glyphs < 18.0, "{line:?}");
    // The example's own HUD (phase 27, milestone 5): its score and lives in a band, drawn
    // only when they change, cost less than the line over the scene.
    let own = shmup_of(&files_with_hud("shmup"));
    report("shmup with its own HUD (a band)", &own);
    assert!(own.vblanks < line.vblanks && own.draw_mean < line.draw_mean, "{own:?} {line:?}");
}
