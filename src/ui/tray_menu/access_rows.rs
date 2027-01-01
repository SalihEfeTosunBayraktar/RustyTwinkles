// Erişilebilirlik ağacını menünün durumundan kurar / Builds the accessibility tree from the menu state
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::UiaRect;

use crate::ui::geometry::RectF;
use crate::ui::tray_menu::access::{Row, Tree};
use crate::ui::tray_menu::geometry::Frame;
use crate::ui::tray_menu::machine::{Machine, Step};
use crate::ui::tray_menu::model::RowKind;

// Alt menü satırlarının kimlikleri bu tabandan başlar / Submenu row ids start at this base
const SUB_BASE: usize = 1000;

impl Machine {
    // Satır kimliğiyle çalıştırır / Runs the row with this id
    pub fn invoke(&mut self, id: usize) -> Step {
        self.activate(id >= SUB_BASE, id % SUB_BASE, true)
    }
}

impl Tree {
    pub fn new(name: &str) -> Self {
        let empty = UiaRect::default();
        Self { hwnd: Cell::new(0), name: name.to_string(), bounds: Cell::new(empty), rows: RefCell::new(Vec::new()), selected: Cell::new(None) }
    }

    pub fn attach(&self, hwnd: HWND) {
        self.hwnd.set(hwnd.0 as isize);
    }

    // Açık panellerin satırlarını ve seçimi yansıtır / Mirrors the rows and selection of the open panels
    pub fn update(self: &Rc<Self>, machine: &Machine, frame: Frame) {
        let screen = |r: RectF| UiaRect {
            left: f64::from(frame.origin.0) + f64::from(r.left * frame.scale),
            top: f64::from(frame.origin.1) + f64::from(r.top * frame.scale),
            width: f64::from(r.width() * frame.scale),
            height: f64::from(r.height() * frame.scale),
        };
        let mut rows = Vec::new();
        let sub_rows: &[_] = if machine.sub_open { &machine.model.sub } else { &[] };
        for (base, panel, list, scroll) in [(0, &machine.root, &machine.model.rows[..], 0.0), (SUB_BASE, &machine.sub, sub_rows, machine.scroll)] {
            let named = list.iter().enumerate().filter(|(_, r)| r.kind != RowKind::Separator);
            rows.extend(named.map(|(i, r)| Row { row: base + i, name: r.label.clone(), rect: screen(panel.row_rect(i, scroll)) }));
        }
        self.rows.replace(rows);
        self.bounds.set(screen(machine.root.rect));
        let selected = match machine.sub_selected {
            Some(i) if machine.sub_open => Some(SUB_BASE + i),
            _ => machine.selected,
        };
        if selected != self.selected.get() {
            self.focus(selected);
        }
    }
}
