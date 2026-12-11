#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[path = "../update_security.rs"]
mod update_security;

#[cfg(windows)]
fn run() -> anyhow::Result<()> {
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
    let previous = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let archive = paths.cache_dir.join("recovery-installers");
    std::fs::create_dir_all(&archive)?;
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
    // Do not authorize closure until the signed installer has been copied and verified.
    let ready = PathBuf::from(&args[4]);
    let commit = ready.with_file_name("commit");
    std::fs::write(&ready, b"ready")?;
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
    let recovery = tempfile::Builder::new()
        .prefix("recovery-")
        .tempdir_in(bundle)?
        .keep();
    let mut installer_started = false;
    let result = (|| -> anyhow::Result<()> {
        for name in ["streamforge.exe", "streamforge-updater.exe"] {
            std::fs::copy(dir.join(name), recovery.join(name))?;
        }
        for name in ["settings.json", "settings.backup.json", "updates.json"] {
            let source = paths.config_dir.join(name);
            if source.is_file() {
                std::fs::copy(source, recovery.join(name))?;
            }
        }
        std::fs::write(
            recovery.join("previous-version.txt"),
            env!("CARGO_PKG_VERSION"),
        )?;
        let mut installer = installer_command(&setup, &dir).spawn()?;
        installer_started = true;
        let status = installer.wait()?;
        anyhow::ensure!(status.success(), "Installer failed: {status}");
        probe_version(&dir, work.path(), &version)?;
        Ok(())
    })();
    if let Err(error) = result {
        if !installer_started {
            let _ = std::process::Command::new(dir.join("streamforge.exe")).spawn();
        }
        if installer_started {
            if let Some(old_setup) = rollback {
                let recovered = (|| -> anyhow::Result<()> {
                    let status = installer_command(&old_setup, &dir).status()?;
                    anyhow::ensure!(status.success(), "Recovery installer failed: {status}");
                    probe_version(&dir, rollback_work.path(), &previous)?;
                    std::process::Command::new(dir.join("streamforge.exe")).spawn()?;
                    Ok(())
                })();
                log_event(&format!("Recovery result: {recovered:?}"));
            }
        }
        anyhow::bail!(
            "Update failed: {error}; recovery files: {}",
            recovery.display()
        );
    }
    // Keep authenticated media for recovery from the next update. Never overwrite an existing archive.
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
    std::process::Command::new(dir.join("streamforge.exe")).spawn()?;
    let _ = std::fs::remove_dir_all(&recovery);

    Ok(())
}
#[cfg(windows)]
fn installer_command(setup: &std::path::Path, dir: &std::path::Path) -> std::process::Command {
    let mut command = std::process::Command::new(setup);
    command
        .args([
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/NOCLOSEAPPLICATIONS",
        ])
        .arg(format!("/DIR={}", dir.display()));
    command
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
    let probe = work.join("version.txt");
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

fn main() {
    #[cfg(windows)]
    {
        let result = run();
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
        if result.is_err() {
            std::process::exit(1);
        }
    }
}
