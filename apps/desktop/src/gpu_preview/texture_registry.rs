use eframe::egui_wgpu;

use egui::TextureId;

use streamforge_core::{CanvasOrientation, Result, StreamForgeError};

use streamforge_renderer::ForgeRenderer;

pub struct CanvasTextureRegistry {
    render_state: egui_wgpu::RenderState,

    texture_id: Option<TextureId>,
    orientation: CanvasOrientation,
}

impl CanvasTextureRegistry {
    pub fn new(render_state: egui_wgpu::RenderState, orientation: CanvasOrientation) -> Self {
        Self {
            render_state,
            texture_id: None,
            orientation,
        }
    }

    pub fn register(&mut self, renderer: &ForgeRenderer) -> Result<TextureId> {
        if self.texture_id.is_some() {
            return Err(StreamForgeError::Rendering(
                "Canvas texture is already registered".into(),
            ));
        }

        let view = renderer.canvas_view(self.orientation)?;

        let texture_id = self.render_state.renderer.write().register_native_texture(
            &self.render_state.device,
            &view,
            egui_wgpu::wgpu::FilterMode::Linear,
        );

        self.texture_id = Some(texture_id);

        tracing::debug!(?texture_id, "Canvas texture registered in egui");

        Ok(texture_id)
    }

    pub fn replace(&mut self, renderer: &ForgeRenderer) -> Result<TextureId> {
        let view = renderer.canvas_view(self.orientation)?;

        let mut egui_renderer = self.render_state.renderer.write();

        let new_id = egui_renderer.register_native_texture(
            &self.render_state.device,
            &view,
            egui_wgpu::wgpu::FilterMode::Linear,
        );

        if let Some(previous_id) = self.texture_id.replace(new_id) {
            egui_renderer.free_texture(&previous_id);
        }

        Ok(new_id)
    }

    pub fn texture_id(&self) -> Option<TextureId> {
        self.texture_id
    }

    pub fn is_registered(&self) -> bool {
        self.texture_id.is_some()
    }

    pub fn unregister(&mut self) {
        if let Some(texture_id) = self.texture_id.take() {
            self.render_state.renderer.write().free_texture(&texture_id);

            tracing::debug!(?texture_id, "Canvas texture unregistered");
        }
    }
}

impl Drop for CanvasTextureRegistry {
    fn drop(&mut self) {
        self.unregister();
    }
}
