use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::model::app_profile::{AppProfile, ProfileTarget};
use crate::model::{
    AppError, BrightnessLevel, Language, MonitorId, MonitorInfo, MonitorStatus, PresetCommand,
    ThemeMode, UserSettings,
};
use crate::ports::ActivityProbe;
use crate::service::test_mocks::{
    monitor, monitor_with_contrast, test_config, MockAutostart, MockBackend, MockClock,
    MockSettingsRepo,
};
use crate::service::{BrightnessCoordinator, IdleDimmer, TimeOfDayScheduler};

fn id(raw: &str) -> MonitorId {
    MonitorId::new(raw).unwrap()
}

fn level(v: u8) -> BrightnessLevel {
    BrightnessLevel::clamped(v, 0, 100)
}

fn panel(raw: &str) -> MonitorInfo {
    MonitorInfo {
        is_internal: true,
        backend: crate::model::MonitorBackend::Wmi,
        ..monitor(raw, 70, MonitorStatus::Online)
    }
}

fn ext(raw: &str, brightness: u8) -> MonitorInfo {
    monitor_with_contrast(raw, brightness, Some(50), MonitorStatus::Online)
}

fn settings(linked: bool) -> UserSettings {
    let mut s = UserSettings::with_defaults(ThemeMode::System, Language::En);
    s.linked = linked;
    s
}

fn setup(monitors: Vec<MonitorInfo>, s: UserSettings) -> (BrightnessCoordinator, Arc<MockBackend>) {
    let backend = MockBackend::new(monitors);
    let mut c = BrightnessCoordinator::new(
        backend.clone(),
        MockSettingsRepo::new(s),
        MockAutostart::new(),
        test_config(),
    )
    .unwrap();
    c.refresh_monitors().unwrap();
    (c, backend)
}

// Dahili panel INT + harici EXT, EXT kapatılmış / Laptop panel plus external, with the external switched off
fn with_ext_off(s: UserSettings) -> (BrightnessCoordinator, Arc<MockBackend>) {
    let (mut c, b) = setup(vec![panel("INT"), ext("EXT", 40)], s);
    c.set_display_power(&id("EXT"), false, Instant::now())
        .unwrap();
    (c, b)
}

fn status(c: &BrightnessCoordinator, raw: &str) -> MonitorStatus {
    c.monitors()
        .iter()
        .find(|m| m.id == id(raw))
        .expect("row present")
        .status
}

fn writes_to(b: &MockBackend, raw: &str) -> usize {
    b.writes().iter().filter(|(m, _)| *m == id(raw)).count()
        + b.contrast_writes()
            .iter()
            .filter(|(m, _)| *m == id(raw))
            .count()
}

fn after_wake(start: Instant) -> Instant {
    start + Duration::from_millis(test_config().power.wake_delay_ms + 1)
}

#[test]
fn switching_off_sends_one_power_write_and_no_brightness_write() {
    let (c, b) = with_ext_off(settings(false));
    assert_eq!(b.power_writes(), vec![(id("EXT"), false)]);
    assert_eq!(status(&c, "EXT"), MonitorStatus::PoweredOff);
    assert!(b.writes().is_empty());
}

#[test]
fn switching_off_twice_writes_once() {
    let (mut c, b) = with_ext_off(settings(false));
    c.set_display_power(&id("EXT"), false, Instant::now())
        .unwrap();
    assert_eq!(b.power_writes().len(), 1);
}

fn refused(c: &mut BrightnessCoordinator, b: &MockBackend, raw: &str) {
    let before = b.power_writes().len();
    let err = c
        .set_display_power(&id(raw), false, Instant::now())
        .unwrap_err();
    assert!(matches!(err, AppError::LastDisplay { .. }), "{err:?}");
    assert_eq!(b.power_writes().len(), before, "nothing may be written");
}

#[test]
fn the_only_display_stays_on() {
    let (mut c, b) = setup(vec![ext("EXT", 40)], settings(false));
    refused(&mut c, &b, "EXT");
    assert!(c.power_view().blocked.contains(&id("EXT")));
}

