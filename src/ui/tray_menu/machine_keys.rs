// Klavye: yerel menü gibi. Alt menüde seçim varsa tuşlar ona gider
// Keyboard, as a native menu. Keys go to the submenu while it holds the selection
use crate::ui::settings_window::scroll_focus::clamp_scroll;
use crate::ui::tray_menu::machine::{choosable, Key, Machine, Step};
use crate::ui::tray_menu::model::{Row, RowKind};

impl Machine {
    pub fn in_sub(&self) -> bool {
        self.sub_open && self.sub_selected.is_some()
    }

    fn rows(&self) -> &[Row] {
        if self.in_sub() { &self.model.sub } else { &self.model.rows }
    }

    fn at(&self) -> Option<usize> {
        if self.in_sub() { self.sub_selected } else { self.selected }
    }

    pub fn key(&mut self, key: Key) -> Step {
        let at = self.at();
        self.pending = None;
        let items: Vec<usize> = choosable(self.rows()).collect();
        match key {
            Key::Down => self.select(items.iter().copied().find(|&i| at.is_none_or(|s| i > s)).or(items.first().copied())),
            Key::Up => self.select(items.iter().rev().copied().find(|&i| at.is_none_or(|s| i < s)).or(items.last().copied())),
            Key::Home => self.select(items.first().copied()),
            Key::End => self.select(items.last().copied()),
            Key::Enter => at.map_or(Step::Nothing, |row| self.activate(self.in_sub(), row, true)),
            Key::Right if !self.in_sub() && at.is_some() && at == self.model.submenu_row() => self.open_sub(true),
            Key::Left if self.sub_open => self.close_sub(),
            Key::Left | Key::Right => Step::Nothing,
            Key::Escape if self.sub_open => self.close_sub(),
            Key::Escape => Step::Close,
            Key::Char(c) => self.letter(lower(c), &items),
        }
    }

    fn select(&mut self, row: Option<usize>) -> Step {
        if self.in_sub() {
            self.sub_selected = row;
            self.reveal();
        } else {
            self.selected = row;
            // Başka satıra geçmek alt menüyü kapatır / Moving to another row closes the submenu
            if self.sub_open && row != self.model.submenu_row() {
                self.close_sub();
            }
        }
        Step::Redraw
    }

    // Seçili alt menü satırını görünür alana kaydırır / Scrolls the selected submenu row into view
    fn reveal(&mut self) {
        let Some(row) = self.sub_selected.and_then(|i| self.sub.rows.get(i)) else { return };
        let margin = row.left;
        let low = row.bottom + margin - self.sub.rect.height();
        self.scroll = clamp_scroll(self.scroll.min(row.top - margin).max(low), self.sub.max_scroll());
    }

    // Windows gibi: o harfle tek satır varsa çalışır, birkaç tane varsa aralarında dolaşılır
    // As Windows: a single row with that first letter runs, several are cycled through
    fn letter(&mut self, c: char, items: &[usize]) -> Step {
        let starts = |i: &usize| self.rows()[*i].label.chars().next().map(lower) == Some(c);
        let found: Vec<usize> = items.iter().copied().filter(starts).collect();
        match found.as_slice() {
            [] => Step::Nothing,
            [only] if self.rows()[*only].kind != RowKind::Separator => {
                let only = *only;
                let in_sub = self.in_sub();
                self.select(Some(only));
                self.activate(in_sub, only, true)
            }
            many => {
                let next = many.iter().copied().find(|&i| self.at().is_none_or(|s| i > s)).or(many.first().copied());
                self.select(next)
            }
        }
    }
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}
