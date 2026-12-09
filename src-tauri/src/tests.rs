use crate::{
    database::Database,
    dependencies::Engine,
    downloader, media_engine,
    model::{Format, Input, Metadata, Mode, Output, Phase, Source, TaskRequest},
    presets::Preset,
    process, results,
    settings::Settings,
};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Result<Self> {
        let parent = std::env::temp_dir().join("opencode");
        fs::create_dir_all(&parent)?;
        let path = parent.join(format!("media-downloader-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }

    fn engine(&self) -> Result<Engine> {
        Engine::new(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("engine"),
            self.0.join("data"),
        )
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("{}: {error}", self.0.display());
        }
    }
}

fn ffmpeg(engine: &Engine, args: &[&str], output: &Path) -> Result<()> {
    let args = ["-hide_banner", "-loglevel", "error", "-y"]
        .into_iter()
        .chain(args.iter().copied())
        .map(str::to_owned)
        .chain([downloader::path_string(output)])
        .collect::<Vec<_>>();
    process::stream(
        &engine.ffmpeg(),
        &args,
        &engine.data,
        &AtomicBool::new(false),
        |line, _| eprintln!("{line}"),
    )
}

fn fixture(engine: &Engine, dir: &Path) -> Result<PathBuf> {
    let file = dir.join("источник & sample.mp4");
    ffmpeg(
        engine,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x240:r=24:d=1",
            "-f",
            "lavfi",
            "-i",
            "sine=sample_rate=44100:duration=1",
            "-c:v",
            "libx264",
            "-threads",
            "2",
            "-c:a",
            "aac",
        ],
        &file,
    )?;
    Ok(file)
}

