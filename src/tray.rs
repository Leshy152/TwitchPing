use super::*;
use std::cell::RefCell;
use tao::{platform::windows::WindowExtWindows, window::Window};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
const MENU_BASE: usize = 0x5100;
const CALLBACK: u32 = WM_APP + 0x351;
thread_local! {
 static EVENTS:RefCell<Option<(Proxy,u32)>>=const{RefCell::new(None)};
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe extern "system" fn proc(
    hwnd: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _id: usize,
    _data: usize,
) -> isize {
    let handled = EVENTS.with(|state| {
        let state = state.borrow();
        let Some((proxy, recreated)) = state.as_ref() else {
            return false;
        };
        // Use dedicated menu IDs so WebView2 and window commands stay separate.
        if msg == WM_COMMAND && l == 0 && (MENU_BASE + 1..=MENU_BASE + 6).contains(&w) {
            let _ = proxy.send_event(EventMsg::TrayChoice((w - MENU_BASE) as i32));
            return true;
        }
        let command = if msg == CALLBACK && w == 1 {
            match l as u32 {
                WM_LBUTTONUP => "restore",
                WM_RBUTTONUP | WM_CONTEXTMENU => "menu",
                _ => return true,
            }
        } else if msg == *recreated && msg != 0 {
            "recreate"
        } else {
            return false;
        };
        let _ = proxy.send_event(EventMsg::Tray(command));
        true
    });
    if handled {
        0
    } else {
        unsafe { DefSubclassProc(hwnd, msg, w, l) }
    }
}
pub struct Tray {
    data: NOTIFYICONDATAW,
    pub active: bool,
}
impl Tray {
    pub fn new(win: &Window, proxy: Proxy) -> Self {
        unsafe {
            let hwnd = win.hwnd() as HWND;
            let mut data: NOTIFYICONDATAW = std::mem::zeroed();
            data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = hwnd;
            data.uID = 1;
            data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            data.uCallbackMessage = CALLBACK;
            data.hIcon = LoadImageW(
                GetModuleHandleW(std::ptr::null()),
                1usize as _,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_SHARED,
            ) as _;
            let name = wide(&format!("Twitch Ping {}", update::VERSION));
            data.szTip[..name.len()].copy_from_slice(&name);
            let taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            EVENTS.with(|s| s.replace(Some((proxy, taskbar))));
            let mut tray = Self {
                data,
                active: false,
            };
            if !tray.data.hIcon.is_null() && SetWindowSubclass(hwnd, Some(proc), 1, 0) != 0 {
                tray.register()
            }
            tray
        }
    }
    pub fn register(&mut self) {
        self.active = unsafe { Shell_NotifyIconW(NIM_ADD, &self.data) != 0 };
    }
    pub fn remove(&mut self) {
        unsafe {
            if self.active {
                Shell_NotifyIconW(NIM_DELETE, &self.data);
                self.active = false
            }
            RemoveWindowSubclass(self.data.hWnd, Some(proc), 1);
            EVENTS.with(|s| s.replace(None));
        }
    }
    pub fn menu(&self, connected: bool, hide: bool) -> i32 {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return 0;
            }
            let add = |id, label: &str, flags| {
                AppendMenuW(menu, flags, MENU_BASE + id, wide(label).as_ptr());
            };
            add(1, "Открыть Twitch Ping", MF_STRING);
            add(
                2,
                if connected {
                    "Отключиться"
                } else {
                    "Подключиться"
                },
                MF_STRING,
            );
            add(0, "", MF_SEPARATOR);
            add(3, "Настройки", MF_STRING);
            add(
                4,
                "Сворачивать в трей при закрытии",
                if hide { MF_CHECKED } else { MF_UNCHECKED },
            );
            add(5, "Проверить обновления", MF_STRING);
            add(0, "", MF_SEPARATOR);
            add(6, "Выйти", MF_STRING);
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            SetForegroundWindow(self.data.hWnd);
            TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON,
                p.x,
                p.y,
                0,
                self.data.hWnd,
                std::ptr::null(),
            );
            DestroyMenu(menu);
            PostMessageW(self.data.hWnd, WM_NULL, 0, 0);
            0
        }
    }
}
pub fn restore(win: &Window) {
    win.set_visible(true);
    win.set_minimized(false);
    win.set_focus()
}
