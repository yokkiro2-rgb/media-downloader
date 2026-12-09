use crate::{
    dependencies::EngineStatus,
    downloader,
    model::{Input, Inspection, Job, Metadata, Source, TaskRequest},
    presets::Preset,
    queue::{Event, Queue, Snapshot},
    results::{self, ResultDetails},
    settings::Settings,
};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};
use tauri::{
    AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, ipc::Channel,
};
use tauri_plugin_opener::OpenerExt;

type Reply<T> = Result<T, String>;
type AppState<'a> = State<'a, Arc<Queue>>;

fn error(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

#[tauri::command]
pub fn subscribe(
    window: WebviewWindow,
    state: AppState<'_>,
    on_event: Channel<Event>,
) -> Reply<Snapshot> {
    state
        .subscribe(window.label().into(), on_event)
        .map_err(error)
}

#[tauri::command]
pub async fn inspect(state: AppState<'_>, input: Input) -> Reply<Inspection> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let output = downloader::inspect(&state.engine, &input, &AtomicBool::new(false));
        if let Err(error) = &output {
            state.log(format!("Предпросмотр: {error:#}"));
        }
        output.map_err(error)
    })
    .await
    .map_err(error)?
}

#[tauri::command]
pub fn enqueue(state: AppState<'_>, requests: Vec<TaskRequest>) -> Reply<Vec<Job>> {
    state.enqueue(requests).map_err(error)
}

#[tauri::command]
pub fn cancel(state: AppState<'_>, id: String) -> Reply<Job> {
    state.cancel(&id).map_err(error)
}

#[tauri::command]
pub fn retry(state: AppState<'_>, id: String) -> Reply<Job> {
    state.retry(&id).map_err(error)
}

#[tauri::command]
pub fn history(state: AppState<'_>, search: String, source: Option<Source>) -> Reply<Vec<Job>> {
    state.history(&search, source).map_err(error)
}

#[tauri::command]
pub fn save_settings(state: AppState<'_>, settings: Settings) -> Reply<Vec<Preset>> {
    state.save_settings(settings).map_err(error)
}

#[tauri::command]
pub fn appearance(state: AppState<'_>) -> Reply<Option<String>> {
    state.appearance().map_err(error)
}

#[tauri::command]
pub fn save_appearance(state: AppState<'_>, json: Option<String>) -> Reply<()> {
    state.save_appearance(json.as_deref()).map_err(error)
}

#[tauri::command]
pub fn save_preset(state: AppState<'_>, preset: Preset) -> Reply<Vec<Preset>> {
    state.save_preset(preset).map_err(error)
}

#[tauri::command]
pub fn delete_preset(state: AppState<'_>, id: String) -> Reply<Vec<Preset>> {
    state.delete_preset(&id).map_err(error)
}

#[tauri::command]
pub fn open_result(app: AppHandle, state: AppState<'_>, id: String, reveal: bool) -> Reply<()> {
    let path = state.file(&id).map_err(error)?;
    if reveal {
        app.opener().reveal_item_in_dir(path).map_err(error)
    } else {
        app.opener()
            .open_path(path.to_string_lossy(), None::<&str>)
            .map_err(error)
    }
}

#[tauri::command]
pub async fn result_details(state: AppState<'_>, id: String) -> Reply<ResultDetails> {
    let queue = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let path = queue.file(&id).map_err(error)?;
        results::details(&queue.engine, path).map_err(error)
    })
    .await
    .map_err(error)?
}

#[tauri::command]
pub async fn result_waveform(state: AppState<'_>, id: String) -> Reply<Vec<f32>> {
    let queue = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = queue
            .waveform
            .try_lock()
            .map_err(|_| "Уже строится звуковая волна. Повторите после завершения.")?;
        let path = queue.file(&id).map_err(error)?;
        results::waveform(&queue.engine, &path).map_err(error)
    })
    .await
    .map_err(error)?
}

#[tauri::command]
pub async fn save_result_tags(state: AppState<'_>, id: String, tags: Metadata) -> Reply<Job> {
    let queue = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = queue
            .result_edit
            .try_lock()
            .map_err(|_| "Сохранение тегов уже выполняется.")?;
        let path = queue.file(&id).map_err(error)?;
        let (saved, bytes) = results::write_tags(&queue.engine, &path, &tags).map_err(error)?;
        queue
            .update_result(&id, &saved, bytes)
            .map_err(|err| format!("Теги записаны, но историю не удалось обновить: {err:#}"))
    })
    .await
    .map_err(error)?
}

