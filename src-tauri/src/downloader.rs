use crate::{
    dependencies::Engine,
    model::{Format, Input, Inspection, Media, MediaFormat, Metadata, Mode, Output, Source},
    process,
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
use url::Url;

pub fn remote(value: &str) -> Result<(Input, Source)> {
    let value = value.trim();
    ensure!(
        !value.chars().any(char::is_whitespace) && !value.is_empty(),
        "Вставьте одну ссылку YouTube или SoundCloud."
    );
    let mut url = if value.contains("://") {
        Url::parse(value)?
    } else {
        Url::parse(&format!("https://{value}"))?
    };
    ensure!(
        matches!(url.scheme(), "http" | "https")
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none(),
        "Неподдерживаемый тип ссылки."
    );
    let path = url.path().trim_matches('/');
    let source = match url.host_str().unwrap_or_default() {
        "youtube.com"
        | "www.youtube.com"
        | "m.youtube.com"
        | "music.youtube.com"
        | "youtu.be"
        | "youtube-nocookie.com"
        | "www.youtube-nocookie.com" => {
            let id = if url.host_str() == Some("youtu.be") {
                Some(path.to_owned())
            } else if path == "watch" {
                url.query_pairs()
                    .find(|(k, _)| k == "v")
                    .map(|(_, v)| v.into_owned())
            } else {
                path.split_once('/')
                    .filter(|(kind, _)| matches!(*kind, "shorts" | "live" | "embed" | "v"))
                    .map(|(_, id)| id.to_owned())
            };
            if let Some(id) = id {
                ensure!(
                    id.len() == 11 && identifier(&id),
                    "Некорректный идентификатор видео YouTube."
                );
                url = Url::parse(&format!("https://www.youtube.com/watch?v={id}"))?;
            } else {
                ensure!(
                    path == "playlist",
                    "Нужна ссылка на видео или плейлист YouTube."
                );
                let list = url
                    .query_pairs()
                    .find(|(k, _)| k == "list")
                    .map(|(_, v)| v.into_owned())
                    .context("В ссылке нет идентификатора плейлиста.")?;
                ensure!(
                    identifier(&list) && list.len() <= 128,
                    "Некорректный идентификатор плейлиста."
                );
                url = Url::parse(&format!("https://www.youtube.com/playlist?list={list}"))?;
            }
            Source::YouTube
        }
        "soundcloud.com" | "www.soundcloud.com" | "m.soundcloud.com" => {
            let parts: Vec<_> = path.split('/').collect();
            ensure!(
                match parts.as_slice() {
                    [_, slug] => !matches!(
                        *slug,
                        "" | "tracks"
                            | "likes"
                            | "reposts"
                            | "sets"
                            | "albums"
                            | "spotlight"
                            | "comments"
                    ),
                    [_, "sets", slug] => !slug.is_empty(),
                    [_, _, token] | [_, "sets", _, token] => token.starts_with("s-"),
                    _ => false,
                },
                "Нужна ссылка на трек или плейлист SoundCloud."
            );
            Source::SoundCloud
        }
        "on.soundcloud.com" | "soundcloud.app.goo.gl" if !path.is_empty() => Source::SoundCloud,
        _ => bail!("Поддерживаются ссылки на YouTube и SoundCloud."),
    };
    url.set_fragment(None);
    Ok((Input::Remote(url.into()), source))
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

pub fn normalize(input: &Input) -> Result<(Input, Source)> {
    match input {
        Input::Remote(value) => remote(value),
        Input::Local(path) => {
            ensure!(
                path.is_absolute() && path.is_file(),
                "Локальный файл не найден."
            );
            let ext = path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            ensure!(
                matches!(
                    ext.as_str(),
                    "mp3"
                        | "wav"
                        | "flac"
                        | "opus"
                        | "ogg"
                        | "m4a"
                        | "aac"
                        | "aif"
                        | "aiff"
                        | "mp4"
                        | "mkv"
                        | "webm"
                        | "mov"
                        | "avi"
                        | "m4v"
                        | "wma"
                        | "alac"
                ),
                "Локальный формат не поддерживается."
            );
            Ok((input.clone(), Source::Local))
        }
    }
}

pub fn base_args(engine: &Engine) -> Vec<String> {
    let cache = engine.data.join("cache");
    [
        "--ignore-config",
        "--no-plugin-dirs",
        "--encoding",
        "utf-8",
        "--no-colors",
        "--socket-timeout",
        "18",
        "--extractor-retries",
        "2",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain([
        "--ffmpeg-location".into(),
        path_string(&engine.bundle),
        "--cache-dir".into(),
        path_string(&cache),
        "--no-js-runtimes".into(),
        "--js-runtimes".into(),
        format!("deno:{}", engine.deno().display()),
        "--ies".into(),
        "youtube.*,soundcloud.*,generic".into(),
    ])
    .collect()
}

pub fn inspect(engine: &Engine, input: &Input, cancel: &AtomicBool) -> Result<Inspection> {
    let (input, source) = normalize(input)?;
    if let Input::Local(path) = &input {
        let info = probe(engine, path, cancel)?;
        return local_inspection(input.clone(), source, &info);
    }

    let Input::Remote(url) = &input else {
        unreachable!()
    };
    inspect_remote(engine, url, input.clone(), source, cancel)
}

pub fn local_inspection(input: Input, source: Source, info: &Value) -> Result<Inspection> {
    let Input::Local(path) = &input else {
        bail!("Нужен путь к локальному файлу.");
    };
    let tag = |key: &str| {
        std::iter::once(&info["format"]["tags"])
            .chain(
                info["streams"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|stream| stream["disposition"]["attached_pic"].as_u64() != Some(1))
                    .map(|stream| &stream["tags"]),
            )
            .filter_map(Value::as_object)
            .find_map(|tags| {
                tags.iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(key))
                    .and_then(|(_, value)| value.as_str())
                    .filter(|value| !value.is_empty())
            })
            .unwrap_or_default()
            .to_owned()
    };
    let title = first_nonempty([
        tag("title"),
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
    ]);
    let formats = info["streams"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let codec = string(s, "codec_name");
            let kind = string(s, "codec_type");
            if kind != "audio"
                && (kind != "video" || s["disposition"]["attached_pic"].as_u64() == Some(1))
            {
                return None;
            }
            Some(MediaFormat {
                id: s["index"].to_string(),
                extension: path
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into(),
                description: codec.clone(),
                width: integer(s, "width"),
                height: integer(s, "height"),
                audio_codec: (kind == "audio").then(|| codec.clone()),
                video_codec: (kind == "video").then_some(codec),
                audio_bitrate: number(s, "bit_rate").map(|b| b / 1000.0),
                sample_rate: integer(s, "sample_rate"),
                size: integer(&info["format"], "size"),
            })
        })
        .collect::<Vec<_>>();
    ensure!(!formats.is_empty(), "В файле нет аудио или видео.");
    let metadata = Metadata {
        title: title.clone(),
        artist: tag("artist"),
        album: tag("album"),
        date: tag("date"),
        source_url: tag("comment"),
        artwork: String::new(),
    };
    let item = Media {
        input,
        source,
        metadata,
        duration: number(&info["format"], "duration"),
        formats,
    };
    Ok(Inspection {
        title,
        playlist: false,
        items: vec![item],
        unavailable: 0,
    })
}

fn inspect_remote(
    engine: &Engine,
    url: &str,
    input: Input,
    source: Source,
    cancel: &AtomicBool,
) -> Result<Inspection> {
    let mut args = base_args(engine);
    args.extend([
        "--flat-playlist".into(),
        "--dump-single-json".into(),
        "--".into(),
        url.into(),
    ]);
    let raw = process::capture(&engine.ytdlp(), &args, &engine.data, cancel)?;
    let info: Value = serde_json::from_str(&raw).context("Не удалось прочитать ответ yt-dlp")?;
    let title = string(&info, "title");
    if let Some(entries) = info["entries"].as_array() {
        let items: Vec<_> = entries
            .iter()
            .filter_map(|entry| {
                let id = string(entry, "id");
                let url = if source == Source::YouTube && id.len() == 11 && identifier(&id) {
                    format!("https://www.youtube.com/watch?v={id}")
                } else {
                    first_nonempty([string(entry, "webpage_url"), string(entry, "url")])
                };
                let (entry_input, entry_source) = remote(&url).ok()?;
                let mut media = parse_media(entry, entry_input, entry_source);
                if entry_source == Source::SoundCloud
                    && let Input::Remote(url) = &media.input
                    && let Ok(url) = Url::parse(url)
                {
                    let mut parts = url.path().trim_matches('/').split('/');
                    if let (Some(artist), Some(slug)) = (parts.next(), parts.next()) {
                        if string(entry, "title").is_empty() {
                            media.metadata.title = slug.replace('-', " ");
                        }
                        if media.metadata.artist.is_empty() {
                            media.metadata.artist = artist.into();
                        }
                    }
                }
                Some(media)
            })
            .collect();
        ensure!(
            !items.is_empty(),
            "Плейлист пуст или его элементы недоступны."
        );
        return Ok(Inspection {
            title,
            playlist: true,
            unavailable: entries.len() - items.len(),
            items,
        });
    }
    ensure!(
        !matches!(
            info["live_status"].as_str(),
            Some("is_live" | "is_upcoming")
        ),
        "Доступны только завершённые видео."
    );
    Ok(Inspection {
        title,
        playlist: false,
        items: vec![parse_media(&info, input, source)],
        unavailable: 0,
    })
}

pub fn probe(engine: &Engine, path: &Path, cancel: &AtomicBool) -> Result<Value> {
    let args = [
        "-v".into(),
        "error".into(),
        "-show_streams".into(),
        "-show_format".into(),
        "-of".into(),
        "json".into(),
        path_string(path),
    ];
    let result = process::capture(&engine.ffprobe(), &args, &engine.data, cancel)?;
    serde_json::from_str(&result).context("Не удалось прочитать ответ FFprobe")
}

pub fn tags(info: &Value, fallback: &str) -> Metadata {
    let artist_list = info["artists"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join("; ");
    let date = first_nonempty([string(info, "upload_date"), string(info, "release_date")]);
    let date = if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) {
        format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..])
    } else {
        date
    };
    Metadata {
        title: first_nonempty([
            string(info, "track"),
            string(info, "title"),
            fallback.into(),
        ]),
        artist: first_nonempty([
            artist_list,
            string(info, "artist"),
            string(info, "creator"),
            string(info, "uploader"),
            string(info, "channel"),
        ]),
        album: string(info, "album"),
        date,
        source_url: first_nonempty([string(info, "webpage_url"), string(info, "original_url")]),
        artwork: first_nonempty([
            string(info, "thumbnail"),
            info["thumbnails"]
                .as_array()
                .and_then(|a| a.last())
                .map(|v| string(v, "url"))
                .unwrap_or_default(),
        ]),
    }
}

