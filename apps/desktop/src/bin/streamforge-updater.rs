#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(windows)]
#[path = "../update_guard.rs"]
mod update_guard;
#[cfg(windows)]
#[path = "../update_recovery.rs"]
mod update_recovery;
#[path = "../update_security.rs"]
mod update_security;
#[cfg(windows)]
#[path = "../update_transaction.rs"]
mod update_transaction;
#[cfg(windows)]
#[path = "../updater_diagnostics.rs"]
mod updater_diagnostics;
#[cfg(windows)]
#[path = "../updater_ui.rs"]
mod updater_ui;

#[cfg(windows)]
fn run(state: &mut UpdateState) -> anyhow::Result<()> {
    use semver::Version;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::{io::Read, path::PathBuf, time::Duration};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexW(
            attributes: *mut std::ffi::c_void,
            owner: i32,
            name: *const u16,
        ) -> *mut std::ffi::c_void;
        fn GetLastError() -> u32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut std::ffi::c_void;
        fn WaitForSingleObject(handle: *mut std::ffi::c_void, millis: u32) -> u32;
    }
    state.enter(Stage::Preparing);
    log_event("Starting updater");
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    anyhow::ensure!(args.len() == 5, "Invalid arguments");
    let pid: u32 = args[0].to_string_lossy().parse()?;
    let dir = PathBuf::from(&args[1]).canonicalize()?;
    let expected = PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or_else(|| anyhow::anyhow!("Missing LOCALAPPDATA"))?,
    )
    .join("Programs/StreamForge")
    .canonicalize()?;
    anyhow::ensure!(
        dir == expected && dir.join("unins000.exe").is_file(),
        "Unsupported installation"
    );
    let install_dir = conventional_install_dir(&dir)?;
    log_event(&format!(
        "Installation directory: {}",
        install_dir.display()
    ));
    let path = PathBuf::from(&args[2]);
    let version = Version::parse(&args[3].to_string_lossy())?;
    anyhow::ensure!(
        version > Version::parse(env!("CARGO_PKG_VERSION"))?,
        "Downgrade rejected"
    );
    let mutex_name: Vec<u16> = "Local\\StreamForge.Update.Juanppdev"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mutex = unsafe { CreateMutexW(std::ptr::null_mut(), 0, mutex_name.as_ptr()) };
    let mutex_error = unsafe { GetLastError() };
    anyhow::ensure!(!mutex.is_null(), "Cannot create update mutex");
    let _mutex = unsafe { OwnedHandle::from_raw_handle(mutex) };
    anyhow::ensure!(mutex_error != 183, "Another update is running");
    let raw = unsafe { OpenProcess(0x00100000, 0, pid) };
    anyhow::ensure!(!raw.is_null(), "Cannot open parent process; retry update");
    let handle = unsafe { OwnedHandle::from_raw_handle(raw) };

    let bundle = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Missing bundle"))?;
    let read = |name: &str, max: u64| -> anyhow::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        std::fs::File::open(bundle.join(name))?
            .take(max + 1)
            .read_to_end(&mut bytes)?;
        anyhow::ensure!(bytes.len() as u64 <= max, "Metadata too large");
        Ok(bytes)
    };
    let manifest = update_security::verify_manifest(
        &read("update.json", 65536)?,
        &read("update.json.sig", 64)?,
        &version,
    )?;
    anyhow::ensure!(
        path.file_name() == Some(std::ffi::OsStr::new(&manifest.installer.name)),
        "Wrong installer name"
    );
    let work = tempfile::tempdir()?;
    let setup = update_security::stage_bundle(bundle, &version, work.path())?;
    let paths = streamforge_settings::AppPaths::discover()?;
    let mut gate = Some(update_guard::lock(&paths.cache_dir, "update.lock")?);
    let marker = update_guard::marker(&paths.cache_dir);
    anyhow::ensure!(
        !marker.try_exists()?,
        "Previous incomplete installation requires manual recovery"
    );
    let previous = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let archive = paths.cache_dir.join("recovery-installers");
    std::fs::create_dir_all(&archive)?;
    std::fs::create_dir_all(&paths.logs_dir)?;
    let log_dir = tempfile::Builder::new()
        .prefix("install-")
        .tempdir_in(&paths.logs_dir)?
        .keep();
    let install_log = log_dir.join("update.log");
    let rollback_log = log_dir.join("rollback.log");
    log_event(&format!("Installer logs: {}", log_dir.display()));
    let rollback_work = tempfile::tempdir()?;
    let rollback = update_security::stage_bundle(
        &archive.join(previous.to_string()),
        &previous,
        rollback_work.path(),
    );
    // Missing or invalid recovery media must never be executed.
    let rollback = match rollback {
        Ok(path) => Some(path),
        Err(error) => {
            log_event(&format!("Recovery installer unavailable: {error}"));
            None
        }
    };
    // Reserve backup storage before authorizing closure.
    let transactions = paths.cache_dir.join("transactions");
    std::fs::create_dir_all(&transactions)?;
    let recovery = tempfile::Builder::new()
        .prefix("recovery-")
        .tempdir_in(&transactions)?;
    // Do not authorize closure until the signed installer has been copied and verified.
    let ready = PathBuf::from(&args[4]);
    let commit = ready.with_file_name("commit");
    state.enter(Stage::WaitingForAuthorization);
    std::fs::write(&ready, b"ready")?;
    log_event("READY: signed installer staged");
    let mut authorized = false;
    for _ in 0..600 {
        if commit.is_file() {
            authorized = true;
            break;
        }
        anyhow::ensure!(
            unsafe { WaitForSingleObject(handle.as_raw_handle(), 0) } == 258,
            "Parent exited without authorization"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    anyhow::ensure!(authorized, "Installation was not authorized");
    anyhow::ensure!(
        unsafe { WaitForSingleObject(handle.as_raw_handle(), 60000) } == 0,
        "Parent did not exit"
    );
    drop(handle);
    state.committed = true;
    let mut application_lock = Some(update_guard::lock(&paths.cache_dir, "application.lock")?);
    state.start_ui(version.to_string());
    state.enter(Stage::BackingUp);
    log_event("COMMIT: parent exited");
    let recovery = recovery.keep();
    use update_transaction::{Journal, Phase};
    let mut journal = Journal::new(previous.to_string(), version.to_string());
    let mut installer_started = false;
    let mut installer_exited = false;
    let result = (|| -> anyhow::Result<()> {
        for name in ["streamforge.exe", "streamforge-updater.exe"] {
            std::fs::copy(dir.join(name), recovery.join(name))?;
        }
        anyhow::ensure!(
            ["streamforge.exe", "streamforge-updater.exe"]
                .iter()
                .all(|name| files_equal(&dir.join(name), &recovery.join(name))),
            "Binary backup verification failed"
        );
        update_recovery::backup(&paths.config_dir, &recovery)?;
        std::fs::write(
            recovery.join("previous-version.txt"),
            env!("CARGO_PKG_VERSION"),
        )?;
        journal.save(&recovery)?;
        state.enter(Stage::Installing);
        log_event("Starting update installer");
        {
            use std::io::Write;
            let mut pending = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&marker)?;
            writeln!(pending, "{}", recovery.display())?;
            pending.sync_all()?;
        }
        journal.set(&recovery, Phase::Installing)?;
        let mut installer = installer_command(&setup, &install_dir, &install_log).spawn()?;
        installer_started = true;
        let status = wait_installer(&mut installer)?;
        installer_exited = true;
        anyhow::ensure!(status.success(), "Installer failed: {status}");
        journal.set(&recovery, Phase::Verifying)?;
        state.enter(Stage::Verifying);
        log_event("Installer completed; validating version");
        probe_version(&dir, work.path(), &version)?;
        Ok(())
    })();
    if let Err(error) = result {
        log_event(&format!("Update error: {error:#}"));
        if !update_transaction::rollback_allowed(installer_started, installer_exited) {
            let _ = work.keep();
            let _ = rollback_work.keep();
            anyhow::bail!(
                "Installer exit could not be confirmed; no rollback or restart attempted. Recovery files: {}. Error: {error:#}",
                recovery.display()
            );
        }
        if marker.exists() {
            journal.set(&recovery, Phase::Recovering)?;
        }
        state.enter(Stage::Recovering);
        // Only reuse the previous installation if both binaries still match
        // the pre-installation backups and the version probe succeeds.
        let unchanged = ["streamforge.exe", "streamforge-updater.exe"]
            .iter()
            .all(|name| files_equal(&dir.join(name), &recovery.join(name)));
        let previous_ok = (!installer_started || unchanged)
            && probe_version(&dir, rollback_work.path(), &previous).is_ok();
        let recovered = if previous_ok {
            log_event("Previous binaries unchanged; restarting without reinstalling");
            Ok(())
        } else if installer_started {
            (|| -> anyhow::Result<()> {
                let old_setup =
                    rollback.ok_or_else(|| anyhow::anyhow!("No verified recovery installer"))?;
                log_event("Starting signed recovery installer");
                let mut child =
                    installer_command(&old_setup, &install_dir, &rollback_log).spawn()?;
                let status = match wait_installer(&mut child) {
                    Ok(status) => status,
                    Err(error) => {
                        log_event("Recovery installer exit uncertain; preserving staged files");
                        return Err(error);
                    }
                };
                anyhow::ensure!(status.success(), "Recovery installer failed: {status}");
                probe_version(&dir, rollback_work.path(), &previous)?;
                anyhow::ensure!(
                    ["streamforge.exe", "streamforge-updater.exe"]
                        .iter()
                        .all(|name| files_equal(&dir.join(name), &recovery.join(name))),
                    "Recovered binaries differ from backup"
                );
                Ok(())
            })()
        } else {
            Err(anyhow::anyhow!(
                "Previous installation could not be verified"
            ))
        };
        let recovered = recovered.and_then(|_| {
            if installer_started {
                update_recovery::restore(&paths.config_dir, &recovery)?;
            }
            if marker.exists() {
                confirmed_restart(
                    &dir,
                    &recovery,
                    &marker,
                    &mut journal,
                    &previous,
                    &mut application_lock,
                )?;
                drop(gate.take());
                Ok(())
            } else {
                drop(application_lock.take());
                drop(gate.take());
                restart(&dir)
            }
        });
        if recovered.is_err() {
            let _ = work.keep();
            let _ = rollback_work.keep();
        }
        log_event(&format!("Recovery result: {recovered:?}"));
        state.recovered = recovered.is_ok();
        anyhow::bail!(
            "Update failed: {error}; recovery files: {}",
            recovery.display()
        );
    }
    // Keep authenticated media for recovery from the next update. Never overwrite an existing archive.
    state.enter(Stage::Archiving);
    let destination = archive.join(version.to_string());
    if !destination.exists() {
        let saved = (|| -> anyhow::Result<()> {
            let staging = tempfile::tempdir_in(&archive)?;
            update_security::stage_bundle(work.path(), &version, staging.path())?;
            std::fs::rename(staging.path(), &destination)?;
            Ok(())
        })();
        log_event(&format!("Recovery media archive: {saved:?}"));
    }
    state.enter(Stage::Restarting);
    confirmed_restart(
        &dir,
        &recovery,
        &marker,
        &mut journal,
        &version,
        &mut application_lock,
    )?;
    drop(gate.take());
    if let Some(worker) = ready.parent() {
        if worker.parent() == Some(paths.cache_dir.join("updater-workers").as_path())
            && worker
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("worker-"))
        {
            let _ = std::fs::write(worker.join("completed"), b"completed");
        }
    }
    state.enter(Stage::Completed);
    log_event("Update completed; startup acknowledged");
    log_event(&format!(
        "Completed transaction retained: {}",
        recovery.display()
    ));

    Ok(())
}
#[cfg(windows)]
fn installer_command(
    setup: &std::path::Path,
    dir: &std::path::Path,
    log: &std::path::Path,
) -> std::process::Command {
    let mut command = std::process::Command::new(setup);
    command
        .args([
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/NOCLOSEAPPLICATIONS",
        ])
        .arg(path_argument("/DIR=", dir))
        .arg(path_argument("/LOG=", log));
    command
}

