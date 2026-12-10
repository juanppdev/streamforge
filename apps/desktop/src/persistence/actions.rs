#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageAction {
    Save,
    Export,
    Import,
    CreateBackup,
    RestoreBackup,
    OpenFolder,
    Reset,
}

#[derive(Debug, Clone, Default)]
pub struct StorageInfo {
    pub directory: String,

    pub primary_exists: bool,

    pub backup_exists: bool,

    pub primary_size: Option<u64>,

    pub backup_size: Option<u64>,
}
