//! Isolated diagnostics. Never invoke the installer or discover production paths.
use super::{update_guard, update_recovery};
use std::{fs, path::Path, time::Instant};

fn configuration(corrupt: bool, missing: bool) -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let config = root.path().join("config");
    let backup = root.path().join("backup");
    fs::create_dir(&config)?;
    fs::create_dir(&backup)?;
    fs::write(config.join("settings.json"), b"original")?;
    fs::write(config.join("settings.backup.json"), b"second")?;
    update_recovery::backup(&config, &backup)?;
    fs::write(config.join("settings.json"), b"changed")?;
    fs::write(config.join("updates.json"), b"new")?;
    if corrupt {
        fs::write(backup.join("settings.backup.json"), b"corrupt")?;
    }
    if missing {
        fs::remove_file(backup.join("settings.backup.json"))?;
    }
    let result = update_recovery::restore(&config, &backup);
    if corrupt || missing {
        anyhow::ensure!(result.is_err(), "Invalid backup accepted");
        anyhow::ensure!(
            fs::read(config.join("settings.json"))? == b"changed",
            "Configuration modified before validation"
        );
        anyhow::ensure!(
            fs::read(config.join("updates.json"))? == b"new",
            "Unexpected deletion"
        );
    } else {
        result?;
        anyhow::ensure!(
            fs::read(config.join("settings.json"))? == b"original",
            "Restore mismatch"
        );
        anyhow::ensure!(
            !config.join("updates.json").exists(),
            "Absent file not restored"
        );
    }
    Ok(())
}
fn locks() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let first = update_guard::startup(root.path())?;
    anyhow::ensure!(
        update_guard::startup(root.path()).is_err(),
        "Duplicate startup accepted"
    );
    drop(first);
    let second = update_guard::startup(root.path())?;
    drop(second);
    let gate = update_guard::lock(root.path(), "update.lock")?;
    anyhow::ensure!(
        update_guard::startup(root.path()).is_err(),
        "Startup during update accepted"
    );
    drop(gate);
    Ok(())
}
fn interrupted() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let marker = update_guard::marker(root.path());
    fs::write(&marker, b"simulated incomplete transaction")?;
    anyhow::ensure!(
        update_guard::startup(root.path()).is_err(),
        "Incomplete installation accepted"
    );
    anyhow::ensure!(marker.is_file(), "Marker removed");
    Ok(())
}
pub(super) fn run(report: &Path) -> anyhow::Result<bool> {
    let cases: [(&str, fn() -> anyhow::Result<()>); 5] = [
        ("configuration_restore", || configuration(false, false)),
        ("corrupt_backup", || configuration(true, false)),
        ("missing_backup", || configuration(false, true)),
        ("exclusive_locks", locks),
        ("incomplete_marker", interrupted),
    ];
    let mut tests = Vec::new();
    let mut passed = 0;
    for (name, test) in cases {
        let start = Instant::now();
        let result = test();
        if result.is_ok() {
            passed += 1;
        }
        tests.push(serde_json::json!({"id":name,"passed":result.is_ok(),"duration_ms":start.elapsed().as_millis() as u64,"error":result.err().map(|e|format!("{e:#}"))}));
    }
    let total = tests.len();
    let data = serde_json::json!({"schema_version":1,"version":env!("CARGO_PKG_VERSION"),"mode":"isolated-self-test","summary":{"total":total,"passed":passed,"failed":total-passed},"tests":tests});
    // Never overwrite an existing report or other user file.
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(report)?;
    serde_json::to_writer_pretty(&mut file, &data)?;
    file.sync_all()?;
    Ok(passed == total)
}