#[cfg(windows)]
fn conventional_install_dir(dir: &std::path::Path) -> anyhow::Result<std::path::PathBuf> {
    use std::path::{Component, Prefix};
    let mut components = dir.components();
    let drive = match components.next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::VerbatimDisk(drive) | Prefix::Disk(drive) => drive,
            _ => anyhow::bail!("Unsupported installation path prefix"),
        },
        _ => anyhow::bail!("Missing installation drive"),
    };
    anyhow::ensure!(
        matches!(components.next(), Some(Component::RootDir)),
        "Installation path must be absolute"
    );
    let mut result = std::path::PathBuf::from(format!("{}:\\", char::from(drive)));
    for component in components {
        match component {
            Component::Normal(name) => result.push(name),
            _ => anyhow::bail!("Invalid installation path component"),
        }
    }
    anyhow::ensure!(result.canonicalize()? == dir, "Installation path changed");
    Ok(result)
}

#[cfg(windows)]
fn path_argument(prefix: &str, path: &std::path::Path) -> std::ffi::OsString {
    let mut argument = std::ffi::OsString::from(prefix);
    argument.push(path.as_os_str());
    argument
}

#[cfg(windows)]
fn files_equal(a: &std::path::Path, b: &std::path::Path) -> bool {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    fn digest(path: &std::path::Path) -> std::io::Result<[u8; 32]> {
        let mut file = std::fs::File::open(path)?;
        let mut hash = Sha256::new();
        let mut buffer = [0; 65536];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
        }
        Ok(hash.finalize().into())
    }
    matches!((digest(a), digest(b)), (Ok(a), Ok(b)) if a == b)
}

