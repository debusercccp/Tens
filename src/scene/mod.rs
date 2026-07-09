pub mod camera;
pub mod camera_controller;
pub mod transform;

use camera::Camera;
use transform::Transform;

/// Un oggetto renderizzabile: riferimento a una mesh + trasformazione.
pub struct Entity {
    pub mesh: usize,
    pub transform: Transform,
}

/// Contenitore della scena.
pub struct Scene {
    pub camera: Camera,
    pub entities: Vec<Entity>,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            camera: Camera::default(),
            entities: Vec::new(),
        }
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}
