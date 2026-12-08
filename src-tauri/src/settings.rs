use crate::model::Output;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme: Theme,
    pub parallel: usize,
    pub clipboard: bool,
    pub notifications: bool,
    pub tray: bool,
    pub automatic_updates: bool,
    pub destination: PathBuf,
    pub filename: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            parallel: 2,
            clipboard: false,
            notifications: true,
            tray: true,
            automatic_updates: true,
            destination: PathBuf::new(),
            filename: Output::default().filename,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=4).contains(&self.parallel),
            "Одновременно можно выполнять от 1 до 4 задач."
        );
        ensure!(
            self.destination.is_absolute(),
            "Папка сохранения должна быть абсолютным путём."
        );
        crate::metadata::validate_template(&self.filename)
    }
}
