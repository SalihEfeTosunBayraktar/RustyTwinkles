use serde::Deserialize;

// Harici ekran güç anahtarı süreleri / Timings of the external display power switch
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct PowerConfig {
    // Açma komutundan sonra ilk yazıma kadar bekleme; her denemede artar / Wait after "on" before the first write; grows per attempt
    pub wake_delay_ms: u64,
    pub wake_attempts: u32,
    // Simge dönüşümünün süresi ve kare aralığı / Icon morph duration and frame interval
    pub morph_ms: u64,
    pub morph_tick_ms: u32,
}

impl Default for PowerConfig {
    fn default() -> Self {
        Self {
            wake_delay_ms: 2000,
            wake_attempts: 4,
            morph_ms: 170,
            morph_tick_ms: 15,
        }
    }
}
