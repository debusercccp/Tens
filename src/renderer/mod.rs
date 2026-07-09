//! Astrazione del backend grafico (wgpu).

pub mod context;
pub mod mesh;
pub mod pipeline;
pub mod texture;

use std::sync::Arc;
use winit::window::Window;

use context::GpuContext;
use mesh::{Mesh, Vertex};
use texture::Texture;

use crate::scene::camera::CameraUniform;
use crate::scene::transform::ModelUniform;
use crate::scene::Scene;

/// Sorgente WGSL condivisa tra il renderer su finestra e i test offscreen.
pub const SHADER_SOURCE: &str = include_str!("../shaders/shader.wgsl");

/// Esito negativo dell'acquisizione della surface texture.
///
/// In wgpu 29 `get_current_texture` non restituisce piu un `Result`, ma un enum
/// `CurrentSurfaceTexture`: lo riduciamo alle tre reazioni che il chiamante deve
/// davvero distinguere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    /// Frame non disponibile ora (timeout, finestra occlusa): saltarlo.
    Skipped,
    /// La surface non e piu valida: va riconfigurata.
    Outdated,
    /// Errore di validazione gia riportato dagli error scope.
    Validation,
}

/// Risorse GPU per-entita: la sua model matrix e il bind group che la espone.
struct GpuObject {
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    context: GpuContext,
    config: wgpu::SurfaceConfiguration,
    depth: Texture,
    clear_color: wgpu::Color,
    pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    model_layout: wgpu::BindGroupLayout,
    meshes: Vec<Mesh>,
    objects: Vec<GpuObject>,
}

impl Renderer {
    pub async fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();
        let (context, surface) = GpuContext::new(window.clone())
            .await
            .expect("inizializzazione GPU fallita");

        let caps = surface.get_capabilities(&context.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&context.device, &config);

        let depth = Texture::create_depth_texture(&context.device, &config, "depth");

        let camera_layout = CameraUniform::bind_group_layout(&context.device);
        let model_layout = ModelUniform::bind_group_layout(&context.device);

        let camera_buffer = context.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera uniform"),
            size: std::mem::size_of::<CameraUniform>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let camera_bind_group = context
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("camera bind group"),
                layout: &camera_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                }],
            });

        let pipeline = pipeline::create_render_pipeline(
            &context.device,
            &[&camera_layout, &model_layout],
            SHADER_SOURCE,
            format,
            Some(Texture::DEPTH_FORMAT),
            &[Vertex::layout()],
        );

        Self {
            surface,
            context,
            config,
            depth,
            clear_color: wgpu::Color {
                r: 0.02,
                g: 0.02,
                b: 0.05,
                a: 1.0,
            },
            pipeline,
            camera_buffer,
            camera_bind_group,
            model_layout,
            meshes: Vec::new(),
            objects: Vec::new(),
        }
    }

    /// Carica una mesh sulla GPU e restituisce l'indice con cui referenziarla
    /// da `Entity::mesh`.
    pub fn add_mesh(&mut self, vertices: &[Vertex], indices: &[u32]) -> usize {
        self.meshes
            .push(Mesh::new(&self.context.device, vertices, indices));
        self.meshes.len() - 1
    }

    /// Crea le risorse per-entita mancanti e vi scrive le model matrix correnti.
    fn sync_objects(&mut self, scene: &Scene) {
        while self.objects.len() < scene.entities.len() {
            let buffer = self.context.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("model uniform"),
                size: std::mem::size_of::<ModelUniform>() as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = self
                .context
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("model bind group"),
                    layout: &self.model_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    }],
                });
            self.objects.push(GpuObject { buffer, bind_group });
        }

        for (object, entity) in self.objects.iter().zip(scene.entities.iter()) {
            let uniform = ModelUniform::from_transform(&entity.transform);
            self.context
                .queue
                .write_buffer(&object.buffer, 0, bytemuck::bytes_of(&uniform));
        }
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.context.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.context.queue
    }

    pub fn config(&self) -> &wgpu::SurfaceConfiguration {
        &self.config
    }

    pub fn aspect(&self) -> f32 {
        self.config.width as f32 / self.config.height.max(1) as f32
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.context.device, &self.config);
            self.depth = Texture::create_depth_texture(&self.context.device, &self.config, "depth");
        }
    }

    /// Riconfigura senza cambiare dimensione (surface persa/obsoleta).
    pub fn reconfigure(&mut self) {
        self.surface.configure(&self.context.device, &self.config);
    }

    pub fn render(&mut self, scene: &Scene) -> Result<(), FrameError> {
        let camera = CameraUniform::from_camera(&scene.camera);
        self.context
            .queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&camera));
        self.sync_objects(scene);

        use wgpu::CurrentSurfaceTexture as Cst;
        let output = match self.surface.get_current_texture() {
            // Suboptimal: disegnabile lo stesso, conviene riconfigurare a breve.
            Cst::Success(texture) | Cst::Suboptimal(texture) => texture,
            Cst::Timeout | Cst::Occluded => return Err(FrameError::Skipped),
            Cst::Outdated | Cst::Lost => return Err(FrameError::Outdated),
            Cst::Validation => return Err(FrameError::Validation),
        };
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder =
            self.context
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("command encoder"),
                });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth.view,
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

            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);

            for (entity, object) in scene.entities.iter().zip(self.objects.iter()) {
                let Some(mesh) = self.meshes.get(entity.mesh) else {
                    continue;
                };
                pass.set_bind_group(1, &object.bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
        }

        self.context.queue.submit(std::iter::once(encoder.finish()));
        output.present();
        Ok(())
    }
}
