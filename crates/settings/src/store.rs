use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use tempfile::NamedTempFile;

use crate::error::{Result, SettingsError};

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

const MAX_FILE_SIZE: u64 = 16 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
struct SettingsEnvelope<T> {
    schema_version: u32,
    data: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadSource {
    Primary,
    Backup,
    Default,
}

#[derive(Debug)]
pub struct LoadResult<T> {
    pub data: T,
    pub source: LoadSource,
}

#[derive(Debug, Clone)]
pub struct SettingsStore {
    primary: PathBuf,
    backup: PathBuf,
}

impl SettingsStore {
    pub fn new(primary: PathBuf, backup: PathBuf) -> Self {
        Self { primary, backup }
    }

    pub fn load<T>(&self) -> Result<LoadResult<T>>
    where
        T: DeserializeOwned + Default,
    {
        match self.read_file::<T>(&self.primary) {
            Ok(data) => {
                return Ok(LoadResult {
                    data,
                    source: LoadSource::Primary,
                });
            }

            Err(error @ SettingsError::UnsupportedVersion(_)) => {
                return Err(error);
            }

            Err(error) => {
                tracing::debug!(
                    %error,
                    "Primary configuration unavailable"
                );
            }
        }

        match self.read_file::<T>(&self.backup) {
            Ok(data) => {
                tracing::warn!("Configuration recovered from backup");

                Ok(LoadResult {
                    data,
                    source: LoadSource::Backup,
                })
            }

            Err(error @ SettingsError::UnsupportedVersion(_)) => Err(error),

            Err(error) => {
                tracing::debug!(
                    %error,
                    "Backup configuration unavailable"
                );

                Ok(LoadResult {
                    data: T::default(),
                    source: LoadSource::Default,
                })
            }
        }
    }

    pub fn save<T>(&self, data: &T) -> Result<()>
    where
        T: Serialize + DeserializeOwned,
    {
        let envelope = SettingsEnvelope {
            schema_version: CURRENT_SCHEMA_VERSION,
            data,
        };

        let bytes = serde_json::to_vec_pretty(&envelope)?;

        if bytes.len() as u64 > MAX_FILE_SIZE {
            return Err(SettingsError::FileTooLarge);
        }

        match self.read_file::<T>(&self.primary) {
            Ok(previous) => {
                let previous_envelope = SettingsEnvelope {
                    schema_version: CURRENT_SCHEMA_VERSION,
                    data: previous,
                };

                let previous_bytes = serde_json::to_vec_pretty(&previous_envelope)?;

                Self::atomic_write(&self.backup, &previous_bytes)?;
            }

            Err(error @ SettingsError::UnsupportedVersion(_)) => {
                return Err(error);
            }

            Err(_) => {
                // Do not replace a valid backup
                // with a corrupted primary file.
            }
        }

        Self::atomic_write(&self.primary, &bytes)?;

        tracing::debug!("StreamForge configuration saved");

        Ok(())
    }

    fn read_file<T>(&self, path: &Path) -> Result<T>
    where
        T: DeserializeOwned,
    {
        let file = File::open(path)?;

        let mut bytes = Vec::new();

        file.take(MAX_FILE_SIZE + 1).read_to_end(&mut bytes)?;

        if bytes.len() as u64 > MAX_FILE_SIZE {
            return Err(SettingsError::FileTooLarge);
        }

        let value: serde_json::Value = serde_json::from_slice(&bytes)?;

        // Check the version before decoding the
        // application-specific data.
        #[derive(Deserialize)]
        struct VersionHeader {
            schema_version: u32,
        }

        let header: VersionHeader = serde_json::from_value(value.clone())?;

        if header.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(SettingsError::UnsupportedVersion(header.schema_version));
        }

        let envelope: SettingsEnvelope<T> = serde_json::from_value(value)?;

        Ok(envelope.data)
    }

    fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
        let parent = path.parent().ok_or(SettingsError::DirectoryUnavailable)?;

        std::fs::create_dir_all(parent)?;

        let mut temporary = NamedTempFile::new_in(parent)?;

        temporary.write_all(bytes)?;

        temporary.as_file().sync_all()?;

        temporary
            .persist(path)
            .map_err(|error| SettingsError::Io(error.error))?;

