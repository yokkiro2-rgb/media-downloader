use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Metadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub date: String,
    pub source_url: String,
    pub artwork: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Input {
    Remote(String),
    Local(PathBuf),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    YouTube,
    SoundCloud,
    Local,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    pub input: Input,
    pub source: Source,
    pub metadata: Metadata,
    pub duration: Option<f64>,
    pub formats: Vec<MediaFormat>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaFormat {
    pub id: String,
    pub extension: String,
    pub description: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub audio_codec: Option<String>,
    pub video_codec: Option<String>,
    pub audio_bitrate: Option<f64>,
    pub sample_rate: Option<u32>,
    pub size: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub title: String,
    pub playlist: bool,
    pub items: Vec<Media>,
    pub unavailable: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Audio,
    Video,
    Both,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Original,
    Mp3,
    M4a,
    Opus,
    Flac,
    Wav,
    Mp4,
    Mkv,
    Webm,
}

impl Format {
    pub fn extension(self) -> Option<&'static str> {
        Some(match self {
            Self::Original => return None,
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Opus => "opus",
            Self::Flac => "flac",
            Self::Wav => "wav",
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
            Self::Webm => "webm",
        })
    }

    pub fn is_video(self) -> bool {
        matches!(self, Self::Mp4 | Self::Mkv | Self::Webm)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioCodec {
    Auto,
    Copy,
    Mp3,
    Aac,
    Opus,
    Flac,
    Pcm,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VideoCodec {
    Copy,
    H264,
    H265,
    Vp9,
    Av1,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Output {
    pub mode: Mode,
    pub format: Format,
    pub audio_codec: AudioCodec,
    pub video_codec: VideoCodec,
    pub bitrate: Option<u32>,
    pub sample_rate: Option<u32>,
    pub pcm_bits: u16,
    pub height: Option<u32>,
    pub metadata: bool,
    pub cover: bool,
    pub destination: PathBuf,
    pub filename: String,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            mode: Mode::Audio,
            format: Format::Original,
            audio_codec: AudioCodec::Auto,
            video_codec: VideoCodec::Copy,
            bitrate: None,
            sample_rate: None,
            pcm_bits: 16,
            height: None,
            metadata: true,
            cover: true,
            destination: PathBuf::new(),
            filename: "{title}".into(),
        }
    }
}

impl Output {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.destination.is_absolute(),
            "Выберите абсолютный путь к папке сохранения."
        );
        crate::metadata::validate_template(&self.filename)?;
        ensure!(
            self.format == Format::Original || (self.mode != Mode::Audio) == self.format.is_video(),
            "Формат не подходит выбранному режиму."
        );
        ensure!(
            matches!(self.pcm_bits, 16 | 24 | 32),
            "Допустимый PCM: 16, 24 или 32 бит."
        );
        ensure!(
            self.bitrate.is_none_or(|v| (32..=320).contains(&v)),
            "Битрейт должен быть от 32 до 320 кбит/с."
        );
        ensure!(
            self.sample_rate.is_none_or(|v| matches!(
                v,
                16000 | 22050 | 24000 | 32000 | 44100 | 48000 | 88200 | 96000 | 192000
            )),
            "Недопустимая частота дискретизации."
        );
        ensure!(
            self.height.is_none_or(|v| (144..=4320).contains(&v)),
            "Недопустимая высота кадра."
        );
        if self.format == Format::Original {
            ensure!(
                matches!(self.audio_codec, AudioCodec::Auto | AudioCodec::Copy)
                    && self.video_codec == VideoCodec::Copy
                    && self.bitrate.is_none()
                    && self.sample_rate.is_none(),
                "Исходный поток нельзя перекодировать: выберите другой формат."
            );
        }
        if self.mode != Mode::Audio {
            ensure!(
                self.video_codec == VideoCodec::Copy
                    || self.format != Format::Webm
                    || matches!(self.video_codec, VideoCodec::Vp9 | VideoCodec::Av1),
                "WebM поддерживает VP9 и AV1 из выбранных кодеков."
            );
        }
        if self.mode != Mode::Video {
            let allowed = match self.format {
                Format::Original => &[AudioCodec::Copy][..],
                Format::Mp3 => &[AudioCodec::Copy, AudioCodec::Mp3],
                Format::M4a | Format::Mp4 => &[AudioCodec::Copy, AudioCodec::Aac],
                Format::Opus | Format::Webm => &[AudioCodec::Copy, AudioCodec::Opus],
                Format::Flac => &[AudioCodec::Copy, AudioCodec::Flac],
                Format::Wav => &[AudioCodec::Copy, AudioCodec::Pcm],
                Format::Mkv => &[
                    AudioCodec::Copy,
                    AudioCodec::Aac,
                    AudioCodec::Opus,
                    AudioCodec::Flac,
                    AudioCodec::Pcm,
                    AudioCodec::Mp3,
                ],
            };
            ensure!(
                self.audio_codec == AudioCodec::Auto || allowed.contains(&self.audio_codec),
                "Аудиокодек несовместим с контейнером."
            );
            let codec = self.effective_audio_codec();
            ensure!(
                self.bitrate.is_none()
                    || matches!(codec, AudioCodec::Mp3 | AudioCodec::Aac | AudioCodec::Opus),
                "Для этого кодека битрейт не задаётся."
            );
            ensure!(
                self.sample_rate.is_none() || codec != AudioCodec::Copy,
                "Изменение частоты дискретизации требует перекодирования."
            );
        }
        Ok(())
    }

    pub fn effective_audio_codec(&self) -> AudioCodec {
        if self.audio_codec != AudioCodec::Auto {
            return self.audio_codec;
        }
        match self.format {
            Format::Original => AudioCodec::Copy,
            Format::Mp3 => AudioCodec::Mp3,
            Format::M4a => AudioCodec::Aac,
            Format::Opus => AudioCodec::Opus,
            Format::Flac => AudioCodec::Flac,
            Format::Wav => AudioCodec::Pcm,
            Format::Mp4 | Format::Mkv if self.bitrate.is_some() || self.sample_rate.is_some() => {
                AudioCodec::Aac
            }
            Format::Webm if self.bitrate.is_some() || self.sample_rate.is_some() => {
                AudioCodec::Opus
            }
            _ => AudioCodec::Copy,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskRequest {
    pub media: Media,
    pub output: Output,
    pub edited_metadata: Option<Metadata>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Queued,
    Preparing,
    Downloading,
    Converting,
    Saving,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

impl Phase {
    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::Preparing | Self::Downloading | Self::Converting | Self::Saving
        )
    }

    pub fn can_retry(self) -> bool {
        matches!(self, Self::Failed | Self::Cancelled | Self::Interrupted)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub source: Source,
    pub format: Format,
    pub phase: Phase,
    pub percent: Option<f64>,
    pub bytes: Option<u64>,
    pub total: Option<u64>,
    pub speed: Option<f64>,
    pub eta: Option<u64>,
    pub output_path: Option<PathBuf>,
    pub message: Option<String>,
    pub warnings: Vec<String>,
    pub created: u64,
    pub finished: Option<u64>,
}

impl Job {
    pub fn new(request: &TaskRequest) -> Self {
        let tags = request
            .edited_metadata
            .as_ref()
            .unwrap_or(&request.media.metadata);
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            title: tags.title.clone(),
            artist: tags.artist.clone(),
            source: request.media.source,
            format: request.output.format,
            phase: Phase::Queued,
            percent: None,
            bytes: None,
            total: None,
            speed: None,
            eta: None,
            output_path: None,
            message: None,
            warnings: Vec::new(),
            created: now(),
            finished: None,
        }
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