fn parse_media(info: &Value, input: Input, source: Source) -> Media {
    let mut metadata = tags(info, "Без названия");
    if metadata.source_url.is_empty()
        && let Input::Remote(url) = &input
    {
        metadata.source_url.clone_from(url);
    }
    let formats = info["formats"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| {
            v["ext"].as_str() != Some("mhtml") && !string(v, "format_id").ends_with("preview")
        })
        .map(|v| MediaFormat {
            id: string(v, "format_id"),
            extension: string(v, "ext"),
            description: first_nonempty([string(v, "format"), string(v, "format_note")]),
            width: integer(v, "width"),
            height: integer(v, "height"),
            audio_codec: codec(v, "acodec"),
            video_codec: codec(v, "vcodec"),
            audio_bitrate: number(v, "abr"),
            sample_rate: integer(v, "asr"),
            size: integer(v, "filesize").or_else(|| integer(v, "filesize_approx")),
        })
        .collect();
    Media {
        input,
        source,
        metadata,
        duration: number(info, "duration"),
        formats,
    }
}

#[derive(Default)]
pub struct Transfer {
    pub percent: Option<f64>,
    pub bytes: Option<u64>,
    pub total: Option<u64>,
    pub speed: Option<f64>,
    pub eta: Option<u64>,
}

