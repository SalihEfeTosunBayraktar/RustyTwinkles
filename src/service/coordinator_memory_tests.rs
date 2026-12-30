use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::model::{BrightnessLevel, MonitorId, UserSettings};
use crate::ports::LevelMemoryRepository;
use crate::service::override_stack::OverrideOwner;
use crate::service::test_false_zero::{Panel, SessionBackend, PANEL};
use crate::service::test_mocks::{test_config, MockAutostart, MockSettingsRepo};
use crate::service::{BrightnessCoordinator, FileLevelMemory};

const LATER: Duration = Duration::from_secs(60);

fn state_path() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let unique = format!("rusty_twinkles_state_{nanos}_{}", NEXT.fetch_add(1, Ordering::Relaxed));
    std::env::temp_dir().join(unique).join("state.json")
}

// Uygulamayı baştan açar: aynı dosya, aynı monitör, boş bellek / Starts the app afresh: same file, same monitor, empty memory
fn boot(panel: &Arc<Panel>, path: &Path) -> BrightnessCoordinator {
    let cfg = test_config();
    let settings = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    let mut coord = BrightnessCoordinator::new(
        SessionBackend::new(panel.clone()),
        MockSettingsRepo::new(settings),
        MockAutostart::new(),
        cfg,
    )
    .unwrap()
    .with_level_memory(Arc::new(FileLevelMemory::new(path.to_path_buf())));
    coord.refresh_monitors().unwrap();
    coord
}

fn id() -> MonitorId {
    MonitorId::new(PANEL).unwrap()
}

fn level(value: u8) -> BrightnessLevel {
    BrightnessLevel::clamped(value, 0, 100)
}

fn shown(coord: &BrightnessCoordinator) -> u8 {
    coord.monitors()[0].brightness.value()
}

// Değeri yazar ve oturmasını bekler / Writes a value and lets it settle
fn set(coord: &mut BrightnessCoordinator, value: u8) {
    coord.set_monitor_brightness(&id(), level(value)).unwrap();
    settle(coord);
}

fn settle(coord: &mut BrightnessCoordinator) {
    let now = Instant::now();
    coord.tick_memory(now);
    coord.tick_memory(now + LATER);
}

fn stored(path: &Path) -> Option<u8> {
    FileLevelMemory::new(path.to_path_buf()).load().get(&id()).map(|l| l.value())
}

fn override_to(coord: &mut BrightnessCoordinator, owner: OverrideOwner, value: u8) {
    coord.enter_override(owner, vec![(id(), level(value))], Duration::ZERO, Instant::now()).unwrap();
}

#[test]
fn after_a_restart_the_last_value_is_shown_without_writing_it() {
    let (panel, path) = (Panel::new(50, true), state_path());
    set(&mut boot(&panel, &path), 80);
    let mut next = boot(&panel, &path);
    assert_eq!(shown(&next), 80);
    assert_eq!(*panel.writes.lock().unwrap(), vec![80], "startup writes nothing");
    next.step_all(-5).unwrap();
    assert_eq!(panel.writes.lock().unwrap().last(), Some(&75), "stepping starts from the remembered value");
}

#[test]
fn an_honest_zero_is_believed_and_nothing_is_stored() {
    let (panel, path) = (Panel::new(50, false), state_path());
    set(&mut boot(&panel, &path), 80);
    *panel.level.lock().unwrap() = 0;
    assert_eq!(shown(&boot(&panel, &path)), 0);
    assert_eq!(stored(&path), None);
}

#[test]
fn a_last_set_zero_stays_zero_even_after_an_app_profile() {
    let (panel, path) = (Panel::new(50, true), state_path());
    let mut first = boot(&panel, &path);
    set(&mut first, 80);
    set(&mut first, 0);
    let mut next = boot(&panel, &path);
    assert_eq!(shown(&next), 0);
    override_to(&mut next, OverrideOwner::AppProfile, 30);
    next.leave_override(OverrideOwner::AppProfile, Duration::ZERO, Instant::now()).unwrap();
    settle(&mut next);
    assert_eq!((shown(&next), stored(&path)), (0, Some(0)));
}

