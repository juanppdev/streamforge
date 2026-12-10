use streamforge_core::{Result, StreamForgeError};

use crate::context::GpuContext;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureFormat {
    Rgba8,
    Bgra8,
    Rgba16Float,
    R8,
    Rg8,
}

impl TextureFormat {
    pub fn to_wgpu(self) -> wgpu::TextureFormat {
        match self {
            Self::Rgba8 => wgpu::TextureFormat::Rgba8Unorm,

            Self::Bgra8 => wgpu::TextureFormat::Bgra8Unorm,

            Self::Rgba16Float => wgpu::TextureFormat::Rgba16Float,

            Self::R8 => wgpu::TextureFormat::R8Unorm,

            Self::Rg8 => wgpu::TextureFormat::Rg8Unorm,
        }
    }

    pub fn bytes_per_pixel(self) -> u64 {
        match self {
            Self::Rgba8 | Self::Bgra8 => 4,
            Self::Rgba16Float => 8,
            Self::R8 => 1,
            Self::Rg8 => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureSpec {
    pub width: u32,
    pub height: u32,
    pub format: TextureFormat,
    pub usage: wgpu::TextureUsages,
}

impl TextureSpec {
    pub fn render_target(width: u32, height: u32) -> Self {
        Self {
            width,
            height,

            format: TextureFormat::Rgba8,

            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
        }
    }

    pub fn source_texture(width: u32, height: u32) -> Self {
        Self {
            width,
            height,

            format: TextureFormat::Rgba8,

            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        }
    }

    pub fn estimated_bytes(self) -> u64 {
        u64::from(self.width)
            .saturating_mul(u64::from(self.height))
            .saturating_mul(self.format.bytes_per_pixel())
    }

    pub fn validate(self, context: &GpuContext) -> Result<()> {
        if !context.supports_texture_size(self.width, self.height) {
            return Err(StreamForgeError::Rendering(format!(
                "Invalid texture dimensions: {} x {}",
                self.width, self.height,
            )));
        }

        let allowed = wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::RENDER_ATTACHMENT;

        if self.usage.is_empty() || !allowed.contains(self.usage) {
            return Err(StreamForgeError::Rendering(
                "Unsupported texture usage".into(),
            ));
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferSpec {
    pub size: u64,
    pub usage: wgpu::BufferUsages,
}

impl BufferSpec {
    pub fn upload(size: u64) -> Self {
        Self {
            size,

            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        }
    }

    pub fn uniform(size: u64) -> Self {
        Self {
            size,

            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        }
    }

    pub fn vertex(size: u64) -> Self {
        Self {
            size,

            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        }
    }

    pub fn validate(self, context: &GpuContext) -> Result<()> {
        if self.size == 0 || self.size % 4 != 0 || self.size > context.limits().max_buffer_size {
            return Err(StreamForgeError::Rendering(format!(
                "Invalid buffer size: {}",
                self.size,
            )));
        }

        let allowed = wgpu::BufferUsages::COPY_SRC
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::UNIFORM
            | wgpu::BufferUsages::VERTEX
            | wgpu::BufferUsages::INDEX
            | wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::INDIRECT;

        if self.usage.is_empty() || !allowed.contains(self.usage) {
            return Err(StreamForgeError::Rendering(
                "Unsupported buffer usage".into(),
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba8_full_hd_size() {
        let spec = TextureSpec::render_target(1920, 1080);

        assert_eq!(spec.estimated_bytes(), 8_294_400,);
    }

    #[test]
    fn vertical_texture_has_same_size() {
        let horizontal = TextureSpec::render_target(1920, 1080);

        let vertical = TextureSpec::render_target(1080, 1920);

        assert_eq!(horizontal.estimated_bytes(), vertical.estimated_bytes(),);

        assert_ne!(horizontal, vertical);
    }

    #[test]
    fn different_usage_is_not_compatible() {
        let target = TextureSpec::render_target(1920, 1080);

        let source = TextureSpec::source_texture(1920, 1080);

        assert_ne!(target, source);
    }

    #[test]
    fn texture_format_sizes() {
        assert_eq!(TextureFormat::Rgba8.bytes_per_pixel(), 4,);

        assert_eq!(TextureFormat::Rgba16Float.bytes_per_pixel(), 8,);

        assert_eq!(TextureFormat::R8.bytes_per_pixel(), 1,);
    }

    #[test]
    fn buffer_usage_is_part_of_descriptor() {
        assert_ne!(BufferSpec::upload(1024), BufferSpec::uniform(1024),);
    }
}