#[test]
fn sqlite_recovers_interrupted_tasks_and_persists_history_settings_and_presets() -> Result<()> {
    let dir = TestDir::new()?;
    let path = dir.0.join("state.sqlite");
    let mut db = Database::open(&path)?;
    let settings = Settings {
        parallel: 3,
        clipboard: true,
        destination: dir.0.clone(),
        ..Settings::default()
    };
    db.save_settings(&settings)?;
    assert!(db.appearance()?.is_none());
    db.save_appearance(Some(r#"{"state":{"themeId":"primary"},"version":0}"#))?;
    assert!(db.save_appearance(Some("[]")).is_err());
    assert!(
        db.appearance()?
            .is_some_and(|json| json.contains("primary"))
    );
    let output = Output {
        destination: dir.0.clone(),
        ..Output::default()
    };
    db.save_preset(Preset {
        id: String::new(),
        name: "Проверка".into(),
        description: String::new(),
        builtin: false,
        output: output.clone(),
    })?;
    let input = Input::Remote("https://www.youtube.com/watch?v=jNQXAC9IVRw".into());
    let request = TaskRequest {
        media: crate::model::Media {
            input,
            source: Source::YouTube,
            metadata: Metadata {
                title: "Музыкальный тест".into(),
                ..Metadata::default()
            },
            duration: None,
            formats: vec![],
        },
        output,
        edited_metadata: None,
    };
    db.add_all(vec![request.clone(), request.clone(), request])?;
    let (mut job, _) = db.next()?.context("empty queue")?;
    job.phase = Phase::Downloading;
    db.update(&job)?;
    let (mut completed, _) = db.next()?.context("second job missing")?;
    completed.phase = Phase::Completed;
    db.update(&completed)?;
    let (mut saving, _) = db.next()?.context("third job missing")?;
    saving.phase = Phase::Saving;
    db.update(&saving)?;
    let saved_path = dir.0.join("saved.mp3");
    fs::write(&saved_path, b"saved")?;
    let staging = dir.0.join(".media-downloader").join(&saving.id);
    fs::create_dir_all(&staging)?;
    media_engine::write_receipt(
        &staging,
        &media_engine::Saved {
            path: saved_path.clone(),
            bytes: 5,
            title: "Recovered".into(),
            artist: String::new(),
            warnings: vec![],
        },
    )?;
    drop(db);

    let db = Database::open(&path)?;
    assert_eq!(db.job(&job.id)?.phase, Phase::Interrupted);
    assert_eq!(db.job(&saving.id)?.output_path, Some(saved_path));
    assert_eq!(db.job(&saving.id)?.phase, Phase::Completed);
    assert!(!staging.exists());
    assert_eq!(db.history("муЗЫКА", Some(Source::YouTube))?.len(), 1);
    assert!(db.history("музыка", Some(Source::SoundCloud))?.is_empty());
    assert_eq!(db.settings()?.unwrap().parallel, 3);
    let preset = db.presets()?.pop().unwrap();
    assert_eq!(preset.name, "Проверка");
    db.delete_preset(&preset.id)?;
    assert!(db.presets()?.is_empty());
    Ok(())
}

#[test]
fn result_inspector_reads_cover_and_waveform_and_preserves_samples_when_retagging() -> Result<()> {
    let dir = TestDir::new()?;
    let engine = dir.engine()?;
    let cover = dir.0.join("Cover.jpg");
    ffmpeg(
        &engine,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=48x48:d=1",
            "-frames:v",
            "1",
            "-update",
            "1",
        ],
        &cover,
    )?;
    let file = dir.0.join("Проверка & result.mp3");
    ffmpeg(
        &engine,
        &[
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=2",
            "-i",
            &downloader::path_string(&cover),
            "-map",
            "0:a",
            "-map",
            "1:v",
            "-af",
            "volume=if(lt(t\\,1)\\,0\\,1):eval=frame",
            "-c:a",
            "libmp3lame",
            "-c:v",
            "copy",
            "-disposition:v",
            "attached_pic",
            "-metadata",
            "title=Original",
        ],
        &file,
    )?;
    let details = results::details(&engine, file.clone())?;
    assert!(
        details
            .cover
            .is_some_and(|data| data.starts_with(&[0xff, 0xd8]))
    );
    let peaks = results::waveform(&engine, &file)?;
    assert!((20..=240).contains(&peaks.len()));
    assert!(peaks.iter().take(10).all(|peak| *peak < 0.01));
    assert!(peaks.iter().rev().take(10).any(|peak| *peak > 0.05));
    let original = fs::read(&file)?;
    assert!(results::write_tags(&engine, &file, &Metadata::default()).is_err());
    assert_eq!(fs::read(&file)?, original);
    let tags = Metadata {
        title: "Новый заголовок".into(),
        artist: "Demo Artist".into(),
        ..Metadata::default()
    };
    let (saved, bytes) = results::write_tags(&engine, &file, &tags)?;
    assert_eq!(saved.title, tags.title);
    assert_eq!(saved.artist, tags.artist);
    assert_eq!(bytes, fs::metadata(&file)?.len());
    assert_eq!(results::waveform(&engine, &file)?, peaks);
    assert!(results::details(&engine, file)?.cover.is_some());
    Ok(())
}

#[test]
fn local_conversion_tags_artwork_and_collision() -> Result<()> {
    let dir = TestDir::new()?;
    let engine = dir.engine()?;
    let input = fixture(&engine, &dir.0)?;
    let cover = dir.0.join("cover.png");
    ffmpeg(
        &engine,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=blue:s=64x64",
            "-frames:v",
            "1",
            "-threads",
            "1",
        ],
        &cover,
    )?;
    let cancel = AtomicBool::new(false);
    let media = downloader::inspect(&engine, &Input::Local(input), &cancel)?
        .items
        .remove(0);
    let tags = Metadata {
        title: "с тобою: тест".into(),
        artist: "Ёлка".into(),
        album: "Моя музыка".into(),
        date: "2026-02-01".into(),
        artwork: downloader::path_string(&cover),
        source_url: "https://soundcloud.com/test/example".into(),
    };
    let dest = dir.0.join("вывод & тест");
    fs::create_dir(&dest)?;
    let collision = dest.join("Ёлка — с тобою_ тест.mp3");
    fs::write(&collision, b"existing")?;
    for (format, codec, cover_expected) in [
        (Format::Mp3, "mp3", true),
        (Format::M4a, "aac", true),
        (Format::Flac, "flac", true),
        (Format::Wav, "pcm_s24le", false),
        (Format::Opus, "opus", false),
        (Format::Original, "aac", true),
    ] {
        let request = TaskRequest {
            media: media.clone(),
            output: Output {
                format,
                pcm_bits: 24,
                bitrate: (format == Format::Mp3).then_some(320),
                destination: dest.clone(),
                filename: "{artist} — {title}".into(),
                ..Output::default()
            },
            edited_metadata: Some(tags.clone()),
        };
        let id = uuid::Uuid::new_v4().to_string();
        let saved = media_engine::execute(
            &engine,
            &id,
            &request,
            &cancel,
            |_, _, _| {},
            |line| eprintln!("{line}"),
        )?;
        let info = downloader::probe(&engine, &saved.path, &cancel)?;
        let streams = info["streams"].as_array().unwrap();
        let query_tags = if format == Format::Opus {
            &streams[0]["tags"]
        } else {
            &info["format"]["tags"]
        };
        assert_eq!(query_tags["artist"], tags.artist, "{format:?}");
        assert_eq!(query_tags["title"], tags.title, "{format:?}");
        let inspection = downloader::inspect(&engine, &Input::Local(saved.path.clone()), &cancel)?;
        assert_eq!(inspection.items[0].metadata.artist, tags.artist);
        assert_eq!(streams[0]["codec_name"], codec);
        let found_cover = streams
            .iter()
            .any(|s| s["disposition"]["attached_pic"] == 1);
        assert_eq!(found_cover, cover_expected, "{format:?}");
        if format == Format::Mp3 {
            assert!(saved.path.ends_with("Ёлка — с тобою_ тест (2).mp3"));
            assert_eq!(streams[0]["bit_rate"], "320000");
        }
        media_engine::cleanup_published(&saved.path, &id)?;
        assert!(!dest.join(".media-downloader").join(&id).exists());
    }
    assert_eq!(fs::read(collision)?, b"existing");
    Ok(())
}

