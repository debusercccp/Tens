use std::sync::Arc;
use winit::window::Window;

use glam::{EulerRot, Quat};

use crate::input::Input;
use crate::renderer::mesh;
use crate::renderer::Renderer;
use crate::scene::camera_controller::CameraController;
use crate::scene::{Entity, Scene};
use crate::time::Time;

/// Orchestratore del motore: possiede GPU renderer, scena, input e timing.
pub struct Engine {
    window: Arc<Window>,
    renderer: Renderer,
    scene: Scene,
    controller: CameraController,
    input: Input,
    time: Time,
}

impl Engine {
    pub async fn new(window: Arc<Window>) -> Self {
        let mut renderer = Renderer::new(window.clone()).await;
        let mut scene = Scene::new();
        scene.camera.aspect = renderer.aspect();

        let (vertices, indices) = mesh::cube(1.0);
        let cube = renderer.add_mesh(&vertices, &indices);
        scene.entities.push(Entity {
            mesh: cube,
            transform: Default::default(),
        });

        let controller = CameraController::from_camera(&scene.camera);

        Self {
            window,
            renderer,
            scene,
            controller,
            input: Input::default(),
            time: Time::new(),
        }
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn input(&mut self) -> &mut Input {
        &mut self.input
    }

    pub fn renderer(&self) -> &Renderer {
        &self.renderer
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.renderer.resize(width, height);
        self.scene.camera.aspect = self.renderer.aspect();
    }

    pub fn resize_current(&mut self) {
        self.renderer.reconfigure();
    }

    /// Aggiorna lo stato del mondo (una volta per frame, prima del render).
    pub fn update(&mut self) {
        self.time.tick();

        // Rotazione ancorata al tempo trascorso, non al delta: resta identica
        // qualunque sia il frame rate.
        let t = self.time.elapsed;
        if let Some(cube) = self.scene.entities.first_mut() {
            cube.transform.rotation = Quat::from_euler(EulerRot::YXZ, t * 0.9, t * 0.5, 0.0);
        }

        self.controller
            .update(&mut self.scene.camera, &self.input, self.time.delta);

        self.input.end_frame();
    }

    pub fn render(&mut self) -> Result<(), crate::renderer::FrameError> {
        self.renderer.render(&self.scene)
    }
}
