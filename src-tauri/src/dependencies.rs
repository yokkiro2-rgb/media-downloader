use crate::process;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::Duration,
};

const LATEST: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";

#[derive(Clone)]
pub struct Engine {
    pub bundle: PathBuf,
    pub data: PathBuf,
    pub http: reqwest::Client,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub ready: bool,
    pub current: String,
    pub latest: Option<String>,
    pub rollback: bool,
    pub detail: Option<String>,
}

#[derive(Default, Deserialize, Serialize)]
struct Versions {
    active: Option<String>,
    previous: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

impl Engine {
    pub fn new(bundle: PathBuf, data: PathBuf) -> Result<Self> {
        fs::create_dir_all(&data)?;
        let http = reqwest::Client::builder()
            .user_agent("Media-Downloader")
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(120))
            .build()?;
        Ok(Self { bundle, data, http })
    }

    pub fn ffmpeg(&self) -> PathBuf {
        self.bundle.join("ffmpeg.exe")
    }
    pub fn ffprobe(&self) -> PathBuf {
        self.bundle.join("ffprobe.exe")
    }
    pub fn deno(&self) -> PathBuf {
        self.bundle.join("deno.exe")
    }

    pub fn ytdlp(&self) -> PathBuf {
        self.versions()
            .active
            .filter(|v| valid_version(v))
            .map(|v| self.binary(&v))
            .filter(|p| p.is_file())
            .unwrap_or_else(|| self.bundle.join("yt-dlp.exe"))
    }

    fn versions_path(&self) -> PathBuf {
        self.data.join("engine.json")
    }

    fn versions(&self) -> Versions {
        match fs::read(self.versions_path()) {
            Ok(data) => serde_json::from_slice(&data).unwrap_or_default(),
            Err(_) => Versions::default(),
        }
    }

    fn binary(&self, version: &str) -> PathBuf {
        self.data.join("engines").join(version).join("yt-dlp.exe")
    }

    pub fn validate(&self) -> Result<()> {
        for path in [self.ytdlp(), self.ffmpeg(), self.ffprobe(), self.deno()] {
            ensure!(path.is_file(), "Не найден файл движка: {}", path.display());
        }
        Ok(())
    }

    pub fn status(&self) -> EngineStatus {
        let result = self.validate().and_then(|_| {
            process::capture(
                &self.ytdlp(),
                &["--ignore-config".into(), "--version".into()],
                &self.data,
                &AtomicBool::new(false),
            )
        });
        let rollback = self.versions().active.is_some();
        match result {
            Ok(version) => EngineStatus {
                ready: true,
                current: version.trim().into(),
                rollback,
                ..EngineStatus::default()
            },
            Err(error) => EngineStatus {
                detail: Some(format!("{error:#}")),
                rollback,
                ..EngineStatus::default()
            },
        }
    }

    pub async fn check(&self) -> Result<String> {
        Ok(self.release().await?.tag_name)
    }

    async fn release(&self) -> Result<Release> {
        let release: Release = self
            .http
            .get(LATEST)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        ensure!(
            valid_version(&release.tag_name),
            "Некорректная версия релиза yt-dlp."
        );
        Ok(release)
    }

