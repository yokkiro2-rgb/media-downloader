use crate::{
    dependencies::Engine,
    downloader::{self, DownloadEvent, path_string},
    metadata,
    model::{AudioCodec, Input, Job, Mode, Output, Phase, TaskRequest, VideoCodec},
    process,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Deserialize, Serialize)]
pub struct Saved {
    pub path: PathBuf,
    pub bytes: u64,
    pub title: String,
    pub artist: String,
    pub warnings: Vec<String>,
}

pub fn execute(
    engine: &Engine,
    id: &str,
    request: &TaskRequest,
    cancel: &AtomicBool,
    mut progress: impl FnMut(Phase, Option<f64>, Option<downloader::Transfer>),
    mut log: impl FnMut(String),
) -> Result<Saved> {
    engine.validate()?;
    let (input, source) = downloader::normalize(&request.media.input)?;
    let output = &request.output;
    output.validate()?;
    ensure!(
        source != crate::model::Source::SoundCloud || output.mode == Mode::Audio,
        "SoundCloud предоставляет только аудио."
    );
    let staging = staging_path(&output.destination, id);
    fs::create_dir_all(&staging)
        .with_context(|| format!("Не удалось создать {}", staging.display()))?;
    let (source_file, mut detected_tags, fetched_art) = match input {
        Input::Local(path) => (path, request.media.metadata.clone(), None),
        Input::Remote(url) => {
            let downloaded =
                downloader::download(engine, &url, source, output, &staging, cancel, |event| {
                    match event {
                        DownloadEvent::Transfer(transfer) => {
                            progress(Phase::Downloading, transfer.percent, Some(transfer))
                        }
                        DownloadEvent::Processing => progress(Phase::Converting, None, None),
                        DownloadEvent::Log(line) => log(line),
                    }
                })?;
            (downloaded.path, downloaded.tags, downloaded.cover)
        }
    };
    if detected_tags.album.is_empty() {
        detected_tags
            .album
            .clone_from(&request.media.metadata.album);
    }
    if detected_tags.source_url.is_empty() {
        detected_tags
            .source_url
            .clone_from(&request.media.metadata.source_url);
    }
    let tags = request.edited_metadata.as_ref().unwrap_or(&detected_tags);
    ensure!(
        !tags.title.trim().is_empty(),
        "Название композиции не должно быть пустым."
    );
    let probe = downloader::probe(engine, &source_file, cancel)?;
    let streams = probe["streams"]
        .as_array()
        .context("В источнике нет заявленных дорожек.")?;
    let audio = streams.iter().find(|s| s["codec_type"] == "audio");
    let video = streams.iter().find(|s| {
        s["codec_type"] == "video" && s["disposition"]["attached_pic"].as_u64() != Some(1)
    });
    let embedded_cover = streams
        .iter()
        .find(|s| s["disposition"]["attached_pic"].as_u64() == Some(1));
    if output.mode != Mode::Video {
        ensure!(audio.is_some(), "В источнике нет аудиодорожки.");
    }
    if output.mode != Mode::Audio {
        ensure!(video.is_some(), "В источнике нет видеодорожки.");
    }

    let extension = output.format.extension().unwrap_or_else(|| {
        if output.mode != Mode::Audio {
            "mkv"
        } else {
            match audio
                .and_then(|s| s["codec_name"].as_str())
                .unwrap_or_default()
            {
                "mp3" => "mp3",
                "aac" | "alac" => "m4a",
                "flac" => "flac",
                "opus" => "opus",
                "vorbis" => "ogg",
                codec if codec.starts_with("pcm_s") && codec.ends_with("be") => "aiff",
                codec if codec.starts_with("pcm_") => "wav",
                _ => "mka",
            }
        }
    });
    let mut warnings = Vec::new();
    let render = staging.join(format!("render.{extension}"));
    let mut args = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "warning".into(),
        "-nostdin".into(),
        "-y".into(),
        "-threads".into(),
        "2".into(),
        "-i".into(),
        path_string(&source_file),
    ];
    let attached = matches!(extension, "mp3" | "m4a" | "flac" | "mp4");
    let cover_compatible = attached || extension == "mkv";
    let custom_cover = Path::new(&tags.artwork);
    let cover_file = if output.cover
        && custom_cover.is_absolute()
        && custom_cover.is_file()
        && matches!(
            custom_cover
                .extension()
                .and_then(|v| v.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Some("jpg" | "jpeg" | "png" | "webp")
        ) {
        Some(custom_cover.to_path_buf())
    } else {
        fetched_art
    };
    let cover_file = if output.cover && cover_compatible && extension == "mkv" {
        if cover_file.is_some() || embedded_cover.is_some() {
            let jpeg = staging.join("attachment.jpg");
            let (cover_input, map) = cover_file
                .as_deref()
                .map(|p| (p, "0:v:0".to_string()))
                .unwrap_or_else(|| {
                    (
                        source_file.as_path(),
                        format!("0:{}", embedded_cover.unwrap()["index"]),
                    )
                });
            let art_args = vec![
                "-hide_banner".into(),
                "-loglevel".into(),
                "error".into(),
                "-nostdin".into(),
                "-y".into(),
                "-i".into(),
                path_string(cover_input),
                "-map".into(),
                map,
                "-frames:v".into(),
                "1".into(),
                path_string(&jpeg),
            ];
            process::stream(&engine.ffmpeg(), &art_args, &staging, cancel, |line, _| {
                log(line.into())
            })?;
            Some(jpeg)
        } else {
            None
        }
    } else {
        cover_file
    };
    if output.cover
        && attached
        && let Some(cover) = &cover_file
    {
        args.extend(["-i".into(), path_string(cover)]);
    }

    args.extend([
        "-map_metadata".into(),
        "-1".into(),
        "-map_chapters".into(),
        "-1".into(),
    ]);
    if let Some(video) = video.filter(|_| output.mode != Mode::Audio) {
        let codec = match output.video_codec {
            VideoCodec::Copy => "copy",
            VideoCodec::H264 => "libx264",
            VideoCodec::H265 => "libx265",
            VideoCodec::Vp9 => "libvpx-vp9",
            VideoCodec::Av1 => "libsvtav1",
        };
        args.extend([
            "-map".into(),
            format!("0:{}", video["index"]),
            "-c:v:0".into(),
            codec.into(),
        ]);
        if codec != "copy" {
            args.extend(["-threads:v:0".into(), "2".into()]);
            match output.video_codec {
                VideoCodec::H264 | VideoCodec::H265 => {
                    args.extend(["-preset".into(), "fast".into(), "-crf".into(), "20".into()])
                }
                VideoCodec::Vp9 => {
                    args.extend(["-b:v".into(), "0".into(), "-crf".into(), "29".into()])
                }
                VideoCodec::Av1 => {
                    args.extend(["-preset".into(), "8".into(), "-crf".into(), "28".into()])
                }
                _ => {}
            }
        }
        if let Some(max) = output.height
            && video["height"].as_u64().is_some_and(|h| h > u64::from(max))
        {
            ensure!(
                codec != "copy",
                "Исходное видео выше выбранного разрешения. Выберите видеокодек для уменьшения размера."
            );
            args.extend(["-filter:v:0".into(), format!("scale=-2:{max}")]);
        }
    }
    if let Some(audio) = audio.filter(|_| output.mode != Mode::Video) {
        append_audio(&mut args, output, audio, &mut warnings);
    }
    if output.metadata {
        metadata::append_tags(&mut args, tags, extension);
        if extension == "wav" {
            warnings.push("WAV: название и исполнитель записаны в RIFF INFO, но Проводник Windows может не показать эти поля.".into());
        } else if matches!(extension, "flac" | "opus" | "ogg" | "mkv" | "webm" | "mka") {
            warnings.push("Теги записываются в контейнер; наличие полей во вкладке «Подробно» зависит от обработчика Windows.".into());
        }
    }
    if output.cover {
        if !cover_compatible {
            warnings.push(format!("Обложка не встроена: для {extension} в этой программе нет совместимого способа записи."));
        } else if extension == "mkv" {
            if let Some(cover) = cover_file.as_ref() {
                args.extend([
                    "-attach".into(),
                    path_string(cover),
                    "-metadata:s:t:0".into(),
                    "mimetype=image/jpeg".into(),
                    "-metadata:s:t:0".into(),
                    "filename=cover.jpg".into(),
                ]);
            } else {
                warnings.push("У источника нет доступной обложки.".into());
            }
        } else if let Some(map) = cover_file
            .as_ref()
            .map(|_| "1:v:0".to_string())
            .or_else(|| embedded_cover.map(|s| format!("0:{}", s["index"])))
        {
            let position = usize::from(output.mode != Mode::Audio);
            args.extend([
                "-map".into(),
                map,
                format!("-c:v:{position}"),
                "mjpeg".into(),
                format!("-disposition:v:{position}"),
                "attached_pic".into(),
            ]);
        } else {
            warnings.push("У источника нет доступной обложки.".into());
        }
    }
    if extension == "mp3" {
        args.extend(["-id3v2_version".into(), "3".into()]);
    }
    if matches!(extension, "m4a" | "mp4") {
        args.extend(["-movflags".into(), "+faststart".into()]);
    }
    let duration = probe["format"]["duration"]
        .as_str()
        .and_then(|v| v.parse::<f64>().ok())
        .or(request.media.duration);
    args.extend([
        "-nostats".into(),
        "-progress".into(),
        "pipe:1".into(),
        path_string(&render),
    ]);
    progress(Phase::Converting, None, None);
    process::stream(&engine.ffmpeg(), &args, &staging, cancel, |line, is_error| {
        if let Some(value) = line.strip_prefix("out_time_us=") {
            let percent = value.parse::<f64>().ok().zip(duration.filter(|d| *d > 0.0))
                .map(|(time, seconds)| (time / seconds / 10_000.0).clamp(0.0, 100.0));
            progress(Phase::Converting, percent, None);
        } else if is_error && !line.trim().is_empty() {
            log(line.into());
        }
    }).context("Не удалось собрать выбранный формат. Для несовместимых потоков выберите перекодирование или MKV.")?;
    let bytes = fs::metadata(&render)?.len();
    ensure!(bytes > 0, "Движок вернул пустой файл.");
    ensure!(!cancel.load(Ordering::Acquire), "Операция отменена.");
    progress(Phase::Saving, None, None);
    ensure!(!cancel.load(Ordering::Acquire), "Операция отменена.");
    let name = metadata::render_name(&output.filename, tags);
    let mut saved = Saved {
        path: PathBuf::new(),
        bytes,
        title: tags.title.clone(),
        artist: tags.artist.clone(),
        warnings,
    };
    saved.path = metadata::publish(&render, &output.destination, &name, extension, |target| {
        saved.path = target.to_path_buf();
        write_receipt(&staging, &saved)
    })?;
    Ok(saved)
}

