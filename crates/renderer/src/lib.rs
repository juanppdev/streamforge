pub mod canvas;
pub mod canvas_render;
pub mod context;
pub mod diagnostics;
pub mod gpu;
pub mod pipeline;
pub mod renderer;
pub mod resources;
pub mod stats;

pub use canvas::Canvas;

pub use context::GpuContext;

pub use diagnostics::DiagnosticReport;

pub use gpu::GpuInfo;

pub use renderer::{ForgeRenderer, RendererState};

pub use stats::RendererStats;

pub use resources::{
    BufferSpec, GpuResourceManager, MIB, MemoryBudget, PoolStats, ResourceDiagnosticReport,
    ResourceDiagnostics, ResourceId, ResourceStats, TextureFormat, TextureSpec,
};

pub use canvas_render::{
    CanvasPipeline, CanvasRenderStats, CanvasRenderTarget, CanvasRenderer, CanvasTestPattern,
    CanvasUniforms, HorizontalCanvasRenderer,
};

pub mod compositor;
