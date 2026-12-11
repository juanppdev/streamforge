use egui::{Context, Ui};
use semver::Version;
use serde::Deserialize;
use std::{
    sync::mpsc::{self, Receiver},
    time::Duration,
};

const API: &str = "https://api.github.com/repos/juanppdev/streamforge/releases";
const RELEASES: &str = "https://github.com/juanppdev/streamforge/releases";

#[derive(Clone, Copy, PartialEq, Eq, Default)]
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
        use std::io::Read;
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

#[derive(Default)]
pub struct UpdatesScreen {
    channel: Channel,
    receiver: Option<Receiver<Result<Option<Version>, String>>>,
    result: Option<Result<Option<Version>, String>>,
}

impl UpdatesScreen {
    pub fn poll(&mut self) {
        if let Some(receiver) = &self.receiver {
            match receiver.try_recv() {
                Ok(result) => {
                    self.result = Some(result);
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.result = Some(Err("Update worker stopped".into()));
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, ctx: &Context) {
        ui.heading("Software Updates");
        ui.label(format!("Installed version: {}", env!("CARGO_PKG_VERSION")));
        if !cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            ui.label("Automatic update discovery is currently supported on Windows x64 only.");
            return;
        }
        let previous = self.channel;
        ui.add_enabled_ui(self.receiver.is_none(), |ui| {
            egui::ComboBox::from_id_salt("update_channel")
                .selected_text(match self.channel {
                    Channel::Alpha => "Alpha",
                    Channel::Beta => "Beta",
                    Channel::Stable => "Stable",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.channel, Channel::Alpha, "Alpha");
                    ui.selectable_value(&mut self.channel, Channel::Beta, "Beta");
                    ui.selectable_value(&mut self.channel, Channel::Stable, "Stable");
                });
        });
        if previous != self.channel {
            self.result = None;
        }
        if ui
            .add_enabled(
                self.receiver.is_none(),
                egui::Button::new("Check for updates"),
            )
            .clicked()
        {
            let (tx, rx) = mpsc::channel();
            let channel = self.channel;
            let ctx = ctx.clone();
            self.result = None;
            match std::thread::Builder::new()
                .name("update-check".into())
                .spawn(move || {
                    let result = check(channel).map_err(|e| e.to_string());
                    let _ = tx.send(result);
                    ctx.request_repaint();
                }) {
                Ok(_) => self.receiver = Some(rx),
                Err(error) => self.result = Some(Err(error.to_string())),
            }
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
        ui.separator();
        ui.label(
            "Preview: download and installation remain manual until signed updates are supported.",
        );
        ui.hyperlink_to("All releases", RELEASES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
