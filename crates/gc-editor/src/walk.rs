//! The walking preview's keyboard; the walking itself is gc-project's (`gc_project::walk`).

pub use gc_project::walk::*;

/// The pad bits for the arrow keys held now, Space for A and Shift for the run button.
pub fn pad_of(i: &egui::InputState) -> u8 {
    use egui::Key;
    let run = if i.modifiers.shift { RUN } else { 0 };
    [(Key::ArrowUp, UP), (Key::ArrowDown, DOWN), (Key::ArrowLeft, LEFT), (Key::ArrowRight, RIGHT), (Key::Space, A)]
        .into_iter()
        .filter(|(k, _)| i.key_down(*k))
        .fold(run, |m, (_, b)| m | b)
}
