use egui::{Context, Ui};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};
use std::{
    sync::mpsc::{self, Receiver},
    time::Duration,
};

const API: &str = "https://api.github.com/repos/juanppdev/streamforge/releases";
const RELEASES: &str = "https://github.com/juanppdev/streamforge/releases";

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
enum Channel {
    #[default]
    Alpha,
    Beta,
    Stable,
}

impl Channel {
    fn accepts(self, version: &Version) -> bool {
        let pre = version.pre.as_str();
        pre.is_empty()
            || match self {
                Self::Alpha => {
                    pre.starts_with("alpha.") || pre.starts_with("beta.") || pre.starts_with("rc.")
                }
                Self::Beta => pre.starts_with("beta.") || pre.starts_with("rc."),
                Self::Stable => false,
            }
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

fn select_release(releases: Vec<Release>, current: &Version, channel: Channel) -> Option<Version> {
    releases
        .into_iter()
        .filter_map(|release| {
            if release.draft {
                return None;
            }
            let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
            if release.prerelease == version.pre.is_empty()
                || !channel.accepts(&version)
                || &version <= current
            {
                return None;
            }
            let installer = format!("StreamForge-Setup-{version}-x64.exe");
            if !release.assets.iter().any(|a| a.name == installer) {
                return None;
            }
            Some(version)
        })
        .max()
}

fn check(channel: Channel) -> anyhow::Result<Option<Version>> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(concat!("StreamForge/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let current = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let mut best = None;
    for page in 1..=5 {
        let response = client
            .get(API)
            .query(&[("per_page", 100), ("page", page)])
            .send()?
            .error_for_status()?;
        let mut bytes = Vec::new();
        response.take(8 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
        anyhow::ensure!(bytes.len() <= 8 * 1024 * 1024, "Release response too large");
        let releases: Vec<Release> = serde_json::from_slice(&bytes)?;
        let last = releases.len() < 100;
        best = best.max(select_release(releases, &current, channel));
        if last {
            return Ok(best);
        }
    }
    anyhow::bail!("Release history exceeds search limit")
}

use crate::update_security::verify_manifest;

fn download(
    version: Version,
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicU64>,
) -> anyhow::Result<PathBuf> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("StreamForge updater")
        .timeout(Duration::from_secs(300))
        .connect_timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let u = attempt.url();
            if attempt.previous().len() >= 5
                || u.scheme() != "https"
                || !matches!(
                    u.host_str(),
                    Some(
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                    )
                )
            {
                attempt.error("Unexpected redirect")
            } else {
                attempt.follow()
            }
        }))
        .build()?;
    let base = format!("{RELEASES}/download/v{version}");
    let fetch = |name: &str, max: u64| -> anyhow::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        client
            .get(format!("{base}/{name}"))
            .send()?
            .error_for_status()?
            .take(max + 1)
            .read_to_end(&mut bytes)?;
        anyhow::ensure!(bytes.len() as u64 <= max, "Metadata too large");
        Ok(bytes)
    };
    let bytes = fetch("update.json", 65536)?;
    let sig = fetch("update.json.sig", 64)?;
    let m = verify_manifest(&bytes, &sig, &version)?;
    let dir = streamforge_settings::AppPaths::discover()?
        .cache_dir
        .join("updates");
    std::fs::create_dir_all(&dir)?;
    let bundle = tempfile::tempdir_in(&dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(bundle.path())?;
    let mut response = client.get(&m.installer.url).send()?.error_for_status()?;
    let mut hash = Sha256::new();
    let mut count = 0u64;
    let mut buffer = [0u8; 65536];
    loop {
        anyhow::ensure!(!cancel.load(Ordering::Relaxed), "Download cancelled");
        let n = response.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        anyhow::ensure!(count <= m.installer.size, "Installer exceeds signed size");
        temp.write_all(&buffer[..n])?;
        hash.update(&buffer[..n]);
        progress.store(count * 100 / m.installer.size, Ordering::Relaxed);
    }
    anyhow::ensure!(!cancel.load(Ordering::Relaxed), "Download cancelled");
    anyhow::ensure!(
        count == m.installer.size
            && hex::encode(hash.finalize()) == m.installer.sha256.to_lowercase(),
        "Installer integrity check failed"
    );
    temp.as_file().sync_all()?;
    let path = bundle.path().join(m.installer.name);
    temp.persist(&path)?;
    std::fs::write(bundle.path().join("update.json"), bytes)?;
    std::fs::write(bundle.path().join("update.json.sig"), sig)?;
    let _ = bundle.keep();
    Ok(path)
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    channel: Channel,
    auto_check: bool,
    auto_download: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            channel: Channel::Alpha,
            auto_check: true,
            auto_download: false,
        }
    }
}
fn prefs_path() -> anyhow::Result<PathBuf> {
    Ok(streamforge_settings::AppPaths::discover()?
        .config_dir
        .join("updates.json"))
}
fn save_prefs(p: Preferences) -> anyhow::Result<()> {
    let path = prefs_path()?;
    let mut temp = tempfile::NamedTempFile::new_in(
        path.parent()
            .ok_or_else(|| anyhow::anyhow!("Invalid preferences path"))?,
    )?;
    serde_json::to_writer(&mut temp, &p)?;
    temp.as_file().sync_all()?;
    temp.persist(path)?;
    Ok(())
}