#[test]
fn an_inactive_laptop_panel_does_not_count() {
    let (mut c, b) = setup(vec![panel("INT"), ext("EXT", 40)], settings(false));
    b.set_active(&["EXT"]);
    c.refresh_monitors().unwrap();
    refused(&mut c, &b, "EXT");
    assert!(c.power_view().blocked.contains(&id("EXT")));
}

#[test]
fn the_topology_is_read_again_at_the_moment_of_switching() {
    let (mut c, b) = setup(vec![panel("INT"), ext("EXT", 40)], settings(false));
    b.set_active(&["EXT"]);
    refused(&mut c, &b, "EXT");
}

#[test]
fn an_unreadable_topology_refuses() {
    let (mut c, b) = setup(vec![panel("INT"), ext("EXT", 40)], settings(false));
    b.set_active(&[]);
    refused(&mut c, &b, "EXT");
}

#[test]
fn a_display_this_app_switched_off_does_not_count() {
    let (mut c, b) = setup(vec![ext("A", 40), ext("B", 40)], settings(false));
    c.set_display_power(&id("A"), false, Instant::now())
        .unwrap();
    refused(&mut c, &b, "B");
    assert!(c.power_view().blocked.contains(&id("B")));
    assert!(
        !c.power_view().blocked.contains(&id("A")),
        "the off display can always be switched on"
    );
}

#[test]
fn a_display_that_is_still_waking_does_not_count() {
    let (mut c, b) = setup(vec![ext("A", 40), ext("B", 40)], settings(false));
    c.set_display_power(&id("A"), false, Instant::now())
        .unwrap();
    c.set_display_power(&id("A"), true, Instant::now()).unwrap();
    refused(&mut c, &b, "B");
}

#[test]
fn a_display_that_reads_as_off_or_is_offline_does_not_count() {
    let (mut c, b) = setup(vec![ext("A", 40), ext("B", 40)], settings(false));
    b.reads_off_on("A");
    refused(&mut c, &b, "B");
    let (mut c, b) = setup(
        vec![monitor("A", 40, MonitorStatus::Offline), ext("B", 40)],
        settings(false),
    );
    refused(&mut c, &b, "B");
}

#[test]
fn an_active_display_without_brightness_control_counts() {
    let (mut c, b) = setup(vec![ext("EXT", 40)], settings(false));
    b.set_active(&["EXT", "TV"]);
    c.set_display_power(&id("EXT"), false, Instant::now())
        .unwrap();
    assert_eq!(b.power_writes(), vec![(id("EXT"), false)]);
}

#[test]
fn the_laptop_panel_has_no_power_switch() {
    let (mut c, b) = setup(vec![panel("INT"), ext("EXT", 40)], settings(false));
    let err = c
        .set_display_power(&id("INT"), false, Instant::now())
        .unwrap_err();
    assert!(matches!(err, AppError::PowerUnsupported { .. }));
    assert!(b.power_writes().is_empty());
}

#[test]
fn manual_linked_and_wheel_writes_skip_an_off_display() {
    for linked in [true, false] {
        let (mut c, b) = with_ext_off(settings(linked));
        c.set_monitor_brightness(&id("EXT"), level(10)).unwrap();
        c.set_monitor_brightness(&id("INT"), level(20)).unwrap();
        c.set_linked_brightness(level(30)).unwrap();
        c.step_all(5).unwrap();
        c.step_monitor_individual(&id("EXT"), 5).unwrap();
        c.set_monitor_contrast(&id("EXT"), level(10)).unwrap();
        assert_eq!(writes_to(&b, "EXT"), 0, "linked={linked}");
        assert!(writes_to(&b, "INT") > 0, "the other display still follows");
        assert_eq!(status(&c, "EXT"), MonitorStatus::PoweredOff);
    }
}

#[test]
fn presets_skip_an_off_display() {
    let (mut c, b) = setup(vec![panel("INT"), ext("EXT", 40)], settings(false));
    let create = PresetCommand::Create {
        id: "p".into(),
        name: "n".into(),
        icon: String::new(),
        color: String::new(),
    };
    crate::ui::worker_presets::execute_preset(create, &mut c).unwrap();
    c.apply_preset("p").unwrap();
    c.step_all(5).unwrap();
    let before = writes_to(&b, "EXT");
    c.set_display_power(&id("EXT"), false, Instant::now())
        .unwrap();
    c.apply_preset("p").unwrap();
    assert_eq!(writes_to(&b, "EXT"), before);
}

