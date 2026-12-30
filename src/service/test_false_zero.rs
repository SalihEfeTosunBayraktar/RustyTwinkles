use std::sync::{Arc, Mutex};

use crate::backend::ddc_reading::{ReadingMemory, Reread};
use crate::backend::ddc_vcp::DdcFeature::Brightness;
use crate::backend::display_config::DisplayTargetInfo;
use crate::model::{AppError, BrightnessLevel, MonitorId, MonitorInfo, MonitorStatus, RememberedLevels};
use crate::ports::DisplayBackend;
use crate::service::test_mocks::monitor;

pub const PANEL: &str = "M1";

// Yeniden başlatmadan sağ çıkan sahte monitör / A fake monitor that outlives an app restart
pub struct Panel {
    pub gdi: Mutex<String>,
    pub level: Mutex<u8>,
    // G40B gibi her okumaya 0 der / Answers 0 to every read, like the G40B
    pub always_zero: Mutex<bool>,
    pub writes: Mutex<Vec<u8>>,
}

impl Panel {
    pub fn new(level: u8, always_zero: bool) -> Arc<Self> {
        Arc::new(Self {
            gdi: Mutex::new(r"\\.\DISPLAY1".to_string()),
            level: Mutex::new(level),
            always_zero: Mutex::new(always_zero),
            writes: Mutex::new(Vec::new()),
        })
    }

    fn reply(&self) -> u8 {
        if *self.always_zero.lock().unwrap() { 0 } else { *self.level.lock().unwrap() }
    }

    fn gdi(&self) -> String {
        self.gdi.lock().unwrap().clone()
    }
}

impl Reread for &Panel {
    fn again(&mut self) -> Option<u8> {
        Some(self.reply())
    }
    fn high_level(&mut self) -> Option<u8> {
        Some(self.reply())
    }
}

// Bir uygulama oturumu: gerçek okuma belleği, boş başlar / One app session: the real reading memory, starting empty
pub struct SessionBackend {
    panel: Arc<Panel>,
    memory: ReadingMemory,
}

impl SessionBackend {
    pub fn new(panel: Arc<Panel>) -> Arc<Self> {
        Arc::new(Self { panel, memory: ReadingMemory::default() })
    }
}

impl DisplayBackend for SessionBackend {
    fn discover_monitors(&self) -> Result<Vec<MonitorInfo>, AppError> {
        let gdi = self.panel.gdi();
        self.memory.track_owners(&[DisplayTargetInfo {
            normalized_id: PANEL.to_string(),
            raw_device_path: String::new(),
            friendly_name: String::new(),
            gdi_device_name: gdi.clone(),
            is_internal: false,
        }]);
        let value = self.memory.settle(&gdi, Brightness, self.panel.reply(), &mut &*self.panel);
        Ok(vec![monitor(PANEL, value, MonitorStatus::Online)])
    }

    fn get_brightness(&self, _id: &MonitorId) -> Result<BrightnessLevel, AppError> {
        Ok(self.discover_monitors()?[0].brightness)
    }

    fn set_brightness(&self, _id: &MonitorId, level: BrightnessLevel) -> Result<(), AppError> {
        *self.panel.level.lock().unwrap() = level.value();
        self.panel.writes.lock().unwrap().push(level.value());
        self.memory.wrote(&self.panel.gdi(), Brightness, level.value(), &mut &*self.panel);
        Ok(())
    }

    fn reads_false_zero(&self, _id: &MonitorId) -> bool {
        self.memory.zero_is_false(&self.panel.gdi(), Brightness)
    }

    fn recall(&self, levels: &RememberedLevels) {
        self.memory.recall(levels);
    }
}
