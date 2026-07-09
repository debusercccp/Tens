//! Test del cubo: geometria (senza GPU) e rendering reale su texture offscreen.
//!
//! I test di rendering riusano gli stessi pezzi del renderer su finestra
//! (shader, pipeline, mesh, uniform, depth texture) sostituendo solo la surface
//! con una texture leggibile da CPU.

use glam::{Quat, Vec3};

use tens::renderer::mesh::{self, Vertex};
use tens::renderer::pipeline::create_render_pipeline;
use tens::renderer::texture::Texture;
use tens::renderer::SHADER_SOURCE;
use tens::scene::camera::{Camera, CameraUniform};
use tens::scene::transform::{ModelUniform, Transform};

// ---------------------------------------------------------------------------
// Geometria: nessuna GPU richiesta.
// ---------------------------------------------------------------------------

#[test]
fn il_cubo_ha_24_vertici_e_36_indici() {
    let (vertices, indices) = mesh::cube(1.0);

    // 4 vertici per faccia (normali per-faccia), 2 triangoli per faccia.
    assert_eq!(vertices.len(), 24);
    assert_eq!(indices.len(), 36);
    assert!(indices.iter().all(|&i| (i as usize) < vertices.len()));
}

#[test]
fn le_normali_sono_unitarie_e_sui_sei_assi() {
    let (vertices, _) = mesh::cube(2.0);

    for v in &vertices {
        let n = Vec3::from(v.normal);
        assert!((n.length() - 1.0).abs() < 1e-6, "normale non unitaria: {n:?}");
    }

    let mut normals: Vec<[i32; 3]> = vertices
        .iter()
        .map(|v| [v.normal[0] as i32, v.normal[1] as i32, v.normal[2] as i32])
        .collect();
    normals.sort();
    normals.dedup();
    assert_eq!(normals.len(), 6, "attese 6 normali distinte, una per faccia");
}

#[test]
fn i_vertici_stanno_sul_bordo_del_cubo() {
    let size = 3.0;
    let (vertices, _) = mesh::cube(size);
    let h = size / 2.0;

    for v in &vertices {
        for c in v.position {
            assert!((c.abs() - h).abs() < 1e-6, "vertice fuori dal cubo: {:?}", v.position);
        }
    }
}

/// Con `front_face: Ccw` + `cull_mode: Back` un avvolgimento sbagliato
/// renderebbe il cubo invisibile: ogni triangolo deve girare in senso
/// antiorario visto da fuori, cioe la sua normale geometrica deve puntare
/// come la normale dichiarata nei vertici.
#[test]
fn i_triangoli_sono_avvolti_in_senso_antiorario_visti_da_fuori() {
    let (vertices, indices) = mesh::cube(1.0);

    for (tri, chunk) in indices.chunks(3).enumerate() {
        let a = Vec3::from(vertices[chunk[0] as usize].position);
        let b = Vec3::from(vertices[chunk[1] as usize].position);
        let c = Vec3::from(vertices[chunk[2] as usize].position);

        let geometrica = (b - a).cross(c - a).normalize();
        let dichiarata = Vec3::from(vertices[chunk[0] as usize].normal);

        assert!(
            geometrica.dot(dichiarata) > 0.99,
            "triangolo {tri}: avvolgimento invertito (geometrica {geometrica:?}, dichiarata {dichiarata:?})"
        );

        // Coerente anche con l'uscita dall'origine, che sta dentro al cubo.
        let centro = (a + b + c) / 3.0;
        assert!(geometrica.dot(centro) > 0.0, "triangolo {tri}: normale rivolta verso l'interno");
    }
}

#[test]
fn la_camera_proietta_l_origine_dentro_al_volume_di_clip() {
    let camera = camera_di_test();
    let clip = camera.view_proj() * glam::Vec4::new(0.0, 0.0, 0.0, 1.0);
    let ndc = clip.truncate() / clip.w;

    assert!(ndc.x.abs() < 1e-5 && ndc.y.abs() < 1e-5, "origine non centrata: {ndc:?}");
    // wgpu usa profondita in [0, 1], non [-1, 1] come OpenGL.
    assert!((0.0..=1.0).contains(&ndc.z), "profondita fuori da [0,1]: {}", ndc.z);
}

// ---------------------------------------------------------------------------
// Rendering offscreen: richiede un adapter (anche software, es. lavapipe).
// ---------------------------------------------------------------------------

const SIZE: u32 = 256;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const CLEAR: wgpu::Color = wgpu::Color { r: 0.02, g: 0.02, b: 0.05, a: 1.0 };

