//! Play's window side: the keyboard's buttons and the screen as an image. The console itself,
//! with its boot, launch, watch and trace, is gc-project's (`gc_project::play`).

pub use gc_project::play::*;

/// Keys for the console's buttons: arrows, Z (A), X (B), C, V (D), Enter (Pause).
pub const KEYS: [(egui::Key, u16); 9] = crate::keys::CONSOLE;

/// The screen as an image.
pub fn image(c: &Console) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([200, 160], &c.sys.framebuffer_rgba())
}
