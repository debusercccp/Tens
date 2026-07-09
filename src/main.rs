use tens::app;
use winit::event_loop::{ControlFlow, EventLoop};

fn main() {
    env_logger::init();

    let event_loop = EventLoop::new().expect("creazione event loop fallita");
    // Poll: renderizza in continuo (loop da videogioco). Usa Wait per app a eventi.
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = app::App::default();
    event_loop
        .run_app(&mut app)
        .expect("event loop terminato con errore");
}
