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
    verify_with_key(bytes, signature, version, &VerifyingKey::from_bytes(&key)?)
}

fn verify_with_key(
    bytes: &[u8],
    signature: &[u8],
    version: &Version,
    key: &VerifyingKey,
) -> anyhow::Result<Manifest> {
    key.verify_strict(bytes, &Signature::from_slice(signature)?)?;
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
    // The detached worker must carry the app-local CRT too. Older installations
    // may use the system runtime, so absent libraries are allowed for migration.
    for name in [
        "concrt140.dll",
        "msvcp140.dll",
        "msvcp140_1.dll",
        "msvcp140_2.dll",
        "msvcp140_atomic_wait.dll",
        "msvcp140_codecvt_ids.dll",
        "vccorlib140.dll",
        "vcruntime140.dll",
        "vcruntime140_1.dll",
        "vcruntime140_threads.dll",
    ] {
        let source = dir.join(name);
        match std::fs::symlink_metadata(&source) {
            Ok(metadata) => {
                anyhow::ensure!(metadata.is_file(), "Invalid runtime library: {name}");
                std::fs::copy(source, work.path().join(name))?;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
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
        if let Some(status) = prepared.child.try_wait()? {
            anyhow::bail!("Updater failed to initialize ({status}); see updater.log");
        }
        if ready.is_file() {
            return Ok(prepared);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    anyhow::bail!("Updater preparation timed out")
}

// Copy only the authenticated installer into a private staging directory.
#[cfg(windows)]
pub fn stage_bundle(
    bundle: &std::path::Path,
    version: &Version,
    target: &std::path::Path,
) -> anyhow::Result<std::path::PathBuf> {
    use std::io::Read;
    let read = |name: &str, max: u64| -> anyhow::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        std::fs::File::open(bundle.join(name))?
            .take(max + 1)
            .read_to_end(&mut bytes)?;
        anyhow::ensure!(bytes.len() as u64 <= max, "Metadata too large");
        Ok(bytes)
    };
    let bytes = read("update.json", 65536)?;
    let signature = read("update.json.sig", 64)?;
    let manifest = verify_manifest(&bytes, &signature, version)?;
    let path = copy_installer(bundle, target, &manifest.installer)?;
    std::fs::write(target.join("update.json"), bytes)?;
    std::fs::write(target.join("update.json.sig"), signature)?;
    Ok(path)
}

#[cfg(windows)]
pub(crate) fn copy_installer(
    bundle: &std::path::Path,
    target: &std::path::Path,
    installer: &Installer,
) -> anyhow::Result<std::path::PathBuf> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let path = target.join(&installer.name);
    let mut input = std::fs::File::open(bundle.join(&installer.name))?.take(installer.size + 1);
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    let size = std::io::copy(&mut input, &mut output)?;
    output.sync_all()?;
    drop(output);
    anyhow::ensure!(size == installer.size, "Wrong installer size");
    let mut hash = Sha256::new();
    let mut file = std::fs::File::open(&path)?;
    let mut buffer = [0u8; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    anyhow::ensure!(
        hex::encode(hash.finalize()) == installer.sha256.to_lowercase(),
        "Wrong installer hash"
    );
    Ok(path)
}

#[cfg(test)]
mod security_tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    #[test]
    fn signed_manifest_rejects_tampering_and_wrong_version() {
        let key = SigningKey::from_bytes(&[42; 32]);
        let version = Version::parse("0.1.0-alpha.8").unwrap();
        let name = format!("StreamForge-Setup-{version}-x64.exe");
        let bytes = serde_json::to_vec(&serde_json::json!({"schema_version":1,"version":version.to_string(),"platform":"windows","arch":"x64","installer":{"name":name,"sha256":"00".repeat(32),"size":1,"url":format!("{RELEASES}/download/v{version}/{name}")}})).unwrap();
        let sig = key.sign(&bytes).to_bytes();
        assert!(verify_with_key(&bytes, &sig, &version, &key.verifying_key()).is_ok());
        let mut altered = bytes.clone();
        altered.push(b' ');
        assert!(verify_with_key(&altered, &sig, &version, &key.verifying_key()).is_err());
        assert!(
            verify_with_key(
                &bytes,
                &sig,
                &Version::parse("0.1.0-alpha.9").unwrap(),
                &key.verifying_key()
            )
            .is_err()
        );
        assert!(verify_with_key(&bytes, &[0; 64], &version, &key.verifying_key()).is_err());
    }
}
