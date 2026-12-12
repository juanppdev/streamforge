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
fn journal_roundtrip() -> anyhow::Result<()> {
    use super::update_transaction::{Journal, Phase};
    let root = tempfile::tempdir()?;
    let mut journal = Journal::new("0.1.0-alpha.11".into(), "0.1.0-alpha.12".into());
    journal.save(root.path())?;
    journal.set(root.path(), Phase::Installing)?;
    anyhow::ensure!(
        Journal::load(root.path())?.phase == Phase::Installing,
        "Journal phase lost"
    );
    journal.set(root.path(), Phase::Recovering)?;
    anyhow::ensure!(
        Journal::load(root.path())?.phase == Phase::Recovering,
        "Recovery phase lost"
    );
    Ok(())
}
fn journal_interrupted() -> anyhow::Result<()> {
    use super::update_transaction::{Journal, Phase, recovery_root};
    let cache = tempfile::tempdir()?;
    let root = cache.path().join("transactions/recovery-test");
    fs::create_dir_all(&root)?;
    let marker = update_guard::marker(cache.path());
    fs::write(&marker, root.to_string_lossy().as_bytes())?;
    let mut journal = Journal::new("0.1.0-alpha.11".into(), "0.1.0-alpha.12".into());
    journal.set(&root, Phase::Installing)?;
    anyhow::ensure!(
        Journal::load(&recovery_root(cache.path(), &marker)?)?.phase == Phase::Installing,
        "Interrupted phase not detected"
    );
    anyhow::ensure!(
        update_guard::startup(cache.path()).is_err(),
        "Interrupted startup accepted"
    );
    fs::write(root.join("transaction.json"), b"invalid")?;
    anyhow::ensure!(
        Journal::load(&root).is_err() && marker.exists(),
        "Corrupt journal accepted or marker removed"
    );
    Ok(())
}
fn invalid_signature() -> anyhow::Result<()> {
    let version = semver::Version::parse("0.1.0-alpha.12")?;
    anyhow::ensure!(
        super::update_security::verify_manifest(b"{}", &[0; 64], &version).is_err(),
        "Invalid signature accepted"
    );
    Ok(())
}
pub(super) fn run(report: &Path) -> anyhow::Result<bool> {
    let cases: [(&str, fn() -> anyhow::Result<()>); 8] = [
        ("configuration_restore", || configuration(false, false)),
        ("corrupt_backup", || configuration(true, false)),
        ("missing_backup", || configuration(false, true)),
        ("exclusive_locks", locks),
        ("incomplete_marker", interrupted),
        ("journal_roundtrip", journal_roundtrip),
        ("journal_interrupted", journal_interrupted),
        ("invalid_signature", invalid_signature),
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