fn staging_path(destination: &Path, id: &str) -> PathBuf {
    destination.join(".media-downloader").join(id)
}

pub fn write_receipt(staging: &Path, saved: &Saved) -> Result<()> {
    use std::io::Write;
    let temporary = staging.join("published.pending.json");
    let mut file = fs::File::create(&temporary)?;
    file.write_all(&serde_json::to_vec(saved)?)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temporary, staging.join("published.json"))?;
    Ok(())
}

pub fn recover_published(destination: &Path, id: &str) -> Result<Option<Saved>> {
    let staging = staging_path(destination, id);
    let receipt = staging.join("published.json");
    if !receipt.is_file() {
        return Ok(None);
    }
    let saved: Saved = serde_json::from_slice(&fs::read(receipt)?)?;
    let extension = saved
        .path
        .extension()
        .and_then(|value| value.to_str())
        .context("В записи сохранения нет расширения.")?;
    ensure!(
        saved.path.parent() == Some(destination),
        "В записи сохранения неверный путь."
    );
    if staging.join(format!("render.{extension}")).exists()
        || !fs::metadata(&saved.path).is_ok_and(|m| m.is_file() && m.len() == saved.bytes)
    {
        return Ok(None);
    }
    Ok(Some(saved))
}

pub fn cleanup_published(path: &Path, id: &str) -> Result<()> {
    let destination = path
        .parent()
        .context("У сохранённого файла нет родительской папки.")?;
    let staging = staging_path(destination, id);
    if staging.is_dir() {
        fs::remove_dir_all(&staging)
            .with_context(|| format!("Не удалось очистить {}", staging.display()))?;
    }
    if let Some(parent) = staging.parent() {
        let _ = fs::remove_dir(parent);
    }
    Ok(())
}