#[cfg(windows)]
fn confirmed_restart(
    dir: &std::path::Path,
    recovery: &std::path::Path,
    marker: &std::path::Path,
    journal: &mut update_transaction::Journal,
    version: &semver::Version,
    application_lock: &mut Option<std::fs::File>,
) -> anyhow::Result<()> {
    use update_transaction::Phase;
    if !update_transaction::supports_restart(version) {
        // Legacy application cannot acknowledge startup. Only used after verified recovery.
        journal.restart_version = Some(version.to_string());
        journal.set(recovery, Phase::RestartPending)?;
        std::fs::remove_file(marker)?;
        drop(application_lock.take());
        // Legacy app does not use the update gate. Do not claim acknowledged completion.
        restart(dir)?;
        log_event("Legacy restart requested; startup not acknowledged");
        return Ok(());
    }
    journal.restart_version = Some(version.to_string());
    journal.set(recovery, Phase::RestartPending)?;
    let ack = recovery.join("startup-ack");
    anyhow::ensure!(!ack.exists(), "Unexpected startup acknowledgement");
    drop(application_lock.take());
    let mut child = std::process::Command::new(dir.join("streamforge.exe"))
        .current_dir(dir)
        .arg("--update-restart")
        .arg(recovery)
        .spawn()?;
    for _ in 0..300 {
        anyhow::ensure!(
            child.try_wait()?.is_none(),
            "Application exited before startup acknowledgement"
        );
        if ack.is_file() {
            update_transaction::verify_ack(&std::fs::read_to_string(&ack)?, child.id(), version)?;
            journal.set(recovery, Phase::Completed)?;
            std::fs::remove_file(marker)?;
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // Never terminate an application that might be saving settings.
    anyhow::bail!("Startup acknowledgement timed out; recovery files and marker preserved")
}

#[cfg(windows)]
fn restart(dir: &std::path::Path) -> anyhow::Result<()> {
    std::process::Command::new(dir.join("streamforge.exe"))
        .current_dir(dir)
        .spawn()?;
    Ok(())
}

#[cfg(windows)]
fn probe_version(
    dir: &std::path::Path,
    work: &std::path::Path,
    version: &semver::Version,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        dir.join("streamforge-updater.exe").is_file(),
        "Missing installed updater"
    );
    let probe_dir = tempfile::tempdir_in(work)?;
    let probe = probe_dir.path().join("version.txt");
    let mut child = std::process::Command::new(dir.join("streamforge.exe"))
        .arg("--version-probe")
        .arg(&probe)
        .spawn()?;
    for _ in 0..100 {
        if let Some(status) = child.try_wait()? {
            anyhow::ensure!(status.success(), "Version probe failed");
            anyhow::ensure!(
                std::fs::read_to_string(&probe)? == version.to_string(),
                "Installed version mismatch"
            );
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
    anyhow::bail!("Version probe timed out")
}

#[cfg(windows)]
fn log_event(message: &str) {
    use std::io::Write;
    if let Ok(paths) = streamforge_settings::AppPaths::discover() {
        let _ = std::fs::create_dir_all(&paths.logs_dir);
        if let Ok(mut log) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(paths.logs_dir.join("updater.log"))
        {
            let _ = writeln!(log, "{:?}: {message}", std::time::SystemTime::now());
        }
    }
}

#[cfg(windows)]
#[derive(Debug, Clone, Copy)]
enum Stage {
    Preparing,
    WaitingForAuthorization,
    BackingUp,
    Installing,
    Verifying,
    Archiving,
    Recovering,
    Restarting,
    Completed,
    Failed,
}

#[cfg(windows)]
#[derive(Default)]
struct UpdateState {
    committed: bool,
    recovered: bool,
    ui: Option<updater_ui::Ui>,
}

#[cfg(windows)]
impl UpdateState {
    fn start_ui(&mut self, version: String) {
        match updater_ui::Ui::start(version) {
            Ok(ui) => self.ui = Some(ui),
            Err(error) => log_event(&format!("Updater UI unavailable: {error}")),
        }
    }
    fn enter(&mut self, stage: Stage) {
        log_event(&format!("STATE: {stage:?}"));
        if let Some(ui) = &self.ui {
            ui.stage(stage);
        }
    }
    fn finish_ui(&mut self) {
        if let Some(ui) = self.ui.take() {
            ui.finish();
        }
    }
}

#[cfg(windows)]
fn wait_installer(child: &mut std::process::Child) -> anyhow::Result<std::process::ExitStatus> {
    use std::time::{Duration, Instant};
    let start = Instant::now();
    let mut next_warning = Duration::from_secs(120);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if start.elapsed() >= next_warning {
            log_event(&format!(
                "Installer still running after {} seconds; waiting safely",
                start.elapsed().as_secs()
            ));
            next_warning += Duration::from_secs(120);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(windows)]
fn show_failure(message: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            hwnd: *mut std::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            flags: u32,
        ) -> i32;
    }
    let text: Vec<u16> = message
        .replace('\0', " ")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let caption: Vec<u16> = "StreamForge Updater"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            0x10 | 0x10000,
        );
    }
}

