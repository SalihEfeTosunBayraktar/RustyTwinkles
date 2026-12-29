use std::collections::VecDeque;

use super::*;
use DdcFeature::{Brightness, Contrast};

const GDI: &str = r"\\.\DISPLAY1";

// Sahte monitör: sıradaki VCP yanıtları ve yüksek seviye yanıtı / Fake monitor: queued VCP replies and the high-level reply
struct Fake {
    vcp: VecDeque<u8>,
    high: Option<u8>,
    reads: usize,
}

impl Fake {
    fn new(vcp: &[u8], high: Option<u8>) -> Self {
        Self { vcp: vcp.iter().copied().collect(), high, reads: 0 }
    }
}

impl Reread for Fake {
    fn again(&mut self) -> Option<u8> {
        self.reads += 1;
        self.vcp.pop_front()
    }
    fn high_level(&mut self) -> Option<u8> {
        self.reads += 1;
        self.high
    }
}

// Uygulama 80 yazdı, monitör doğru yanıtladı / The app wrote 80 and the monitor read back correctly
fn set_to_80() -> ReadingMemory {
    let memory = ReadingMemory::default();
    memory.wrote(GDI, Brightness, 80, &mut Fake::new(&[80], None));
    memory
}

fn settle(memory: &ReadingMemory, first: u8, vcp: &[u8], high: Option<u8>) -> (u8, usize) {
    let mut fake = Fake::new(vcp, high);
    (memory.settle(GDI, Brightness, first, &mut fake), fake.reads)
}

#[test]
fn a_single_wrong_zero_does_not_reach_the_slider() {
    assert_eq!(settle(&set_to_80(), 0, &[80], None), (80, 1));
}

#[test]
fn zeros_the_high_level_read_contradicts_keep_the_known_value() {
    assert_eq!(settle(&set_to_80(), 0, &[0], Some(80)), (80, 2));
}

#[test]
fn a_monitor_that_always_answers_zero_is_found_out_by_the_write() {
    let memory = ReadingMemory::default();
    assert_eq!(settle(&memory, 0, &[0], Some(0)).0, 0, "nothing known yet");
    memory.wrote(GDI, Brightness, 80, &mut Fake::new(&[0, 0], Some(0)));
    assert!(memory.zero_is_false(GDI, Brightness));
    assert_eq!(settle(&memory, 0, &[0], Some(0)), (80, 0), "kept without any extra read");
    assert_eq!(settle(&memory, 40, &[40], None).0, 40, "other values still arrive");
}

#[test]
fn a_real_zero_from_the_monitor_buttons_arrives() {
    let memory = set_to_80();
    assert!(!memory.zero_is_false(GDI, Brightness));
    assert_eq!(settle(&memory, 0, &[0], Some(0)), (0, 2));
    assert_eq!(settle(&memory, 0, &[], None), (0, 0), "and is then the known value");
}

#[test]
fn a_zero_the_app_wrote_is_shown() {
    let memory = set_to_80();
    memory.wrote(GDI, Brightness, 0, &mut Fake::new(&[], None));
    assert_eq!(settle(&memory, 0, &[], None), (0, 0));
}

#[test]
fn a_change_on_the_monitor_itself_arrives_after_one_confirmation() {
    let memory = set_to_80();
    assert_eq!(settle(&memory, 55, &[55], None), (55, 1));
    assert_eq!(settle(&memory, 55, &[], None), (55, 0));
}

#[test]
fn a_wrong_zero_followed_by_a_new_real_value_takes_the_real_value() {
    assert_eq!(settle(&set_to_80(), 0, &[50], Some(50)), (50, 2));
    assert_eq!(settle(&set_to_80(), 0, &[50], None).0, 80, "replies disagree: keep the known value");
    assert_eq!(settle(&set_to_80(), 55, &[0], None).0, 80);
}

#[test]
fn no_second_reply_keeps_the_known_value() {
    assert_eq!(settle(&set_to_80(), 0, &[], None).0, 80);
}

#[test]
fn the_first_ever_zero_is_checked_too() {
    assert_eq!(settle(&ReadingMemory::default(), 0, &[70], None), (70, 1));
    assert_eq!(settle(&ReadingMemory::default(), 0, &[0], Some(70)), (70, 2));
    assert_eq!(settle(&ReadingMemory::default(), 0, &[0], None), (0, 2));
    assert_eq!(settle(&ReadingMemory::default(), 70, &[], None), (70, 0));
}

#[test]
fn the_write_check_runs_once_and_ignores_tiny_levels() {
    let memory = ReadingMemory::default();
    let mut tiny = Fake::new(&[0, 0], None);
    memory.wrote(GDI, Brightness, 1, &mut tiny);
    assert_eq!(tiny.reads, 0, "1% may truthfully read back as 0");
    memory.wrote(GDI, Brightness, 80, &mut Fake::new(&[0, 80], None));
    assert!(!memory.zero_is_false(GDI, Brightness), "a slow monitor gets a second look");
    let mut next = Fake::new(&[0, 0], None);
    memory.wrote(GDI, Brightness, 60, &mut next);
    assert_eq!(next.reads, 0);
}

#[test]
fn features_and_monitors_do_not_mix() {
    let memory = set_to_80();
    assert_eq!(memory.settle(GDI, Contrast, 30, &mut Fake::new(&[], None)), 30);
    let target = |id: &str| DisplayTargetInfo {
        normalized_id: id.into(),
        raw_device_path: String::new(),
        friendly_name: String::new(),
        gdi_device_name: GDI.into(),
        is_internal: false,
    };
    memory.track_owners(&[target("A")]);
    assert_eq!(settle(&memory, 80, &[], None), (80, 0), "same monitor keeps its value");
    memory.track_owners(&[target("B")]);
    assert_eq!(settle(&memory, 30, &[], None), (30, 0), "another monitor starts fresh");
}