#[tauri::command]
pub async fn drag_result(window: WebviewWindow, state: AppState<'_>, id: String) -> Reply<()> {
    #[cfg(windows)]
    {
        if window.label() != "main" {
            return Err("Перетаскивание доступно в основном окне.".into());
        }
        let path = state.file(&id).map_err(error)?;
        let (send, receive) = tokio::sync::oneshot::channel();
        let target = window.clone();
        window
            .run_on_main_thread(move || {
                let result = target
                    .hwnd()
                    .map_err(error)
                    .and_then(|hwnd| crate::windows_drag::drag(hwnd, &path).map_err(error));
                let _ = send.send(result);
            })
            .map_err(error)?;
        receive.await.map_err(error)?
    }
    #[cfg(not(windows))]
    {
        let _ = (window, state, id);
        Err("Нативное перетаскивание доступно в Windows.".into())
    }
}

#[tauri::command]
pub async fn open_logs(app: AppHandle) -> Reply<()> {
    if let Some(window) = app.get_webview_window("logs") {
        return window.set_focus().map_err(error);
    }
    WebviewWindowBuilder::new(&app, "logs", WebviewUrl::App("index.html?logs".into()))
        .title("Media Downloader — Технический журнал")
        .inner_size(850.0, 480.0)
        .min_inner_size(470.0, 260.0)
        .build()
        .map(|_| ())
        .map_err(error)
}

#[tauri::command]
pub fn technical_logs(state: AppState<'_>) -> Reply<Vec<String>> {
    state.logs().map_err(error)
}

#[tauri::command]
pub async fn engine_status(state: AppState<'_>) -> Reply<EngineStatus> {
    let queue = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || queue.engine_status())
        .await
        .map_err(error)
}

#[tauri::command]
pub async fn engine_check(state: AppState<'_>) -> Reply<String> {
    state.engine.check().await.map_err(error)
}

#[tauri::command]
pub async fn engine_update(state: AppState<'_>) -> Reply<String> {
    let _guard = state.engine_update.lock().await;
    let version = state.engine.update().await.map_err(error)?;
    state.log(format!("Активирован yt-dlp {version} (SHA-256 проверен)."));
    Ok(version)
}

#[tauri::command]
pub async fn engine_rollback(state: AppState<'_>) -> Reply<()> {
    let _guard = state.engine_update.lock().await;
    state.engine.rollback().map_err(error)?;
    state.log("Восстановлена предыдущая версия yt-dlp.".into());
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    inputs: Vec<Input>,
    skipped: usize,
}

#[tauri::command]
pub async fn import_paths(paths: Vec<PathBuf>) -> Reply<Imported> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut inputs = Vec::new();
        let mut skipped = 0;
        for path in paths {
            let ext = path
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or_default();
            if ext.eq_ignore_ascii_case("txt") || ext.eq_ignore_ascii_case("url") {
                let info = std::fs::metadata(&path).map_err(error)?;
                if info.len() > 2 * 1024 * 1024 {
                    return Err("Список ссылок превышает 2 МиБ.".into());
                }
                let bytes = std::fs::read(&path).map_err(error)?;
                let data = if let Some((bytes, little_endian)) = bytes
                    .strip_prefix(&[0xff, 0xfe])
                    .map(|bytes| (bytes, true))
                    .or_else(|| {
                        bytes
                            .strip_prefix(&[0xfe, 0xff])
                            .map(|bytes| (bytes, false))
                    }) {
                    if bytes.len() % 2 != 0 {
                        return Err("Повреждённый список UTF-16.".into());
                    }
                    let words: Vec<_> = bytes
                        .chunks_exact(2)
                        .map(|pair| {
                            let pair = [pair[0], pair[1]];
                            if little_endian {
                                u16::from_le_bytes(pair)
                            } else {
                                u16::from_be_bytes(pair)
                            }
                        })
                        .collect();
                    String::from_utf16(&words).map_err(error)?
                } else {
                    String::from_utf8(bytes)
                        .map_err(|_| "Сохраните список в UTF-8 или UTF-16 с BOM.".to_string())?
                };
                for line in data
                    .trim_start_matches('\u{feff}')
                    .lines()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && !s.starts_with('#') && !s.starts_with('['))
                {
                    if let Ok((input, _)) =
                        downloader::remote(line.strip_prefix("URL=").unwrap_or(line))
                    {
                        if !inputs.contains(&input) {
                            inputs.push(input);
                        }
                    } else {
                        skipped += 1;
                    }
                }
            } else if let Ok((input, _)) = downloader::normalize(&Input::Local(path)) {
                if !inputs.contains(&input) {
                    inputs.push(input);
                }
            } else {
                skipped += 1;
            }
        }
        Ok(Imported { inputs, skipped })
    })
    .await
    .map_err(error)?
}

#[tauri::command]
pub fn hide_main(app: AppHandle) -> Reply<()> {
    app.get_webview_window("main")
        .ok_or("Окно не найдено".to_string())?
        .hide()
        .map_err(error)
}