fn camera_di_test() -> Camera {
    Camera {
        eye: Vec3::new(0.0, 0.0, 3.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        aspect: 1.0,
        fovy_deg: 60.0,
        znear: 0.1,
        zfar: 100.0,
    }
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

/// `None` se non esiste alcun adapter: il test viene saltato invece di fallire.
fn gpu() -> Option<Gpu> {
    pollster::block_on(async {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await
            .ok()?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("device di test"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::default(),
                trace: wgpu::Trace::Off,
            })
            .await
            .ok()?;
        Some(Gpu { device, queue })
    })
}

struct Frame {
    colore: Vec<u8>,
    depth: Vec<f32>,
}

impl Frame {
    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * SIZE + x) * 4) as usize;
        [self.colore[i], self.colore[i + 1], self.colore[i + 2], self.colore[i + 3]]
    }

    fn profondita(&self, x: u32, y: u32) -> f32 {
        self.depth[(y * SIZE + x) as usize]
    }

    fn centro(&self) -> [u8; 4] {
        self.pixel(SIZE / 2, SIZE / 2)
    }

    fn angolo(&self) -> [u8; 4] {
        self.pixel(2, 2)
    }
}

/// Disegna `transforms` cubi con la pipeline reale su una texture offscreen e
/// rilegge colore e profondita.
fn disegna_cubi(gpu: &Gpu, camera: &Camera, transforms: &[Transform]) -> Frame {
    let Gpu { device, queue } = gpu;

    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format: FORMAT,
        width: SIZE,
        height: SIZE,
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode: wgpu::CompositeAlphaMode::Auto,
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
    };

    let colore = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("target colore"),
        size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let colore_view = colore.create_view(&wgpu::TextureViewDescriptor::default());

    // Stessa funzione usata dal renderer su finestra.
    let depth = Texture::create_depth_texture(device, &config, "depth di test");

    let camera_layout = CameraUniform::bind_group_layout(device);
    let model_layout = ModelUniform::bind_group_layout(device);

    let camera_buffer = buffer_uniforme(device, bytemuck::bytes_of(&CameraUniform::from_camera(camera)));
    let camera_bind_group = bind_group(device, &camera_layout, &camera_buffer);

    let pipeline = create_render_pipeline(
        device,
        &[&camera_layout, &model_layout],
        SHADER_SOURCE,
        FORMAT,
        Some(Texture::DEPTH_FORMAT),
        &[Vertex::layout()],
    );

    let (vertices, indices) = mesh::cube(1.0);
    let cubo = mesh::Mesh::new(device, &vertices, &indices);

    let oggetti: Vec<_> = transforms
        .iter()
        .map(|t| {
            let buffer = buffer_uniforme(device, bytemuck::bytes_of(&ModelUniform::from_transform(t)));
            let bg = bind_group(device, &model_layout, &buffer);
            (buffer, bg)
        })
        .collect();

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });

    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("pass di test"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &colore_view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(CLEAR), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth.view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });

        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &camera_bind_group, &[]);
        for (_, bg) in &oggetti {
            pass.set_bind_group(1, bg, &[]);
            pass.set_vertex_buffer(0, cubo.vertex_buffer.slice(..));
            pass.set_index_buffer(cubo.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..cubo.index_count, 0, 0..1);
        }
    }

    // 256 px * 4 byte = 1024, gia multiplo dell'allineamento richiesto (256).
    let riga = SIZE * 4;
    let colore_buf = buffer_di_lettura(device, (riga * SIZE) as u64);
    let depth_buf = buffer_di_lettura(device, (riga * SIZE) as u64);

    copia_su_buffer(&mut encoder, &colore, &colore_buf, riga);
    copia_su_buffer(&mut encoder, &depth.texture, &depth_buf, riga);

    queue.submit(std::iter::once(encoder.finish()));

    // I byte tornano da un Vec<u8> non allineato a 4: niente bytemuck::cast_slice.
    let depth_bytes = leggi(device, &depth_buf);
    let depth = depth_bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();

    Frame { colore: leggi(device, &colore_buf), depth }
}

fn buffer_uniforme(device: &wgpu::Device, dati: &[u8]) -> wgpu::Buffer {
    use wgpu::util::DeviceExt;
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: dati,
        usage: wgpu::BufferUsages::UNIFORM,
    })
}

fn bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
    })
}

fn buffer_di_lettura(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    })
}

fn copia_su_buffer(
    encoder: &mut wgpu::CommandEncoder,
    texture: &wgpu::Texture,
    buffer: &wgpu::Buffer,
    riga: u32,
) {
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(riga),
                rows_per_image: Some(SIZE),
            },
        },
        wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
    );
}

fn leggi(device: &wgpu::Device, buffer: &wgpu::Buffer) -> Vec<u8> {
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll fallita");
    rx.recv().unwrap().expect("map fallita");

    let dati = slice.get_mapped_range().to_vec();
    buffer.unmap();
    dati
}

macro_rules! gpu_o_salta {
    () => {
        match gpu() {
            Some(g) => g,
            None => {
                eprintln!("SALTATO: nessun adapter wgpu disponibile");
                return;
            }
        }
    };
}