#[derive(Default)]
pub struct UpdatesScreen {
    prefs: Preferences,
    pub install_requested: bool,
    confirm_install: bool,
    install_rx: Option<Receiver<Result<crate::update_security::PreparedUpdate, String>>>,
    pub install_allowed: bool,
    pub install_error: Option<String>,
    started: bool,
    download_rx: Option<Receiver<Result<PathBuf, String>>>,
    downloaded: Option<Result<PathBuf, String>>,
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicU64>,
    preference_error: Option<String>,
    receiver: Option<Receiver<Result<Option<Version>, String>>>,
    result: Option<Result<Option<Version>, String>>,
}

impl UpdatesScreen {
    fn start_check(&mut self, ctx: &Context) {
        let (tx, rx) = mpsc::channel();
        let channel = self.prefs.channel;
        let ctx = ctx.clone();
        self.result = None;
        self.downloaded = None;
        self.confirm_install = false;
        match std::thread::Builder::new()
            .name("update-check".into())
            .spawn(move || {
                let _ = tx.send(check(channel).map_err(|e| e.to_string()));
                ctx.request_repaint();
            }) {
            Ok(_) => self.receiver = Some(rx),
            Err(e) => self.result = Some(Err(e.to_string())),
        }
    }
    fn start_download(&mut self, version: Version, ctx: &Context) {
        let (tx, rx) = mpsc::channel();
        self.cancel = Arc::new(AtomicBool::new(false));
        self.progress = Arc::new(AtomicU64::new(0));
        let cancel = self.cancel.clone();
        let progress = self.progress.clone();
        let ctx = ctx.clone();
        self.downloaded = None;
        self.confirm_install = false;
        match std::thread::Builder::new()
            .name("update-download".into())
            .spawn(move || {
                let _ = tx.send(download(version, cancel, progress).map_err(|e| e.to_string()));
                ctx.request_repaint();
            }) {
            Ok(_) => self.download_rx = Some(rx),
            Err(e) => self.downloaded = Some(Err(e.to_string())),
        }
    }
    pub fn poll(&mut self, ctx: &Context) {
        if !cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            return;
        }
        if !self.started {
            self.started = true;
            if let Ok(path) = prefs_path() {
                if let Ok(bytes) = std::fs::read(path) {
                    match serde_json::from_slice(&bytes) {
                        Ok(p) => self.prefs = p,
                        Err(e) => self.preference_error = Some(e.to_string()),
                    }
                }
            }
            if self.prefs.auto_check {
                self.start_check(ctx);
            }
        }
        if let Some(rx) = &self.download_rx {
            match rx.try_recv() {
                Ok(r) => {
                    self.downloaded = Some(r);
                    self.download_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.downloaded = Some(Err("Download worker stopped".into()));
                    self.download_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(receiver) = &self.receiver {
            match receiver.try_recv() {
                Ok(result) => {
                    let candidate = match &result {
                        Ok(Some(v)) if self.prefs.auto_download => Some(v.clone()),
                        _ => None,
                    };
                    self.result = Some(result);
                    self.receiver = None;
                    if let Some(v) = candidate {
                        self.start_download(v, ctx);
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.result = Some(Err("Update worker stopped".into()));
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    pub fn launch_installer(&mut self, ctx: &Context) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.install_rx.is_none(),
            "Update preparation already running"
        );
        let path = self
            .downloaded
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .ok_or_else(|| anyhow::anyhow!("No verified download"))?
            .clone();
        let version = match &self.result {
            Some(Ok(Some(v))) => v.clone(),
            _ => anyhow::bail!("No selected update"),
        };
        anyhow::ensure!(self.prefs.channel.accepts(&version), "Channel changed");
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .name("update-prepare".into())
            .spawn(move || {
                let _ = tx.send(
                    crate::update_security::launch(&path, &version).map_err(|e| e.to_string()),
                );
                ctx.request_repaint();
            })?;
        self.install_error = None;
        self.install_rx = Some(rx);
        Ok(())
    }

    pub fn take_prepared(
        &mut self,
    ) -> Option<Result<crate::update_security::PreparedUpdate, String>> {
        let result = match self.install_rx.as_ref()?.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Update preparation worker stopped".into())
            }
        };
        self.install_rx = None;
        Some(result)
    }

    pub fn show(&mut self, ui: &mut Ui, ctx: &Context) {
        ui.heading("Software Updates");
        ui.label(format!("Installed version: {}", env!("CARGO_PKG_VERSION")));
        if !cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            ui.label("Automatic update discovery is currently supported on Windows x64 only.");
            return;
        }
        let previous = self.prefs;
        let idle =
            self.receiver.is_none() && self.download_rx.is_none() && self.install_rx.is_none();
        if self.install_rx.is_some() {
            ui.spinner();
            ui.label("Preparing and verifying update...");
        }
        ui.add_enabled_ui(idle, |ui| {
            egui::ComboBox::from_id_salt("update_channel")
                .selected_text(match self.prefs.channel {
                    Channel::Alpha => "Alpha",
                    Channel::Beta => "Beta",
                    Channel::Stable => "Stable",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.prefs.channel, Channel::Alpha, "Alpha");
                    ui.selectable_value(&mut self.prefs.channel, Channel::Beta, "Beta");
                    ui.selectable_value(&mut self.prefs.channel, Channel::Stable, "Stable");
                });
            ui.checkbox(&mut self.prefs.auto_check, "Check on startup");
            ui.checkbox(
                &mut self.prefs.auto_download,
                "Automatically download signed updates",
            );
        });
        if previous != self.prefs {
            if previous.channel != self.prefs.channel {
                self.result = None;
                self.downloaded = None;
                self.confirm_install = false;
            }
            self.preference_error = save_prefs(self.prefs).err().map(|e| e.to_string());
        }
        if let Some(e) = &self.preference_error {
            ui.label(format!("Preferences: {e}"));
        }
        if ui
            .add_enabled(idle, egui::Button::new("Check for updates"))
            .clicked()
        {
            self.start_check(ctx);
        }
        if self.receiver.is_some() {
            ui.spinner();
            ui.label("Checking GitHub Releases...");
        }
        match &self.result {
            Some(Ok(Some(version))) => {
                ui.label(format!("New version available: {version}"));
                ui.hyperlink_to("View release", format!("{RELEASES}/tag/v{version}"));
            }
            Some(Ok(None)) => {
                ui.label("No newer compatible release found.");
            }
            Some(Err(error)) => {
                ui.label(format!("Update check failed: {error}"));
            }
            None => {}
        }
        let candidate = match &self.result {
            Some(Ok(Some(v))) => Some(v.clone()),
            _ => None,
        };
        if let Some(v) = candidate {
            if ui
                .add_enabled(idle, egui::Button::new("Download signed update"))
                .clicked()
            {
                self.start_download(v, ctx);
            }
        }
        if self.download_rx.is_some() {
            ui.add(
                egui::ProgressBar::new(self.progress.load(Ordering::Relaxed) as f32 / 100.0)
                    .show_percentage(),
            );
            if ui.button("Cancel download").clicked() {
                self.cancel.store(true, Ordering::Relaxed);
            }
        }
        match &self.downloaded {
            Some(Ok(path)) => {
                ui.label(format!("Verified download: {}", path.display()));
            }
            Some(Err(e)) => {
                ui.label(format!("Download failed: {e}"));
            }
            None => {}
        }
        ui.separator();
        if matches!(self.downloaded, Some(Ok(_))) {
            if ui
                .add_enabled(
                    self.install_allowed && idle,
                    egui::Button::new("Install and restart"),
                )
                .clicked()
            {
                self.confirm_install = true;
            }
            if !self.install_allowed || !idle {
                self.confirm_install = false;
            }
            if self.confirm_install {
                ui.label("Save settings, close StreamForge and install this verified update?");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.confirm_install = false;
                    }
                    if ui.button("Confirm installation").clicked() {
                        self.confirm_install = false;
                        self.install_requested = true;
                    }
                });
            }
            if !self.install_allowed {
                ui.label("Installation requires an installed copy and idle streaming/recording.");
            }
        }
        if let Some(error) = &self.install_error {
            ui.label(error);
        }
        ui.hyperlink_to("All releases", RELEASES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_signature() {
        assert!(
            verify_manifest(b"{}", &[0; 64], &Version::parse("0.1.0-alpha.9").unwrap()).is_err()
        );
    }
    #[test]
    fn channels() {
        let alpha = Version::parse("0.1.0-alpha.10").unwrap();
        assert!(Channel::Alpha.accepts(&alpha));
        assert!(!Channel::Beta.accepts(&alpha));
        assert!(!Channel::Stable.accepts(&alpha));
        assert!(alpha > Version::parse("0.1.0-alpha.9").unwrap());
        assert!(Channel::Stable.accepts(&Version::parse("0.1.0").unwrap()));
    }
    #[test]
    fn ignores_missing_installer_and_downgrade() {
        let release = |tag: &str, assets: Vec<Asset>| Release {
            tag_name: tag.into(),
            draft: false,
            prerelease: true,
            assets,
        };
        let asset = |version: &str| Asset {
            name: format!("StreamForge-Setup-{version}-x64.exe"),
        };
        let releases = vec![
            release("v0.1.0-alpha.9", vec![asset("0.1.0-alpha.9")]),
            release("v0.1.0-alpha.10", vec![]),
            release("v0.1.0-alpha.7", vec![asset("0.1.0-alpha.7")]),
        ];
        assert_eq!(
            select_release(
                releases,
                &Version::parse("0.1.0-alpha.8").unwrap(),
                Channel::Alpha
            ),
            Some(Version::parse("0.1.0-alpha.9").unwrap())
        );
    }
}
