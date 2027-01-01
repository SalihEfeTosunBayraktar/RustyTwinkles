use std::collections::BTreeMap;

use serde::Deserialize;

// Tepsi simgesi seçici metinleri / Tray icon picker strings
#[derive(Debug, Clone, Deserialize)]
pub struct TrayIconStrings {
    // {name} = seçili simgenin adı / {name} = name of the selected icon
    pub title: String,
    // Simge anahtarına göre ad / Name by icon key
    pub names: BTreeMap<String, String>,
}
