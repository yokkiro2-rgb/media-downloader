use crate::{
    dependencies::Engine,
    downloader::{local_inspection, path_string, probe},
    model::{Input, Media, Metadata, Source},
    process,
    queue::Queue,
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};
use tauri::{
    Manager, UriSchemeContext, UriSchemeResponder, Wry,
    http::{Method, Request, Response, StatusCode, header},
};

#[derive(Serialize)]
pub struct ResultDetails {
    media: Media,
    pub(crate) cover: Option<Vec<u8>>,
    cover_error: Option<String>,
}

pub fn details(engine: &Engine, path: PathBuf) -> Result<ResultDetails> {
    let cancel = AtomicBool::new(false);
    let info = probe(engine, &path, &cancel)?;
    let cover_index = info["streams"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|stream| {
            (stream["disposition"]["attached_pic"].as_u64() == Some(1))
                .then(|| stream["index"].as_u64())
                .flatten()
        });
    let (cover, cover_error) = match cover_index.map(|index| extract_cover(engine, &path, index)) {
        Some(Ok(bytes)) => (Some(bytes), None),
        Some(Err(error)) => (None, Some(format!("{error:#}"))),
        None => (None, None),
    };
    let media = local_inspection(Input::Local(path), Source::Local, &info)?
        .items
        .into_iter()
        .next()
        .context("Не удалось прочитать данные файла.")?;
    Ok(ResultDetails {
        media,
        cover,
        cover_error,
    })
}

fn input(path: &Path) -> Vec<String> {
    vec![
        "-hide_banner".into(),
        "-nostdin".into(),
        "-v".into(),
        "error".into(),
        "-protocol_whitelist".into(),
        "file,pipe".into(),
        "-i".into(),
        path_string(path),
    ]
}

fn extract_cover(engine: &Engine, path: &Path, index: u64) -> Result<Vec<u8>> {
    let directory = tempfile::tempdir_in(&engine.data)?;
    let target = directory.path().join("cover.jpg");
    let mut args = input(path);
    args.extend([
        "-map".into(),
        format!("0:{index}"),
        "-frames:v".into(),
        "1".into(),
        "-vf".into(),
        "scale=320:320:force_original_aspect_ratio=decrease".into(),
        "-update".into(),
        "1".into(),
        path_string(&target),
    ]);
    process::capture(
        &engine.ffmpeg(),
        &args,
        &engine.data,
        &AtomicBool::new(false),
    )?;
    Ok(fs::read(target)?)
}

pub fn waveform(engine: &Engine, path: &Path) -> Result<Vec<f32>> {
    const BINS: usize = 240;
    const RATE: f64 = 8000.0;
    let cancel = AtomicBool::new(false);
    let info = probe(engine, path, &cancel)?;
    let duration = info["format"]["duration"]
        .as_str()
        .and_then(|value| value.parse::<f64>().ok());
    let window = duration
        .filter(|value| value.is_finite() && *value > 0.0)
        .map_or(RATE, |seconds| {
            (RATE * seconds / (BINS as f64 - 1.0)).ceil()
        })
        .clamp(256.0, 8_000_000.0) as u32;
    let filter = format!(
        "aresample=8000,asetnsamples=n={window}:p=0,astats=metadata=1:reset=1:measure_perchannel=none:measure_overall=Peak_level,ametadata=mode=print:key=lavfi.astats.Overall.Peak_level:file=-"
    );
    let mut args = input(path);
    args.extend([
        "-map".into(),
        "0:a:0".into(),
        "-af".into(),
        filter,
        "-f".into(),
        "null".into(),
        "-".into(),
    ]);
    let mut peaks: Vec<f32> = Vec::with_capacity(BINS);
    let (mut width, mut count) = (1, 0);
    process::stream(
        &engine.ffmpeg(),
        &args,
        &engine.data,
        &cancel,
        |line, is_error| {
            if is_error {
                return;
            }
            let Some(value) = line.strip_prefix("lavfi.astats.Overall.Peak_level=") else {
                return;
            };
            let Ok(db) = value.parse::<f32>() else { return };
            let sample = 10_f32.powf(db / 20.0).clamp(0.0, 1.0);
            if !sample.is_finite() {
                return;
            }
            if count == 0 {
                if peaks.len() == BINS {
                    peaks = peaks
                        .chunks_exact(2)
                        .map(|pair| pair[0].max(pair[1]))
                        .collect();
                    width *= 2;
                }
                peaks.push(sample);
            } else if let Some(last) = peaks.last_mut() {
                *last = last.max(sample);
            }
            count += 1;
            if count == width {
                count = 0;
            }
        },
    )?;
    ensure!(!peaks.is_empty(), "В файле нет читаемых аудиосэмплов.");
    Ok(peaks)
}

