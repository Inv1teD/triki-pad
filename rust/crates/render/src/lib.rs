#![allow(
    clippy::needless_range_loop,
    clippy::chunks_exact_to_as_chunks,
    clippy::too_many_arguments
)]
pub use egui_wgpu::wgpu;

mod dial;
mod env;
mod geometry;
mod gpu;
pub mod headless;
mod motion;
mod phone;
mod scene;
mod textures;
mod waves;

pub use dial::Dial;
pub use motion::{Motion, MotionFrame};
pub use scene::{CapScene, Device, Reaction};
pub use waves::{Wave, Waves};

use gpu::{FrameData, Gpu};
use std::sync::{Arc, Mutex};

pub fn init(render_state: &egui_wgpu::RenderState) {
    let gpu = Gpu::new(
        &render_state.device,
        &render_state.queue,
        render_state.target_format,
    );
    render_state.renderer.write().callback_resources.insert(gpu);
}

pub(crate) struct SceneCallback {
    pub data: Arc<Mutex<FrameData>>,
    pub rect: egui::Rect,
}

impl egui_wgpu::CallbackTrait for SceneCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(gpu) = resources.get_mut::<Gpu>() else {
            return Vec::new();
        };
        let scale = screen.pixels_per_point.min(2.0);
        let size = (
            (self.rect.width() * scale).round() as u32,
            (self.rect.height() * scale).round() as u32,
        );
        let mut data = self.data.lock().unwrap_or_else(|e| e.into_inner());
        gpu.prepare(device, queue, encoder, &mut data, size);
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(gpu) = resources.get::<Gpu>() {
            gpu.paint(pass);
        }
    }
}
