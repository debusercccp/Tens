//! Test del controllo camera. Logica pura: nessuna GPU coinvolta.

use glam::Vec3;
use winit::keyboard::KeyCode;

use tens::input::Input;
use tens::scene::camera::Camera;
use tens::scene::camera_controller::CameraController;

fn setup() -> (Camera, CameraController, Input) {
    let camera = Camera::default();
    let controller = CameraController::from_camera(&camera);
    (camera, controller, Input::default())
}

/// `from_camera` deve ricostruire esattamente la direzione in cui la camera
/// stava gia guardando, altrimenti al primo frame la vista salterebbe.
#[test]
fn from_camera_conserva_la_direzione_di_vista() {
    let (camera, controller, _) = setup();
    let attesa = (camera.target - camera.eye).normalize();

    assert!(
        controller.forward().abs_diff_eq(attesa, 1e-5),
        "direzione ricostruita {:?}, attesa {attesa:?}",
        controller.forward()
    );
}

#[test]
fn forward_e_right_sono_versori_ortogonali() {
    let (_, mut controller, _) = setup();
    controller.pitch = 0.7;
    controller.yaw = -2.1;

    assert!((controller.forward().length() - 1.0).abs() < 1e-5);
    assert!((controller.right().length() - 1.0).abs() < 1e-5);
    assert!(controller.forward().dot(controller.right()).abs() < 1e-5);
}

#[test]
fn w_avanza_lungo_la_direzione_di_vista() {
    let (mut camera, mut controller, mut input) = setup();
    let partenza = camera.eye;
    let forward = controller.forward();

    input.key(KeyCode::KeyW, true);
    controller.update(&mut camera, &input, 1.0);

    let atteso = partenza + forward * controller.speed;
    assert!(camera.eye.abs_diff_eq(atteso, 1e-5), "eye {:?}, atteso {atteso:?}", camera.eye);
    // Il target resta un passo davanti all'occhio.
    assert!(camera.target.abs_diff_eq(camera.eye + forward, 1e-5));
}

#[test]
fn s_e_a_vanno_nella_direzione_opposta_a_w_e_d() {
    let (mut avanti, mut c1, mut i1) = setup();
    i1.key(KeyCode::KeyW, true);
    c1.update(&mut avanti, &i1, 1.0);

    let (mut indietro, mut c2, mut i2) = setup();
    i2.key(KeyCode::KeyS, true);
    c2.update(&mut indietro, &i2, 1.0);

    let origine = Camera::default().eye;
    assert!((avanti.eye - origine).abs_diff_eq(-(indietro.eye - origine), 1e-5));

    let (mut destra, mut c3, mut i3) = setup();
    i3.key(KeyCode::KeyD, true);
    c3.update(&mut destra, &i3, 1.0);

    let (mut sinistra, mut c4, mut i4) = setup();
    i4.key(KeyCode::KeyA, true);
    c4.update(&mut sinistra, &i4, 1.0);

    assert!((destra.eye - origine).abs_diff_eq(-(sinistra.eye - origine), 1e-5));
}

/// Muoversi in diagonale non deve essere piu veloce che muoversi dritti.
#[test]
fn la_diagonale_non_e_piu_veloce() {
    let (mut dritto, mut c1, mut i1) = setup();
    i1.key(KeyCode::KeyW, true);
    c1.update(&mut dritto, &i1, 1.0);

    let (mut diagonale, mut c2, mut i2) = setup();
    i2.key(KeyCode::KeyW, true);
    i2.key(KeyCode::KeyD, true);
    c2.update(&mut diagonale, &i2, 1.0);

    let origine = Camera::default().eye;
    let v_dritto = (dritto.eye - origine).length();
    let v_diagonale = (diagonale.eye - origine).length();

    assert!(
        (v_dritto - v_diagonale).abs() < 1e-5,
        "dritto {v_dritto}, diagonale {v_diagonale}"
    );
}

#[test]
fn senza_tasti_la_camera_non_si_sposta() {
    let (mut camera, mut controller, input) = setup();
    let partenza = camera.eye;

    controller.update(&mut camera, &input, 1.0);

    assert_eq!(camera.eye, partenza);
}

/// A 90 gradi esatti la direzione diventerebbe parallela a `up` e `look_at_rh`
/// produrrebbe una matrice degenere: il pitch va bloccato prima.
#[test]
fn il_pitch_resta_bloccato_sotto_la_verticale() {
    let (mut camera, mut controller, mut input) = setup();

    // Spinte del mouse enormi, ben oltre la verticale, in entrambi i versi.
    input.mouse_motion(0.0, 100_000.0);
    controller.update(&mut camera, &input, 1.0);
    assert!(controller.pitch < std::f32::consts::FRAC_PI_2, "pitch {}", controller.pitch);
    assert!(controller.forward().dot(Vec3::Y) < 0.9999, "vista parallela a up");

    input.mouse_motion(0.0, -200_000.0);
    controller.update(&mut camera, &input, 1.0);
    assert!(controller.pitch > -std::f32::consts::FRAC_PI_2, "pitch {}", controller.pitch);
    assert!(controller.forward().dot(Vec3::Y) > -0.9999, "vista parallela a up");
}

/// Convenzione scelta per questo progetto: gli assi del mouse sono invertiti
/// rispetto al solito FPS. Mouse a destra guarda a sinistra, mouse giu guarda su.
#[test]
fn di_default_gli_assi_del_mouse_sono_invertiti() {
    let (mut camera, mut controller, mut input) = setup();
    assert!(controller.invert_x && controller.invert_y);

    let destra = controller.right();
    let prima = controller.forward();

    input.mouse_motion(50.0, 50.0);
    controller.update(&mut camera, &input, 0.0);
    let dopo = controller.forward();

    assert!(dopo.dot(destra) < 0.0, "mouse a destra: lo sguardo dovrebbe andare a sinistra");
    assert!(dopo.y > prima.y, "mouse in basso: lo sguardo dovrebbe alzarsi");
    // Rotazione pura: nessuno spostamento.
    assert_eq!(camera.eye, Camera::default().eye);
}

/// Spegnendo i flag si torna alla convenzione FPS standard: mouse a destra
/// guarda a destra, mouse giu guarda giu.
#[test]
fn coi_flag_spenti_si_torna_alla_convenzione_fps() {
    let (mut camera, mut controller, mut input) = setup();
    controller.invert_x = false;
    controller.invert_y = false;

    let destra = controller.right();
    let prima = controller.forward();

    input.mouse_motion(50.0, 50.0);
    controller.update(&mut camera, &input, 0.0);
    let dopo = controller.forward();

    assert!(dopo.dot(destra) > 0.0, "mouse a destra: lo sguardo dovrebbe andare a destra");
    assert!(dopo.y < prima.y, "mouse in basso: lo sguardo dovrebbe abbassarsi");
    assert_eq!(camera.eye, Camera::default().eye);
}