    pub async fn update(&self) -> Result<String> {
        let release = self.release().await?;
        let asset = release
            .assets
            .iter()
            .find(|asset| asset.name == "yt-dlp.exe")
            .context("В релизе отсутствует yt-dlp.exe")?;
        let expected = asset
            .digest
            .as_deref()
            .and_then(|d| d.strip_prefix("sha256:"))
            .context("GitHub не предоставил SHA-256 релиза")?;
        let release_url = format!(
            "https://github.com/yt-dlp/yt-dlp/releases/download/{}/yt-dlp.exe",
            release.tag_name
        );
        ensure!(
            asset.browser_download_url == release_url,
            "Неожиданный адрес файла релиза."
        );
        let mut response = self
            .http
            .get(&release_url)
            .send()
            .await?
            .error_for_status()?;
        let binary = self.binary(&release.tag_name);
        let folder = binary.parent().context("Нет папки для обновления")?;
        tokio::fs::create_dir_all(folder).await?;
        let temp = folder.join(format!("pending-{}.exe", uuid::Uuid::new_v4()));
        let result = async {
            use tokio::io::AsyncWriteExt;
            let mut dest = tokio::fs::File::create_new(&temp).await?;
            let mut hash = Sha256::new();
            let mut size = 0;
            while let Some(chunk) = response.chunk().await? {
                size += chunk.len();
                ensure!(
                    size <= 100 * 1024 * 1024,
                    "Размер обновления превышает 100 МиБ."
                );
                hash.update(&chunk);
                dest.write_all(&chunk).await?;
            }
            dest.sync_all().await?;
            drop(dest);
            ensure!(
                format!("{:x}", hash.finalize()).eq_ignore_ascii_case(expected),
                "Контрольная сумма yt-dlp не совпала."
            );
            let inspect = temp.clone();
            let cwd = folder.to_path_buf();
            let version = tauri::async_runtime::spawn_blocking(move || {
                process::capture(
                    &inspect,
                    &["--ignore-config".into(), "--version".into()],
                    &cwd,
                    &AtomicBool::new(false),
                )
            })
            .await??;
            ensure!(
                version.trim() == release.tag_name,
                "Версия обновлённого файла не соответствует релизу."
            );
            if binary.is_file() {
                let existing = tokio::fs::read(&binary).await?;
                ensure!(
                    format!("{:x}", Sha256::digest(existing)).eq_ignore_ascii_case(expected),
                    "В каталоге этой версии уже есть другой файл."
                );
            } else {
                tokio::fs::rename(&temp, &binary).await?;
            }
            let current = self.versions();
            if current.active.as_deref() != Some(&release.tag_name) {
                self.store(&Versions {
                    active: Some(release.tag_name.clone()),
                    previous: current.active,
                })?;
            }
            Ok(release.tag_name)
        }
        .await;
        if temp.is_file()
            && let Err(error) = fs::remove_file(&temp)
        {
            eprintln!("{}: {error}", temp.display());
        }
        result
    }

    pub fn rollback(&self) -> Result<()> {
        let current = self.versions();
        ensure!(
            current.active.is_some(),
            "Сейчас работает встроенная версия."
        );
        let previous = current
            .previous
            .filter(|v| valid_version(v) && self.binary(v).is_file());
        self.store(&Versions {
            active: previous,
            previous: None,
        })
    }

    fn store(&self, versions: &Versions) -> Result<()> {
        let temporary = self.data.join("engine.pending.json");
        fs::write(&temporary, serde_json::to_vec_pretty(versions)?)?;
        fs::rename(temporary, self.versions_path())?;
        Ok(())
    }
}

fn valid_version(value: &str) -> bool {
    let parts: Vec<_> = value.split('.').collect();
    parts.len() == 3
        && parts[0].len() == 4
        && parts[1..].iter().all(|s| s.len() == 2)
        && parts.iter().all(|s| s.bytes().all(|b| b.is_ascii_digit()))
}

pub fn layout(executable: &Path, resource_dir: &Path, local_data: &Path) -> Result<Engine> {
    let neighbor = executable.parent().context("Не найдена папка приложения")?;
    let portable = neighbor.join("portable.flag").is_file();
    let bundled = [
        neighbor.join("engine"),
        resource_dir.join("engine"),
        #[cfg(debug_assertions)]
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("engine"),
    ]
    .into_iter()
    .find(|p| p.is_dir())
    .unwrap_or_else(|| resource_dir.join("engine"));
    Engine::new(
        bundled,
        if portable {
            neighbor.join("data")
        } else {
            local_data.into()
        },
    )
}
