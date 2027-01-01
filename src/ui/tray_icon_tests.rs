use crate::config::ConfigBundle;
use crate::model::{Language, UserSettings, DEFAULT_TRAY_ICON};
use crate::ui::svg_shapes::shapes;
use crate::ui::tray_icon_set::{resolve, tray_icon_pixels, TRAY_ICONS};

const SIZES: [i32; 6] = [16, 20, 24, 32, 40, 48];

fn alpha(key: &str, size: i32) -> Vec<u8> {
    tray_icon_pixels(key, size, (255, 255, 255)).iter().map(|p| (p >> 24) as u8).collect()
}

#[test]
fn every_icon_is_visible_and_not_clipped_at_any_size() {
    for (key, _) in TRAY_ICONS {
        for size in SIZES {
            let map = alpha(key, size);
            let covered = map.iter().filter(|a| **a > 0x80).count();
            assert!(covered > (size * size / 16) as usize, "{key} at {size} is too empty: {covered}");
            let last = size - 1;
            let edge = (0..size).flat_map(|i| [i, last * size + i, i * size, i * size + last]);
            assert!(edge.map(|i| map[i as usize]).all(|a| a < 0x80), "{key} at {size} touches the edge");
        }
    }
}

#[test]
fn icons_differ_from_each_other_at_every_size() {
    for size in SIZES {
        for (i, (a, _)) in TRAY_ICONS.iter().enumerate() {
            for (b, _) in &TRAY_ICONS[i + 1..] {
                let differing = alpha(a, size).iter().zip(alpha(b, size)).filter(|(x, y)| x.abs_diff(*y) > 0x40).count();
                assert!(differing > (size * size / 40) as usize, "{a} and {b} look alike at {size}: {differing}");
            }
        }
    }
}

// Yeni bir SVG çizicinin bilmediği bir öğe getirirse burada yakalanır / Catches an SVG using an element the renderer does not know
#[test]
fn every_element_of_every_icon_file_is_drawn() {
    for (key, svg) in TRAY_ICONS {
        let elements = svg.matches('<').count() - svg.matches("</").count() - 1;
        assert_eq!(shapes(svg).len(), elements, "{key}");
    }
}

#[test]
fn keys_are_unique_and_named_in_both_languages() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    for lang in [Language::En, Language::Tr] {
        let names = &bundle.locales.for_language(lang).tray_icon.names;
        assert_eq!(names.len(), TRAY_ICONS.len(), "{lang:?}: unused, missing or duplicate names");
        assert!(TRAY_ICONS.iter().all(|(key, _)| names.get(*key).is_some_and(|n| !n.trim().is_empty())), "{lang:?}");
    }
}

#[test]
fn the_choice_survives_a_round_trip_and_bad_values_fall_back() {
    let settings = UserSettings { tray_icon: "glint".into(), ..Default::default() };
    let read: UserSettings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
    assert_eq!(read.tray_icon, "glint");
    let old: UserSettings = serde_json::from_str(r#"{ "linked": true }"#).unwrap();
    assert_eq!(old.tray_icon, DEFAULT_TRAY_ICON);
    let unknown: UserSettings = serde_json::from_str(r#"{ "linked": true, "tray_icon": "nope" }"#).unwrap();
    assert!(unknown.linked);
    assert_eq!(resolve(&unknown.tray_icon).0, DEFAULT_TRAY_ICON);
    assert_eq!(tray_icon_pixels("nope", 32, (0, 0, 0)), tray_icon_pixels(DEFAULT_TRAY_ICON, 32, (0, 0, 0)));
}
