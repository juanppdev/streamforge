use std::path::PathBuf;

use directories::ProjectDirs;

use crate::error::{Result, SettingsError};

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub settings_file: PathBuf,
    pub backup_file: PathBuf,
}

impl AppPaths {
    pub fn discover() -> Result<Self> {
        let project = ProjectDirs::from("com", "Juanppdev", "StreamForge")
            .ok_or(SettingsError::DirectoryUnavailable)?;

        let config_dir = project.config_dir().to_path_buf();

        let data_dir = project.data_dir().to_path_buf();

        let cache_dir = project.cache_dir().to_path_buf();

        let logs_dir = data_dir.join("logs");

        let settings_file = config_dir.join("settings.json");

        let backup_file = config_dir.join("settings.backup.json");

        Ok(Self {
            config_dir,
            data_dir,
            cache_dir,
            logs_dir,
            settings_file,
            backup_file,
        })
    }

    pub fn ensure_directories(&self) -> Result<()> {
        std::fs::create_dir_all(&self.config_dir)?;
        std::fs::create_dir_all(&self.data_dir)?;
        std::fs::create_dir_all(&self.cache_dir)?;
        std::fs::create_dir_all(&self.logs_dir)?;

        Ok(())
    }
}
