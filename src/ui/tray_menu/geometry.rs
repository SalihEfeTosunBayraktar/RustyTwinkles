// Panelleri monitöre yerleştirir; pencere ikisini de kapsar (saydam alan tıklamayı geçirir)
// Puts the panels on the monitor; one window covers both (its transparent area lets clicks through)
use windows::Win32::Foundation::RECT;

use crate::config::TrayMenuConfig;
use crate::ui::tray_menu::layout::{place_root, place_sub, Panel};
use crate::ui::tray_menu::machine::Machine;
use crate::ui::tray_menu::model::MenuModel;

const BASE_DPI: f32 = 96.0;

// Menünün açıldığı yer: imleç, çalışma alanı, DPI / Where the menu opens: pointer, work area, DPI
#[derive(Debug, Clone, Copy)]
pub struct Spot {
    pub cursor: (i32, i32),
    pub work: RECT,
    pub dpi: f32,
}

// Pencerenin piksel dikdörtgeni ve ölçeği / The window's pixel rectangle and scale
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub origin: (i32, i32),
    pub size: (i32, i32),
    pub scale: f32,
}

impl Frame {
    // Ekran pikselinden pencere DIP'ine / Screen pixels to window DIPs
    pub fn to_window(&self, (x, y): (i32, i32)) -> (f32, f32) {
        ((x - self.origin.0) as f32 / self.scale, (y - self.origin.1) as f32 / self.scale)
    }
}

// En geniş etiketlerden paneller kurar ve yerleştirir / Builds the panels from the widest labels and places them
pub fn arrange(model: MenuModel, widest: (f32, f32), spot: Spot, m: &TrayMenuConfig) -> (Machine, Frame) {
    let scale = spot.dpi / BASE_DPI;
    let px = |v: f32| (v * scale).round() as i32;
    let work = spot.work;
    let room = (work.bottom - work.top) as f32 / scale;
    let mut root = Panel::new(&model.rows, widest.0, room, m);
    let mut sub = Panel::new(&model.sub, widest.1, room, m);
    let size = |p: &Panel| (px(p.rect.width()), px(p.rect.height()));
    let at = place_root(spot.cursor, size(&root), work);
    let root_px = RECT { left: at.0, top: at.1, right: at.0 + size(&root).0, bottom: at.1 + size(&root).1 };
    let row_top = model.submenu_row().map_or(0.0, |i| root.rows[i].top - m.pad);
    let sub_at = match model.sub.is_empty() {
        true => at,
        false => place_sub(root_px, at.1 + px(row_top), size(&sub), px(m.submenu_overlap), work),
    };
    let sub_size = if model.sub.is_empty() { (0, 0) } else { size(&sub) };
    let shadow = px(m.shadow);
    let origin = (at.0.min(sub_at.0) - shadow, at.1.min(sub_at.1) - shadow);
    let far = (root_px.right.max(sub_at.0 + sub_size.0) + shadow, root_px.bottom.max(sub_at.1 + sub_size.1) + shadow);
    let frame = Frame { origin, size: (far.0 - origin.0, far.1 - origin.1), scale };
    let (x, y) = frame.to_window(at);
    root.move_to(x, y);
    let (x, y) = frame.to_window(sub_at);
    sub.move_to(x, y);
    let pointer = frame.to_window(spot.cursor);
    (Machine::new(model, root, sub, pointer), frame)
}
