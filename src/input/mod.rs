use std::collections::HashSet;
use winit::keyboard::KeyCode;

/// Stato di input accumulato tra un frame e l'altro.
#[derive(Default)]
pub struct Input {
    pressed: HashSet<KeyCode>,
    /// Delta del mouse accumulato nel frame corrente (dx, dy).
    pub mouse_delta: (f64, f64),
}

impl Input {
    pub fn key(&mut self, code: KeyCode, pressed: bool) {
        if pressed {
            self.pressed.insert(code);
        } else {
            self.pressed.remove(&code);
        }
    }

    pub fn pressed(&self, code: KeyCode) -> bool {
        self.pressed.contains(&code)
    }

    pub fn mouse_motion(&mut self, dx: f64, dy: f64) {
        self.mouse_delta.0 += dx;
        self.mouse_delta.1 += dy;
    }

    /// Azzera i delta accumulati. Da chiamare a fine frame.
    pub fn end_frame(&mut self) {
        self.mouse_delta = (0.0, 0.0);
    }
}
