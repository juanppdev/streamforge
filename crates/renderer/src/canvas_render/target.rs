use streamforge_core::{Resolution, Result, StreamForgeError};

use crate::resources::{GpuResourceManager, ResourceId, TextureSpec};

pub struct CanvasRenderTarget {
    id: ResourceId,
    resolution: Resolution,
    estimated_bytes: u64,
}

impl CanvasRenderTarget {
    pub fn new(resources: &mut GpuResourceManager, resolution: Resolution) -> Result<Self> {
        Self::validate_resolution(resolution)?;

        let spec = TextureSpec::render_target(resolution.width, resolution.height);

        let id = resources.acquire_texture(spec, "StreamForge Canvas Render Target")?;

        tracing::debug!(
            width = resolution.width,
            height = resolution.height,
            bytes = spec.estimated_bytes(),
            "Canvas render target acquired"
        );

        Ok(Self {
            id,
            resolution,
            estimated_bytes: spec.estimated_bytes(),
        })
    }

    pub fn validate_resolution(resolution: Resolution) -> Result<()> {
        if !resolution.is_valid() {
            return Err(StreamForgeError::InvalidConfiguration(format!(
                "Invalid canvas resolution: {} x {}",
                resolution.width, resolution.height,
            )));
        }

        Ok(())
    }

    pub fn id(&self) -> ResourceId {
        self.id
    }

    pub fn resolution(&self) -> Resolution {
        self.resolution
    }

    pub fn estimated_bytes(&self) -> u64 {
        self.estimated_bytes
    }

    pub fn estimated_mib(&self) -> f64 {
        self.estimated_bytes as f64 / 1_048_576.0
    }

    pub fn texture<'a>(&self, resources: &'a GpuResourceManager) -> Result<&'a wgpu::Texture> {
        resources.texture(self.id)
    }

    pub fn create_view(&self, resources: &GpuResourceManager) -> Result<wgpu::TextureView> {
        let texture = self.texture(resources)?;

        Ok(texture.create_view(&wgpu::TextureViewDescriptor::default()))
    }

    /// The caller must ensure that no external renderer
    /// will use this texture again before releasing it.
    pub fn release(self, resources: &mut GpuResourceManager) -> Result<()> {
        resources.release_texture(self.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_hd_resolution_is_valid() {
        assert!(CanvasRenderTarget::validate_resolution(Resolution::FULL_HD,).is_ok());
    }

    #[test]
    fn zero_width_is_rejected() {
        assert!(CanvasRenderTarget::validate_resolution(Resolution::new(0, 1080),).is_err());
    }

    #[test]
    fn zero_height_is_rejected() {
        assert!(CanvasRenderTarget::validate_resolution(Resolution::new(1920, 0),).is_err());
    }

    #[test]
    fn odd_dimensions_are_rejected() {
        assert!(CanvasRenderTarget::validate_resolution(Resolution::new(1921, 1080),).is_err());
    }

    #[test]
    fn vertical_resolution_is_supported() {
        assert!(CanvasRenderTarget::validate_resolution(Resolution::VERTICAL_FULL_HD,).is_ok());
    }
}
