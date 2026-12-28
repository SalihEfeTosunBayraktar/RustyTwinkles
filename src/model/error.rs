use thiserror::Error;

// Uygulama genelindeki katmanlı hata türleri / Layered application error variants
#[derive(Debug, Error)]
pub enum AppError {
    #[error("configuration error: {0}")]
    Config(String),

    #[error("display discovery failed: {0}")]
    DisplayDiscovery(String),

    #[error("brightness read failed for '{monitor}': {reason}")]
    BrightnessRead { monitor: String, reason: String },

    #[error("brightness write failed for '{monitor}': {reason}")]
    BrightnessWrite { monitor: String, reason: String },

    #[error("brightness value {value} out of allowed range {min}..={max}")]
    InvalidBrightness { value: u8, min: u8, max: u8 },

    #[error("power switch failed for '{monitor}': {reason}")]
    PowerSwitch { monitor: String, reason: String },

    #[error("'{monitor}' does not support power switching")]
    PowerUnsupported { monitor: String },

    #[error("'{monitor}' is the only display that is on")]
    LastDisplay { monitor: String },

    #[error("registry operation failed: {0}")]
    Registry(String),

    #[error("settings storage failed: {0}")]
    Storage(String),

    #[error("ui error: {0}")]
    Ui(String),
}
