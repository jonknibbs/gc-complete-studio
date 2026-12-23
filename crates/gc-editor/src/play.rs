//! Play's window side: the keyboard's buttons and the screen as an image. The console itself,
//! with its boot, launch, watch and trace, is gc-project's (`gc_project::play`).

pub use gc_project::play::*;

/// Keys for the console's buttons: arrows, Z (A), X (B), C, V (D), Enter (Pause).
pub const KEYS: [(egui::Key, u16); 9] = crate::keys::CONSOLE;

/// Keys for player 2's console in Play two: I, J, K, L (the D-pad), U (A), O (B), Y (C),
/// P (D), Backspace (Pause).
pub const KEYS2: [(egui::Key, u16); 9] = crate::keys::CONSOLE2;

/// The screen as an image.
pub fn image(c: &Console) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([200, 160], &c.sys.framebuffer_rgba())
}
