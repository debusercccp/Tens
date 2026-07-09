use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

use crate::engine::Engine;
use crate::renderer::FrameError;

/// Ponte tra winit e il motore. Il motore viene costruito in `resumed`,
/// quando il sistema fornisce un contesto valido per creare la finestra.
#[derive(Default)]
pub struct App {
    engine: Option<Engine>,
    /// Quando e vero il cursore e catturato e il mouse pilota la camera.
    cursore_catturato: bool,
}

/// Cattura o rilascia il cursore.
///
/// `Locked` (cursore fermo, delta illimitati) non e supportato ovunque: su X11
/// fallisce e serve `Confined`, che lo tiene dentro la finestra. Se nessuno dei
/// due passa, il mouse look resta disattivo invece di far crashare l'app.
fn cattura_cursore(window: &Window, attiva: bool) -> bool {
    let esito = if attiva {
        window
            .set_cursor_grab(CursorGrabMode::Locked)
            .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))
    } else {
        window.set_cursor_grab(CursorGrabMode::None)
    };

    match esito {
        Ok(()) => {
            window.set_cursor_visible(!attiva);
            attiva
        }
        Err(e) => {
            eprintln!("cattura del cursore non riuscita: {e}");
            window.set_cursor_visible(true);
            false
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.engine.is_some() {
            return;
        }
        let attributes = Window::default_attributes().with_title("Tens");
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .expect("creazione finestra fallita"),
        );
        // L'init GPU e async; qui siamo in un contesto sincrono, quindi blocchiamo.
        self.engine = Some(pollster::block_on(Engine::new(window)));
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(engine) = self.engine.as_mut() else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::Resized(size) => engine.resize(size.width, size.height),

            // Click sulla finestra: il mouse passa a pilotare la camera.
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if !self.cursore_catturato {
                    self.cursore_catturato = cattura_cursore(engine.window(), true);
                }
            }

            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        ..
                    },
                ..
            } => {
                // Escape libera il cursore; premuto di nuovo, chiude l'app.
                if code == KeyCode::Escape && state == ElementState::Pressed {
                    if self.cursore_catturato {
                        self.cursore_catturato = cattura_cursore(engine.window(), false);
                    } else {
                        event_loop.exit();
                    }
                }
                engine.input().key(code, state == ElementState::Pressed);
            }

            // Perdere il fuoco senza rilasciare il cursore lo lascerebbe
            // invisibile e bloccato su un'altra finestra.
            WindowEvent::Focused(false) => {
                if self.cursore_catturato {
                    self.cursore_catturato = cattura_cursore(engine.window(), false);
                }
            }

            WindowEvent::RedrawRequested => {
                engine.update();
                match engine.render() {
                    Ok(()) | Err(FrameError::Skipped) => {}
                    Err(FrameError::Outdated) => engine.resize_current(),
                    Err(FrameError::Validation) => {
                        eprintln!("errore di validazione durante il rendering")
                    }
                }
            }

            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        // Senza cattura il mouse serve al desktop, non alla camera: ignorarlo
        // evita che la vista ruoti mentre il puntatore passa sulla finestra.
        if !self.cursore_catturato {
            return;
        }
        if let (Some(engine), DeviceEvent::MouseMotion { delta }) = (self.engine.as_mut(), event) {
            engine.input().mouse_motion(delta.0, delta.1);
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(engine) = &self.engine {
            engine.window().request_redraw();
        }
    }
}
