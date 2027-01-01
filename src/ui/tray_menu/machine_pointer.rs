// Fare: üzerine gelme seçer; alt menü gecikmeyle açılıp kapanır, böylece çapraz geçiş onu kaybetmez
// Pointer: hover selects; the submenu opens and closes after a delay, so diagonal travel keeps it
use crate::ui::settings_window::scroll_focus::wheel_scroll;
use crate::ui::tray_menu::machine::{Machine, Step};
use crate::ui::tray_menu::model::RowKind;

impl Machine {
    // (alt menüde mi, satır) / (in the submenu, row)
    fn hit(&self, x: f32, y: f32) -> Option<(bool, usize)> {
        if self.sub_open && self.sub.rect.contains(x, y) {
            return self.sub.row_at(x, y, self.scroll).map(|row| (true, row));
        }
        self.root.row_at(x, y, 0.0).map(|row| (false, row))
    }

    fn inside(&self, x: f32, y: f32) -> bool {
        self.root.rect.contains(x, y) || (self.sub_open && self.sub.rect.contains(x, y))
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) -> Step {
        if (x, y) == self.pointer {
            return Step::Nothing;
        }
        self.pointer = (x, y);
        match self.hit(x, y) {
            Some((true, row)) => self.hover_sub(row),
            Some((false, row)) if self.model.rows[row].kind != RowKind::Separator => self.hover_root(row),
            _ => Step::Nothing,
        }
    }

    fn hover_sub(&mut self, row: usize) -> Step {
        self.pending = None;
        let parent = self.model.submenu_row();
        if (self.selected, self.sub_selected) == (parent, Some(row)) {
            return Step::Nothing;
        }
        (self.selected, self.sub_selected) = (parent, Some(row));
        Step::Redraw
    }

    fn hover_root(&mut self, row: usize) -> Step {
        if self.selected == Some(row) && self.sub_selected.is_none() {
            return Step::Nothing;
        }
        (self.selected, self.sub_selected) = (Some(row), None);
        // Açılacak veya kapanacak bir şey varsa gecikme başlar / The delay starts when there is something to open or close
        let is_parent = Some(row) == self.model.submenu_row();
        self.pending = (is_parent != self.sub_open).then_some(row);
        Step::Redraw
    }

    // Fare pencereden çıktı: açık alt menü kalır / The mouse left the window: an open submenu stays
    pub fn pointer_leave(&mut self) -> Step {
        self.pending = None;
        self.sub_selected = None;
        self.selected = if self.sub_open { self.model.submenu_row() } else { None };
        Step::Redraw
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) -> Step {
        if !self.inside(x, y) {
            return Step::Close;
        }
        self.pointer_move(x, y)
    }

    // Satır üstünde bırakmak onu çalıştırır (yerel menü gibi) / Releasing over a row runs it, as a native menu
    pub fn pointer_up(&mut self, x: f32, y: f32) -> Step {
        self.hit(x, y).map_or(Step::Nothing, |(in_sub, row)| {
            if !in_sub && self.sub_open && Some(row) == self.model.submenu_row() {
                return Step::Nothing;
            }
            self.activate(in_sub, row, false)
        })
    }

    // Tekerlek alt menüyü satır satır kaydırır / The wheel scrolls the submenu row by row
    pub fn wheel(&mut self, notches: f32) -> Step {
        let step = self.sub.rows.first().map_or(0.0, |r| r.height());
        let next = wheel_scroll(self.scroll, notches, step, self.sub.max_scroll());
        if !self.sub_open || (next - self.scroll).abs() < f32::EPSILON {
            return Step::Nothing;
        }
        (self.scroll, self.sub_selected) = (next, None);
        Step::Redraw
    }
}
