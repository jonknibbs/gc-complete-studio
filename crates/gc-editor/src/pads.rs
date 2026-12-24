//! Game controllers, for Play: the first plays the first console, the second the other one in
//! Play two. Buttons go by position, as in COMplete, so every maker's pads play the same way:
//! the bottom face button is A, whatever its label.

use gc_core::button;
use gilrs::{Axis, Button, Gilrs};

/// How far the left stick leans to press a direction.
const STICK: f32 = 0.5;

const BUTTONS: [(Button, u16); 10] = [
    (Button::DPadUp, button::UP),
    (Button::DPadDown, button::DOWN),
    (Button::DPadLeft, button::LEFT),
    (Button::DPadRight, button::RIGHT),
    (Button::South, button::A),
    (Button::East, button::B),
    (Button::West, button::C),
    (Button::North, button::D),
    (Button::Start, button::PAUSE),
    (Button::Select, button::MENU),
];

/// The controllers. None until `open`, so tests never depend on what's plugged in.
#[derive(Default)]
pub struct Pads {
    gilrs: Option<Gilrs>,
    /// Pretend controllers, for tests: the buttons each holds.
    pub fake: Option<Vec<u16>>,
}

impl Pads {
    /// Start reading the system's controllers; without support for them, there are none.
    pub fn open(&mut self) {
        self.gilrs = match Gilrs::new() {
            Ok(g) => Some(g),
            Err(gilrs::Error::NotImplemented(g)) => Some(g),
            Err(_) => None,
        };
    }

    /// The console's buttons held on each controller connected, in the order they came.
    pub fn held(&mut self) -> Vec<u16> {
        if let Some(f) = &self.fake {
            return f.clone();
        }
        let Some(g) = &mut self.gilrs else { return vec![] };
        while g.next_event().is_some() {} // (reading its events is what updates it)
        g.gamepads().filter(|(_, p)| p.is_connected()).map(|(_, p)| buttons(|b| p.is_pressed(b), p.value(Axis::LeftStickX), p.value(Axis::LeftStickY))).collect()
    }
}

/// What a pad presses: its buttons, and its left stick (y up) as a second D-pad.
fn buttons(pressed: impl Fn(Button) -> bool, x: f32, y: f32) -> u16 {
    let stick = [(y >= STICK, button::UP), (y <= -STICK, button::DOWN), (x <= -STICK, button::LEFT), (x >= STICK, button::RIGHT)];
    let held = BUTTONS.iter().filter(|(b, _)| pressed(*b)).map(|(_, bit)| *bit);
    held.chain(stick.iter().filter(|s| s.0).map(|s| s.1)).fold(0, |all, bit| all | bit)
}

/// What each of the consoles playing is given: the keyboard's `keys` go to the one `focus`ed,
/// and with two, the first pad's to the first and the second's to the other. One console
/// playing takes every pad.
pub fn share(two: bool, focus: usize, keys: u16, pads: &[u16]) -> [u16; 2] {
    if !two {
        return [pads.iter().fold(keys, |all, p| all | p), 0];
    }
    let mut out = [0, 1].map(|i| pads.get(i).copied().unwrap_or(0));
    out[focus.min(1)] |= keys;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pads_buttons_go_by_position_and_its_stick_is_a_d_pad() {
        let held = |b: &[Button]| buttons(|x| b.contains(&x), 0.0, 0.0);
        assert_eq!(held(&[Button::South, Button::DPadUp]), button::A | button::UP);
        assert_eq!(held(&[Button::East, Button::West, Button::North]), button::B | button::C | button::D);
        assert_eq!(held(&[Button::Start]), button::PAUSE);
        assert_eq!(held(&[Button::Mode]), 0);
        let stick = |x, y| buttons(|_| false, x, y);
        assert_eq!(stick(0.4, -0.4), 0, "barely leaning");
        assert_eq!(stick(-0.9, 0.6), button::LEFT | button::UP, "up is up");
    }

    #[test]
    fn the_keyboard_plays_the_console_focused_and_each_pad_its_own() {
        assert_eq!(share(false, 0, 1, &[2, 4]), [7, 0], "one console: every pad plays");
        assert_eq!(share(true, 0, 1, &[]), [1, 0]);
        assert_eq!(share(true, 1, 1, &[]), [0, 1]);
        assert_eq!(share(true, 1, 1, &[2, 4, 8]), [2, 5], "a third pad has no console");
        assert_eq!(share(true, 0, 0, &[2]), [2, 0]);
    }
}
