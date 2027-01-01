use crate::ui::settings_window::page::{ControlId, ControlKind, ControlSpec, PageCtx, PageItem, TileVisual};
use crate::ui::state::UiCommand;
use crate::ui::tray_icon_set::{resolve, TRAY_ICONS};

// Karo kimlik tabanı (simge dizini eklenir) / Tile id base (the icon index is added)
const TILE_BASE: u16 = 100;
// Başlıktaki seçili simge adının yer tutucusu / Placeholder of the selected icon's name in the title
const NAME_SLOT: &str = "{name}";

// Genel sayfasındaki tepsi simgesi ızgarası / The tray icon grid of the general page
pub(super) fn grid(ctx: &PageCtx<'_>) -> PageItem {
    let strings = &ctx.locale.tray_icon;
    let name = |key: &str| strings.names.get(key).cloned().unwrap_or_default();
    let (chosen, _) = resolve(&ctx.snapshot.settings.tray_icon);
    let tiles = TRAY_ICONS.iter().zip(TILE_BASE..).map(|(&(key, _), id)| ControlSpec {
        id: ControlId(id),
        kind: ControlKind::Tile { visual: TileVisual::TrayIcon { key, name: name(key) }, selected: key == chosen },
    });
    PageItem::Grid { title: strings.title.replace(NAME_SLOT, &name(chosen)), tiles: tiles.collect(), collapsed: None }
}

// Bir karonun komutu; kimlik bu ızgaraya ait değilse None / The command of a tile; None for ids outside this grid
pub(super) fn command(id: ControlId) -> Option<UiCommand> {
    let index = id.0.checked_sub(TILE_BASE)?;
    TRAY_ICONS.get(usize::from(index)).map(|&(key, _)| UiCommand::SetTrayIcon(key))
}
