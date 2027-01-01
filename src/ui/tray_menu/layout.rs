// Panel ölçüleri ve ekrandaki yerleri; platformdan bağımsız hesap
// Panel sizes and where they go on screen; pure arithmetic
use windows::Win32::Foundation::RECT;

use crate::config::TrayMenuConfig;
use crate::ui::geometry::RectF;
use crate::ui::tray_menu::model::{Row, RowKind};

// Bir panel: dikdörtgeni pencere koordinatında, satırları içerik koordinatında (kaydırma öncesi)
// One panel: its rect in window space, its rows in content space (before scrolling)
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub rect: RectF,
    pub rows: Vec<RectF>,
    pub content_height: f32,
}

impl Panel {
    // `text_width` en geniş etiket; `max_height` aşılırsa panel kayar / `text_width` is the widest label; past `max_height` it scrolls
    pub fn new(rows: &[Row], text_width: f32, max_height: f32, m: &TrayMenuConfig) -> Self {
        let chrome = 2.0 * (m.pad + m.row_pad + m.icon_size + m.icon_gap);
        let width = (text_width + chrome).ceil().clamp(m.min_width, m.max_width);
        let mut top = m.pad;
        let rects = rows.iter().map(|row| {
            let height = if row.kind == RowKind::Separator { m.separator_height } else { m.row_height };
            let rect = RectF::from_xywh(m.pad, top, width - 2.0 * m.pad, height);
            top += height;
            rect
        });
        let rects: Vec<RectF> = rects.collect();
        let content_height = top + m.pad;
        let rect = RectF::from_xywh(0.0, 0.0, width, content_height.min(max_height));
        Self { rect, rows: rects, content_height }
    }

    pub fn max_scroll(&self) -> f32 {
        (self.content_height - self.rect.height()).max(0.0)
    }

    // Satırın pencere koordinatındaki yeri / Where a row sits in window space
    pub fn row_rect(&self, row: usize, scroll: f32) -> RectF {
        let r = self.rows[row];
        RectF::from_xywh(self.rect.left + r.left, self.rect.top + r.top - scroll, r.width(), r.height())
    }

    pub fn row_at(&self, x: f32, y: f32, scroll: f32) -> Option<usize> {
        if !self.rect.contains(x, y) {
            return None;
        }
        (0..self.rows.len()).find(|&i| self.row_rect(i, scroll).contains(x, y))
    }

    pub fn move_to(&mut self, left: f32, top: f32) {
        self.rect = RectF::from_xywh(left, top, self.rect.width(), self.rect.height());
    }
}

// İmlecin solunda ve üstünde açılır; sığmayan yön çevrilir, sonra çalışma alanında tutulur (piksel)
// Opens up and left of the pointer; flips where it does not fit, then stays inside the work area (pixels)
pub fn place_root((px, py): (i32, i32), (w, h): (i32, i32), work: RECT) -> (i32, i32) {
    let x = if px - w < work.left { px } else { px - w };
    let y = if py - h < work.top { py } else { py - h };
    (keep(x, w, work.left, work.right), keep(y, h, work.top, work.bottom))
}

// Alt menü satırın sağında; yer yoksa solda / The submenu sits right of its parent, or left when there is no room
pub fn place_sub(root: RECT, row_top: i32, (w, h): (i32, i32), overlap: i32, work: RECT) -> (i32, i32) {
    let right = root.right - overlap;
    let x = if right + w > work.right { root.left - w + overlap } else { right };
    (keep(x, w, work.left, work.right), keep(row_top, h, work.top, work.bottom))
}

fn keep(at: i32, len: i32, low: i32, high: i32) -> i32 {
    at.min(high - len).max(low)
}
