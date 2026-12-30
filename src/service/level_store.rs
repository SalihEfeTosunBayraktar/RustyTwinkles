use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::config::AppConfig;
use crate::model::{AppError, RememberedLevels};
use crate::ports::LevelMemoryRepository;
use crate::service::atomic_file::write_atomic;

// Ayarlar penceresi ayarları bütünüyle yazdığı için bu veri ayrı dosyada durur
// Kept apart from settings, which the settings window replaces wholesale from its own draft
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StateFile {
    false_zero_brightness: RememberedLevels,
}

pub struct FileLevelMemory {
    path: PathBuf,
}

impl FileLevelMemory {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    // Ayarlar dosyasıyla aynı klasör / Same folder as the settings file
    pub fn beside(settings_path: &Path, config: &AppConfig) -> Self {
        Self::new(settings_path.with_file_name(&config.app.state_filename))
    }
}

impl LevelMemoryRepository for FileLevelMemory {
    fn load(&self) -> RememberedLevels {
        let raw = match fs::read(&self.path) {
            Ok(raw) => raw,
            Err(err) => {
                if err.kind() != io::ErrorKind::NotFound {
                    warn!(error = %err, "could not read the state file");
                }
                return RememberedLevels::new();
            }
        };
        serde_json::from_slice::<StateFile>(&raw)
            .inspect_err(|err| warn!(error = %err, "state file is corrupt; ignoring it"))
            .unwrap_or_default()
            .false_zero_brightness
    }

    fn save(&self, levels: &RememberedLevels) -> Result<(), AppError> {
        let state = StateFile { false_zero_brightness: levels.clone() };
        let payload = serde_json::to_string_pretty(&state)
            .map_err(|err| AppError::Storage(format!("failed to serialize state: {err}")))?;
        write_atomic(&self.path, payload.as_bytes())
            .map_err(|err| AppError::Storage(format!("failed to write state file: {err}")))
    }
}
