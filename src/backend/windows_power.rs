use std::collections::HashSet;

use crate::backend::display_config::DisplayTargetInfo;
use crate::backend::merge::{internal_gdi_names, DiscoveredMonitor, MonitorRoute};
use crate::model::{MonitorId, MonitorStatus};

// DisplayConfig eşleşmesi olmayan monitörlerin yedek kimlik öneki / Id prefix of monitors DisplayConfig could not match
const FALLBACK_ID_PREFIX: &str = "GDI\\";

// DDC yoklamasından atlanacak GDI adları: dahili paneller ve kapalı ekranlar (yoklama onları uyandırabilir)
// GDI names the DDC probe skips: internal panels and switched-off displays (probing can wake them)
pub(crate) fn probe_skip_names(
    targets: &[DisplayTargetInfo],
    previous: &[DiscoveredMonitor],
    off: &HashSet<MonitorId>,
) -> HashSet<String> {
    let mut skip = internal_gdi_names(targets);
    for id in off {
        if let Some(gdi) = current_gdi_name(id, targets, previous) {
            skip.insert(gdi.to_ascii_uppercase());
        }
    }
    skip
}

// Monitörün şu anki GDI adı; Windows onu listelemiyorsa None (eski ad artık başka ekranın olabilir)
// The monitor's GDI name right now; None when Windows no longer lists it (an old name may belong to another display)
pub(crate) fn current_gdi_name(
    id: &MonitorId,
    targets: &[DisplayTargetInfo],
    previous: &[DiscoveredMonitor],
) -> Option<String> {
    if let Some(target) = targets.iter().find(|t| t.normalized_id == id.as_str()) {
        return (!target.gdi_device_name.is_empty()).then(|| target.gdi_device_name.clone());
    }
    if !id.as_str().starts_with(FALLBACK_ID_PREFIX) {
        return None;
    }
    previous
        .iter()
        .find(|m| &m.info.id == id)
        .and_then(|m| match &m.route {
            MonitorRoute::DdcCi { gdi_device_name } => Some(gdi_device_name.clone()),
            _ => None,
        })
}

// Kapalı ekranlar yoklanmadığı için son bilgileriyle listede tutulur / Unprobed off displays are kept with their last data
pub(crate) fn keep_switched_off(
    previous: &[DiscoveredMonitor],
    off: &HashSet<MonitorId>,
    merged: &mut Vec<DiscoveredMonitor>,
) {
    for old in previous {
        if off.contains(&old.info.id) && merged.iter().all(|m| m.info.id != old.info.id) {
            let mut kept = old.clone();
            kept.info.status = MonitorStatus::Offline;
            merged.push(kept);
        }
    }
}

#[cfg(test)]
#[path = "windows_power_tests.rs"]
mod tests;
