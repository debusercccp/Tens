//! Controllo camera in stile "fly": WASD per muoversi, mouse per guardarsi
//! attorno, Spazio/Shift per salire e scendere.

use glam::Vec3;
use winit::keyboard::KeyCode;

use super::camera::Camera;
use crate::input::Input;

/// Poco meno di 90 gradi: a 90 esatti la direzione diventa parallela a `up` e
/// la matrice di vista degenera.
const LIMITE_PITCH: f32 = 1.55;

/// Tiene l'orientamento come angoli di Eulero. La `Camera` continua a esporre
/// solo `eye`/`target`: il controller li ricalcola a ogni frame.
pub struct CameraController {
    /// Rotazione attorno a Y, in radianti.
    pub yaw: f32,
    /// Rotazione verso l'alto/basso, in radianti, limitata a +/- `LIMITE_PITCH`.
    pub pitch: f32,
    /// Unita di mondo al secondo.
    pub speed: f32,
    /// Radianti per pixel di movimento del mouse.
    pub sensitivity: f32,
    /// Mouse a destra fa guardare a sinistra.
    pub invert_x: bool,
    /// Mouse in basso fa guardare in alto.
    pub invert_y: bool,
}

impl CameraController {
    /// Ricava yaw e pitch dalla direzione in cui la camera sta gia guardando.
    pub fn from_camera(camera: &Camera) -> Self {
        let dir = (camera.target - camera.eye).normalize_or_zero();
        Self {
            yaw: dir.z.atan2(dir.x),
            pitch: dir.y.clamp(-1.0, 1.0).asin(),
            speed: 4.0,
            sensitivity: 0.0025,
            invert_x: true,
            invert_y: true,
        }
    }

    /// Versore della direzione di vista corrente.
    pub fn forward(&self) -> Vec3 {
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        Vec3::new(cos_pitch * cos_yaw, sin_pitch, cos_pitch * sin_yaw)
    }

    /// Versore che punta a destra della direzione di vista.
    pub fn right(&self) -> Vec3 {
        self.forward().cross(Vec3::Y).normalize_or_zero()
    }

    /// Da chiamare una volta per frame, prima di `Input::end_frame`.
    pub fn update(&mut self, camera: &mut Camera, input: &Input, delta: f32) {
        let (dx, dy) = input.mouse_delta;
        // Entrambi gli assi sono invertiti rispetto alla convenzione FPS: e la
        // convenzione voluta qui. Per tornare allo standard basta girare i due
        // segni (`+= dx` e `- dy`), o mettere a `false` i campi `invert_*`.
        let segno_x = if self.invert_x { -1.0 } else { 1.0 };
        let segno_y = if self.invert_y { 1.0 } else { -1.0 };

        self.yaw += segno_x * dx as f32 * self.sensitivity;
        // In winit la Y del mouse cresce verso il basso.
        self.pitch =
            (self.pitch + segno_y * dy as f32 * self.sensitivity).clamp(-LIMITE_PITCH, LIMITE_PITCH);

        let forward = self.forward();
        let right = self.right();

        let mut direzione = Vec3::ZERO;
        if input.pressed(KeyCode::KeyW) {
            direzione += forward;
        }
        if input.pressed(KeyCode::KeyS) {
            direzione -= forward;
        }
        if input.pressed(KeyCode::KeyD) {
            direzione += right;
        }
        if input.pressed(KeyCode::KeyA) {
            direzione -= right;
        }
        if input.pressed(KeyCode::Space) {
            direzione += Vec3::Y;
        }
        if input.pressed(KeyCode::ShiftLeft) {
            direzione -= Vec3::Y;
        }

        // Normalizzare evita che muoversi in diagonale sia piu veloce.
        if direzione != Vec3::ZERO {
            camera.eye += direzione.normalize() * self.speed * delta;
        }
        camera.target = camera.eye + forward;
    }
}
