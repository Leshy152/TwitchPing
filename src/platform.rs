use super::*;
use tao::{
    dpi::{PhysicalPosition, PhysicalSize},
    event_loop::EventLoopWindowTarget,
    platform::windows::WindowBuilderExtWindows,
    window::{Window, WindowBuilder},
};
use windows_sys::Win32::Graphics::Gdi::*;
use wry::{WebContext, WebView, WebViewBuilder};
pub fn sample_screen() -> Option<String> {
    use windows_sys::Win32::{
        Foundation::POINT,
        UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::GetCursorPos},
    };
    for _ in 0..1500 {
        thread::sleep(Duration::from_millis(20));
        unsafe {
            if GetAsyncKeyState(27) < 0 {
                return None;
            }
            if GetAsyncKeyState(1) < 0 {
                let mut p = POINT { x: 0, y: 0 };
                GetCursorPos(&mut p);
                let dc = GetDC(std::ptr::null_mut());
                let rgb = GetPixel(dc, p.x, p.y);
                ReleaseDC(std::ptr::null_mut(), dc);
                if rgb != u32::MAX {
                    return Some(format!(
                        "#{:02x}{:02x}{:02x}",
                        rgb & 255,
                        (rgb >> 8) & 255,
                        (rgb >> 16) & 255
                    ));
                }
            }
        }
    }
    None
}
pub fn fonts() -> Vec<String> {
    unsafe extern "system" fn add(
        lf: *const LOGFONTW,
        _: *const TEXTMETRICW,
        _: u32,
        data: isize,
    ) -> i32 {
        unsafe {
            let list = &mut *(data as *mut Vec<String>);
            let buf = &(*lf).lfFaceName;
            let face = String::from_utf16_lossy(
                &buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())],
            );
            if !face.starts_with('@') {
                list.push(face)
            }
        }
        1
    }
    let mut out: Vec<String> = vec![];
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        EnumFontFamiliesW(dc, std::ptr::null(), Some(add), &mut out as *mut _ as isize);
        ReleaseDC(std::ptr::null_mut(), dc);
    }
    out.sort();
    out.dedup();
    out
}
pub fn monitors(win: &Window) -> V {
    V::Array(
        win.available_monitors()
            .enumerate()
            .map(|(i, m)| {
                let size = m.size();
                json!([
                    m.name().unwrap_or_default(),
                    format!("Монитор {} · {} × {}", i + 1, size.width, size.height)
                ])
            })
            .collect(),
    )
}
pub struct Desktop {
    web: WebView,
    win: Window,
}
impl Desktop {
    pub fn new(
        target: &EventLoopWindowTarget<EventMsg>,
        context: &mut WebContext,
        proxy: Proxy,
    ) -> Result<Self, String> {
        let win = WindowBuilder::new()
            .with_title("Twitch Ping · Чат")
            .with_visible(false)
            .with_focused(false)
            .with_focusable(false)
            .with_decorations(false)
            .with_skip_taskbar(true)
            .with_transparent(true)
            .with_always_on_top(true)
            .build(target)
            .map_err(err)?;
        win.set_ignore_cursor_events(true).map_err(err)?;
        let web = WebViewBuilder::new_with_web_context(context)
            .with_transparent(true)
            .with_html(overlay())
            .with_ipc_handler(move |_| {
                let _ = proxy.send_event(EventMsg::Ready);
            })
            .build(&win)
            .map_err(err)?;
        Ok(Self { web, win })
    }
    pub fn update(&self, chat: &V) {
        let s = &chat["settings"];
        let win = &self.win;
        if s["desktop_enabled"] != true || chat["messages"][0].is_null() {
            win.set_visible(false);
            return;
        }
        if let Some(m) = win
            .available_monitors()
            .find(|m| m.name().as_deref() == s["desktop_monitor"].as_str())
            .or_else(|| win.primary_monitor())
        {
            let pos = m.position();
            let size = m.size();
            let mut area = windows_sys::Win32::Foundation::RECT {
                left: pos.x,
                top: pos.y,
                right: pos.x + size.width as i32,
                bottom: pos.y + size.height as i32,
            };
            unsafe {
                let handle = MonitorFromRect(&area, MONITOR_DEFAULTTONEAREST);
                let mut info: MONITORINFO = std::mem::zeroed();
                info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(handle, &mut info) != 0 {
                    area = info.rcWork
                }
            }
            let pos = PhysicalPosition::new(area.left, area.top);
            let size = PhysicalSize::new(
                (area.right - area.left) as u32,
                (area.bottom - area.top) as u32,
            );
            if win.outer_position().ok() != Some(pos) {
                win.set_outer_position(pos)
            }
            if win.inner_size() != size {
                win.set_inner_size(size)
            }
        }
        let _ = self
            .web
            .evaluate_script(&format!("window.update?.({chat})"));
        win.set_visible(true);
    }
}
pub type Pages = Arc<std::sync::RwLock<[String; 2]>>;
pub fn serve(pages: Pages) -> bool {
    let Ok(server) = tiny_http::Server::http("127.0.0.1:18765") else {
        return false;
    };
    thread::spawn(move || {
        let html = overlay();
        for req in server.incoming_requests() {
            let (body, mime) = match req.url() {
                "/" | "/overlay" => (html.clone(), "text/html"),
                "/poll" => (POLL.into(), "text/html"),
                "/state" | "/poll/state" => (
                    pages.read().unwrap()[usize::from(req.url() == "/poll/state")].clone(),
                    "application/json",
                ),
                _ => {
                    let _ = req.respond(tiny_http::Response::empty(404));
                    continue;
                }
            };
            let _ = req.respond(
                tiny_http::Response::from_string(body)
                    .with_header(
                        tiny_http::Header::from_bytes(
                            "Content-Type",
                            format!("{mime}; charset=utf-8"),
                        )
                        .unwrap(),
                    )
                    .with_header(
                        "Cache-Control: no-store"
                            .parse::<tiny_http::Header>()
                            .unwrap(),
                    ),
            );
        }
    });
    true
}