        Ok(())
    }

    pub fn primary_path(&self) -> &Path {
        &self.primary
    }

    pub fn backup_path(&self) -> &Path {
        &self.backup
    }

    pub fn export<T>(&self, path: &Path, data: &T) -> Result<()>
    where
        T: Serialize,
    {
        let envelope = SettingsEnvelope {
            schema_version: CURRENT_SCHEMA_VERSION,
            data,
        };

        let bytes = serde_json::to_vec_pretty(&envelope)?;

        if bytes.len() as u64 > MAX_FILE_SIZE {
            return Err(SettingsError::FileTooLarge);
        }

        Self::atomic_write(path, &bytes)?;

        tracing::info!(
            path = %path.display(),
            "Configuration exported"
        );

        Ok(())
    }

    pub fn import<T>(&self, path: &Path) -> Result<T>
    where
        T: DeserializeOwned,
    {
        let data = self.read_file::<T>(path)?;

        tracing::info!(
            path = %path.display(),
            "Configuration imported"
        );

        Ok(data)
    }

    pub fn manual_backup_path(&self) -> PathBuf {
        self.config_directory().join("settings.manual-backup.json")
    }

    pub fn create_backup<T>(&self, data: &T) -> Result<()>
    where
        T: Serialize,
    {
        self.export(&self.manual_backup_path(), data)?;

        tracing::info!(
            path = %self.manual_backup_path().display(),
            "Manual backup created"
        );

        Ok(())
    }

    pub fn load_backup<T>(&self) -> Result<T>
    where
        T: DeserializeOwned,
    {
        let manual = self.manual_backup_path();
        if manual.exists() {
            self.read_file::<T>(&manual)
        } else {
            self.read_file::<T>(&self.backup)
        }
    }

    pub fn config_directory(&self) -> &Path {
        self.primary.parent().unwrap_or_else(|| Path::new("."))
    }

    pub fn primary_exists(&self) -> bool {
        self.primary.is_file()
    }

    pub fn backup_exists(&self) -> bool {
        self.manual_backup_path().is_file() || self.backup.is_file()
    }

    pub fn primary_size(&self) -> Option<u64> {
        std::fs::metadata(&self.primary)
            .ok()
            .map(|metadata| metadata.len())
    }

    pub fn backup_size(&self) -> Option<u64> {
        std::fs::metadata(if self.manual_backup_path().exists() {
            self.manual_backup_path()
        } else {
            self.backup.clone()
        })
        .ok()
        .map(|metadata| metadata.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
    struct TestSettings {
        name: String,
        value: u32,
    }

    fn create_store(directory: &tempfile::TempDir) -> SettingsStore {
        SettingsStore::new(
            directory.path().join("settings.json"),
            directory.path().join("settings.backup.json"),
        )
    }

    #[test]
    fn missing_file_returns_defaults() {
        let directory = tempfile::tempdir().unwrap();

        let store = create_store(&directory);

        let loaded = store.load::<TestSettings>().unwrap();

        assert_eq!(loaded.source, LoadSource::Default,);

        assert_eq!(loaded.data, TestSettings::default(),);
    }

    #[test]
    fn settings_can_be_saved_and_loaded() {
        let directory = tempfile::tempdir().unwrap();

        let store = create_store(&directory);

        let settings = TestSettings {
            name: "StreamForge".into(),
            value: 42,
        };

        store.save(&settings).unwrap();

        let loaded = store.load::<TestSettings>().unwrap();

        assert_eq!(loaded.source, LoadSource::Primary,);

        assert_eq!(loaded.data, settings,);
    }

    #[test]
    fn second_save_creates_backup() {
        let directory = tempfile::tempdir().unwrap();

        let store = create_store(&directory);

        let mut settings = TestSettings::default();

        settings.value = 10;

        store.save(&settings).unwrap();

        settings.value = 20;

        store.save(&settings).unwrap();

        assert!(store.backup_path().exists());

        let backup: TestSettings = store.read_file(store.backup_path()).unwrap();

        assert_eq!(backup.value, 10);
    }

    #[test]
    fn corrupted_primary_recovers_backup() {
        let directory = tempfile::tempdir().unwrap();

        let store = create_store(&directory);

        let mut settings = TestSettings::default();

        settings.value = 10;

        store.save(&settings).unwrap();

        settings.value = 20;

        store.save(&settings).unwrap();

        std::fs::write(store.primary_path(), "invalid json").unwrap();

        let loaded = store.load::<TestSettings>().unwrap();

        assert_eq!(loaded.source, LoadSource::Backup,);

        assert_eq!(loaded.data.value, 10,);
    }

    #[test]
    fn corrupted_primary_preserves_backup() {
        let directory = tempfile::tempdir().unwrap();

        let store = create_store(&directory);

        let mut settings = TestSettings::default();

        settings.value = 10;

        store.save(&settings).unwrap();

        settings.value = 20;

        store.save(&settings).unwrap();

        std::fs::write(store.primary_path(), "invalid json").unwrap();

        settings.value = 30;

        store.save(&settings).unwrap();

        let backup: TestSettings = store.read_file(store.backup_path()).unwrap();

        assert_eq!(backup.value, 10);
    }

    #[test]
    fn future_version_is_rejected() {
        let directory = tempfile::tempdir().unwrap();

        let store = create_store(&directory);

        std::fs::write(
            store.primary_path(),
            r#"{
                "schema_version": 999,
                "data": {}
            }"#,
        )
        .unwrap();

        let result = store.load::<TestSettings>();

        assert!(matches!(
            result,
            Err(SettingsError::UnsupportedVersion(999))
        ));
    }

    #[test]
    fn future_version_is_not_overwritten() {
        let directory = tempfile::tempdir().unwrap();

        let store = create_store(&directory);

        let original = r#"{
            "schema_version": 999,
            "data": {}
        }"#;

        std::fs::write(store.primary_path(), original).unwrap();

        let result = store.save(&TestSettings::default());

        assert!(matches!(
            result,
            Err(SettingsError::UnsupportedVersion(999))
        ));

        let contents = std::fs::read_to_string(store.primary_path()).unwrap();

        assert_eq!(contents, original);
    }
}

#[cfg(test)]
mod stabilization_tests {
    use super::*;
    #[test]
    fn manual_backup_survives_automatic_rotation() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(
            dir.path().join("settings.json"),
            dir.path().join("settings.backup.json"),
        );
        store.save(&1u32).unwrap();
        store.create_backup(&1u32).unwrap();
        store.save(&2u32).unwrap();
        store.save(&3u32).unwrap();
        assert_eq!(store.load_backup::<u32>().unwrap(), 1);
    }
}
