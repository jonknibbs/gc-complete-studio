//! The paint tools' keys and icons; the drawing itself is gc-project's (`gc_project::paint`).

pub use gc_project::paint::*;

/// Each tool, its name and its key.
pub const TOOLS: [(Tool, &str, egui::Key, &str); 13] = [
    (Tool::Pencil, "Pencil", crate::keys::paint::PENCIL, crate::icons::PENCIL),
    (Tool::Eraser, "Eraser", crate::keys::paint::ERASER, crate::icons::ERASER),
    (Tool::Line, "Line", crate::keys::paint::LINE, crate::icons::LINE),
    (Tool::Rect, "Rectangle", crate::keys::paint::RECT, crate::icons::SQUARE),
    (Tool::Ellipse, "Ellipse", crate::keys::paint::ELLIPSE, crate::icons::CIRCLE),
    (Tool::Fill, "Fill", crate::keys::paint::FILL, crate::icons::FILL),
    (Tool::Pick, "Pick a shade", crate::keys::paint::PICK, crate::icons::EYEDROPPER),
    (Tool::Select, "Select", crate::keys::paint::SELECT, crate::icons::SELECTION),
    (Tool::Stamp, "Stamp", crate::keys::paint::STAMP, crate::icons::STAMP),
    (Tool::Terrain, "Terrain brush", crate::keys::paint::TERRAIN, crate::icons::TERRAIN),
    (Tool::Pattern, "Pattern fill", crate::keys::paint::PATTERN, crate::icons::CHECKERBOARD),
    (Tool::PatternBrush, "Pattern brush", crate::keys::paint::PATTERN_BRUSH, crate::icons::BRUSH),
    (Tool::Origin, "Origin and hitbox", crate::keys::paint::ORIGIN, crate::icons::CROSSHAIR),
];