pub enum DownloadEvent {
    Transfer(Transfer),
    Processing,
    Log(String),
}

pub struct Downloaded {
    pub path: PathBuf,
    pub cover: Option<PathBuf>,
    pub tags: Metadata,
}

pub fn download(
    engine: &Engine,
    url: &str,
    source: Source,
    output: &Output,
    staging: &Path,
    cancel: &AtomicBool,
    mut event: impl FnMut(DownloadEvent),
) -> Result<Downloaded> {
    let mut args = base_args(engine);
    let has_youtube_video = source == Source::YouTube && output.mode != Mode::Audio;
    let match_filter = "!playlist & !is_live & !is_upcoming";
    args.extend([
        "--no-playlist".into(), "--playlist-items".into(), "1".into(), "--break-match-filters".into(), match_filter.into(),
        "--retries".into(), "3".into(), "--fragment-retries".into(), "3".into(), "--abort-on-unavailable-fragments".into(),
        "--continue".into(), "--no-overwrites".into(), "--no-mtime".into(), "--abort-on-error".into(),
        "--write-info-json".into(), "--output".into(), "source.%(ext)s".into(),
        "--progress".into(), "--no-simulate".into(), "--newline".into(), "--progress-delta".into(), "0.5".into(),
        "--print".into(), "after_move:FILE:%(filepath)j".into(),
        "--progress-template".into(), "download:TRANSFER:%(progress._percent_str)s\t%(progress.downloaded_bytes)s\t%(progress.total_bytes,progress.total_bytes_estimate)s\t%(progress.speed)s\t%(progress.eta)s".into(),
        "--progress-template".into(), "postprocess:PROCESS:%(progress.status)s".into(),
        "--format".into(), selector(source, output),
    ]);
    if has_youtube_video && output.mode == Mode::Both {
        args.extend(["--merge-output-format".into(), "mkv".into()]);
    }
    if output.cover && cover_supported(output) {
        args.extend([
            "--write-thumbnail".into(),
            "--convert-thumbnails".into(),
            "jpg".into(),
        ]);
    }
    args.extend(["--".into(), url.into()]);
    let mut file = None;
    process::stream(&engine.ytdlp(), &args, staging, cancel, |line, is_error| {
        if let Some(value) = line.strip_prefix("FILE:") {
            file = serde_json::from_str::<String>(value).ok();
        } else if let Some(value) = line.strip_prefix("TRANSFER:") {
            let mut fields = value.split('\t');
            event(DownloadEvent::Transfer(Transfer {
                percent: fields
                    .next()
                    .and_then(|v| v.trim().trim_end_matches('%').parse::<f64>().ok())
                    .map(|v| v.clamp(0.0, 100.0)),
                bytes: fields.next().and_then(|v| v.parse().ok()),
                total: fields.next().and_then(|v| v.parse().ok()),
                speed: fields.next().and_then(|v| v.parse().ok()),
                eta: fields.next().and_then(|v| v.parse().ok()),
            }));
        } else if let Some(status) = line.strip_prefix("PROCESS:") {
            if status == "started" {
                event(DownloadEvent::Processing);
            }
        } else if is_error && !line.trim().is_empty() {
            event(DownloadEvent::Log(line.into()));
        }
    })?;
    let file = file.context("Движок не вернул готовый файл. Проверьте доступность ссылки.")?;
    let path = staging.join(file).canonicalize()?;
    ensure!(
        path.parent() == Some(staging.canonicalize()?.as_path()) && path.is_file(),
        "Неожиданный путь от yt-dlp."
    );
    let info: Value = serde_json::from_slice(&fs::read(staging.join("source.info.json"))?)
        .context("Не удалось прочитать метаданные загрузки")?;
    let cover = staging.join("source.jpg");
    Ok(Downloaded {
        path,
        tags: tags(&info, "Без названия"),
        cover: cover.is_file().then_some(cover),
    })
}

