use eframe::{NativeOptions, Renderer};

use egui::ViewportBuilder;

pub fn create_window_options() -> NativeOptions {
    NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("StreamForge Studio")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1000.0, 650.0])
            .with_resizable(true)
            .with_decorations(true),

        renderer: Renderer::Wgpu,

        vsync: true,

        multisampling: 0,

        depth_buffer: 0,

        stencil_buffer: 0,

        centered: true,

        ..Default::default()
    }
}
