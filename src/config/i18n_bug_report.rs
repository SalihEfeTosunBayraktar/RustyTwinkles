use serde::Deserialize;

// Hata raporu kartı ve onay görünümü metinleri / Strings of the bug report card and its consent view
#[derive(Debug, Clone, Deserialize)]
pub struct BugReportStrings {
    pub title: String,
    pub description: String,
    pub prepare_button: String,
    pub notice_tooltip: String,
    pub notice_title: String,
    pub app_title: String,
    pub app_description: String,
    pub monitors_title: String,
    pub monitors_description: String,
    pub events_title: String,
    pub events_description: String,
    pub excluded_title: String,
    pub excluded_description: String,
    pub skip_title: String,
    pub skip_description: String,
    pub create_title: String,
    pub create_description: String,
    pub cancel_tooltip: String,
    pub create_button: String,
}
