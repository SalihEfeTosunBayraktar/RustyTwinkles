use super::*;
use crate::model::{BrightnessLevel, MonitorBackend, MonitorInfo};

fn target(id: &str, gdi: &str, is_internal: bool) -> DisplayTargetInfo {
    DisplayTargetInfo {
        normalized_id: id.to_string(),
        raw_device_path: String::new(),
        friendly_name: id.to_string(),
        gdi_device_name: gdi.to_string(),
        is_internal,
    }
}

fn known(id: &str, gdi: &str) -> DiscoveredMonitor {
    DiscoveredMonitor {
        info: MonitorInfo {
            id: MonitorId::new(id).unwrap(),
            name: id.to_string(),
            backend: MonitorBackend::DdcCi,
            status: MonitorStatus::Online,
            brightness: BrightnessLevel::clamped(40, 0, 100),
            contrast: None,
            is_internal: false,
        },
        route: MonitorRoute::DdcCi {
            gdi_device_name: gdi.to_string(),
        },
    }
}

fn off(ids: &[&str]) -> HashSet<MonitorId> {
    ids.iter().map(|id| MonitorId::new(*id).unwrap()).collect()
}

#[test]
fn an_off_display_is_not_probed_even_after_windows_renumbers_it() {
    let targets = [
        target("INT", r"\\.\DISPLAY1", true),
        target("EXT", r"\\.\DISPLAY5", false),
    ];
    let skip = probe_skip_names(&targets, &[known("EXT", r"\\.\DISPLAY2")], &off(&["EXT"]));
    assert!(skip.contains(r"\\.\DISPLAY5"));
    assert!(skip.contains(r"\\.\DISPLAY1"));
    assert!(
        !skip.contains(r"\\.\DISPLAY2"),
        "the old name may belong to another display"
    );
}

#[test]
fn a_removed_display_has_no_gdi_name_to_write_to() {
    let previous = [known("EXT", r"\\.\DISPLAY2")];
    let id = MonitorId::new("EXT").unwrap();
    assert_eq!(
        current_gdi_name(&id, &[target("B", r"\\.\DISPLAY2", false)], &previous),
        None
    );
}

#[test]
fn switched_off_displays_stay_listed_when_windows_drops_them() {
    let mut merged = vec![known("B", r"\\.\DISPLAY2")];
    keep_switched_off(
        &[known("EXT", r"\\.\DISPLAY3"), known("C", r"\\.\DISPLAY4")],
        &off(&["EXT"]),
        &mut merged,
    );
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[1].info.id.as_str(), "EXT");
}