#[test]
fn local_video_modes_and_effective_resolution() -> Result<()> {
    use crate::model::{AudioCodec, VideoCodec};
    let dir = TestDir::new()?;
    let engine = dir.engine()?;
    let input = fixture(&engine, &dir.0)?;
    let cancel = AtomicBool::new(false);
    let media = downloader::inspect(&engine, &Input::Local(input), &cancel)?
        .items
        .remove(0);
    for (mode, format, video_codec, audio_codec) in [
        (Mode::Video, Format::Mp4, VideoCodec::Copy, AudioCodec::Copy),
        (Mode::Both, Format::Mkv, VideoCodec::Copy, AudioCodec::Copy),
        (Mode::Both, Format::Webm, VideoCodec::Vp9, AudioCodec::Opus),
    ] {
        let request = TaskRequest {
            media: media.clone(),
            output: Output {
                mode,
                format,
                video_codec,
                audio_codec,
                destination: dir.0.join("video"),
                height: (format == Format::Webm).then_some(144),
                cover: false,
                ..Output::default()
            },
            edited_metadata: None,
        };
        let saved = media_engine::execute(
            &engine,
            &uuid::Uuid::new_v4().to_string(),
            &request,
            &cancel,
            |_, _, _| {},
            |line| eprintln!("{line}"),
        )?;
        let info = downloader::probe(&engine, &saved.path, &cancel)?;
        let streams = info["streams"].as_array().unwrap();
        assert_eq!(streams.len(), if mode == Mode::Video { 1 } else { 2 });
        assert_eq!(streams[0]["codec_type"], "video");
        if format == Format::Webm {
            assert_eq!(streams[0]["height"], 144);
        }
    }
    Ok(())
}

#[test]
fn running_process_can_be_cancelled() -> Result<()> {
    let dir = TestDir::new()?;
    let engine = dir.engine()?;
    let cancel = AtomicBool::new(false);
    let start = std::time::Instant::now();
    let args = [
        "-nostdin",
        "-hide_banner",
        "-re",
        "-f",
        "lavfi",
        "-i",
        "sine=duration=20",
        "-progress",
        "pipe:1",
        "-f",
        "null",
        "-",
    ]
    .map(str::to_owned);
    let stopped = process::stream(&engine.ffmpeg(), &args, &dir.0, &cancel, |line, _| {
        if line.starts_with("out_time_us=") {
            cancel.store(true, Ordering::Release);
        }
    });
    ensure!(
        stopped.is_err() && cancel.load(Ordering::Acquire) && start.elapsed().as_secs() < 10,
        "process not cancelled"
    );
    Ok(())
}

