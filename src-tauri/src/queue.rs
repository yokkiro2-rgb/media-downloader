use crate::{
    database::Database,
    dependencies::{Engine, EngineStatus},
    downloader::{self, Transfer},
    media_engine,
    model::{Job, Phase, Source, TaskRequest, now},
    presets::{self, Preset},
    settings::Settings,
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    collections::{HashMap, VecDeque},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{AppHandle, ipc::Channel};
use tauri_plugin_notification::NotificationExt;

#[derive(Clone, Serialize)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
pub enum Event {
    Job(Job),
    ResultUpdated(Job),
    Log(String),
    Problem(String),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub queue: Vec<Job>,
    pub presets: Vec<Preset>,
    pub settings: Settings,
    pub data_path: PathBuf,
    pub version: &'static str,
}

struct Running {
    job: Job,
    cancel: Arc<AtomicBool>,
}

struct Inner {
    db: Database,
    settings: Settings,
    queue_started: bool,
    running: HashMap<String, Arc<Mutex<Running>>>,
    subscribers: HashMap<String, Channel<Event>>,
    logs: VecDeque<String>,
}

pub struct Queue {
    pub engine: Engine,
    pub engine_update: tokio::sync::Mutex<()>,
    pub result_edit: Mutex<()>,
    pub waveform: tokio::sync::Mutex<()>,
    inner: Mutex<Inner>,
    app: AppHandle,
}

impl Queue {
    pub fn new(engine: Engine, default_folder: PathBuf, app: AppHandle) -> Result<Arc<Self>> {
        let db = Database::open(&engine.data.join("media.sqlite3"))
            .context("Не удалось открыть хранилище приложения")?;
        let settings = db.settings()?.unwrap_or(Settings {
            destination: default_folder,
            ..Settings::default()
        });
        Ok(Arc::new(Self {
            engine,
            engine_update: tokio::sync::Mutex::new(()),
            result_edit: Mutex::new(()),
            waveform: tokio::sync::Mutex::new(()),
            app,
            inner: Mutex::new(Inner {
                db,
                settings,
                queue_started: false,
                running: HashMap::new(),
                subscribers: HashMap::new(),
                logs: VecDeque::new(),
            }),
        }))
    }

    fn lock(&self) -> Result<MutexGuard<'_, Inner>> {
        self.inner.lock().map_err(|_| {
            anyhow::anyhow!("Очередь недоступна после внутренней ошибки. Перезапустите приложение.")
        })
    }

    pub fn subscribe(
        self: &Arc<Self>,
        window: String,
        on_event: Channel<Event>,
    ) -> Result<Snapshot> {
        let mut inner = self.lock()?;
        let start = window == "main" && !inner.queue_started;
        if start {
            inner.queue_started = true;
        }
        inner.subscribers.insert(window, on_event);
        let mut jobs = inner.db.jobs(true)?;
        for job in &mut jobs {
            if let Some(active) = inner.running.get(&job.id)
                && let Ok(active) = active.lock()
            {
                job.clone_from(&active.job);
            }
        }
        let snapshot = Snapshot {
            settings: inner.settings.clone(),
            queue: jobs,
            presets: get_presets(&inner)?,
            data_path: self.engine.data.clone(),
            version: env!("CARGO_PKG_VERSION"),
        };
        drop(inner);
        if start {
            self.pump()?;
        }
        Ok(snapshot)
    }

    pub fn engine_status(&self) -> EngineStatus {
        self.engine.status()
    }

    pub fn settings(&self) -> Result<Settings> {
        Ok(self.lock()?.settings.clone())
    }

    pub fn save_settings(self: &Arc<Self>, settings: Settings) -> Result<Vec<Preset>> {
        let mut inner = self.lock()?;
        inner.db.save_settings(&settings)?;
        inner.settings = settings;
        let presets = get_presets(&inner)?;
        drop(inner);
        self.pump()?;
        Ok(presets)
    }

    pub fn save_preset(&self, preset: Preset) -> Result<Vec<Preset>> {
        let inner = self.lock()?;
        inner.db.save_preset(preset)?;
        get_presets(&inner)
    }

    pub fn delete_preset(&self, id: &str) -> Result<Vec<Preset>> {
        let inner = self.lock()?;
        inner.db.delete_preset(id)?;
        get_presets(&inner)
    }

    pub fn enqueue(self: &Arc<Self>, mut requests: Vec<TaskRequest>) -> Result<Vec<Job>> {
        ensure!(!requests.is_empty(), "Выберите хотя бы один файл.");
        ensure!(
            requests.len() <= 1000,
            "Добавляйте не более 1000 элементов за один раз."
        );
        for request in &mut requests {
            let (input, source) = downloader::normalize(&request.media.input)?;
            request.media.input = input;
            request.media.source = source;
            if source == Source::SoundCloud {
                ensure!(
                    request.output.mode == crate::model::Mode::Audio,
                    "SoundCloud предоставляет только аудио."
                );
            }
            if let Some(tags) = &request.edited_metadata {
                ensure!(
                    !tags.title.trim().is_empty(),
                    "Название не должно быть пустым."
                );
                ensure!(
                    [
                        &tags.title,
                        &tags.artist,
                        &tags.album,
                        &tags.date,
                        &tags.source_url,
                        &tags.artwork
                    ]
                    .into_iter()
                    .all(|text| !text.contains('\0') && text.len() <= 8192),
                    "Поле метаданных слишком длинное или содержит запрещённый символ."
                );
            }
            request.output.validate()?;
        }
        let mut inner = self.lock()?;
        inner.db.add_all(requests)?;
        let jobs = inner.db.jobs(true)?;
        drop(inner);
        self.pump()?;
        Ok(jobs)
    }

    pub fn cancel(&self, id: &str) -> Result<Job> {
        let mut inner = self.lock()?;
        if let Some(active) = inner.running.get(id) {
            let active = active
                .lock()
                .map_err(|_| anyhow::anyhow!("Состояние задачи недоступно."))?;
            ensure!(active.job.phase != Phase::Saving, "Файл уже сохраняется.");
            active.cancel.store(true, Ordering::Release);
            return Ok(active.job.clone());
        }
        let mut job = inner.db.job(id)?;
        ensure!(job.phase == Phase::Queued, "Задача уже завершена.");
        job.phase = Phase::Cancelled;
        job.finished = Some(now());
        inner.db.update(&job)?;
        send(&mut inner, Event::Job(job.clone()));
        Ok(job)
    }

    pub fn retry(self: &Arc<Self>, id: &str) -> Result<Job> {
        let mut inner = self.lock()?;
        let mut job = inner.db.job(id)?;
        ensure!(
            job.phase.can_retry(),
            "Задачу нельзя повторить в текущем состоянии."
        );
        job.phase = Phase::Queued;
        job.message = None;
        job.finished = None;
        job.percent = None;
        job.bytes = None;
        job.total = None;
        job.speed = None;
        job.eta = None;
        inner.db.update(&job)?;
        send(&mut inner, Event::Job(job.clone()));
        drop(inner);
        self.pump()?;
        Ok(job)
    }

    pub fn history(&self, search: &str, source: Option<Source>) -> Result<Vec<Job>> {
        self.lock()?.db.history(search, source)
    }

    pub fn appearance(&self) -> Result<Option<String>> {
        self.lock()?.db.appearance()
    }

    pub fn save_appearance(&self, json: Option<&str>) -> Result<()> {
        self.lock()?.db.save_appearance(json)
    }

    pub fn file(&self, id: &str) -> Result<PathBuf> {
        let job = self.lock()?.db.job(id)?;
        ensure!(job.phase == Phase::Completed, "Задача ещё не завершена.");
        let path = job
            .output_path
            .context("У задачи ещё нет сохранённого файла.")?;
        ensure!(
            path.is_file(),
            "Файл перемещён или удалён: {}",
            path.display()
        );
        Ok(path)
    }

    pub fn update_result(
        &self,
        id: &str,
        metadata: &crate::model::Metadata,
        bytes: u64,
    ) -> Result<Job> {
        let mut inner = self.lock()?;
        let mut job = inner.db.job(id)?;
        ensure!(job.phase == Phase::Completed, "Задача ещё не завершена.");
        job.title.clone_from(&metadata.title);
        job.artist.clone_from(&metadata.artist);
        job.bytes = Some(bytes);
        job.total = Some(bytes);
        inner.db.update(&job)?;
        send(&mut inner, Event::ResultUpdated(job.clone()));
        Ok(job)
    }

    pub fn logs(&self) -> Result<Vec<String>> {
        let inner = self.lock()?;
        if !inner.logs.is_empty() {
            return Ok(inner.logs.iter().cloned().collect());
        }
        let path = self.engine.data.join("technical.log");
        if !path.is_file() {
            return Ok(Vec::new());
        }
        let content = std::fs::read_to_string(path)?;
        let mut lines: Vec<_> = content.lines().rev().take(500).map(str::to_owned).collect();
        lines.reverse();
        Ok(lines)
    }

    pub fn log(&self, line: String) {
        let line: String = line.chars().take(2500).collect();
        if let Ok(mut inner) = self.lock() {
            if inner.logs.len() >= 500 {
                inner.logs.pop_front();
            }
            inner.logs.push_back(line.clone());
            if let Err(error) = append_log(&self.engine.data.join("technical.log"), &line) {
                eprintln!("Не удалось записать журнал: {error:#}");
            }
            send(&mut inner, Event::Log(line));
        }
    }

    fn pump(self: &Arc<Self>) -> Result<()> {
        let mut inner = self.lock()?;
        while inner.running.len() < inner.settings.parallel {
            let Some((mut job, request)) = inner.db.next()? else {
                break;
            };
            job.phase = Phase::Preparing;
            inner.db.update(&job)?;
            let active = Arc::new(Mutex::new(Running {
                job: job.clone(),
                cancel: Arc::new(AtomicBool::new(false)),
            }));
            let id = job.id.clone();
            inner.running.insert(id.clone(), active.clone());
            send(&mut inner, Event::Job(job));
            let queue = self.clone();
            tauri::async_runtime::spawn_blocking(move || queue.work(id, active, request));
        }
        Ok(())
    }

    fn work(self: Arc<Self>, id: String, active: Arc<Mutex<Running>>, request: TaskRequest) {
        let cancel = {
            let state = match active.lock() {
                Ok(state) => state,
                Err(error) => {
                    self.log(format!("[{id}] {error}"));
                    return;
                }
            };
            state.cancel.clone()
        };
        self.log(format!("[{id}] Начало: {}", request.media.metadata.title));
        let result = media_engine::execute(
            &self.engine,
            &id,
            &request,
            &cancel,
            |phase, percent, transfer| self.progress(&active, phase, percent, transfer),
            |line| self.log(format!("[{id}] {line}")),
        );
        if let Err(error) = self.finish(&id, &active, result) {
            self.log(format!("[{id}] Не удалось обновить очередь: {error:#}"));
            if let Ok(mut inner) = self.lock() {
                send(&mut inner, Event::Problem(format!("{error:#}")));
            }
        }
        if let Err(error) = self.pump() {
            self.log(format!("Не удалось запустить следующую задачу: {error:#}"));
        }
    }

    fn progress(
        &self,
        active: &Mutex<Running>,
        phase: Phase,
        percent: Option<f64>,
        transfer: Option<Transfer>,
    ) {
        let Ok(mut inner) = self.lock() else { return };
        let Ok(mut active) = active.lock() else {
            return;
        };
        let job = &mut active.job;
        let changed = job.phase != phase;
        job.phase = phase;
        job.percent = percent;
        match transfer {
            Some(transfer) => {
                job.bytes = transfer.bytes;
                job.total = transfer.total;
                job.speed = transfer.speed;
                job.eta = transfer.eta;
            }
            None => {
                job.speed = None;
                job.eta = None;
            }
        }
        if changed && let Err(error) = inner.db.update(job) {
            send(
                &mut inner,
                Event::Problem(format!("Не удалось сохранить статус: {error:#}")),
            );
        }
        send(&mut inner, Event::Job(job.clone()));
    }

    fn finish(
        &self,
        id: &str,
        active: &Mutex<Running>,
        result: Result<media_engine::Saved>,
    ) -> Result<()> {
        let mut inner = self.lock()?;
        let mut active = active
            .lock()
            .map_err(|_| anyhow::anyhow!("Состояние задачи недоступно."))?;
        let cancelled = active.cancel.load(Ordering::Acquire);
        let job = &mut active.job;
        match result {
            Ok(saved) => media_engine::complete(job, saved),
            Err(error) if cancelled => {
                job.phase = Phase::Cancelled;
                job.message = Some(format!(
                    "Отменено. Частичные данные сохранены для повтора. {error:#}"
                ));
            }
            Err(error) => {
                job.phase = Phase::Failed;
                job.message = Some(format!("{error:#}"));
            }
        }
        job.speed = None;
        job.eta = None;
        job.finished = Some(now());
        inner.running.remove(id);
        inner.db.update(job)?;
        send(&mut inner, Event::Job(job.clone()));
        let notify = inner.settings.notifications && job.phase == Phase::Completed;
        drop(inner);
        if let Some(path) = &job.output_path
            && let Err(error) = media_engine::cleanup_published(path, id)
        {
            self.log(format!("[{id}] {error:#}"));
        }
        if let Some(message) = &job.message {
            self.log(format!("[{id}] {message}"));
        }
        if notify
            && let Err(error) = self
                .app
                .notification()
                .builder()
                .title("Файл сохранён")
                .body(&job.title)
                .show()
        {
            self.log(format!("Уведомление Windows: {error:#}"));
        }
        Ok(())
    }
}

fn get_presets(inner: &Inner) -> Result<Vec<Preset>> {
    let mut list = presets::builtins(&inner.settings);
    list.extend(inner.db.presets()?);
    Ok(list)
}

fn send(inner: &mut Inner, event: Event) {
    inner
        .subscribers
        .retain(|_, channel| channel.send(event.clone()).is_ok());
}

fn append_log(path: &Path, line: &str) -> Result<()> {
    if std::fs::metadata(path).is_ok_and(|m| m.len() > 2 * 1024 * 1024) {
        std::fs::rename(path, path.with_extension("previous.log"))?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(file, "{} {line}", now())?;
    Ok(())
}