fn main() {
    #[cfg(windows)]
    {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        if args.len() == 1 && args[0] == "--recover" {
            match manual_recovery() {
                Ok(()) => return,
                Err(error) => {
                    show_failure(&format!(
                        "Recovery stopped: {error:#}\nPreserve all recovery files."
                    ));
                    std::process::exit(1);
                }
            }
        }
        if args.len() == 2 && args[0] == "--recovery-status" {
            let result = recovery_status(std::path::Path::new(&args[1]));
            if let Err(error) = result {
                show_failure(&format!("Recovery status failed: {error:#}"));
                std::process::exit(2);
            }
            return;
        }
        if args.len() == 2 && args[0] == "--self-test" {
            let code = match updater_diagnostics::run(std::path::Path::new(&args[1])) {
                Ok(true) => 0,
                Ok(false) => 1,
                Err(error) => {
                    show_failure(&format!("Diagnostic report failed: {error:#}"));
                    2
                }
            };
            std::process::exit(code);
        }
        if args.len() == 1
            && (args[0] == "--preview-ui"
                || args[0] == "--preview-ui-error"
                || args[0] == "--preview-ui-recovery")
        {
            let mut state = UpdateState::default();
            state.start_ui("0.1.0-alpha.12 (preview)".into());
            let stages = if args[0] == "--preview-ui-error" {
                vec![
                    Stage::Preparing,
                    Stage::BackingUp,
                    Stage::Installing,
                    Stage::Failed,
                ]
            } else if args[0] == "--preview-ui-recovery" {
                vec![
                    Stage::Preparing,
                    Stage::BackingUp,
                    Stage::Installing,
                    Stage::Recovering,
                    Stage::Failed,
                ]
            } else {
                vec![
                    Stage::Preparing,
                    Stage::WaitingForAuthorization,
                    Stage::BackingUp,
                    Stage::Installing,
                    Stage::Verifying,
                    Stage::Archiving,
                    Stage::Restarting,
                    Stage::Completed,
                ]
            };
            for stage in stages {
                if let Some(ui) = &state.ui {
                    ui.stage(stage);
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
            state.finish_ui();
            return;
        }
        let mut state = UpdateState::default();
        let result = run(&mut state);
        if let Ok(paths) = streamforge_settings::AppPaths::discover() {
            use std::io::Write;
            let _ = std::fs::create_dir_all(&paths.logs_dir);
            if let Ok(mut log) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(paths.logs_dir.join("updater.log"))
            {
                let _ = writeln!(log, "{:?}: {:?}", std::time::SystemTime::now(), result);
            }
        }
        if let Err(error) = result {
            state.enter(Stage::Failed);
            state.finish_ui();
            if state.committed {
                show_failure(&format!(
                    "{}\n\n{error:#}\n\nSee updater.log for details.",
                    if state.recovered {
                        "Previous version recovery completed or restart requested."
                    } else {
                        "Automatic update did not complete."
                    }
                ));
            }
            std::process::exit(1);
        }
        if state.ui.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(1200));
        }
        state.finish_ui();
    }
}

