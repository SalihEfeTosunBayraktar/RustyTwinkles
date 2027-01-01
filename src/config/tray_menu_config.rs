use std::collections::HashMap;

use serde::Deserialize;

// Tepsi sağ tık menüsü ölçüleri ve simgeleri (app.toml [tray_menu]) / Tray right-click menu metrics and icons
#[derive(Debug, Clone, Deserialize)]
pub struct TrayMenuConfig {
    pub min_width: f32,
    pub max_width: f32,
    pub pad: f32,
    pub row_height: f32,
    pub row_radius: f32,
    pub row_pad: f32,
    pub separator_height: f32,
    pub icon_size: f32,
    pub icon_view_box: f32,
    pub icon_gap: f32,
    pub pill_width: f32,
    pub pill_height: f32,
    pub scrollbar_width: f32,
    pub shadow: f32,
    pub shadow_drop: f32,
    pub shadow_alpha: f32,
    pub submenu_delay_ms: u32,
    pub submenu_overlap: f32,
    // Anahtara göre SVG yol verisi / SVG path data by key
    pub icons: HashMap<String, String>,
}

// Bölümü olmayan eski disk dosyaları gömülü değerleri alır / Old on-disk files without the section get the embedded values
impl Default for TrayMenuConfig {
    fn default() -> Self {
        #[derive(Deserialize)]
        struct Embedded {
            tray_menu: TrayMenuConfig,
        }
        let parsed: Result<Embedded, _> = toml::from_str(include_str!("../../config/app.toml"));
        parsed.expect("the embedded app.toml is checked by tests").tray_menu
    }
}

impl TrayMenuConfig {
    pub fn is_valid(&self) -> bool {
        self.row_height > 0.0 && self.icon_view_box > 0.0 && self.min_width <= self.max_width && self.shadow >= self.shadow_drop
    }
}
