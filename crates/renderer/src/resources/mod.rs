pub mod budget;
pub mod descriptor;
pub mod diagnostics;
pub mod id;
pub mod manager;
pub mod stats;

mod pool;

pub use budget::{MIB, MemoryBudget};

pub use descriptor::{BufferSpec, TextureFormat, TextureSpec};

pub use diagnostics::{ResourceDiagnosticReport, ResourceDiagnostics};

pub use id::ResourceId;

pub use manager::GpuResourceManager;

pub use stats::{PoolStats, ResourceStats};
