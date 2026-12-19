use crate::gpu::Gpu;
use crate::scene::CapScene;
use egui_wgpu::wgpu;
use std::sync::Arc;

pub struct Headless {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    gpu: Gpu,
}

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Headless {
    pub fn new(device: Arc<wgpu::Device>, queue: Arc<wgpu::Queue>) -> Self {
        let gpu = Gpu::new(&device, &queue, FORMAT);
        Self { device, queue, gpu }
    }

    fn draw(
        &mut self,
        scene: &CapScene,
        width: u32,
        height: u32,
        target: &wgpu::TextureView,
    ) -> wgpu::CommandBuffer {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("triki_headless"),
            });
        let mut data = scene.frame_data();
        self.gpu.prepare(
            &self.device,
            &self.queue,
            &mut encoder,
            &mut data,
            (width, height),
        );
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("triki_headless_blit"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.gpu.paint(&mut pass);
        }
        encoder.finish()
    }

    fn target(&self, width: u32, height: u32) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("triki_headless_target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    pub fn render(&mut self, scene: &CapScene, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let texture = self.target(width, height);
        let view = texture.create_view(&Default::default());
        let commands = self.draw(scene, width, height, &view);
        let row = width * 4;
        let padded = row.div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("triki_headless_read"),
            size: (padded * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([commands, encoder.finish()]);
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let mapped = slice.get_mapped_range().map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity((row * height) as usize);
        for y in 0..height as usize {
            out.extend_from_slice(&mapped[y * padded as usize..][..row as usize]);
        }
        Ok(out)
    }

    pub fn time_frames(
        &mut self,
        scene: &CapScene,
        width: u32,
        height: u32,
        frames: u32,
    ) -> Result<std::time::Duration, String> {
        let texture = self.target(width, height);
        let view = texture.create_view(&Default::default());
        let warm = self.draw(scene, width, height, &view);
        self.queue.submit([warm]);
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        let start = std::time::Instant::now();
        for _ in 0..frames {
            let commands = self.draw(scene, width, height, &view);
            self.queue.submit([commands]);
        }
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        Ok(start.elapsed())
    }
}
