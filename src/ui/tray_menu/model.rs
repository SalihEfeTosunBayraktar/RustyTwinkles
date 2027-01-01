// Menü satırları: sıra ve komut kimlikleri yerel menüyle aynıdır
// Menu rows: order and command ids are those of the native menu
use crate::config::LocaleBundle;
use crate::ui::tray::{CMD_EXIT, CMD_OPEN_PANEL, CMD_REFRESH, CMD_SETTINGS, CMD_TOGGLE_LINK};
use crate::ui::tray_presets::{MenuPreset, CMD_PRESET_BASE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Command(usize),
    Submenu,
    Separator,
}

// Soldaki simge: menü yapılandırmasından veya ön ayar kataloğundan / Left icon: from the menu config or the preset catalog
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Icon {
    Menu(&'static str),
    Preset(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub label: String,
    pub icon: Option<Icon>,
    // Ön ayarın palet rengi; simge, işaret ve vurgu onunla çizilir / The preset's palette color, used for its icon, check and marker
    pub color: Option<String>,
    // Açık durumdaki satırın simgesi vurgu rengiyle çizilir / The icon of a switched-on row takes the accent color
    pub lit: bool,
    // Sağda onay işareti / Check mark on the right
    pub checked: bool,
    pub enabled: bool,
}

// Ana satırlar ve (varsa) ön ayar alt menüsü / Root rows and the preset submenu (possibly empty)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuModel {
    pub rows: Vec<Row>,
    pub sub: Vec<Row>,
}

impl MenuModel {
    pub fn submenu_row(&self) -> Option<usize> {
        self.rows.iter().position(|r| r.kind == RowKind::Submenu)
    }
}

fn row(kind: RowKind, label: &str, icon: &'static str) -> Row {
    Row { kind, label: label.to_string(), icon: Some(Icon::Menu(icon)), color: None, lit: false, checked: false, enabled: true }
}

pub fn build(locale: &LocaleBundle, linked: bool, presets: &[MenuPreset]) -> MenuModel {
    let t = &locale.tray;
    let (link_text, link_icon) = if linked { (&t.unlink_displays, "link_on") } else { (&t.link_displays, "link") };
    let mut rows = vec![
        row(RowKind::Command(CMD_OPEN_PANEL), &t.open_panel, "open"),
        row(RowKind::Command(CMD_REFRESH), &t.refresh_monitors, "refresh"),
        Row { lit: linked, ..row(RowKind::Command(CMD_TOGGLE_LINK), link_text, link_icon) },
    ];
    if !presets.is_empty() {
        rows.push(row(RowKind::Submenu, &locale.presets.tray_submenu, "presets"));
    }
    rows.push(row(RowKind::Command(CMD_SETTINGS), &t.settings, "settings"));
    rows.push(Row { kind: RowKind::Separator, label: String::new(), icon: None, color: None, lit: false, checked: false, enabled: false });
    rows.push(row(RowKind::Command(CMD_EXIT), &t.exit, "exit"));
    let sub = presets.iter().enumerate().map(|(i, p)| Row {
        kind: RowKind::Command(CMD_PRESET_BASE + i),
        label: p.name.clone(),
        icon: Some(Icon::Preset(p.icon.clone())),
        color: Some(p.color.clone()),
        lit: false,
        checked: p.active,
        enabled: true,
    });
    MenuModel { rows, sub: sub.collect() }
}
