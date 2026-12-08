use crate::{
    model::{Format, Mode, Output},
    settings::Settings,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub builtin: bool,
    pub output: Output,
}

pub fn builtins(settings: &Settings) -> Vec<Preset> {
    [
        (
            "original",
            "Original",
            "Исходная аудиодорожка без перекодирования.",
            Mode::Audio,
            Format::Original,
            None,
            16,
        ),
        (
            "listening",
            "Listening",
            "MP3, 192 кбит/с.",
            Mode::Audio,
            Format::Mp3,
            Some(192),
            16,
        ),
        (
            "sampling",
            "Sampling",
            "WAV PCM 24 бит для DAW, с частотой источника.",
            Mode::Audio,
            Format::Wav,
            None,
            24,
        ),
        (
            "reference",
            "Reference",
            "FLAC для референсов; без дополнительного сжатия с потерями.",
            Mode::Audio,
            Format::Flac,
            None,
            16,
        ),
        (
            "video",
            "Video",
            "Лучшее доступное видео и звук, MKV без перекодирования.",
            Mode::Both,
            Format::Mkv,
            None,
            16,
        ),
    ]
    .into_iter()
    .map(
        |(id, name, description, mode, format, bitrate, pcm_bits)| Preset {
            id: id.into(),
            name: name.into(),
            description: description.into(),
            builtin: true,
            output: Output {
                mode,
                format,
                bitrate,
                pcm_bits,
                destination: settings.destination.clone(),
                filename: settings.filename.clone(),
                ..Output::default()
            },
        },
    )
    .collect()
}
