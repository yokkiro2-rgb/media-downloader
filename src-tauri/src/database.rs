use crate::{
    model::{Job, Phase, Source, TaskRequest},
    presets::Preset,
    settings::Settings,
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

pub struct Database(Connection);

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        let connection = Connection::open(path)?;
        connection.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=FULL;
             PRAGMA busy_timeout=5000;
             CREATE TABLE IF NOT EXISTS jobs (
               seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE,
               phase TEXT NOT NULL, job TEXT NOT NULL, request TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS jobs_phase ON jobs(phase, seq);
             CREATE TABLE IF NOT EXISTS settings (id INTEGER PRIMARY KEY CHECK(id=1), json TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS appearance (id INTEGER PRIMARY KEY CHECK(id=1), json TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS presets (id TEXT PRIMARY KEY NOT NULL, json TEXT NOT NULL);",
        )?;
        let db = Self(connection);
        for mut job in db.jobs(true)?.into_iter().filter(|j| j.phase.is_active()) {
            if job.phase == Phase::Saving {
                let request = db.request(&job.id)?;
                match crate::media_engine::recover_published(&request.output.destination, &job.id) {
                    Ok(Some(saved)) => {
                        crate::media_engine::complete(&mut job, saved);
                        job.finished = Some(crate::model::now());
                        db.update(&job)?;
                        if let Some(path) = &job.output_path
                            && let Err(error) =
                                crate::media_engine::cleanup_published(path, &job.id)
                        {
                            eprintln!("{error:#}");
                        }
                        continue;
                    }
                    Ok(None) => {}
                    Err(error) => {
                        job.message = Some(format!(
                            "Не удалось проверить результат после прерывания: {error:#}"
                        ));
                    }
                }
            }
            job.phase = Phase::Interrupted;
            job.message.get_or_insert_with(|| {
                "Работа прервалась. При повторе движок использует сохранившиеся части.".into()
            });
            db.update(&job)?;
        }
        Ok(db)
    }

    pub fn add_all(&mut self, requests: Vec<TaskRequest>) -> Result<()> {
        let transaction = self.0.transaction()?;
        for request in requests {
            let job = Job::new(&request);
            transaction.execute(
                "INSERT INTO jobs(id, phase, job, request) VALUES (?1, 'queued', ?2, ?3)",
                params![
                    job.id,
                    serde_json::to_string(&job)?,
                    serde_json::to_string(&request)?
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn job(&self, id: &str) -> Result<Job> {
        let json: Option<String> = self
            .0
            .query_row("SELECT job FROM jobs WHERE id=?1", [id], |r| r.get(0))
            .optional()?;
        Ok(serde_json::from_str(&json.context("Задача не найдена.")?)?)
    }

    fn request(&self, id: &str) -> Result<TaskRequest> {
        let json: String =
            self.0
                .query_row("SELECT request FROM jobs WHERE id=?1", [id], |row| {
                    row.get(0)
                })?;
        Ok(serde_json::from_str(&json)?)
    }

    pub fn jobs(&self, queue: bool) -> Result<Vec<Job>> {
        let sql = if queue {
            "SELECT job FROM jobs WHERE phase <> 'completed' ORDER BY seq"
        } else {
            "SELECT job FROM jobs WHERE phase = 'completed' ORDER BY json_extract(job, '$.finished') DESC, seq DESC"
        };
        let mut query = self.0.prepare(sql)?;
        query
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|row| Ok(serde_json::from_str(&row?)?))
            .collect()
    }

    pub fn history(&self, search: &str, source: Option<Source>) -> Result<Vec<Job>> {
        let search = search.trim().to_lowercase();
        Ok(self
            .jobs(false)?
            .into_iter()
            .filter(|job| {
                source.is_none_or(|source| job.source == source)
                    && (search.is_empty()
                        || job.title.to_lowercase().contains(&search)
                        || job.artist.to_lowercase().contains(&search)
                        || job.output_path.as_ref().is_some_and(|path| {
                            path.to_string_lossy().to_lowercase().contains(&search)
                        }))
            })
            .collect())
    }

    pub fn next(&self) -> Result<Option<(Job, TaskRequest)>> {
        let next: Option<(String, String)> = self
            .0
            .query_row(
                "SELECT job, request FROM jobs WHERE phase = 'queued' ORDER BY seq LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        next.map(|(job, request)| {
            Ok((serde_json::from_str(&job)?, serde_json::from_str(&request)?))
        })
        .transpose()
    }

    pub fn update(&self, job: &Job) -> Result<()> {
        let phase = serde_json::to_value(job.phase)?;
        self.0.execute(
            "UPDATE jobs SET phase=?2, job=?3 WHERE id=?1",
            params![job.id, phase.as_str(), serde_json::to_string(job)?],
        )?;
        Ok(())
    }

    pub fn settings(&self) -> Result<Option<Settings>> {
        let json: Option<String> = self
            .0
            .query_row("SELECT json FROM settings WHERE id=1", [], |r| r.get(0))
            .optional()?;
        json.map(|s| Ok(serde_json::from_str(&s)?)).transpose()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        settings.validate()?;
        self.0.execute(
            "INSERT OR REPLACE INTO settings VALUES (1, ?1)",
            [serde_json::to_string(settings)?],
        )?;
        Ok(())
    }

    pub fn appearance(&self) -> Result<Option<String>> {
        Ok(self
            .0
            .query_row("SELECT json FROM appearance WHERE id=1", [], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn save_appearance(&self, json: Option<&str>) -> Result<()> {
        if let Some(json) = json {
            ensure!(
                json.len() <= 1024 * 1024,
                "Настройки внешнего вида превышают 1 МиБ."
            );
            ensure!(
                serde_json::from_str::<serde_json::Value>(json)?.is_object(),
                "Неверные настройки внешнего вида."
            );
            self.0
                .execute("INSERT OR REPLACE INTO appearance VALUES (1, ?1)", [json])?;
        } else {
            self.0.execute("DELETE FROM appearance WHERE id=1", [])?;
        }
        Ok(())
    }

    pub fn presets(&self) -> Result<Vec<Preset>> {
        let mut query = self.0.prepare("SELECT json FROM presets ORDER BY rowid")?;
        query
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|row| Ok(serde_json::from_str(&row?)?))
            .collect()
    }

    pub fn save_preset(&self, mut preset: Preset) -> Result<()> {
        ensure!(
            !preset.builtin && !preset.name.trim().is_empty() && preset.name.chars().count() <= 64,
            "Укажите имя пользовательского пресета (до 64 символов)."
        );
        preset.output.validate()?;
        if preset.id.is_empty() {
            preset.id = uuid::Uuid::new_v4().to_string();
        }
        ensure!(
            uuid::Uuid::parse_str(&preset.id).is_ok(),
            "Неверный ID пресета."
        );
        self.0.execute(
            "INSERT INTO presets VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET json=excluded.json",
            params![preset.id, serde_json::to_string(&preset)?],
        )?;
        Ok(())
    }

    pub fn delete_preset(&self, id: &str) -> Result<()> {
        ensure!(
            self.0.execute("DELETE FROM presets WHERE id=?1", [id])? == 1,
            "Пользовательский пресет не найден."
        );
        Ok(())
    }
}
