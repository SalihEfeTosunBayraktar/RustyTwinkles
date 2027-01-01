use crate::model::DEFAULT_TRAY_ICON;
use crate::ui::svg_raster::coverage;
use crate::ui::svg_shapes::shapes;
use crate::ui::tray_icon_art::{pack_premultiplied_bgra, rasterize_sun_pixels, REFERENCE_SIZE};

// Seçilebilir tepsi simgeleri, seçicideki sırayla. Yeni simge: bir SVG, burada bir satır, her dilde bir ad
// Selectable tray icons in picker order. A new icon: one SVG, one line here, one name per locale
pub const TRAY_ICONS: &[(&str, &str)] = &[
    (DEFAULT_TRAY_ICON, include_str!("../../assets/tray-icons/sun.svg")),
    ("sun-filled", include_str!("../../assets/tray-icons/sun-filled.svg")),
    ("sun-dots", include_str!("../../assets/tray-icons/sun-dots.svg")),
    ("sparkle", include_str!("../../assets/tray-icons/sparkle.svg")),
    ("monitor", include_str!("../../assets/tray-icons/monitor.svg")),
    ("bulb", include_str!("../../assets/tray-icons/bulb.svg")),
    ("sliders", include_str!("../../assets/tray-icons/sliders.svg")),
    ("glint", include_str!("../../assets/tray-icons/glint.svg")),
];

// Ayardaki ada karşılık gelen kayıt; bilinmeyen ad varsayılana düşer / The entry named by the setting; an unknown name falls back to the default
pub fn resolve(name: &str) -> (&'static str, &'static str) {
    TRAY_ICONS.iter().find(|(key, _)| *key == name).copied().unwrap_or(TRAY_ICONS[0])
}

// Seçilen simgenin `size` x `size` önceden çarpılmış BGRA pikselleri; varsayılan güneş eski çizimini korur
// Premultiplied BGRA pixels of the chosen icon; the default sun keeps its original rasterizer
pub fn tray_icon_pixels(name: &str, size: i32, rgb: (u8, u8, u8)) -> Vec<u32> {
    let (key, svg) = resolve(name);
    if key == DEFAULT_TRAY_ICON {
        let mut pixels = vec![0; (size * size) as usize];
        rasterize_sun_pixels(&mut pixels, size, rgb);
        return pixels;
    }
    let (r, g, b) = rgb;
    let map = coverage(&shapes(svg), size, REFERENCE_SIZE);
    map.into_iter().map(|alpha| pack_premultiplied_bgra(r, g, b, alpha)).collect()
}