#[test]
#[ignore = "uses YouTube and SoundCloud"]
fn live_sites_playlist_and_download_matrix() -> Result<()> {
    let dir = TestDir::new()?;
    let engine = dir.engine()?;
    let cancel = AtomicBool::new(false);
    let url = |value: &str| Input::Remote(value.to_owned());
    for link in [
        "https://www.youtube.com/playlist?list=PLrAXtmErZgOeiKm4sgNOknGvNjby9efdf",
        "https://soundcloud.com/the-concept-band/sets/the-royal-concept-ep",
    ] {
        let playlist = downloader::inspect(&engine, &url(link), &cancel)?;
        assert!(
            playlist.playlist
                && playlist.items.len() >= 2
                && !playlist.items[0].metadata.title.is_empty()
        );
        if playlist.items[0].source == Source::YouTube {
            let detail = downloader::inspect(&engine, &playlist.items[0].input, &cancel)?;
            assert!(!detail.playlist && !detail.items[0].formats.is_empty());
        }
    }
    let soundcloud = std::env::var("MEDIA_DOWNLOADER_SOUNDCLOUD_TEST_URL").ok();
    for (link, mode, format) in [
        (
            "https://www.youtube.com/watch?v=jNQXAC9IVRw",
            Mode::Both,
            Format::Mp4,
        ),
        (
            "https://www.youtube.com/watch?v=jNQXAC9IVRw",
            Mode::Video,
            Format::Webm,
        ),
        (
            "https://www.youtube.com/watch?v=jNQXAC9IVRw",
            Mode::Audio,
            Format::Original,
        ),
    ]
    .into_iter()
    .chain(
        soundcloud
            .as_deref()
            .map(|link| (link, Mode::Audio, Format::Mp3)),
    ) {
        let media = downloader::inspect(&engine, &url(link), &cancel)?
            .items
            .remove(0);
        let request = TaskRequest {
            media,
            output: Output {
                mode,
                format,
                destination: dir.0.join("live"),
                height: (mode != Mode::Audio).then_some(360),
                ..Output::default()
            },
            edited_metadata: None,
        };
        let saved = media_engine::execute(
            &engine,
            &uuid::Uuid::new_v4().to_string(),
            &request,
            &cancel,
            |phase, _, _| eprintln!("{phase:?}"),
            |line| eprintln!("{line}"),
        )?;
        assert!(saved.bytes > 1024 && saved.path.is_file());
        let info = downloader::probe(&engine, &saved.path, &cancel)?;
        let streams = info["streams"].as_array().unwrap();
        assert_eq!(
            streams.iter().any(|s| s["codec_type"] == "audio"),
            mode != Mode::Video
        );
        assert_eq!(
            streams
                .iter()
                .any(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1),
            mode != Mode::Audio
        );
        assert!(
            !saved
                .path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .contains("[jNQXAC9IVRw]")
        );
    }
    Ok(())
}

#[test]
#[ignore = "uses a public YouTube sample and HTTP range requests"]
fn live_partial_download_resumes() -> Result<()> {
    let dir = TestDir::new()?;
    let engine = dir.engine()?;
    let staging = dir.0.join("partial");
    fs::create_dir(&staging)?;
    let cancel = AtomicBool::new(false);
    let output = Output {
        mode: Mode::Video,
        format: Format::Mp4,
        height: Some(360),
        cover: false,
        destination: dir.0.clone(),
        ..Output::default()
    };
    let url = "https://www.youtube.com/watch?v=YE7VzlLtp-4";
    let stopped = downloader::download(
        &engine,
        url,
        Source::YouTube,
        &output,
        &staging,
        &cancel,
        |event| {
            if let downloader::DownloadEvent::Transfer(transfer) = event
                && transfer.bytes.is_some_and(|bytes| bytes >= 64 * 1024)
                && transfer.percent.is_some_and(|percent| percent < 95.0)
                && fs::metadata(staging.join("source.mp4.part")).is_ok_and(|part| part.len() > 0)
            {
                cancel.store(true, Ordering::Release);
            }
        },
    );
    ensure!(
        stopped.is_err() && cancel.load(Ordering::Acquire),
        "download not stopped during transfer"
    );
    let partial = fs::read_dir(&staging)?
        .filter_map(|entry| entry.ok())
        .find(|entry| entry.path().extension().is_some_and(|ext| ext == "part"))
        .context("interrupted transfer did not leave a partial file")?
        .metadata()?
        .len();
    assert!(partial > 0);
    let mut first_bytes = None;
    let finished = downloader::download(
        &engine,
        url,
        Source::YouTube,
        &output,
        &staging,
        &AtomicBool::new(false),
        |event| {
            if let downloader::DownloadEvent::Transfer(transfer) = event
                && first_bytes.is_none()
            {
                first_bytes = transfer.bytes;
            }
        },
    )?;
    assert!(fs::metadata(finished.path)?.len() > partial);
    assert!(
        first_bytes.is_some_and(|bytes| bytes >= partial),
        "transfer restarted instead of continuing at byte {partial}: {first_bytes:?}"
    );
    eprintln!("Resumed YouTube transfer from {partial} retained bytes.");
    Ok(())
}
