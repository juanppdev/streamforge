use crate::error::{Result, SettingsError};

const SERVICE_NAME: &str = "com.juanppdev.streamforge";

pub struct CredentialStore;

impl CredentialStore {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    fn entry(account: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(SERVICE_NAME, account)
            .map_err(|error| SettingsError::Credential(error.to_string()))
    }

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    pub fn set(account: &str, secret: &str) -> Result<()> {
        Self::entry(account)?
            .set_password(secret)
            .map_err(|error| SettingsError::Credential(error.to_string()))
    }

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    pub fn get(account: &str) -> Result<Option<String>> {
        match Self::entry(account)?.get_password() {
            Ok(secret) => Ok(Some(secret)),

            Err(keyring::Error::NoEntry) => Ok(None),

            Err(error) => Err(SettingsError::Credential(error.to_string())),
        }
    }

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    pub fn delete(account: &str) -> Result<()> {
        match Self::entry(account)?.delete_credential() {
            Ok(()) => Ok(()),

            Err(keyring::Error::NoEntry) => Ok(()),

            Err(error) => Err(SettingsError::Credential(error.to_string())),
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    pub fn set(_account: &str, _secret: &str) -> Result<()> {
        Err(SettingsError::UnsupportedPlatform)
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    pub fn get(_account: &str) -> Result<Option<String>> {
        Err(SettingsError::UnsupportedPlatform)
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    pub fn delete(_account: &str) -> Result<()> {
        Err(SettingsError::UnsupportedPlatform)
    }
}