pub fn cover_supported(output: &Output) -> bool {
    matches!(
        output.format,
        Format::Original | Format::Mp3 | Format::M4a | Format::Flac | Format::Mp4 | Format::Mkv
    )
}

fn selector(source: Source, output: &Output) -> String {
    if output.mode == Mode::Audio {
        return if source == Source::SoundCloud {
            "ba[format_id!$=preview]".into()
        } else {
            "ba/b".into()
        };
    }
    let bound = output
        .height
        .map(|h| format!("[height<={h}]"))
        .unwrap_or_default();
    let container = if output.video_codec == crate::model::VideoCodec::Copy {
        match output.format {
            Format::Mp4 => "[ext=mp4]",
            Format::Webm => "[ext=webm]",
            _ => "",
        }
    } else {
        ""
    };
    let video = format!("bv*{container}{bound}");
    if output.mode == Mode::Video {
        return video;
    }
    let audio = if output.effective_audio_codec() == crate::model::AudioCodec::Copy {
        match output.format {
            Format::Mp4 => "ba[ext=m4a]",
            Format::Webm => "ba[ext=webm]",
            _ => "ba",
        }
    } else {
        "ba"
    };
    let combined = match output.format {
        Format::Webm => "[ext=webm]",
        Format::Mp4 => "[ext=mp4]",
        _ => "",
    };
    format!("{video}+{audio}/b{combined}{bound}")
}

