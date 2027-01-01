// Gerçek pencere yalnız ekrana hiç çıkmayan ayrı bir masaüstünde denenir; UI Automation için pencere gösterilmez
// The real window is only exercised on a separate desktop that never reaches the screen; UI Automation needs no visible window
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::StationsAndDesktops::{CloseDesktop, CreateDesktopW, SetThreadDesktop, DESKTOP_CONTROL_FLAGS};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, TreeScope_Children, UIA_InvokePatternId,
    UIA_MenuControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::config::ConfigBundle;
use crate::model::Language;
use crate::ui::tray::{CMD_EXIT, CMD_OPEN_PANEL, CMD_REFRESH};
use crate::ui::tray_menu::geometry::Spot;
use crate::ui::tray_menu::model::build;
use crate::ui::tray_menu::{open_at, window};

fn menu(owner: HWND) -> HWND {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let model = build(bundle.locales.for_language(Language::En), false, &[]);
    let work = RECT { left: 0, top: 0, right: 1920, bottom: 1032 };
    open_at(owner, &bundle, true, model, Spot { cursor: (900, 900), work, dpi: 96.0 }).unwrap()
}

// Görünmeyen sahip pencere / An invisible owner window
fn owner() -> HWND {
    // SAFETY: A system class window.
    unsafe { CreateWindowExW(Default::default(), w!("STATIC"), None, WS_POPUP, 0, 0, 50, 50, None, None, None, None) }.unwrap()
}

// Kuyruğu boşaltır; sahibe gelen WM_COMMAND'ları döner / Drains the queue; returns the WM_COMMANDs posted to the owner
fn pump(owner: HWND) -> Vec<usize> {
    let mut msg = MSG::default();
    let mut commands = Vec::new();
    // SAFETY: Plain message pumping on this thread.
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.hwnd == owner && msg.message == WM_COMMAND {
                commands.push(msg.wParam.0);
            }
            DispatchMessageW(&msg);
        }
    }
    commands
}

fn play(owner: HWND, messages: &[(u32, usize)]) -> (bool, Vec<usize>) {
    let hwnd = menu(owner);
    for &(msg, w) in messages {
        // SAFETY: Sends to our own menu window; a destroyed one ignores it.
        unsafe { SendMessageW(hwnd, msg, WPARAM(w), LPARAM(0)) };
    }
    let commands = pump(owner);
    // SAFETY: A handle check.
    let open = unsafe { IsWindow(hwnd) }.as_bool();
    window::destroy(hwnd);
    (open, commands)
}

#[test]
#[ignore = "creates windows on a hidden desktop: cargo test tray_menu_window -- --ignored"]
fn tray_menu_window_opens_closes_and_leaves_nothing_behind() {
    // Yeni iş parçacığı ayrı masaüstüne bağlanır / A fresh thread is bound to its own desktop
    std::thread::spawn(|| {
        // SAFETY: A private desktop of this process, never switched to.
        let desktop = unsafe { CreateDesktopW(w!("RustyTwinklesMenuTest"), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None) }.unwrap();
        unsafe { SetThreadDesktop(desktop) }.unwrap();
        let owner = owner();
        let (key, vk) = (WM_KEYDOWN, |k: u16| usize::from(k));
        assert_eq!(play(owner, &[]), (true, vec![]));
        assert_eq!(play(owner, &[(key, vk(0x1B))]), (false, vec![]), "Esc");
        assert_eq!(play(owner, &[(key, vk(0x28)), (key, vk(0x28)), (key, vk(0x0D))]), (false, vec![CMD_REFRESH]));
        assert_eq!(play(owner, &[(key, vk(0x23)), (key, vk(0x0D))]), (false, vec![CMD_EXIT]));
        assert_eq!(play(owner, &[(WM_CHAR, usize::from(b'o'))]), (false, vec![CMD_OPEN_PANEL]));
        assert_eq!(play(owner, &[(WM_SYSKEYDOWN, vk(0x79))]), (false, vec![]), "F10");
        assert_eq!(play(owner, &[(WM_ACTIVATE, 0)]), (false, vec![]), "focus loss");
        // SAFETY: A window lookup, then teardown of what this test made.
        unsafe {
            assert!(FindWindowW(w!("RustyTwinklesTrayMenu"), None).is_err(), "no menu window left");
            let _ = DestroyWindow(owner);
            let _ = CloseDesktop(desktop);
        }
    })
    .join()
    .unwrap();
}

fn describe(client: &IUIAutomation, element: &IUIAutomationElement) -> windows::core::Result<(String, Vec<String>)> {
    // SAFETY: UI Automation client calls on live elements.
    unsafe {
        assert_eq!(element.CurrentControlType()?, UIA_MenuControlTypeId);
        let children = element.FindAll(TreeScope_Children, &client.CreateTrueCondition()?)?;
        let mut names = Vec::new();
        for i in 0..children.Length()? {
            names.push(children.GetElement(i)?.CurrentName()?.to_string());
        }
        let last = children.GetElement(children.Length()? - 1)?;
        last.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke()?;
        Ok((element.CurrentName()?.to_string(), names))
    }
}

#[test]
fn a_screen_reader_sees_named_menu_items_and_can_invoke_one() {
    let owner = owner();
    let hwnd = menu(owner);
    let (send, receive) = mpsc::channel();
    let target = hwnd.0 as isize;
    let client = std::thread::spawn(move || {
        // SAFETY: COM and a UI Automation client of this thread.
        let found = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            client.ElementFromHandle(HWND(target as *mut _)).and_then(|e| describe(&client, &e))
        };
        send.send(found.map_err(|e| e.to_string())).unwrap();
    });
    let until = Instant::now() + Duration::from_secs(30);
    let mut commands = Vec::new();
    let found = loop {
        commands.extend(pump(owner));
        if let Ok(found) = receive.try_recv() {
            break found;
        }
        assert!(Instant::now() < until, "UI Automation did not answer");
        std::thread::sleep(Duration::from_millis(2));
    };
    commands.extend(pump(owner));
    client.join().unwrap();
    let (name, names) = found.unwrap();
    assert_eq!(name, "RustyTwinkles");
    assert_eq!(names, ["Open Brightness Panel", "Refresh Monitors", "Link Displays", "Settings", "Exit"]);
    assert_eq!(commands, [CMD_EXIT]);
    window::destroy(hwnd);
    // SAFETY: Our own window.
    unsafe {
        let _ = DestroyWindow(owner);
    }
}