#[test]
fn the_schedule_skips_an_off_display() {
    for ramp_minutes in [0, 10] {
        let mut s = settings(true);
        s.time_based_enabled = true;
        s.ramp_minutes = Some(ramp_minutes);
        s.schedules = vec![crate::model::ScheduleEntry {
            id: "s".into(),
            hour: 12,
            minute: 0,
            brightness: level(15),
            enabled: true,
            trigger: Default::default(),
        }];
        let (mut c, b) = with_ext_off(s);
        let mut scheduler = TimeOfDayScheduler::new(MockClock::new(12, 1));
        let start = Instant::now();
        c.apply_due_schedule_at(&mut scheduler, start).unwrap();
        c.tick_ramp(start + Duration::from_secs(3600));
        assert_eq!(writes_to(&b, "EXT"), 0, "ramp={ramp_minutes}");
        assert!(writes_to(&b, "INT") > 0);
    }
}

struct Idle;
impl ActivityProbe for Idle {
    fn idle_for(&self) -> Option<Duration> {
        Some(Duration::from_secs(24 * 3600))
    }
    fn display_busy(&self) -> bool {
        false
    }
}

#[test]
fn idle_dimming_skips_an_off_display() {
    let mut s = settings(false);
    s.idle.enabled = true;
    let (mut c, b) = with_ext_off(s);
    let mut dimmer = IdleDimmer::new(Box::new(Idle));
    let start = Instant::now();
    dimmer.poll(&mut c, start);
    c.tick_ramp(start + Duration::from_secs(3600));
    c.begin_manual_change();
    assert_eq!(writes_to(&b, "EXT"), 0);
    assert!(writes_to(&b, "INT") > 0, "dimming really ran");
}

fn profile_settings() -> UserSettings {
    let mut s = settings(false);
    s.app_profiles = vec![AppProfile {
        id: "r".into(),
        exe: "game.exe".into(),
        target: ProfileTarget::Brightness(90),
        fullscreen_only: false,
        enabled: true,
        path: None,
        name: None,
    }];
    s
}

#[test]
fn app_profiles_skip_an_off_display() {
    let (mut c, b) = with_ext_off(profile_settings());
    let start = Instant::now();
    c.apply_foreground("game.exe", false, start).unwrap();
    c.tick_ramp(start + Duration::from_secs(60));
    c.apply_foreground("other.exe", false, start).unwrap();
    c.tick_ramp(start + Duration::from_secs(120));
    assert_eq!(writes_to(&b, "EXT"), 0);
    assert!(writes_to(&b, "INT") > 0);
}

#[test]
fn a_profile_left_while_off_is_what_switching_on_restores() {
    let (mut c, b) = setup(vec![panel("INT"), ext("EXT", 40)], profile_settings());
    let start = Instant::now();
    c.apply_foreground("game.exe", false, start).unwrap();
    c.tick_ramp(start + Duration::from_secs(60));
    c.set_display_power(&id("EXT"), false, start).unwrap();
    c.apply_foreground("other.exe", false, start).unwrap();
    c.tick_ramp(start + Duration::from_secs(120));
    c.set_display_power(&id("EXT"), true, start).unwrap();
    c.tick_power(after_wake(start)).unwrap().unwrap();
    assert_eq!(b.writes().last(), Some(&(id("EXT"), 40)));
}

#[test]
fn switching_on_waits_and_then_restores_brightness() {
    let (mut c, b) = with_ext_off(settings(false));
    let start = Instant::now();
    c.set_display_power(&id("EXT"), true, start).unwrap();
    assert_eq!(b.power_writes().last(), Some(&(id("EXT"), true)));
    assert_eq!(status(&c, "EXT"), MonitorStatus::Recovering);
    assert!(c.tick_power(start).is_none(), "too early");
    assert!(b.writes().is_empty());
    c.tick_power(after_wake(start)).unwrap().unwrap();
    assert_eq!(b.writes(), vec![(id("EXT"), 40)]);
    assert_eq!(status(&c, "EXT"), MonitorStatus::Online);
    assert!(
        c.tick_power(after_wake(after_wake(start))).is_none(),
        "done"
    );
}

