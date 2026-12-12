//! Persistent recovery journal. A marker is never cleared by diagnostics.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    BackupVerified,
    Installing,
    Verifying,
    Recovering,
    RestartPending,
    Completed,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Journal {
    pub schema_version: u32,
    pub previous: String,
    pub target: String,
    pub phase: Phase,
    pub restart_version: Option<String>,
}
impl Journal {
    pub fn new(previous: String, target: String) -> Self {
        Self {
            schema_version: 1,
            previous,
            target,
            phase: Phase::BackupVerified,
            restart_version: None,
        }
    }
    pub fn save(&self, root: &Path) -> anyhow::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.flush()?;
        file.as_file().sync_all()?;
        file.persist(root.join("transaction.json"))?;
        Ok(())
    }
    pub fn load(root: &Path) -> anyhow::Result<Self> {
        use std::io::Read;
        let mut bytes = Vec::new();
        fs::File::open(root.join("transaction.json"))?
            .take(65537)
            .read_to_end(&mut bytes)?;
        anyhow::ensure!(bytes.len() <= 65536, "Journal too large");
        let journal: Self = serde_json::from_slice(&bytes)?;
        anyhow::ensure!(journal.schema_version == 1, "Unsupported journal");
        semver::Version::parse(&journal.previous)?;
        semver::Version::parse(&journal.target)?;
        Ok(journal)
    }
    pub fn set(&mut self, root: &Path, phase: Phase) -> anyhow::Result<()> {
        self.phase = phase;
        self.save(root)
    }
}
// Only accept recovery directories created under the dedicated cache root.
pub fn recovery_root(cache: &Path, marker: &Path) -> anyhow::Result<PathBuf> {
    use std::io::Read;
    let mut text = String::new();
    fs::File::open(marker)?
        .take(32769)
        .read_to_string(&mut text)?;
    anyhow::ensure!(text.len() <= 32768, "Marker too large");
    let root = PathBuf::from(text.trim()).canonicalize()?;
    let parent = cache.join("transactions").canonicalize()?;
    anyhow::ensure!(
        root.parent() == Some(parent.as_path())
            && root
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("recovery-")),
        "Legacy or invalid recovery location; preserve marker and consult logs"
    );
    Ok(root)
}

// Unknown installer status must never authorize a second installer.
pub fn recovery_allowed(phase: Phase) -> bool {
    matches!(
        phase,
        Phase::Verifying | Phase::RestartPending | Phase::Completed
    )
}
pub fn supports_restart(version: &semver::Version) -> bool {
    version >= &semver::Version::parse("0.1.0-alpha.12").expect("constant version")
}
pub fn rollback_allowed(started: bool, exited: bool) -> bool {
    !started || exited
}
pub fn verify_ack(text: &str, pid: u32, version: &semver::Version) -> anyhow::Result<()> {
    anyhow::ensure!(
        text == format!("{pid}:{version}"),
        "Invalid startup acknowledgement"
    );
    Ok(())
}
