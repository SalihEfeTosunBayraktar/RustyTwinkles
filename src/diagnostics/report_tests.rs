use chrono::{Local, TimeZone};

use crate::diagnostics::report::{build_report, create_report, report_file_name, ReportInput};
use crate::diagnostics::scrub::Private;
use crate::model::{
    BrightnessLevel, GeoPoint, Language, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus, ThemeMode, UserSettings,
};

fn monitor() -> MonitorInfo {
    MonitorInfo {
        id: MonitorId::new(r"DISPLAY\GBT270D\5&2A1B&0&UID4353").unwrap(),
        name: "M27Q".into(),
        backend: MonitorBackend::DdcCi,
        status: MonitorStatus::Recovering,
        brightness: BrightnessLevel::clamped(85, 0, 100),
        contrast: None,
        is_internal: false,
    }
}

#[test]
fn the_report_tells_the_problem_and_nothing_personal() {
    let mut settings = UserSettings::with_defaults(ThemeMode::Dark, Language::Tr);
    settings.location = GeoPoint::from_degrees(41.25, 29.75);
    let input = ReportInput {
        now: Local.with_ymd_and_hms(2026, 12, 31, 1, 5, 12).unwrap(),
        windows: "25H2, build 26300.1".into(),
        settings: &settings,
        monitors: &[monitor()],
        hardware: "\\\\.\\DISPLAY1 | M27Q | DisplayPort\n  VCP 0x10: current=85 max=100 (41 ms)\n".into(),
        events: vec![r"01:05:10.000 WARN  write failed monitor=DISPLAY\GBT270D\5&2A1B&0&UID4353 error 0xC0262589 in C:\Users\Zeynep\x".into()],
    };
    let private = Private { profile_dir: r"C:\Users\Zeynep".into(), names: vec!["Zeynep".into()] };
    let text = build_report(&input, &private);
    for wanted in [env!("CARGO_PKG_VERSION"), "build 26300.1", "M27Q | DISPLAY\\GBT270D\\* | DdcCi | Recovering | brightness 85", "DisplayPort", "current=85 max=100", "0xC0262589"] {
        assert!(text.contains(wanted), "missing {wanted}:\n{text}");
    }
    for hidden in ["2A1B", "UID4353", "Zeynep", "41.25", "29.75"] {
        assert!(!text.contains(hidden), "leaked {hidden}:\n{text}");
    }
    assert!(text.lines().count() > 8 && text.matches("\r\n").count() == text.matches('\n').count());
}

#[test]
fn the_file_is_named_by_time_and_written_to_the_given_folder() {
    let now = Local.with_ymd_and_hms(2026, 12, 31, 1, 5, 12).unwrap();
    assert_eq!(report_file_name(now), "RustyTwinkles-2026-12-31_010512.txt");
    let dir = std::env::temp_dir().join(format!("rusty_twinkles_report_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = create_report(&dir, now, &UserSettings::default(), &[monitor()], String::new()).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let missing = create_report(&dir.join("missing"), now, &UserSettings::default(), &[], String::new());
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(text.starts_with("RustyTwinkles ") && text.contains("windows: ") && !text.contains("build ?"));
    assert!(missing.is_err());
}

// Bu bilgisayarın gerçek raporu; elle bakmak için (yalnız okur) / The real report of this PC, for a look by hand (reads only)
#[test]
#[ignore = "reads the real displays; set REPORT_DIR"]
fn write_a_real_report() {
    use crate::ports::DisplayBackend;
    let dir = std::env::var("REPORT_DIR").unwrap();
    let app = crate::config::ConfigBundle::load_embedded().unwrap().app;
    let backend = crate::backend::WindowsDisplayBackend::new(app.timing);
    let monitors = backend.discover_monitors().unwrap();
    create_report(std::path::Path::new(&dir), Local::now(), &UserSettings::default(), &monitors, backend.hardware_report()).unwrap();
}