/// Il test centrale: il cubo compare davvero sullo schermo, illuminato, e non
/// copre tutto. (Non basta a rilevare un avvolgimento invertito: in quel caso
/// il culling scarta le facce vicine e si vede l'interno di quelle lontane,
/// che al centro resta comunque illuminato. Se ne occupa il test sul depth.)
#[test]
fn il_cubo_viene_disegnato_al_centro_e_lo_sfondo_resta_agli_angoli() {
    let gpu = gpu_o_salta!();
    let frame = disegna_cubi(&gpu, &camera_di_test(), &[Transform::default()]);
    let vuoto = disegna_cubi(&gpu, &camera_di_test(), &[]);

    let centro = frame.centro();
    let angolo = frame.angolo();

    assert_eq!(angolo, vuoto.angolo(), "l'angolo non e piu il colore di sfondo");
    assert!(
        centro[0] as i32 > angolo[0] as i32 + 40,
        "il centro non e illuminato: centro {centro:?}, angolo {angolo:?}"
    );
    assert_eq!(centro[3], 255, "alfa non opaca");
}

/// Il depth buffer viene scritto dove c'e il cubo e resta a 1.0 (far) altrove.
///
/// La profondita al centro deve coincidere con quella della faccia +Z (z = 0.5),
/// non con quella della faccia opposta: e questo a smascherare un avvolgimento
/// invertito, che farebbe scartare la faccia vicina e disegnare quella lontana.
#[test]
fn il_depth_buffer_registra_la_faccia_frontale() {
    let camera = camera_di_test();
    let gpu = gpu_o_salta!();
    let frame = disegna_cubi(&gpu, &camera, &[Transform::default()]);

    let centro = frame.profondita(SIZE / 2, SIZE / 2);
    let angolo = frame.profondita(2, 2);

    assert!((angolo - 1.0).abs() < 1e-6, "lo sfondo dovrebbe restare a far: {angolo}");
    assert!(centro > 0.0 && centro < 1.0, "profondita al centro fuori range: {centro}");
    assert!(centro < angolo, "il cubo non e davanti allo sfondo");

    // Profondita attesa della faccia frontale, calcolata sulla CPU con la stessa
    // matrice della camera.
    let clip = camera.view_proj() * glam::Vec4::new(0.0, 0.0, 0.5, 1.0);
    let attesa = clip.z / clip.w;
    assert!(
        (centro - attesa).abs() < 1e-3,
        "al centro non si vede la faccia frontale: misurata {centro}, attesa {attesa}"
    );
}

/// Un cubo piu vicino deve coprire quello lontano, non viceversa, anche se
/// viene disegnato per primo: e il depth test a decidere, non l'ordine.
#[test]
fn il_cubo_vicino_occlude_quello_lontano() {
    let gpu = gpu_o_salta!();
    let camera = camera_di_test();

    let vicino = Transform::default();
    let lontano = Transform { translation: Vec3::new(0.0, 0.0, -2.0), ..Default::default() };

    let solo_vicino = disegna_cubi(&gpu, &camera, &[vicino]);
    // Il lontano e disegnato per secondo: senza depth test sovrascriverebbe.
    let entrambi = disegna_cubi(
        &gpu,
        &camera,
        &[Transform::default(), lontano],
    );

    assert_eq!(
        entrambi.centro(),
        solo_vicino.centro(),
        "il cubo lontano ha sovrascritto quello vicino: depth test non attivo"
    );
    let d_vicino = solo_vicino.profondita(SIZE / 2, SIZE / 2);
    let d_entrambi = entrambi.profondita(SIZE / 2, SIZE / 2);
    assert!((d_vicino - d_entrambi).abs() < 1e-6, "la profondita al centro e cambiata");
}

/// La model matrix arriva davvero allo shader: traslando il cubo fuori dal
/// campo visivo, il centro torna sfondo.
#[test]
fn la_model_matrix_sposta_il_cubo() {
    let gpu = gpu_o_salta!();
    let camera = camera_di_test();

    let fermo = disegna_cubi(&gpu, &camera, &[Transform::default()]);
    let spostato = disegna_cubi(
        &gpu,
        &camera,
        &[Transform { translation: Vec3::new(5.0, 0.0, 0.0), ..Default::default() }],
    );

    assert!(fermo.centro()[0] > 100, "il cubo fermo dovrebbe illuminare il centro");
    assert_eq!(
        spostato.centro(),
        spostato.angolo(),
        "il cubo traslato copre ancora il centro: model matrix ignorata"
    );
}

/// Ruotando il cubo la normale ruota con lui: la faccia frontale prende piu
/// luce e il pixel centrale si schiarisce. Verifica la normal matrix nel vertex
/// shader, non solo la posizione.
#[test]
fn la_rotazione_cambia_l_illuminazione() {
    let gpu = gpu_o_salta!();
    let camera = camera_di_test();

    let fermo = disegna_cubi(&gpu, &camera, &[Transform::default()]);
    // -30 gradi attorno a X inclinano la faccia +Z verso la luce (che viene
    // dall'alto), quindi il centro deve schiarirsi.
    let ruotato = disegna_cubi(
        &gpu,
        &camera,
        &[Transform {
            rotation: Quat::from_rotation_x(-30f32.to_radians()),
            ..Default::default()
        }],
    );

    assert!(
        ruotato.centro()[0] as i32 > fermo.centro()[0] as i32 + 20,
        "la rotazione non ha cambiato l'illuminazione: fermo {:?}, ruotato {:?}",
        fermo.centro(),
        ruotato.centro()
    );
}
