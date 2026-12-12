//! Back up and restore only the explicitly managed configuration files.
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};

#[derive(serde::Serialize, serde::Deserialize)]
struct Entry {
    name: String,
    sha256: Option<String>,
}

fn digest(path: &Path) -> anyhow::Result<String> {
    Ok(hex::encode(Sha256::digest(fs::read(path)?)))
}

const CONFIGS: [&str; 3] = ["settings.json", "settings.backup.json", "updates.json"];

fn copy_verified(source: &Path, target: &Path) -> anyhow::Result<()> {
    let bytes = fs::read(source)?;
    let mut temp = tempfile::NamedTempFile::new_in(
        target
            .parent()
            .ok_or_else(|| anyhow::anyhow!("Missing parent"))?,
    )?;
    temp.write_all(&bytes)?;
    temp.as_file().sync_all()?;
    anyhow::ensure!(
        fs::read(temp.path())? == bytes,
        "Backup verification failed"
    );
    temp.persist(target)?;
    anyhow::ensure!(fs::read(target)? == bytes, "Copy verification failed");
    Ok(())
}

pub fn backup(config: &Path, recovery: &Path) -> anyhow::Result<()> {
    let mut present = Vec::new();
    for name in CONFIGS {
        match fs::metadata(config.join(name)) {
            Ok(m) => {
                anyhow::ensure!(m.is_file(), "Invalid configuration file");
                copy_verified(&config.join(name), &recovery.join(name))?;
                present.push(Entry {
                    name: name.into(),
                    sha256: Some(digest(&recovery.join(name))?),
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                present.push(Entry {
                    name: name.into(),
                    sha256: None,
                });
            }
            Err(e) => return Err(e.into()),
        }
    }
    let mut manifest = fs::File::create(recovery.join("config-manifest.json"))?;
    serde_json::to_writer(&mut manifest, &present)?;
    manifest.sync_all()?;
    Ok(())
}

fn validated_entries(recovery: &Path) -> anyhow::Result<Vec<Entry>> {
    let present: Vec<Entry> =
        serde_json::from_slice(&fs::read(recovery.join("config-manifest.json"))?)?;
    anyhow::ensure!(
        present.len() == CONFIGS.len(),
        "Invalid backup manifest length"
    );
    for name in CONFIGS {
        anyhow::ensure!(
            present.iter().filter(|e| e.name == name).count() == 1,
            "Invalid backup manifest entry"
        );
    }
    for entry in &present {
        if let Some(expected) = &entry.sha256 {
            anyhow::ensure!(
                digest(&recovery.join(&entry.name))? == *expected,
                "Backup integrity failure: {}",
                entry.name
            );
        }
    }
    Ok(present)
}

pub fn validate(recovery: &Path) -> anyhow::Result<()> {
    validated_entries(recovery).map(|_| ())
}

pub fn restore(config: &Path, recovery: &Path) -> anyhow::Result<()> {
    let present = validated_entries(recovery)?;
    fs::create_dir_all(config)?;
    for name in CONFIGS {
        if present.iter().any(|e| e.name == name && e.sha256.is_some()) {
            copy_verified(&recovery.join(name), &config.join(name))?;
        } else {
            match fs::remove_file(config.join(name)) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restores_original_and_absent_files() {
        let c = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        fs::write(c.path().join("settings.json"), b"original").unwrap();
        backup(c.path(), b.path()).unwrap();
        fs::write(c.path().join("settings.json"), b"changed").unwrap();
        fs::write(c.path().join("updates.json"), b"new").unwrap();
        restore(c.path(), b.path()).unwrap();
        assert_eq!(
            fs::read(c.path().join("settings.json")).unwrap(),
            b"original"
        );
        assert!(!c.path().join("updates.json").exists());
    }
    #[test]
    fn missing_backup_does_not_modify_config() {
        let c = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        fs::write(c.path().join("settings.json"), b"original").unwrap();
        backup(c.path(), b.path()).unwrap();
        fs::remove_file(b.path().join("settings.json")).unwrap();
        assert!(restore(c.path(), b.path()).is_err());
        assert_eq!(
            fs::read(c.path().join("settings.json")).unwrap(),
            b"original"
        );
    }
}
