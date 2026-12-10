pub mod autosave;
pub mod snapshot;

pub use autosave::AutoSave;

pub use snapshot::{SettingsSnapshot, WindowSettings};

pub mod actions;

pub use actions::{StorageAction, StorageInfo};
