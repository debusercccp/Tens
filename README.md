# Tens

Motore grafico 3D minimale in Rust, su wgpu (Vulkan / Metal / DX12 / GL) e winit.

Disegna un cubo illuminato che ruota, esplorabile con una camera fly. Vertici
indicizzati, depth buffer, luce direzionale e una model matrix per entita.

## Avvio

    cargo run

## Comandi

| Tasto           | Azione                                  |
| --------------- | --------------------------------------- |
| Click sinistro  | Cattura il cursore (attiva il mouse look)|
| Mouse           | Ruota la vista (assi invertiti, vedi sotto) |
| `W` `A` `S` `D` | Muove sul piano di vista                 |
| `Spazio`        | Sale                                     |
| `Shift` sin.    | Scende                                   |
| `Esc`           | Rilascia il cursore; premuto di nuovo, esce |

## Test

    cargo test

I test di `tests/camera.rs` sono logica pura. Quelli di `tests/cube.rs` verificano
la geometria e poi renderizzano davvero su una texture offscreen, rileggendo
colore e profondita: riusano shader, pipeline, mesh e depth texture del renderer
su finestra, sostituendo solo la surface. Se non esiste alcun adapter wgpu i test
di rendering si saltano invece di fallire.

## Struttura

    src/main.rs         entry point, event loop
    src/lib.rs          radice della libreria (usata da binario e test)
    src/app.rs          ApplicationHandler winit: finestra, tastiera, mouse, cattura cursore
    src/engine.rs       orchestratore: possiede renderer, scene, input, time
    src/time.rs         delta time, tempo trascorso, fps
    src/input/          stato tastiera e mouse
    src/renderer/
      mod.rs            Renderer: surface, pipeline, uniform, depth, draw
      context.rs        GpuContext: instance / adapter / device / queue
      mesh.rs           Vertex, Mesh e la primitiva cube()
      texture.rs        texture e depth buffer
      pipeline.rs       costruzione render pipeline
    src/scene/
      mod.rs            Scene: camera + entita
      camera.rs         camera prospettica + uniform + bind group layout
      camera_controller.rs  camera fly: yaw/pitch, WASD, mouse
      transform.rs      traslazione/rotazione/scala -> model matrix
    src/shaders/        shader WGSL
    tests/              test di geometria, camera e rendering offscreen

## Note tecniche

`glam::perspective_rh` produce gia l'intervallo di profondita `[0, 1]` che wgpu
si aspetta, quindi non serve la matrice di correzione tipica di OpenGL. La
surface e `Surface<'static>` tenuta viva da un `Arc<Window>`, per non trascinare
lifetime nel renderer.

Il mouse look e **invertito su entrambi gli assi** rispetto alla convenzione FPS:
mouse a destra guarda a sinistra, mouse in basso guarda in alto. E una scelta
deliberata, controllata da `CameraController::invert_x` / `invert_y`: mettili a
`false` per la convenzione standard.

La cattura del cursore prova `CursorGrabMode::Locked` e ripiega su `Confined`,
che su X11 e l'unica supportata; se falliscono entrambe il mouse look resta
disattivo e l'app continua.

## Dipendenze principali

wgpu 29, winit 0.30, glam, bytemuck, pollster.
