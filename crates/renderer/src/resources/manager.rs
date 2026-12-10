use streamforge_core::{Result, StreamForgeError};

use crate::context::GpuContext;

use super::{
    budget::MemoryBudget,
    descriptor::{BufferSpec, TextureSpec},
    id::ResourceId,
    pool::ResourcePool,
    stats::ResourceStats,
};

pub struct GpuResourceManager {
    context: GpuContext,

    textures: ResourcePool<TextureSpec, wgpu::Texture>,

    buffers: ResourcePool<BufferSpec, wgpu::Buffer>,

    budget: MemoryBudget,

    next_id: u64,

    peak_bytes: u64,

    rejected_allocations: u64,
}

impl GpuResourceManager {
    pub fn new(context: GpuContext) -> Self {
        Self {
            context,

            textures: ResourcePool::default(),

            buffers: ResourcePool::default(),

            budget: MemoryBudget::default(),

            next_id: 1,

            peak_bytes: 0,

            rejected_allocations: 0,
        }
    }

    fn allocate_id(&mut self) -> Result<ResourceId> {
        let id = ResourceId(self.next_id);

        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or_else(|| StreamForgeError::Rendering("GPU resource ID exhausted".into()))?;

        Ok(id)
    }

    pub fn budget(&self) -> MemoryBudget {
        self.budget
    }

    pub fn set_budget(&mut self, budget: MemoryBudget) -> Result<()> {
        budget.validate()?;

        if self.stats().active_bytes() > budget.max_total_bytes {
            return Err(StreamForgeError::Rendering(
                "Active resources exceed new budget".into(),
            ));
        }

        self.budget = budget;

        self.trim_cache();

        Ok(())
    }

    pub fn acquire_texture(&mut self, spec: TextureSpec, label: &str) -> Result<ResourceId> {
        spec.validate(&self.context)?;

        let id = self.allocate_id()?;

        if self.textures.try_reuse(id, &spec) {
            return Ok(id);
        }

        let bytes = spec.estimated_bytes();

        self.ensure_capacity(bytes)?;

        let texture = crate::context::checked_gpu(self.context.device(), || {
            self.context
                .device()
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),

                    size: wgpu::Extent3d {
                        width: spec.width,
                        height: spec.height,
                        depth_or_array_layers: 1,
                    },

                    mip_level_count: 1,

                    sample_count: 1,

                    dimension: wgpu::TextureDimension::D2,

                    format: spec.format.to_wgpu(),

                    usage: spec.usage,

                    view_formats: &[],
                })
        })?;

        self.textures.insert(id, spec, texture, bytes);

        self.update_peak();

        tracing::debug!(
            resource_id = %id,
            width = spec.width,
            height = spec.height,
            bytes,
            "GPU texture allocated"
        );

        Ok(id)
    }

    pub fn acquire_buffer(&mut self, spec: BufferSpec, label: &str) -> Result<ResourceId> {
        spec.validate(&self.context)?;

        let id = self.allocate_id()?;

        if self.buffers.try_reuse(id, &spec) {
            return Ok(id);
        }

        self.ensure_capacity(spec.size)?;

        let buffer = crate::context::checked_gpu(self.context.device(), || {
            self.context
                .device()
                .create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),

                    size: spec.size,

                    usage: spec.usage,

                    mapped_at_creation: false,
                })
        })?;

        self.buffers.insert(id, spec, buffer, spec.size);

        self.update_peak();

        tracing::debug!(
            resource_id = %id,
            bytes = spec.size,
            "GPU buffer allocated"
        );

        Ok(id)
    }

    pub fn texture(&self, id: ResourceId) -> Result<&wgpu::Texture> {
        self.textures
            .get(id)
            .ok_or_else(|| StreamForgeError::Rendering(format!("Texture {id} is not active")))
    }

    pub fn buffer(&self, id: ResourceId) -> Result<&wgpu::Buffer> {
        self.buffers
            .get(id)
            .ok_or_else(|| StreamForgeError::Rendering(format!("Buffer {id} is not active")))
    }

    pub fn release_texture(&mut self, id: ResourceId) -> Result<()> {
        if !self.textures.release(id) {
            return Err(StreamForgeError::Rendering(format!(
                "Cannot release texture {id}"
            )));
        }

        self.trim_cache();

        Ok(())
    }

    pub fn release_buffer(&mut self, id: ResourceId) -> Result<()> {
        if !self.buffers.release(id) {
            return Err(StreamForgeError::Rendering(format!(
                "Cannot release buffer {id}"
            )));
        }

        self.trim_cache();

        Ok(())
    }

    pub fn discard_texture(&mut self, id: ResourceId) -> Result<()> {
        if self.textures.discard(id) {
            Ok(())
        } else {
            Err(StreamForgeError::Rendering(format!(
                "Texture {id} is not active"
            )))
        }
    }
    pub fn discard_buffer(&mut self, id: ResourceId) -> Result<()> {
        if self.buffers.discard(id) {
            Ok(())
        } else {
            Err(StreamForgeError::Rendering(format!(
                "Buffer {id} is not active"
            )))
        }
    }
    fn ensure_capacity(&mut self, requested_bytes: u64) -> Result<()> {
        if !self
            .budget
            .can_allocate(self.stats().active_bytes(), requested_bytes)
        {
            self.rejected_allocations = self.rejected_allocations.saturating_add(1);

            return Err(StreamForgeError::Rendering(format!(
                "GPU memory budget exceeded: requested {} bytes",
                requested_bytes,
            )));
        }

        while !self
            .budget
            .can_allocate(self.stats().total_bytes(), requested_bytes)
        {
            if !self.evict_oldest_cached() {
                self.rejected_allocations = self.rejected_allocations.saturating_add(1);

                return Err(StreamForgeError::Rendering(
                    "Unable to free GPU cache".into(),
                ));
            }
        }

        Ok(())
    }

    fn evict_oldest_cached(&mut self) -> bool {
        let texture_time = self.textures.oldest_cached_at();

        let buffer_time = self.buffers.oldest_cached_at();

        match (texture_time, buffer_time) {
            (Some(texture), Some(buffer)) => {
                if texture <= buffer {
                    self.textures.evict_oldest()
                } else {
                    self.buffers.evict_oldest()
                }
            }

            (Some(_), None) => self.textures.evict_oldest(),

            (None, Some(_)) => self.buffers.evict_oldest(),

            (None, None) => false,
        }
    }

    fn trim_cache(&mut self) {
        loop {
            let stats = self.stats();

            let exceeds_cache = stats.cached_bytes() > self.budget.max_cached_bytes;

            let exceeds_total = stats.total_bytes() > self.budget.max_total_bytes;

            if !exceeds_cache && !exceeds_total {
                break;
            }

            if !self.evict_oldest_cached() {
                break;
            }
        }
    }

    fn update_peak(&mut self) {
        self.peak_bytes = self.peak_bytes.max(self.stats().total_bytes());
    }

    pub fn cleanup_expired(&mut self) {
        self.textures.cleanup_expired(self.budget.max_idle_time);

        self.buffers.cleanup_expired(self.budget.max_idle_time);
    }

    pub fn clear_cached(&mut self) {
        self.textures.clear_cached();

        self.buffers.clear_cached();

        tracing::debug!("GPU resource cache cleared");
    }

    pub fn stats(&self) -> ResourceStats {
        ResourceStats {
            textures: self.textures.stats(),

            buffers: self.buffers.stats(),

            peak_bytes: self.peak_bytes,

            rejected_allocations: self.rejected_allocations,
        }
    }

    pub fn context(&self) -> &GpuContext {
        &self.context
    }
}