#[test]
fn idle_dimming_cut_short_keeps_the_value_from_before_it() {
    let (panel, path) = (Panel::new(50, true), state_path());
    let mut first = boot(&panel, &path);
    // Oturma süresi dolmadan karartma başlar / Dimming starts before the settle time has passed
    first.set_monitor_brightness(&id(), level(80)).unwrap();
    override_to(&mut first, OverrideOwner::IdleDim, 20);
    settle(&mut first);
    drop(first);
    assert_eq!(shown(&boot(&panel, &path)), 80);
}

#[test]
fn undoing_idle_dimming_never_stores_the_dimmed_value() {
    let (panel, path) = (Panel::new(50, true), state_path());
    let mut coord = boot(&panel, &path);
    set(&mut coord, 80);
    override_to(&mut coord, OverrideOwner::IdleDim, 20);
    coord.leave_override(OverrideOwner::IdleDim, Duration::ZERO, Instant::now()).unwrap();
    assert_eq!(stored(&path), Some(80));
}

#[test]
fn a_ramp_cut_short_keeps_the_value_from_before_it() {
    let (panel, path) = (Panel::new(50, true), state_path());
    let mut first = boot(&panel, &path);
    set(&mut first, 80);
    let now = Instant::now();
    first.start_ramp_to(vec![(id(), level(20))], LATER, now).unwrap();
    assert!(first.tick_ramp(now + LATER / 2));
    settle(&mut first);
    drop(first);
    assert_eq!(shown(&boot(&panel, &path)), 80);
}

#[test]
fn the_value_follows_the_monitor_when_windows_renumbers_it() {
    let (panel, path) = (Panel::new(50, true), state_path());
    set(&mut boot(&panel, &path), 80);
    *panel.gdi.lock().unwrap() = r"\\.\DISPLAY3".to_string();
    let mut next = boot(&panel, &path);
    assert_eq!(shown(&next), 80);
    set(&mut next, 60);
    *panel.gdi.lock().unwrap() = r"\\.\DISPLAY2".to_string();
    next.refresh_monitors().unwrap();
    assert_eq!(shown(&next), 60, "renumbered while running: the newest value, not the startup one");
}

#[test]
fn a_later_real_value_is_believed_and_stored() {
    let (panel, path) = (Panel::new(50, true), state_path());
    set(&mut boot(&panel, &path), 80);
    *panel.always_zero.lock().unwrap() = false;
    *panel.level.lock().unwrap() = 45;
    let mut next = boot(&panel, &path);
    assert_eq!(shown(&next), 45);
    settle(&mut next);
    assert_eq!(stored(&path), Some(45));
}

#[test]
fn slider_ticks_are_saved_once_after_they_stop() {
    let (panel, path) = (Panel::new(50, true), state_path());
    let mut coord = boot(&panel, &path);
    let start = Instant::now();
    for (step, value) in [60, 65, 70].into_iter().enumerate() {
        coord.set_monitor_brightness(&id(), level(value)).unwrap();
        coord.tick_memory(start + Duration::from_millis(100 * step as u64));
    }
    assert_eq!(stored(&path), None, "still moving");
    coord.tick_memory(start + LATER);
    assert_eq!(stored(&path), Some(70));
}

#[test]
fn missing_corrupt_or_out_of_range_data_counts_as_empty() {
    let path = state_path();
    assert_eq!(stored(&path), None);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for bad in ["{not json", r#"{"false_zero_brightness":{"M1":200}}"#, "[]", ""] {
        fs::write(&path, bad).unwrap();
        assert_eq!(stored(&path), None, "{bad}");
    }
    let panel = Panel::new(50, true);
    let mut coord = boot(&panel, &path);
    set(&mut coord, 80);
    assert_eq!(stored(&path), Some(80), "the bad file is replaced");
}