fn codec(value: &Value, key: &str) -> Option<String> {
    let value = string(value, key);
    (!value.is_empty() && value != "none").then_some(value)
}
fn string(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().trim().into()
}
fn number(value: &Value, key: &str) -> Option<f64> {
    value[key]
        .as_f64()
        .or_else(|| value[key].as_str()?.parse().ok())
}
fn integer<T: TryFrom<u64> + std::str::FromStr>(value: &Value, key: &str) -> Option<T> {
    value[key]
        .as_u64()
        .and_then(|v| T::try_from(v).ok())
        .or_else(|| value[key].as_str()?.parse().ok())
}
fn first_nonempty<const N: usize>(values: [String; N]) -> String {
    values
        .into_iter()
        .find(|s| !s.trim().is_empty())
        .unwrap_or_default()
}
pub fn path_string(path: &Path) -> String {
    let path = path.to_string_lossy();
    if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{unc}");
    }
    path.strip_prefix(r"\\?\").unwrap_or(&path).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_media_and_explicit_playlists() {
        let (input, source) = remote("youtu.be/jNQXAC9IVRw?list=PLabc").unwrap();
        assert_eq!(source, Source::YouTube);
        assert_eq!(
            input,
            Input::Remote("https://www.youtube.com/watch?v=jNQXAC9IVRw".into())
        );
        assert!(remote("https://www.youtube.com/playlist?list=PLabc").is_ok());
        assert!(remote("soundcloud.com/example/sets/a").is_ok());
        assert!(remote("https://youtube.com@evil.test/watch?v=jNQXAC9IVRw").is_err());
        assert!(remote("https://soundcloud.com/example/tracks").is_err());
    }
}