pub fn write_tags(engine: &Engine, path: &Path, tags: &Metadata) -> Result<(Metadata, u64)> {
    let fields = [
        ("title", &tags.title),
        ("artist", &tags.artist),
        ("album", &tags.album),
        ("date", &tags.date),
        ("comment", &tags.source_url),
    ];
    ensure!(!tags.title.trim().is_empty(), "Укажите название.");
    ensure!(
        fields
            .iter()
            .all(|(_, value)| value.len() <= 4096 && !value.contains('\0')),
        "Проверьте длину и формат тегов."
    );
    let original = fs::metadata(path)?;
    let parent = path.parent().context("У файла нет папки.")?;
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    ensure!(
        matches!(
            ext.as_str(),
            "wav" | "flac" | "mp3" | "m4a" | "mp4" | "mkv" | "webm" | "ogg" | "opus"
        ),
        "Редактирование тегов для этого контейнера недоступно."
    );
    let directory = tempfile::Builder::new()
        .prefix(".media-tags-")
        .tempdir_in(parent)?;
    let target = directory.path().join(format!("result.{ext}"));
    let mut args = input(path);
    args.extend(["-map".into(), "0".into(), "-c".into(), "copy".into()]);
    for (name, value) in fields {
        args.extend(["-metadata".into(), format!("{name}={value}")]);
        if matches!(ext.as_str(), "opus" | "ogg") {
            args.extend(["-metadata:s:a".into(), format!("{name}={value}")]);
        }
    }
    if ext == "mp3" {
        args.extend([
            "-id3v2_version".into(),
            "3".into(),
            "-metadata".into(),
            format!("WOAS={}", tags.source_url),
        ]);
    }
    args.push(path_string(&target));
    let cancel = AtomicBool::new(false);
    process::capture(&engine.ffmpeg(), &args, &engine.data, &cancel)?;
    let info = probe(engine, &target, &cancel)?;
    let saved = local_inspection(Input::Local(target.clone()), Source::Local, &info)?
        .items
        .into_iter()
        .next()
        .context("Не удалось проверить сохранённые теги.")?
        .metadata;
    ensure!(
        saved.title == tags.title
            && saved.artist == tags.artist
            && saved.album == tags.album
            && saved.date == tags.date
            && saved.source_url == tags.source_url,
        "Контейнер не сохранил один из введённых тегов. Исходный файл не изменён."
    );
    let converted = File::options().write(true).open(&target)?;
    let bytes = converted.metadata()?.len();
    converted.sync_all()?;
    drop(converted);
    let current = fs::metadata(path)?;
    ensure!(
        original.len() == current.len() && original.modified()? == current.modified()?,
        "Файл изменился во время редактирования. Откройте его заново."
    );
    replace_file(&target, path)
        .context("Не удалось заменить файл. Закройте его в других программах")?;
    Ok((saved, bytes))
}

#[cfg(windows)]
fn replace_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;
    let wide = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>()
    };
    let source = wide(source);
    let destination = wide(destination);
    if unsafe {
        ReplaceFileW(
            destination.as_ptr(),
            source.as_ptr(),
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(windows))]
fn replace_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::rename(source, destination)
}

pub fn serve(
    context: UriSchemeContext<'_, Wry>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let queue = context.app_handle().state::<Arc<Queue>>().inner().clone();
    let main = context.webview_label() == "main";
    tauri::async_runtime::spawn_blocking(move || {
        let response = if main {
            playback(&queue, &request)
        } else {
            Response::builder()
                .status(StatusCode::FORBIDDEN)
                .body(Vec::new())
                .ok()
        };
        responder.respond(response.unwrap_or_else(|| {
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Vec::new())
                .expect("404 response")
        }));
    });
}

fn playback(queue: &Queue, request: &Request<Vec<u8>>) -> Option<Response<Vec<u8>>> {
    let id = request.uri().path().strip_prefix('/')?;
    uuid::Uuid::parse_str(id).ok()?;
    let path = queue.file(id).ok()?;
    let mime = match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "opus" | "ogg" => "audio/ogg",
        "aac" => "audio/aac",
        "webm" => "video/webm",
        "mp4" => "video/mp4",
        "mkv" => "video/x-matroska",
        _ => return None,
    };
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let response = Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-store")
        .header("X-Content-Type-Options", "nosniff");
    if request.method() == Method::HEAD {
        return response
            .header(header::CONTENT_LENGTH, len)
            .body(Vec::new())
            .ok();
    }
    if request.method() != Method::GET {
        return None;
    }
    const MAX_RANGE: u64 = 2 * 1024 * 1024;
    let range = request.headers().get(header::RANGE);
    let (start, end) = match range {
        Some(header) => match header
            .to_str()
            .ok()
            .and_then(|value| byte_range(value, len))
        {
            Some((start, end)) => (start, end.min(start.saturating_add(MAX_RANGE - 1))),
            None => {
                return response
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{len}"))
                    .body(Vec::new())
                    .ok();
            }
        },
        None if len <= MAX_RANGE => {
            return response
                .header(header::CONTENT_LENGTH, len)
                .body(read_range(&mut file, 0, len)?)
                .ok();
        }
        None => return None,
    };
    let count = end + 1 - start;
    response
        .status(StatusCode::PARTIAL_CONTENT)
        .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"))
        .header(header::CONTENT_LENGTH, count)
        .body(read_range(&mut file, start, count)?)
        .ok()
}

fn read_range(file: &mut File, start: u64, count: u64) -> Option<Vec<u8>> {
    let mut bytes = vec![0; count as usize];
    file.seek(SeekFrom::Start(start)).ok()?;
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

fn byte_range(value: &str, len: u64) -> Option<(u64, u64)> {
    let last = len.checked_sub(1)?;
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    if start.is_empty() {
        let suffix: u64 = end.parse().ok()?;
        return (suffix > 0).then(|| (len.saturating_sub(suffix), last));
    }
    let start = start.parse().ok()?;
    let end = if end.is_empty() {
        last
    } else {
        end.parse::<u64>().ok()?.min(last)
    };
    (start <= end).then_some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_ranges_are_bounded_and_reject_invalid_requests() {
        assert_eq!(byte_range("bytes=3-", 10), Some((3, 9)));
        assert_eq!(byte_range("bytes=3-20", 10), Some((3, 9)));
        assert_eq!(byte_range("bytes=-4", 10), Some((6, 9)));
        assert_eq!(byte_range("bytes=-40", 10), Some((0, 9)));
        for value in [
            "bytes=10-",
            "bytes=-0",
            "bytes=6-5",
            "bytes=1-2,4-6",
            "items=1-2",
        ] {
            assert_eq!(byte_range(value, 10), None);
        }
        assert_eq!(byte_range("bytes=0-", 0), None);
    }
}
