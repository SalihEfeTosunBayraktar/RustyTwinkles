use std::collections::HashMap;
use std::sync::Mutex;

use tracing::{debug, info};

use crate::backend::ddc_vcp::DdcFeature;
use crate::backend::display_config::DisplayTargetInfo;
use crate::model::RememberedLevels;

// Bu yüzdenin altındaki yazım kaba ölçekli monitörde gerçekten 0 okunabilir; güven sınaması yapılmaz
// Below this percent a coarse-scaled monitor may truthfully read back 0, so the check is skipped
const READBACK_MIN_PERCENT: u8 = 10;

// Şüpheli yanıtta aynı değeri yeniden okuma yolları; testlerde sahte monitör
// Ways to read the same value again after a doubtful reply; a fake monitor in tests
pub(crate) trait Reread {
    fn again(&mut self) -> Option<u8>;
    fn high_level(&mut self) -> Option<u8>;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum ZeroReply {
    #[default]
    Untested,
    Truthful,
    // Az önce yazılan değere rağmen 0 yanıtladı / Answered 0 right after another value was written
    False,
}

#[derive(Debug, Clone, Copy, Default)]
struct Entry {
    known: Option<u8>,
    zero: ZeroReply,
}

// Monitör başına bilinen değerler: tek bir çelişkili yanıt kaydırıcıyı ezemez
// Known values per monitor: one contradicting reply cannot overwrite the slider
#[derive(Debug, Default)]
pub(crate) struct ReadingMemory {
    entries: Mutex<HashMap<(String, DdcFeature), Entry>>,
    owners: Mutex<HashMap<String, String>>,
    // Kararlı kimliğe göre hatırlananlar; GDI adı yeniden başlatınca değişebilir
    // Remembered values by stable id; the GDI name can change after a restart
    remembered: Mutex<RememberedLevels>,
}

impl ReadingMemory {
    // İlk yanıtı bilinen değerle uzlaştırır; yalnız çelişkide en çok iki ek okuma yapar
    // Settles the first reply against the known value; at most two extra reads, and only on a contradiction
    pub(crate) fn settle(&self, gdi: &str, feature: DdcFeature, first: u8, reader: &mut impl Reread) -> u8 {
        let entry = self.entry(gdi, feature);
        let value = match entry.known {
            Some(known) if first == known => return known,
            Some(known) if first == 0 && entry.zero == ZeroReply::False => return known,
            None if first != 0 => first,
            known => confirm(known, first, reader),
        };
        if value != first {
            debug!(monitor = %gdi, ?feature, first, value, "doubtful DDC/CI reply not used");
        }
        self.store(gdi, feature, Entry { known: Some(value), ..entry });
        value
    }

    // Başarılı yazımı kaydeder; monitör henüz sınanmadıysa 0 yanıtına güvenilip güvenilmeyeceğini bir kez dener
    // Records a successful write; tests once per monitor whether its 0 replies can be believed
    pub(crate) fn wrote(&self, gdi: &str, feature: DdcFeature, percent: u8, reader: &mut impl Reread) {
        let mut entry = self.entry(gdi, feature);
        entry.known = Some(percent);
        if entry.zero == ZeroReply::Untested && percent >= READBACK_MIN_PERCENT {
            entry.zero = match reader.again() {
                Some(0) if reader.again() == Some(0) => {
                    info!(monitor = %gdi, ?feature, "monitor reads back 0 after a write; its 0 replies are ignored");
                    ZeroReply::False
                }
                Some(_) => ZeroReply::Truthful,
                None => ZeroReply::Untested,
            };
        }
        self.store(gdi, feature, entry);
    }

    pub(crate) fn recall(&self, levels: &RememberedLevels) {
        if let Ok(mut remembered) = self.remembered.lock() {
            remembered.clone_from(levels);
        }
    }

    pub(crate) fn zero_is_false(&self, gdi: &str, feature: DdcFeature) -> bool {
        self.entry(gdi, feature).zero == ZeroReply::False
    }

    // GDI adı başka monitöre geçtiyse eski monitörün değerleri unutulur
    // When a GDI name moved to another monitor, the old monitor's values are dropped
    pub(crate) fn track_owners(&self, targets: &[DisplayTargetInfo]) {
        let (Ok(mut owners), Ok(mut entries)) = (self.owners.lock(), self.entries.lock()) else { return };
        for target in targets {
            let gdi = target.gdi_device_name.to_ascii_uppercase();
            let previous = owners.insert(gdi.clone(), target.normalized_id.clone());
            if previous.is_some_and(|id| id != target.normalized_id) {
                entries.retain(|(name, _), _| *name != gdi);
            }
            self.seed(&mut entries, &gdi, &target.normalized_id);
        }
    }

    // Bu oturumda henüz değer bilinmiyorsa hatırlananı yerleştirir / Puts the remembered value in while this session knows none
    fn seed(&self, entries: &mut HashMap<(String, DdcFeature), Entry>, gdi: &str, id: &str) {
        let Ok(remembered) = self.remembered.lock() else { return };
        let Some((_, level)) = remembered.iter().find(|(known, _)| known.as_str() == id) else { return };
        let entry = entries.entry((gdi.to_string(), DdcFeature::Brightness)).or_default();
        if entry.zero == ZeroReply::Untested && entry.known.unwrap_or(0) == 0 {
            *entry = Entry { known: Some(level.value()), zero: ZeroReply::False };
        }
    }

    fn entry(&self, gdi: &str, feature: DdcFeature) -> Entry {
        let key = (gdi.to_ascii_uppercase(), feature);
        self.entries.lock().ok().and_then(|g| g.get(&key).copied()).unwrap_or_default()
    }

    fn store(&self, gdi: &str, feature: DdcFeature, entry: Entry) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.insert((gdi.to_ascii_uppercase(), feature), entry);
        }
    }
}

// Çelişen (ya da hiç bilinmeyen 0) yanıtı yeniden okur; yanıtlar uyuşmazsa bilinen değer kalır
// Re-reads a contradicting (or first-ever 0) reply; when the replies disagree the known value stays
fn confirm(known: Option<u8>, first: u8, reader: &mut impl Reread) -> u8 {
    let Some(second) = reader.again() else { return known.unwrap_or(first) };
    if second != 0 && (first != 0 || known.is_none() || known == Some(second)) {
        return second;
    }
    if first != 0 {
        return known.unwrap_or(first);
    }
    match reader.high_level() {
        Some(high) if high == second => second,
        None if second == 0 => 0,
        Some(high) if second == 0 => known.unwrap_or(high),
        _ => known.unwrap_or(second),
    }
}

#[cfg(test)]
#[path = "ddc_reading_tests.rs"]
mod tests;
