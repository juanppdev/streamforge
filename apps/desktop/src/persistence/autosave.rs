use std::time::{Duration, Instant};

use serde::{Serialize, de::DeserializeOwned};

use streamforge_settings::{Result, SettingsStore};

const CHECK_INTERVAL: Duration = Duration::from_millis(250);

const DEBOUNCE: Duration = Duration::from_millis(750);

const RETRY_INTERVAL: Duration = Duration::from_secs(5);

pub struct AutoSave {
    store: SettingsStore,

    last_saved: Option<Vec<u8>>,

    pending: Option<Vec<u8>>,

    changed_at: Instant,

    last_check: Instant,

    retry_after: Option<Instant>,
}

impl AutoSave {
    pub fn new(store: SettingsStore) -> Self {
        let now = Instant::now();

        Self {
            store,

            last_saved: None,

            pending: None,

            changed_at: now,

            last_check: now,

            retry_after: None,
        }
    }

    pub fn should_check(&mut self) -> bool {
        let now = Instant::now();

        if now.duration_since(self.last_check) < CHECK_INTERVAL {
            return false;
        }

        self.last_check = now;

        true
    }

    pub fn mark_saved<T>(&mut self, data: &T) -> Result<()>
    where
        T: Serialize,
    {
        self.last_saved = Some(serde_json::to_vec(data)?);

        self.pending = None;

        Ok(())
    }

    pub fn observe<T>(&mut self, data: &T) -> Result<()>
    where
        T: Serialize + DeserializeOwned,
    {
        let bytes = serde_json::to_vec(data)?;

        if self.last_saved.as_ref() == Some(&bytes) && self.store.primary_exists() {
            self.pending = None;

            return Ok(());
        }

        let now = Instant::now();

        if self.pending.as_ref() != Some(&bytes) {
            self.pending = Some(bytes);

            self.changed_at = now;

            return Ok(());
        }

        if now.duration_since(self.changed_at) < DEBOUNCE {
            return Ok(());
        }

        if let Some(retry_after) = self.retry_after {
            if now < retry_after {
                return Ok(());
            }
        }

        self.flush(data)
    }

    pub fn flush<T>(&mut self, data: &T) -> Result<()>
    where
        T: Serialize + DeserializeOwned,
    {
        let bytes = serde_json::to_vec(data)?;

        if self.last_saved.as_ref() == Some(&bytes) && self.store.primary_exists() {
            self.pending = None;

            return Ok(());
        }

        match self.store.save(data) {
            Ok(()) => {
                self.last_saved = Some(bytes);

                self.pending = None;

                self.retry_after = None;

                Ok(())
            }

            Err(error) => {
                self.retry_after = Some(Instant::now() + RETRY_INTERVAL);

                Err(error)
            }
        }
    }

    pub fn store(&self) -> &SettingsStore {
        &self.store
    }

    pub fn force_save<T>(&mut self, data: &T) -> Result<()>
    where
        T: Serialize + DeserializeOwned,
    {
        self.store.save(data)?;

        self.mark_saved(data)?;

        self.retry_after = None;

        tracing::info!("Configuration manually saved");

        Ok(())
    }
}
