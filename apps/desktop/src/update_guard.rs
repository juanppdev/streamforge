//! Windows process coordination. Locks are released by the OS on process exit.
use std::os::windows::fs::OpenOptionsExt;
use std::{
    fs::{File, OpenOptions},
    path::Path,
};

pub fn lock(root: &Path, name: &str) -> anyhow::Result<File> {
    std::fs::create_dir_all(root)?;
    Ok(OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(root.join(name))?)
}

pub fn marker(root: &Path) -> std::path::PathBuf {
    root.join("installation-incomplete")
}

pub fn startup(root: &Path) -> anyhow::Result<File> {
    let _gate = lock(root, "update.lock")?;
    anyhow::ensure!(
        !marker(root).try_exists()?,
        "An incomplete update requires recovery; see updater.log"
    );
    let app = lock(root, "application.lock")?;
    cleanup(root);
    Ok(app)
}

// Only remove explicitly completed workers, never unknown or failed transactions.
fn cleanup(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root.join("updater-workers")) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_name().to_string_lossy().starts_with("worker-") {
            continue;
        }
        if !entry
            .file_type()
            .is_ok_and(|t| t.is_dir() && !t.is_symlink())
        {
            continue;
        }
        let done = path.join("completed");
        if std::fs::symlink_metadata(&done).is_ok_and(|m| {
            m.is_file()
                && m.modified()
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age.as_secs() > 86400)
        }) {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}
