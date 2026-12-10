use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

use streamforge_core::{Result, StreamForgeError};

use crate::{context::GpuContext, pipeline::DiagnosticPipeline};

const WIDTH: u32 = 4;
const HEIGHT: u32 = 4;

const BYTES_PER_PIXEL: u32 = 4;

const PADDED_BYTES_PER_ROW: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

const BUFFER_SIZE: u64 = PADDED_BYTES_PER_ROW as u64 * HEIGHT as u64;

const EXPECTED_PIXEL: [u8; 4] = [0, 255, 0, 255];

#[derive(Debug, Clone)]
pub struct DiagnosticReport {
    pub passed: bool,

    pub expected_pixel: [u8; 4],

    pub actual_pixel: [u8; 4],

    pub checked_pixels: u32,

    pub mismatched_pixels: u32,

    pub elapsed_ms: f64,
}

pub struct GpuDiagnostics;

impl GpuDiagnostics {
    pub fn run(context: &GpuContext, pipeline: &DiagnosticPipeline) -> Result<DiagnosticReport> {
        let started_at = Instant::now();

        let device = context.device();

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("StreamForge Diagnostic Texture"),

            size: wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },

            mip_level_count: 1,

            sample_count: 1,

            dimension: wgpu::TextureDimension::D2,

            format: DiagnosticPipeline::FORMAT,

            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,

            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("StreamForge Diagnostic Readback"),

            size: BUFFER_SIZE,

            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,

            mapped_at_creation: false,
        });

        let mut encoder = context.create_command_encoder("StreamForge Diagnostic Commands");

        pipeline.render(&mut encoder, &view);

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

                    bytes_per_row: Some(PADDED_BYTES_PER_ROW),

                    rows_per_image: Some(HEIGHT),
                },
            },
            wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
        );

        let submission = context.submit(encoder);

        let slice = buffer.slice(..);

        let (sender, receiver) = mpsc::channel();

        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });

        device
            .poll(wgpu::PollType::WaitForSubmissionIndex(submission))
            .map_err(|error| {
                StreamForgeError::Rendering(format!("GPU polling failed: {error:?}"))
            })?;

        receiver
            .recv_timeout(Duration::from_secs(5))
            .map_err(|error| {
                StreamForgeError::Rendering(format!("GPU readback callback failed: {error}"))
            })?
            .map_err(|error| {
                StreamForgeError::Rendering(format!("GPU buffer mapping failed: {error}"))
            })?;

        let mapped = slice.get_mapped_range();

        let (actual_pixel, mismatched_pixels) = Self::validate_pixels(&mapped);

        drop(mapped);

        buffer.unmap();

        let elapsed_ms = started_at.elapsed().as_secs_f64() * 1000.0;

        let report = DiagnosticReport {
            passed: mismatched_pixels == 0,

            expected_pixel: EXPECTED_PIXEL,

            actual_pixel,

            checked_pixels: WIDTH * HEIGHT,

            mismatched_pixels,

            elapsed_ms,
        };

        tracing::info!(
            passed = report.passed,
            pixels = report.checked_pixels,
            mismatches = report.mismatched_pixels,
            elapsed_ms = report.elapsed_ms,
            "GPU diagnostic completed"
        );

        Ok(report)
    }

    fn validate_pixels(bytes: &[u8]) -> ([u8; 4], u32) {
        let mut mismatched_pixels = 0;

        let mut actual_pixel = [0; 4];

        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let offset = (y * PADDED_BYTES_PER_ROW + x * BYTES_PER_PIXEL) as usize;

                let pixel = [
                    bytes[offset],
                    bytes[offset + 1],
                    bytes[offset + 2],
                    bytes[offset + 3],
                ];

                if x == 0 && y == 0 {
                    actual_pixel = pixel;
                }

                if pixel != EXPECTED_PIXEL {
                    mismatched_pixels += 1;
                }
            }
        }

        (actual_pixel, mismatched_pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_pixels() -> Vec<u8> {
        let mut bytes = vec![0; BUFFER_SIZE as usize];

        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let offset = (y * PADDED_BYTES_PER_ROW + x * BYTES_PER_PIXEL) as usize;

                bytes[offset..offset + 4].copy_from_slice(&EXPECTED_PIXEL);
            }
        }

        bytes
    }

    #[test]
    fn valid_pixels_pass_diagnostic() {
        let bytes = valid_pixels();

        let (pixel, mismatches) = GpuDiagnostics::validate_pixels(&bytes);

        assert_eq!(pixel, EXPECTED_PIXEL);

        assert_eq!(mismatches, 0);
    }

    #[test]
    fn incorrect_pixel_is_detected() {
        let mut bytes = valid_pixels();

        bytes[1] = 0;

        let (_, mismatches) = GpuDiagnostics::validate_pixels(&bytes);

        assert_eq!(mismatches, 1);
    }

    #[test]
    fn row_padding_is_ignored() {
        let mut bytes = valid_pixels();

        bytes[32] = 255;

        let (_, mismatches) = GpuDiagnostics::validate_pixels(&bytes);

        assert_eq!(mismatches, 0);
    }
}
