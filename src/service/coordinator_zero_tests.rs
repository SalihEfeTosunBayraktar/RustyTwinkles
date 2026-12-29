use std::time::{Duration, Instant};

use crate::model::{BrightnessLevel, MonitorId, MonitorStatus, UserSettings};
use crate::service::override_stack::OverrideOwner;
use crate::service::test_mocks::{monitor, test_config, MockAutostart, MockBackend, MockSettingsRepo};
use crate::service::BrightnessCoordinator;

// Monitörün yanlış okunan 0'ı donanıma geri yazılmamalı (Q54) / A wrongly read 0 must never be written back (Q54)
fn coordinator_reading_zero() -> (BrightnessCoordinator, std::sync::Arc<MockBackend>, MonitorId) {
    let cfg = test_config();
    let settings = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    let backend = MockBackend::new(vec![monitor("M1", 0, MonitorStatus::Online), monitor("M2", 60, MonitorStatus::Online)]);
    let mut coord =
        BrightnessCoordinator::new(backend.clone(), MockSettingsRepo::new(settings), MockAutostart::new(), cfg).unwrap();
    coord.refresh_monitors().unwrap();
    (coord, backend, MonitorId::new("M1").unwrap())
}

fn profile_in_and_out(coord: &mut BrightnessCoordinator, id: &MonitorId) {
    let now = Instant::now();
    let target = vec![(id.clone(), BrightnessLevel::clamped(30, 0, 100))];
    coord.enter_override(OverrideOwner::AppProfile, target, Duration::ZERO, now).unwrap();
    coord.leave_override(OverrideOwner::AppProfile, Duration::ZERO, now).unwrap();
}

#[test]
fn a_false_zero_is_not_restored_after_an_override() {
    let (mut coord, backend, id) = coordinator_reading_zero();
    backend.false_zero_on("M1");
    profile_in_and_out(&mut coord, &id);
    assert_eq!(backend.writes(), vec![(id, 30)]);
}

#[test]
fn a_real_zero_is_still_restored_after_an_override() {
    let (mut coord, backend, id) = coordinator_reading_zero();
    profile_in_and_out(&mut coord, &id);
    assert_eq!(backend.writes(), vec![(id.clone(), 30), (id, 0)]);
}

#[test]
fn switching_a_display_on_never_writes_zero_but_shows_what_it_reads() {
    let (mut coord, backend, id) = coordinator_reading_zero();
    let t0 = Instant::now();
    coord.set_display_power(&id, false, t0).unwrap();
    coord.set_display_power(&id, true, t0).unwrap();
    backend.set_discovered(vec![monitor("M1", 80, MonitorStatus::Online), monitor("M2", 60, MonitorStatus::Online)]);
    coord.tick_power(t0 + Duration::from_secs(60)).unwrap().unwrap();
    assert_eq!(backend.writes(), vec![]);
    let row = coord.monitors().iter().find(|m| m.id == id).unwrap();
    assert_eq!((row.brightness.value(), row.status), (80, MonitorStatus::Online));
}
