#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[path = "../update_security.rs"]
mod update_security;

#[cfg(windows)]
fn run() -> anyhow::Result<()> {
    use semver::Version;
    use sha2::{Digest, Sha256};
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::{io::Read, path::PathBuf, time::Duration};
    #[link(name = "kernel32")]
    unsafe extern "system" {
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
    let raw = unsafe { OpenProcess(0x00100000, 0, pid) };
    anyhow::ensure!(!raw.is_null(), "Cannot open parent process; retry update");
    let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
    std::fs::write(&args[4], b"ready")?;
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
    let setup = work.path().join(&manifest.installer.name);
    let mut input = std::fs::File::open(path)?.take(manifest.installer.size + 1);
    let mut output = std::fs::File::create(&setup)?;
    let count = std::io::copy(&mut input, &mut output)?;
    output.sync_all()?;
    drop(output);
    anyhow::ensure!(count == manifest.installer.size, "Wrong installer size");
    let mut hash = Sha256::new();
    let mut file = std::fs::File::open(&setup)?;
    let mut buffer = [0u8; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    anyhow::ensure!(
        hex::encode(hash.finalize()) == manifest.installer.sha256.to_lowercase(),
        "Wrong installer hash"
    );
    anyhow::ensure!(
        unsafe { WaitForSingleObject(handle.as_raw_handle(), 60000) } == 0,
        "Parent did not exit"
    );
    drop(handle);
    let status = std::process::Command::new(&setup)
        .args([
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/NOCLOSEAPPLICATIONS",
        ])
        .arg(format!("/DIR={}", dir.display()))
        .status()?;
    if !status.success() {
        let _ = std::process::Command::new(dir.join("streamforge.exe")).spawn();
        anyhow::bail!("Installer failed: {status}; reinstall manually if necessary");
    }
    std::thread::sleep(Duration::from_millis(500));
    std::process::Command::new(dir.join("streamforge.exe")).spawn()?;
    Ok(())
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
