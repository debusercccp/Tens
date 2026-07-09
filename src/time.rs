use std::time::Instant;

/// Timing del frame: delta, tempo trascorso e stima degli fps.
pub struct Time {
    start: Instant,
    last: Instant,
    frames: u32,
    fps_accum: f32,
    pub delta: f32,
    pub elapsed: f32,
    pub fps: f32,
}

impl Time {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            start: now,
            last: now,
            frames: 0,
            fps_accum: 0.0,
            delta: 0.0,
            elapsed: 0.0,
            fps: 0.0,
        }
    }

    /// Da chiamare una volta per frame.
    pub fn tick(&mut self) {
        let now = Instant::now();
        self.delta = now.duration_since(self.last).as_secs_f32();
        self.elapsed = now.duration_since(self.start).as_secs_f32();
        self.last = now;

        self.frames += 1;
        self.fps_accum += self.delta;
        if self.fps_accum >= 1.0 {
            self.fps = self.frames as f32 / self.fps_accum;
            self.frames = 0;
            self.fps_accum = 0.0;
        }
    }
}

impl Default for Time {
    fn default() -> Self {
        Self::new()
    }
}
