use ed25519_dalek::{Signature, VerifyingKey};
use semver::Version;
use serde::Deserialize;
const RELEASES: &str = "https://github.com/juanppdev/streamforge/releases";
const PUBLIC_KEY: &str = include_str!("../../../assets/update-public-key.hex");
const MAX_INSTALLER: u64 = 512 * 1024 * 1024;

#[derive(Deserialize)]
pub struct Manifest {
    schema_version: u32,
    version: String,
    platform: String,
    arch: String,
    pub installer: Installer,
}
#[derive(Deserialize)]
pub struct Installer {
    pub name: String,
    pub sha256: String,
    pub size: u64,
    pub url: String,
}

pub fn verify_manifest(
    bytes: &[u8],
    signature: &[u8],
    version: &Version,
) -> anyhow::Result<Manifest> {
    let key: [u8; 32] = hex::decode(PUBLIC_KEY.trim())?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Update public key is not configured"))?;
    VerifyingKey::from_bytes(&key)?.verify_strict(bytes, &Signature::from_slice(signature)?)?;
    let m: Manifest = serde_json::from_slice(bytes)?;
    let name = format!("StreamForge-Setup-{version}-x64.exe");
    anyhow::ensure!(
        m.schema_version == 1
            && m.version == version.to_string()
            && m.platform == "windows"
            && m.arch == "x64",
        "Invalid update metadata"
    );
    anyhow::ensure!(
        m.installer.name == name
            && m.installer.url == format!("{RELEASES}/download/v{version}/{name}"),
        "Invalid installer URL"
    );
    anyhow::ensure!(
        m.installer.size > 0
            && m.installer.size <= MAX_INSTALLER
            && hex::decode(&m.installer.sha256)?.len() == 32,
        "Invalid installer size or hash"
    );
    Ok(m)
}

pub fn installed_dir() -> anyhow::Result<std::path::PathBuf> {
    anyhow::ensure!(
        cfg!(all(target_os = "windows", target_arch = "x86_64")),
        "Windows x64 only"
    );
    let exe = std::env::current_exe()?.canonicalize()?;
    let dir = exe
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Missing executable directory"))?;
    let expected = std::path::PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or_else(|| anyhow::anyhow!("Missing LOCALAPPDATA"))?,
    )
    .join("Programs")
    .join("StreamForge")
    .canonicalize()?;
    anyhow::ensure!(
        dir == expected
            && dir.join("unins000.exe").is_file()
            && dir.join("streamforge-updater.exe").is_file(),
        "Only default installed copy supported"
    );
    Ok(dir.to_owned())
}

// Own the helper until the UI explicitly authorizes installation.
pub struct PreparedUpdate {
    child: std::process::Child,
    work: Option<tempfile::TempDir>,
}
impl PreparedUpdate {
    pub fn commit(mut self) -> anyhow::Result<()> {
        let work = self
            .work
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Missing handshake directory"))?;
        anyhow::ensure!(
            self.child.try_wait()?.is_none(),
            "Updater exited before authorization"
        );
        std::fs::write(work.path().join("commit"), b"commit")?;
        if let Some(work) = self.work.take() {
            let _ = work.keep();
        }
        Ok(())
    }
}
impl Drop for PreparedUpdate {
    fn drop(&mut self) {
        if self.work.is_some() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

pub fn launch(path: &std::path::Path, version: &Version) -> anyhow::Result<PreparedUpdate> {
    let dir = installed_dir()?;
    let paths = streamforge_settings::AppPaths::discover()?;
    let root = paths.cache_dir.join("updater-workers");
    std::fs::create_dir_all(&root)?;
    let work = tempfile::Builder::new()
        .prefix("worker-")
        .tempdir_in(root)?;
    let helper = work.path().join("streamforge-updater.exe");
    std::fs::copy(dir.join("streamforge-updater.exe"), &helper)?;
    let ready = work.path().join("ready");
    let child = std::process::Command::new(helper)
        .arg(std::process::id().to_string())
        .arg(dir)
        .arg(path)
        .arg(version.to_string())
        .arg(&ready)
        .spawn()?;
    let mut prepared = PreparedUpdate {
        child,
        work: Some(work),
    };
    for _ in 0..1200 {
        if prepared.child.try_wait()?.is_some() {
            anyhow::bail!("Updater failed to initialize; see updater.log");
        }
        if ready.is_file() {
            return Ok(prepared);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    anyhow::bail!("Updater preparation timed out")
}
