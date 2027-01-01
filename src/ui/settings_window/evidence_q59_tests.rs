use std::path::Path;

use crate::config::{ConfigBundle, RgbaColor};
use crate::model::Language;
use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
use crate::ui::settings_window::layout::{ControlRef, Hit, SwTarget};
use crate::ui::settings_window::layout_tests::snapshot;
use crate::ui::settings_window::state::SwState;
use crate::ui::tray_icon_set::{tray_icon_pixels, TRAY_ICONS};

const SIZE: (f32, f32) = (980.0, 660.0);
// Kanıt sayfasındaki boyutlar, büyütme ve boşluk / Sheet sizes, magnification and padding
const SHEET_SIZES: [i32; 2] = [16, 32];
const ZOOM: i32 = 4;
const CELL: i32 = 40;

// Görev çubuğu zemini üstünde uygulamanın kendi çizicisinden simgeler; üst sıra 16, alt sıra 32 piksel, 4 kat büyütülmüş
// Icons from the app's own rasterizer on a taskbar color; top row 16 px, bottom row 32 px, magnified 4 times
fn sheet(back: RgbaColor, fore: RgbaColor) -> (u32, u32, Vec<u32>) {
    let (r, g, b, _) = fore.to_u8_tuple();
    let (br, bg, bb, _) = back.to_u8_tuple();
    let (w, h) = (CELL * TRAY_ICONS.len() as i32 * ZOOM, CELL * SHEET_SIZES.len() as i32 * ZOOM);
    let icons: Vec<Vec<Vec<u32>>> = SHEET_SIZES.iter()
        .map(|&s| TRAY_ICONS.iter().map(|(key, _)| tray_icon_pixels(key, s, (r, g, b))).collect())
        .collect();
    let data = (0..w * h).map(|i| {
        let (x, y) = ((i % w) / ZOOM, (i / w) / ZOOM);
        let (row, col) = ((y / CELL) as usize, (x / CELL) as usize);
        let size = SHEET_SIZES[row];
        let (ix, iy) = (x % CELL - (CELL - size) / 2, y % CELL - (CELL - size) / 2);
        let inside = (0..size).contains(&ix) && (0..size).contains(&iy);
        let src = if inside { icons[row][col][(iy * size + ix) as usize] } else { 0 };
        let keep = 255 - (src >> 24);
        let over = |shift: u32, under: u8| ((src >> shift) & 255) + u32::from(under) * keep / 255;
        (over(16, br) << 16) | (over(8, bg) << 8) | over(0, bb)
    }).collect();
    (w as u32, h as u32, data)
}

// SETTINGS_EVIDENCE_DIR ayarlıysa Q59 PNG'lerini yazar / Writes the Q59 PNGs when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_tray_icon_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let t = &bundle.theme;
    let (dark, light) = ((&t.dark, &t.settings_window.dark), (&t.light, &t.settings_window.light));
    let picked = |icon: &str| {
        let mut snap = snapshot(0);
        snap.settings.tray_icon = icon.into();
        snap
    };
    // Koyu karede ikinci karonun üstünde gezinilir (ipucu), açıkta klavye odağı vardır
    // The dark shot hovers a tile (tooltip); the light one has keyboard focus
    let tile = |control| SwTarget::Control(ControlRef { item: 4, control });
    let hover = SwState { scroll: 400.0, hovered: Some(Hit { target: tile(2), option: 0 }), ..Default::default() };
    let focus = SwState { scroll: 400.0, focused: Some(tile(5)), focus_visible: true, ..Default::default() };
    let shots = [
        ("q59-settings-dark-tr.png", Shot { state: hover, snap: picked("sun-dots"), palettes: dark, language: Language::Tr, size: SIZE }),
        ("q59-settings-light-en.png", Shot { state: focus, snap: picked("monitor"), palettes: light, language: Language::En, size: SIZE }),
    ];
    for (file, mut shot) in shots {
        shot.snap.settings.language = shot.language;
        let locale = bundle.locales.for_language(shot.language);
        let env = crate::ui::settings_window::state::Env { snapshot: &shot.snap, app: &bundle.app, locale, size: shot.size };
        let frame = shot.state.build_frame(&env);
        shot.state.sanitize(&frame);
        write_png(&Path::new(&dir).join(file), &render(&bundle, &shot));
    }
    // Tepsinin kullandığı ön plan rengi: görev çubuğu tonuna karşılık gelen tema / The foreground the tray uses per taskbar tone
    for (file, theme) in [("q59-icons-dark-taskbar.png", &t.dark), ("q59-icons-light-taskbar.png", &t.light)] {
        let back = if std::ptr::eq(theme, &t.dark) { t.settings_window.dark.background } else { t.settings_window.light.background };
        write_png(&Path::new(&dir).join(file), &sheet(back, theme.text_primary));
    }
}
