// Menünün davranışı: seçim, klavye, fare, alt menü zamanlaması. Pencereden bağımsız
// Menu behaviour: selection, keyboard, pointer, submenu timing. Independent of the window
use crate::ui::tray_menu::layout::Panel;
use crate::ui::tray_menu::model::{MenuModel, Row, RowKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Home,
    End,
    Left,
    Right,
    Enter,
    Escape,
    Char(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Nothing,
    Redraw,
    // Komut kimliği / Command id
    Pick(usize),
    Close,
}

pub struct Machine {
    pub model: MenuModel,
    pub root: Panel,
    pub sub: Panel,
    pub selected: Option<usize>,
    pub sub_selected: Option<usize>,
    pub sub_open: bool,
    pub scroll: f32,
    // Gecikme dolunca alt menüyü açacak/kapatacak ana satır / Root row that opens or closes the submenu when the delay ends
    pub pending: Option<usize>,
    // Açılışta farenin durduğu yer; tek başına seçim yapmaz / Where the mouse rested at opening; that alone selects nothing
    pub(super) pointer: (f32, f32),
}

impl Machine {
    pub fn new(model: MenuModel, root: Panel, sub: Panel, pointer: (f32, f32)) -> Self {
        Self { model, root, sub, selected: None, sub_selected: None, sub_open: false, scroll: 0.0, pending: None, pointer }
    }

    pub fn open_sub(&mut self, select_first: bool) -> Step {
        let Some(parent) = self.model.submenu_row() else { return Step::Nothing };
        (self.sub_open, self.selected, self.pending, self.scroll) = (true, Some(parent), None, 0.0);
        self.sub_selected = if select_first { choosable(&self.model.sub).next() } else { None };
        Step::Redraw
    }

    pub fn close_sub(&mut self) -> Step {
        (self.sub_open, self.sub_selected, self.pending, self.scroll) = (false, None, None, 0.0);
        Step::Redraw
    }

    // Gecikme doldu / The submenu delay ended
    pub fn timer(&mut self) -> Step {
        match self.pending.take() {
            Some(row) if Some(row) == self.model.submenu_row() => self.open_sub(false),
            Some(_) => self.close_sub(),
            None => Step::Nothing,
        }
    }

    // Seçimi çalıştırır; alt menü satırı alt menüyü açar / Runs a row; the submenu row opens the submenu
    pub fn activate(&mut self, in_sub: bool, row: usize, by_key: bool) -> Step {
        let rows = if in_sub { &self.model.sub } else { &self.model.rows };
        match rows.get(row) {
            Some(Row { enabled: true, kind: RowKind::Command(id), .. }) => Step::Pick(*id),
            Some(Row { enabled: true, kind: RowKind::Submenu, .. }) => self.open_sub(by_key),
            _ => Step::Nothing,
        }
    }
}

// Seçilebilir satır dizinleri / Indexes of the rows that can be chosen
pub(super) fn choosable(rows: &[Row]) -> impl DoubleEndedIterator<Item = usize> + '_ {
    rows.iter().enumerate().filter(|(_, r)| r.enabled && r.kind != RowKind::Separator).map(|(i, _)| i)
}
