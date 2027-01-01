use windows::Win32::Foundation::RECT;

use crate::config::ConfigBundle;
use crate::model::Language;
use crate::ui::d2d_helpers::measure_text_width;
use crate::ui::tray::{CMD_EXIT, CMD_OPEN_PANEL, CMD_REFRESH, CMD_SETTINGS, CMD_TOGGLE_LINK};
use crate::ui::tray_menu::draw::Painter;
use crate::ui::tray_menu::geometry::{arrange, Frame, Spot};
use crate::ui::tray_menu::layout::{place_root, place_sub};
use crate::ui::tray_menu::machine::Machine;
use crate::ui::tray_menu::model::{build, MenuModel, RowKind};
use crate::ui::tray_presets::{preset_index, MenuPreset, CMD_PRESET_BASE};

pub(super) const WORK: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1032 };

fn presets(count: usize) -> Vec<MenuPreset> {
    let names = ["Day", "Night", "Movie"];
    (0..count).map(|i| MenuPreset { name: names.get(i).map_or(format!("Preset {i}"), |n| n.to_string()), icon: "moon".into(), color: "indigo".into(), active: i == 1 }).collect()
}

fn model(count: usize, linked: bool) -> MenuModel {
    let bundle = ConfigBundle::load_embedded().unwrap();
    build(bundle.locales.for_language(Language::En), linked, &presets(count))
}

pub(super) fn open_at(count: usize, cursor: (i32, i32), work: RECT, dpi: f32) -> (Machine, Frame) {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let spot = Spot { cursor, work, dpi };
    arrange(model(count, false), (120.0, 90.0), spot, &bundle.app.tray_menu)
}

pub(super) fn open(count: usize) -> Machine {
    open_at(count, (1800, 1060), WORK, 96.0).0
}

fn commands(rows: &[crate::ui::tray_menu::model::Row]) -> Vec<usize> {
    rows.iter().filter_map(|r| match r.kind { RowKind::Command(id) => Some(id), _ => None }).collect()
}

#[test]
fn rows_keep_the_order_and_ids_of_the_native_menu() {
    let m = model(3, false);
    assert_eq!(commands(&m.rows), [CMD_OPEN_PANEL, CMD_REFRESH, CMD_TOGGLE_LINK, CMD_SETTINGS, CMD_EXIT]);
    let kinds: Vec<bool> = m.rows.iter().map(|r| r.kind == RowKind::Submenu).collect();
    assert_eq!(kinds, [false, false, false, true, false, false, false]);
    assert_eq!(m.rows[5].kind, RowKind::Separator);
    assert_eq!(commands(&m.sub), [CMD_PRESET_BASE, CMD_PRESET_BASE + 1, CMD_PRESET_BASE + 2]);
    assert_eq!(commands(&m.sub).iter().map(|c| preset_index(*c, 3)).collect::<Vec<_>>(), [Some(0), Some(1), Some(2)]);
    assert_eq!(m.sub.iter().map(|r| r.checked).collect::<Vec<_>>(), [false, true, false]);
    assert!(m.sub.iter().all(|r| r.color.as_deref() == Some("indigo")) && m.rows.iter().all(|r| r.color.is_none()));
}

#[test]
fn link_shows_its_state_and_no_presets_hides_the_submenu() {
    let (off, on) = (model(0, false), model(0, true));
    assert_ne!(off.rows[2].icon, on.rows[2].icon);
    assert_eq!((off.rows[2].lit, on.rows[2].lit), (false, true));
    assert_eq!((off.rows[2].label.as_str(), on.rows[2].label.as_str()), ("Link Displays", "Unlink Displays"));
    assert!(off.submenu_row().is_none() && off.sub.is_empty() && off.rows.len() == 6);
}

#[test]
fn every_taskbar_edge_and_dpi_keeps_the_panels_inside_the_work_area() {
    // Görev çubuğu altta, üstte, solda, sağda ve ikinci monitörde / Taskbar bottom, top, left, right, and a second monitor
    let cases = [
        (RECT { left: 0, top: 0, right: 1920, bottom: 1032 }, (1800, 1060)),
        (RECT { left: 0, top: 48, right: 1920, bottom: 1080 }, (1800, 20)),
        (RECT { left: 48, top: 0, right: 1920, bottom: 1080 }, (20, 1000)),
        (RECT { left: 0, top: 0, right: 1872, bottom: 1080 }, (1900, 1000)),
        (RECT { left: -2560, top: 0, right: 0, bottom: 1400 }, (-30, 1430)),
    ];
    for (work, cursor) in cases {
        for dpi in [96.0, 120.0, 144.0, 192.0] {
            for count in [0, 3, 24] {
                let (machine, frame) = open_at(count, cursor, work, dpi);
                let panels = [Some(&machine.root), (count > 0).then_some(&machine.sub)];
                for panel in panels.into_iter().flatten() {
                    let r = panel.rect;
                    let left = frame.origin.0 + (r.left * frame.scale).round() as i32;
                    let top = frame.origin.1 + (r.top * frame.scale).round() as i32;
                    let (w, h) = ((r.width() * frame.scale).round() as i32, (r.height() * frame.scale).round() as i32);
                    assert!(left >= work.left - 1 && top >= work.top - 1, "{work:?} {dpi} {count}");
                    assert!(left + w <= work.right + 1 && top + h <= work.bottom + 1, "{work:?} {dpi} {count}");
                }
            }
        }
    }
}

#[test]
fn placement_flips_to_the_other_side() {
    assert_eq!(place_root((1800, 1000), (200, 250), WORK), (1600, 750));
    assert_eq!(place_root((10, 5), (200, 250), WORK), (10, 5));
    let root = RECT { left: 100, top: 100, right: 300, bottom: 400 };
    assert_eq!(place_sub(root, 200, (200, 100), 4, WORK), (296, 200));
    let edge = RECT { left: 1700, top: 100, right: 1900, bottom: 400 };
    assert_eq!(place_sub(edge, 1000, (200, 100), 4, WORK), (1504, 932), "flips left and moves up");
}

// Uzun ad paneli büyütmez; yazı üç noktayla kesilir (DirectWrite) / A long name does not widen the panel; DirectWrite trims it
#[test]
fn long_preset_names_are_trimmed_to_the_widest_panel() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let painter = Painter::new(&bundle, true).unwrap();
    let mut long = model(1, false);
    long.sub[0].label = "An extremely long preset name ".repeat(5);
    assert!(measure_text_width(&painter.dwrite, &long.sub[0].label, &painter.format) > bundle.app.tray_menu.max_width);
    let widest = painter.widest(&long.sub);
    let spot = Spot { cursor: (1800, 1060), work: WORK, dpi: 96.0 };
    let (m, _) = arrange(long, (100.0, widest), spot, &bundle.app.tray_menu);
    assert_eq!(m.sub.rect.width(), bundle.app.tray_menu.max_width);
    assert_eq!(m.root.rect.width(), bundle.app.tray_menu.min_width);
}

#[test]
fn every_row_icon_exists_in_the_config_and_parses() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let painter = Painter::new(&bundle, false).unwrap();
    assert!(painter.has_icons(&model(3, true)));
    assert!(["chevron", "check"].iter().all(|k| painter.icons.get(*k).is_some_and(|s| !s.is_empty())));
    assert!(painter.icons.values().all(|s| !s.is_empty()));
}
