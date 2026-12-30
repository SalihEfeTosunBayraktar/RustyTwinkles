use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tracing::warn;

use crate::config::AppConfig;
use crate::model::{AppError, UserSettings};
use crate::ports::SettingsRepository;
use crate::service::atomic_file::write_atomic;

// Windows kullanıcı veri dizini ortam değişkeni ve bozuk dosya uzantısı
// Windows user data directory env var and corrupt file extension
const APPDATA_ENV_VAR: &str = "APPDATA";
const CORRUPT_FILE_SUFFIX: &str = "bad";
// Bazı düzenleyicilerin dosya başına eklediği UTF-8 işareti / UTF-8 mark some editors put first
const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

// Kullanıcı ayarlarını JSON olarak atomik biçimde saklayan dosya deposu
// File-backed repository that atomically persists user settings as pretty JSON
pub struct FileSettingsRepository {
    path: PathBuf,
    defaults: UserSettings,
}

impl FileSettingsRepository {
    pub fn new(path: PathBuf, defaults: UserSettings) -> Self {
        Self { path, defaults }
    }

    // Yapılandırmadan %APPDATA%\<app_name>\<settings_filename> yolunu üretir
    // Resolves %APPDATA%\<app_name>\<settings_filename> from centralized config
    pub fn from_config(config: &AppConfig) -> Result<Self, AppError> {
        let base_dir = std::env::var_os(APPDATA_ENV_VAR).ok_or_else(|| {
            AppError::Storage(format!(
                "environment variable '{APPDATA_ENV_VAR}' is not set"
            ))
        })?;
        let path = PathBuf::from(base_dir)
            .join(&config.app.app_name)
            .join(&config.app.settings_filename);
        let defaults =
            UserSettings::with_defaults(config.app.default_theme, config.app.default_language);
        Ok(Self::new(path, defaults))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    // Bozuk dosyayı `.bad` olarak kenara alır (eskisinin üzerine yazar) ve varsayılanlarla devam edilir
    // Moves an unparsable file aside as `.bad` (overwriting an older one) so startup continues with defaults
    fn quarantine_corrupt_file(&self, parse_err: &serde_json::Error) {
        let bad_path = self.path.with_file_name(format!(
            "{}.{CORRUPT_FILE_SUFFIX}",
            self.path.file_name().and_then(|n| n.to_str()).unwrap_or_default()
        ));
        warn!(error = %parse_err, backup = %bad_path.display(), "settings file is corrupt; using defaults");
        let _ = fs::remove_file(&bad_path);
        if let Err(err) = fs::rename(&self.path, &bad_path) {
            warn!(error = %err, "failed to move corrupt settings file aside");
        }
    }
}

impl SettingsRepository for FileSettingsRepository {
    fn load(&self) -> Result<UserSettings, AppError> {
        let raw = match fs::read(&self.path) {
            Ok(content) => content,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(self.defaults.clone()),
            Err(err) => {
                return Err(AppError::Storage(format!(
                    "failed to read settings file: {err}"
                )));
            }
        };
        match serde_json::from_slice(raw.strip_prefix(UTF8_BOM).unwrap_or(&raw)) {
            Ok(settings) => Ok(settings),
            Err(err) => {
                self.quarantine_corrupt_file(&err);
                Ok(self.defaults.clone())
            }
        }
    }

    fn save(&self, settings: &UserSettings) -> Result<(), AppError> {
        let payload = serde_json::to_string_pretty(settings)
            .map_err(|err| AppError::Storage(format!("failed to serialize settings: {err}")))?;
        write_atomic(&self.path, payload.as_bytes())
            .map_err(|err| AppError::Storage(format!("failed to write settings file: {err}")))
    }
}
