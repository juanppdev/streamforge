use eframe::{NativeOptions, Renderer};

use egui::ViewportBuilder;

use crate::persistence::WindowSettings;

pub fn create_window_options(settings: &WindowSettings) -> NativeOptions {
    let viewport = ViewportBuilder::default()
        .with_title("StreamForge Studio")
        .with_inner_size([settings.width, settings.height])
        .with_min_inner_size([1000.0, 650.0])
        .with_maximized(settings.maximized)
        .with_resizable(true)
        .with_decorations(true);

    let viewport = if let Some(position) = settings.position {
        viewport.with_position(position)
    } else {
        viewport
    };

    NativeOptions {
        viewport,

        renderer: Renderer::Wgpu,

        vsync: true,

        multisampling: 0,

        depth_buffer: 0,

        stencil_buffer: 0,

        centered: settings.position.is_none(),

        ..Default::default()
    }
}