#[test]
fn restoring_is_retried_until_the_monitor_answers() {
    let (mut c, b) = with_ext_off(settings(false));
    let start = Instant::now();
    c.set_display_power(&id("EXT"), true, start).unwrap();
    b.fail_on("EXT");
    let first = after_wake(start);
    c.tick_power(first).unwrap().unwrap();
    assert_eq!(status(&c, "EXT"), MonitorStatus::Recovering);
    b.clear_failure("EXT");
    c.tick_power(first + Duration::from_secs(600))
        .unwrap()
        .unwrap();
    assert_eq!(b.writes(), vec![(id("EXT"), 40)]);
}

#[test]
fn a_monitor_that_never_answers_goes_back_to_off() {
    let (mut c, b) = with_ext_off(settings(false));
    let start = Instant::now();
    c.set_display_power(&id("EXT"), true, start).unwrap();
    b.fail_on("EXT");
    let mut now = start;
    let mut failed = None;
    for _ in 0..test_config().power.wake_attempts {
        now += Duration::from_secs(600);
        failed = c.tick_power(now).and_then(Result::err);
    }
    assert!(matches!(failed, Some(AppError::PowerSwitch { .. })));
    assert_eq!(status(&c, "EXT"), MonitorStatus::PoweredOff);
}

#[test]
fn a_failed_off_write_leaves_the_display_on() {
    let (mut c, b) = setup(vec![panel("INT"), ext("EXT", 40)], settings(false));
    b.fail_power("EXT", true);
    let err = c
        .set_display_power(&id("EXT"), false, Instant::now())
        .unwrap_err();
    assert!(matches!(err, AppError::PowerSwitch { .. }));
    assert_eq!(status(&c, "EXT"), MonitorStatus::Online);
}

#[test]
fn a_failed_on_write_leaves_the_display_off() {
    let (mut c, b) = with_ext_off(settings(false));
    b.fail_power("EXT", true);
    c.set_display_power(&id("EXT"), true, Instant::now())
        .unwrap_err();
    assert_eq!(status(&c, "EXT"), MonitorStatus::PoweredOff);
}

#[test]
fn an_unsupported_monitor_stays_on_and_loses_its_switch() {
    let (mut c, b) = setup(vec![panel("INT"), ext("EXT", 40)], settings(false));
    b.power_unsupported_on("EXT");
    let err = c
        .set_display_power(&id("EXT"), false, Instant::now())
        .unwrap_err();
    assert!(matches!(err, AppError::PowerUnsupported { .. }));
    assert_eq!(status(&c, "EXT"), MonitorStatus::Online);
    assert!(c.power_view().unsupported.contains(&id("EXT")));
}

#[test]
fn an_off_display_keeps_its_row_when_windows_drops_or_loses_it() {
    let (mut c, b) = with_ext_off(settings(false));
    for listed in [
        vec![panel("INT")],
        vec![panel("INT"), monitor("EXT", 0, MonitorStatus::Offline)],
    ] {
        b.set_discovered(listed);
        b.set_active(&["INT"]);
        c.refresh_monitors().unwrap();
        assert_eq!(c.monitors().len(), 2);
        let row = &c.monitors()[1];
        assert_eq!(
            (row.status, row.brightness.value()),
            (MonitorStatus::PoweredOff, 40)
        );
    }
    assert_eq!(
        b.power_writes().len(),
        1,
        "another display is on, so it stays off"
    );
}

#[test]
fn it_switches_back_on_when_no_other_display_is_left() {
    let (mut c, b) = with_ext_off(settings(false));
    b.set_active(&["EXT"]);
    c.refresh_monitors().unwrap();
    assert_eq!(b.power_writes().last(), Some(&(id("EXT"), true)));
}

#[test]
fn exit_switches_on_only_what_the_app_switched_off() {
    let (mut c, b) = setup(
        vec![panel("INT"), ext("A", 40), ext("B", 40)],
        settings(false),
    );
    c.set_display_power(&id("A"), false, Instant::now())
        .unwrap();
    drop(c);
    assert_eq!(b.power_writes(), vec![(id("A"), false), (id("A"), true)]);
    assert!(b.writes().is_empty());
}