#[cfg(windows)]
fn recovery_status(report: &std::path::Path) -> anyhow::Result<()> {
    let paths = streamforge_settings::AppPaths::discover()?;
    let marker = update_guard::marker(&paths.cache_dir);
    let data = match std::fs::symlink_metadata(&marker) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            serde_json::json!({"incomplete":false})
        }
        Err(e) => return Err(e.into()),
        Ok(_) => match update_transaction::recovery_root(&paths.cache_dir, &marker)
            .and_then(|root| Ok((update_transaction::Journal::load(&root)?, root)))
        {
            Ok((journal, root)) => {
                serde_json::json!({"incomplete":true,"journal":journal,"recovery_directory":root,"action":"Preserve files; do not remove marker or run installer while process status is unknown"})
            }
            Err(e) => {
                serde_json::json!({"incomplete":true,"error":format!("{e:#}"),"action":"Preserve marker and consult updater.log"})
            }
        },
    };
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(report)?;
    serde_json::to_writer_pretty(&mut file, &data)?;
    file.sync_all()?;
    Ok(())
}

// Only recover phases that prove the original installer exited. Unknown states
// require external investigation; no override is provided.
#[cfg(windows)]
fn manual_recovery() -> anyhow::Result<()> {
    use update_transaction::{Journal, Phase};
    let paths = streamforge_settings::AppPaths::discover()?;
    let _gate = update_guard::lock(&paths.cache_dir, "update.lock")?;
    let mut app_lock = Some(update_guard::lock(&paths.cache_dir, "application.lock")?);
    let marker = update_guard::marker(&paths.cache_dir);
    let root = update_transaction::recovery_root(&paths.cache_dir, &marker)?;
    let mut journal = Journal::load(&root)?;
    anyhow::ensure!(
        update_transaction::recovery_allowed(journal.phase),
        "Installer exit is not proven by this journal; manual investigation required"
    );
    let previous = semver::Version::parse(&journal.previous)?;
    anyhow::ensure!(
        update_transaction::supports_restart(&previous),
        "Legacy recovery requires the official installer and supervised recovery; automatic manual recovery refused"
    );
    let dir = std::path::PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or_else(|| anyhow::anyhow!("Missing LOCALAPPDATA"))?,
    )
    .join("Programs/StreamForge")
    .canonicalize()?;
    anyhow::ensure!(
        dir.join("unins000.exe").is_file(),
        "Unsupported installation"
    );
    let install_dir = conventional_install_dir(&dir)?;
    // Do not touch the live installation until all backups and signed media validate.
    update_recovery::validate(&root)?;
    for name in ["streamforge.exe", "streamforge-updater.exe"] {
        anyhow::ensure!(root.join(name).is_file(), "Missing binary backup: {name}");
    }
    let work = tempfile::tempdir()?;
    let setup = update_security::stage_bundle(
        &paths
            .cache_dir
            .join("recovery-installers")
            .join(previous.to_string()),
        &previous,
        work.path(),
    )?;
    let confirmed = rfd::MessageDialog::new().set_title("StreamForge Recovery")
        .set_description(format!("Restore signed version {previous} and the saved configuration? Changes since the backup will be replaced. Close all legacy StreamForge instances first.")).set_buttons(rfd::MessageButtons::YesNo).show();
    if confirmed != rfd::MessageDialogResult::Yes {
        return Ok(());
    }
    let log_dir = tempfile::Builder::new()
        .prefix("manual-recovery-")
        .tempdir_in(&paths.logs_dir)?
        .keep();
    // Preserve current settings separately, including changes made after a failed restart.
    update_recovery::backup(&paths.config_dir, &log_dir)?;
    journal.set(&root, Phase::Recovering)?;
    let result = (|| -> anyhow::Result<()> {
        let mut child =
            installer_command(&setup, &install_dir, &log_dir.join("rollback.log")).spawn()?;
        anyhow::ensure!(
            wait_installer(&mut child)?.success(),
            "Recovery installer failed"
        );
        probe_version(&dir, work.path(), &previous)?;
        anyhow::ensure!(
            ["streamforge.exe", "streamforge-updater.exe"]
                .iter()
                .all(|name| files_equal(&dir.join(name), &root.join(name))),
            "Recovered binaries differ from backup"
        );
        update_recovery::restore(&paths.config_dir, &root)?;
        // A previous failed restart may have left an acknowledgement. Archive it.
        let ack = root.join("startup-ack");
        if ack.try_exists()? {
            std::fs::rename(&ack, log_dir.join("previous-startup-ack"))?;
        }
        confirmed_restart(&dir, &root, &marker, &mut journal, &previous, &mut app_lock)
    })();
    if result.is_err() {
        let _ = work.keep();
    }
    result
}
