use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::Language;
use crate::ui::test_render::{write_png, Pixels};
use crate::ui::tray_menu::draw::Painter;
use crate::ui::tray_menu::geometry::{arrange, Spot};
use crate::ui::tray_menu::model::build;
use crate::ui::tray_presets::MenuPreset;

const DPI: f32 = 192.0;

fn presets(names: &[&str]) -> Vec<MenuPreset> {
    let icons = ["sun", "moon", "film", "gamepad", "briefcase"];
    let colors = ["amber", "indigo", "rose", "sage", "sky"];
    let preset = |(i, n): (usize, &&str)| MenuPreset { name: (*n).into(), icon: icons[i % icons.len()].into(), color: colors[i % colors.len()].into(), active: i == 1 };
    names.iter().enumerate().map(preset).collect()
}

// Önceden çarpılmış menü görüntüsünü düz bir zeminin üstüne koyar / Lays the premultiplied menu picture over a flat desktop tone
fn over(pixels: &[u32], back: (u32, u32, u32)) -> Vec<u32> {
    let mix = |p: u32, shift: u32, under: u32| ((p >> shift) & 255) + under * (255 - (p >> 24)) / 255;
    pixels.iter().map(|&p| (mix(p, 16, back.0) << 16) | (mix(p, 8, back.1) << 8) | mix(p, 0, back.2)).collect()
}

// SETTINGS_EVIDENCE_DIR ayarlıysa gerçek menü çizicisinden PNG yazar / Writes PNGs from the real menu painter when the variable is set
#[test]
fn write_tray_menu_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let tr = ["Gündüz", "Gece", "Film gecesi", "Oyun", "Çok uzun adlı bir çalışma ön ayarı örneği"];
    let en = ["Day", "Night", "Movie night", "Gaming", "A very long preset name for late work sessions"];
    let shots = [("q60-menu-dark-tr.png", true, Language::Tr, tr, (32, 40, 56)), ("q60-menu-light-en.png", false, Language::En, en, (200, 212, 226))];
    for (file, dark, language, names, back) in shots {
        let model = build(bundle.locales.for_language(language), dark, &presets(&names));
        let painter = Painter::new(&bundle, dark).unwrap();
        let widest = (painter.widest(&model.rows), painter.widest(&model.sub));
        let work = windows::Win32::Foundation::RECT { left: 0, top: 0, right: 2880, bottom: 1700 };
        let spot = Spot { cursor: (1600, 1650), work, dpi: DPI };
        let (mut machine, frame) = arrange(model, widest, spot, &painter.view);
        // Alt menü açık, ikinci ön ayarın üstünde gezinilir / Submenu open, the pointer over its third preset
        machine.open_sub(false);
        let row = machine.sub.row_rect(2, 0.0);
        machine.pointer_move(row.center_x(), row.center_y());
        let bitmap = painter.render(&machine, frame.size, DPI).unwrap();
        write_png(&Path::new(&dir).join(file), &Pixels { width: frame.size.0 as u32, height: frame.size.1 as u32, data: over(bitmap.pixels(), back) });
    }
}