fn append_audio(
    args: &mut Vec<String>,
    output: &Output,
    stream: &Value,
    warnings: &mut Vec<String>,
) {
    let codec = match output.effective_audio_codec() {
        AudioCodec::Mp3 => "libmp3lame",
        AudioCodec::Aac => "aac",
        AudioCodec::Opus => "libopus",
        AudioCodec::Flac => "flac",
        AudioCodec::Pcm => match output.pcm_bits {
            24 => "pcm_s24le",
            32 => "pcm_s32le",
            _ => "pcm_s16le",
        },
        _ => "copy",
    };
    args.extend([
        "-map".into(),
        format!("0:{}", stream["index"]),
        "-c:a".into(),
        codec.into(),
    ]);
    if let Some(bitrate) = output.bitrate {
        args.extend(["-b:a".into(), format!("{bitrate}k")]);
        if codec == "libopus" {
            args.extend(["-vbr".into(), "off".into()]);
        }
    }
    if matches!(codec, "libmp3lame" | "libopus")
        && stream["channels"].as_u64().is_some_and(|n| n > 2)
    {
        args.extend(["-ac".into(), "2".into()]);
    }
    let source_rate = stream["sample_rate"]
        .as_str()
        .and_then(|v| v.parse::<u32>().ok());
    if let Some(rate) = output.sample_rate {
        let rate = if let Some(source) = source_rate.filter(|s| *s < rate) {
            warnings.push(format!(
                "Сохранена частота источника {source} Гц: повышение до {rate} Гц не улучшает аудио."
            ));
            source
        } else {
            rate
        };
        args.extend(["-ar".into(), rate.to_string()]);
    }
}

pub fn complete(job: &mut Job, saved: Saved) {
    job.phase = Phase::Completed;
    job.percent = Some(100.0);
    job.bytes = Some(saved.bytes);
    job.total = Some(saved.bytes);
    job.output_path = Some(saved.path);
    job.title = saved.title;
    job.artist = saved.artist;
    job.warnings = saved.warnings;
}
