use crate::gpu::GpuInfo;

#[derive(Clone)]
pub struct GpuContext {
    device: wgpu::Device,

    queue: wgpu::Queue,

    info: GpuInfo,

    limits: wgpu::Limits,

    features: wgpu::Features,
}

impl GpuContext {
    pub fn new(adapter: &wgpu::Adapter, device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let info = GpuInfo::from_adapter(adapter);

        let limits = device.limits();

        let features = device.features();

        tracing::info!(
            gpu = %info.name,
            backend = %info.backend,
            max_texture_size = limits.max_texture_dimension_2d,
            "Shared GPU context initialized"
        );

        Self {
            device: device.clone(),
            queue: queue.clone(),
            info,
            limits,
            features,
        }
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub fn info(&self) -> &GpuInfo {
        &self.info
    }

    pub fn limits(&self) -> &wgpu::Limits {
        &self.limits
    }

    pub fn features(&self) -> wgpu::Features {
        self.features
    }

    pub fn max_texture_size(&self) -> u32 {
        self.limits.max_texture_dimension_2d
    }

    pub fn supports_texture_size(&self, width: u32, height: u32) -> bool {
        width > 0
            && height > 0
            && width <= self.max_texture_size()
            && height <= self.max_texture_size()
    }

    pub fn supports_features(&self, features: wgpu::Features) -> bool {
        self.features.contains(features)
    }

    pub fn create_command_encoder(&self, label: &str) -> wgpu::CommandEncoder {
        self.device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(label) })
    }

    pub fn submit(&self, encoder: wgpu::CommandEncoder) -> wgpu::SubmissionIndex {
        self.queue.submit(std::iter::once(encoder.finish()))
    }
}

/// Check creation/validation errors before publishing a GPU resource.
pub(crate) fn checked_gpu<T>(
    device: &wgpu::Device,
    create: impl FnOnce() -> T,
) -> streamforge_core::Result<T> {
    use std::{
        future::Future,
        task::{Context, Poll, Waker},
    };
    for filter in [
        wgpu::ErrorFilter::OutOfMemory,
        wgpu::ErrorFilter::Internal,
        wgpu::ErrorFilter::Validation,
    ] {
        device.push_error_scope(filter);
    }
    let value = create();
    let mut error = None;
    for _ in 0..3 {
        let mut future = std::pin::pin!(device.pop_error_scope());
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            match future.as_mut().poll(&mut cx) {
                Poll::Ready(result) => {
                    if let Some(e) = result {
                        error = Some(e.to_string());
                    }
                    break;
                }
                Poll::Pending => {
                    if let Err(e) = device.poll(wgpu::PollType::Poll) {
                        error = Some(e.to_string());
                        break;
                    }
                    std::thread::yield_now();
                }
            }
        }
    }
    match error {
        Some(e) => Err(streamforge_core::StreamForgeError::Rendering(e)),
        None => Ok(value),
    }
}
