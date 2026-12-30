use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};

use crate::diagnostics::event_log::recent_events;
use crate::diagnostics::scrub::{scrub, Private};
use crate::diagnostics::system::windows_version;
use crate::model::{AppError, MonitorInfo, UserSettings};

// Defter'in de doğru okuduğu satır sonu / Line ending that every Notepad version reads
const LINE_END: &str = "\r\n";

// Rapora giren her şey; metin geliştiriciler için İngilizcedir / Everything that goes into a report; the text is English, for the developers
pub(super) struct ReportInput<'a> {
    pub(super) now: DateTime<Local>,
    pub(super) windows: String,
    pub(super) settings: &'a UserSettings,
    pub(super) monitors: &'a [MonitorInfo],
    // Arka ucun ekran ve ham yanıt dökümü / The backend's display list and raw replies
    pub(super) hardware: String,
    pub(super) events: Vec<String>,
}

pub fn report_file_name(now: DateTime<Local>) -> String {
    format!("{}-{}.txt", env!("CARGO_PKG_NAME"), now.format("%Y-%m-%d_%H%M%S"))
}

// Raporu yazar ve dosya yolunu döner / Writes the report and returns its path
pub fn create_report(dir: &Path, now: DateTime<Local>, settings: &UserSettings, monitors: &[MonitorInfo], hardware: String) -> Result<PathBuf, AppError> {
    // Olaylar en son alınır: donanım okuması sırasında oluşanlar da girer / Events come last, so those raised while reading the hardware are included
    let input = ReportInput { now, windows: windows_version(), settings, monitors, hardware, events: recent_events() };
    let path = dir.join(report_file_name(now));
    fs::write(&path, build_report(&input, &Private::from_env()))
        .map_err(|err| AppError::Storage(format!("failed to write the bug report: {err}")))?;
    Ok(path)
}

pub(super) fn build_report(input: &ReportInput<'_>, private: &Private) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{} {} bug report", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
    let _ = writeln!(out, "created: {}", input.now.format("%Y-%m-%d %H:%M:%S %:z"));
    let _ = writeln!(out, "windows: {}", input.windows);
    let _ = writeln!(out, "settings: {}", settings_line(input.settings));
    out.push_str("\n[monitors in the app]\n");
    for m in input.monitors {
        let contrast = m.contrast.map_or_else(|| "none".to_string(), |c| c.value().to_string());
        let _ = writeln!(
            out, "{} | {} | {:?} | {:?} | brightness {} | contrast {contrast} | offset {}",
            m.name, m.id, m.backend, m.status, m.brightness.value(), input.settings.per_monitor_offsets.get(&m.id).copied().unwrap_or(0),
        );
    }
    let _ = write!(out, "\n[hardware]\n{}", input.hardware);
    out.push_str("\n[recent events, oldest first]\n");
    for event in &input.events {
        let _ = writeln!(out, "{event}");
    }
    out.lines().map(|line| scrub(line, private) + LINE_END).collect()
}

// Yalnız açık/kapalı durumlar ve sayılar; ön ayar ve uygulama adları ile konum yazılmaz
// On/off states and counts only; preset names, app names and the location are never written
fn settings_line(s: &UserSettings) -> String {
    format!(
        "language {:?}, theme {:?}, linked {}, autostart {}, schedule {} ({} entries), presets {}, app rules {}, idle dimming {}",
        s.language, s.theme, s.linked, s.autostart, s.time_based_enabled, s.schedules.len(), s.presets.len(), s.app_profiles.len(), s.idle.enabled,
    )
}
