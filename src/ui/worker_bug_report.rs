use std::path::{Path, PathBuf};

use chrono::Local;

use crate::diagnostics::{create_report, default_report_dir, reveal_in_explorer};
use crate::model::AppError;
use crate::service::BrightnessCoordinator;

// Onay tercihini kaydeder, raporu İndirilenler'e yazar ve klasörde gösterir
// Saves the consent choice, writes the report to Downloads and shows it in its folder
pub(super) fn execute(skip_notice: bool, coordinator: &mut BrightnessCoordinator) -> Result<(), AppError> {
    let dir = default_report_dir().ok_or_else(|| AppError::Storage("the Downloads folder was not found".to_string()))?;
    let path = write_report(skip_notice, coordinator, &dir)?;
    reveal_in_explorer(&path);
    Ok(())
}

fn write_report(skip_notice: bool, coordinator: &mut BrightnessCoordinator, dir: &Path) -> Result<PathBuf, AppError> {
    if coordinator.settings().skip_bug_report_notice != skip_notice {
        let mut next = coordinator.settings().clone();
        next.skip_bug_report_notice = skip_notice;
        coordinator.update_settings(next)?;
    }
    let hardware = coordinator.hardware_report();
    create_report(dir, Local::now(), coordinator.settings(), coordinator.monitors(), hardware)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigBundle;
    use crate::model::UserSettings;
    use crate::service::test_mocks::{MockAutostart, MockBackend, MockSettingsRepo};

    #[test]
    fn the_report_is_written_and_the_choice_is_saved_only_when_it_changes() {
        let repo = MockSettingsRepo::new(UserSettings::default());
        let app = ConfigBundle::load_embedded().unwrap().app;
        let mut coordinator = BrightnessCoordinator::new(MockBackend::new(Vec::new()), repo.clone(), MockAutostart::new(), app).unwrap();
        let dir = std::env::temp_dir().join(format!("rusty_twinkles_worker_report_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = write_report(false, &mut coordinator, &dir).unwrap();
        let saves_after_first = repo.saves();
        let written = first.is_file();
        write_report(true, &mut coordinator, &dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(written && saves_after_first == 0 && repo.saved().skip_bug_report_notice);
    }
}
