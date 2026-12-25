#![windows_subsystem = "windows"]
use serde_json::{Value as V, json};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    thread,
    time::{Duration, Instant},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::WindowBuilder,
};
use wry::{WebContext, WebView, WebViewBuilder};
mod audio;
mod download;
mod irc;
mod model;
mod obs_start;
mod platform;
mod tray;
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};
#[path = "client.rs"]
mod update;
use irc::Line;
use model::*;
use platform::*;
type Proxy = EventLoopProxy<EventMsg>;
enum EventMsg {
    Action(V),
    Network(String, Arc<AtomicBool>, Line),
    Error(String),
    Ready,
    WatcherClosed,
    Tray(&'static str),
    TrayChoice(i32),
    Update(Result<Option<String>, String>),
}
fn poll_html() -> String {
    include_str!("../ui/poll.html").replace("/*FONT_FACE*/", include_str!("../ui/font-face.js"))
}
const CHAT: &str = concat!(
    include_str!("../ui/font-face.js"),
    "\n",
    include_str!("../ui/chat.js")
);
fn overlay() -> String {
    include_str!("../ui/overlay.html").replace("/*CHAT*/", CHAT)
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn send(web: &WebView, name: &str, data: V) {
    let _ = web.evaluate_script(&format!("window.{name}?.({data})"));
}
struct App {
    cfg: V,
    path: PathBuf,
    chat: Chat,
    poll: Poll,
    player: audio::Player,
    primary: String,
    workers: HashMap<String, irc::Worker>,
    connected: bool,
    status: V,
    proxy: Proxy,
}
impl App {
    fn save(&self) -> Result<(), String> {
        let mut value = self.cfg.clone();
        value["voting_result"] = self.poll.archive();
        let tmp = self.path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&value).unwrap()).map_err(err)?;
        fs::rename(tmp, &self.path).map_err(err)
    }
    fn sync(&mut self) -> Result<(), String> {
        let mut wanted = vec![];
        self.primary.clear();
        if self.connected {
            let raw = string(&self.cfg["channel"]);
            if !raw.trim().is_empty() {
                self.primary = channel(raw)?;
                wanted.push(self.primary.clone())
            }
            for c in self.cfg["channels"].as_array().unwrap().iter().take(9) {
                if c["enabled"] == true {
                    let name = channel(string(&c["name"]))?;
                    if !wanted.contains(&name) {
                        wanted.push(name)
                    }
                }
            }
        }
        self.workers.retain(|ch, _| {
            if wanted.contains(ch) {
                return true;
            }
            self.chat.remove(ch, None, None);
            self.status.as_object_mut().unwrap().remove(ch);
            false
        });
        for ch in wanted {
            if !self.workers.contains_key(&ch) {
                self.status[&ch] = json!("Подключение…");
                self.workers
                    .insert(ch.clone(), irc::listen(ch, self.proxy.clone()));
            }
        }
        if self.workers.is_empty() {
            self.connected = false;
        }
        Ok(())
    }
    fn action(
        &mut self,
        v: V,
        t: f64,
        web: &WebView,
        win: &tao::window::Window,
        obs: bool,
    ) -> Result<(), String> {
        let cmd = string(&v["cmd"]);
        if v["cfg"].is_object() {
            let mut cfg = defaults();
            merge(&mut cfg, &v["cfg"]);
            self.cfg = cfg
        }
        let s = &self.cfg;
        let o = &s["overlay"];
        match cmd {
            "ready" => send(
                web,
                "init",
                json!({"cfg":s,"defaults":defaults(),"fonts":fonts(),"monitors":monitors(win),"poll":poll_html(),"obs":obs}),
            ),
            "eyedrop" => {
                let proxy = self.proxy.clone();
                thread::spawn(move || {
                    if let Some(c) = sample_screen() {
                        let _ =
                            proxy.send_event(EventMsg::Action(json!({"cmd":"picked","color":c})));
                    }
                });
            }
            "picked" => send(web, "picked", v["color"].clone()),
            "refresh" => send(
                web,
                "devices",
                json!({"fonts":fonts(),"monitors":monitors(win)}),
            ),
            "update" => {
                if self.connected {
                    self.sync()?
                }
            }
            "save" => {
                self.save()?;
                send(web, "toast", json!("Настройки сохранены"))
            }
            "toggle" => {
                if self.connected {
                    self.connected = false;
                    self.sync()?
                } else {
                    if s["sound_enabled"] == true
                        && !string(&s["sound"]).is_empty()
                        && !PathBuf::from(string(&s["sound"])).is_file()
                    {
                        return Err("Выберите существующий звуковой файл".into());
                    }
                    self.connected = true;
                    if let Err(e) = self.sync() {
                        self.connected = false;
                        return Err(e);
                    }
                    if !self.connected {
                        return Err("Укажите основной канал или включите дополнительный".into());
                    }
                    self.save()?
                }
                self.chat.clear()
            }
            "add" => {
                let name = channel(string(&v["name"]))?;
                if channel(string(&s["channel"])).ok().as_ref() == Some(&name)
                    || s["channels"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|x| x["name"] == name)
                {
                    return Err("Канал уже добавлен".into());
                }
                if s["channels"].as_array().unwrap().len() >= 9 {
                    return Err("Можно добавить до 9 каналов".into());
                }
                send(web, "addChannel", json!(name))
            }
            "test" => {
                let name = channel(string(&s["channel"])).unwrap_or("Leshy".into());
                self.chat.start_test(o, t, name);
            }
            "clear" => self.chat.clear(),
            "sound" => audio::play(&self.player, s),
            "choose" => {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter(
                        "Аудио",
                        &[
                            "wav", "mp3", "ogg", "flac", "m4a", "aac", "wma", "opus", "aiff", "aif",
                        ],
                    )
                    .add_filter("Все файлы", &["*"])
                    .pick_file()
                {
                    send(web, "fileChosen", json!(p))
                }
            }
            "start" | "demo" => {
                self.poll.start(&s["voting"], t, cmd == "demo")?;
                self.save()?
            }
            "stop" => {
                self.poll.stop("Остановлено вручную");
                self.save()?
            }
            "reset" => {
                self.poll = Poll::default();
                self.save()?
            }
            "export" => {
                let csv = self.poll.csv()?;
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("CSV", &["csv"])
                    .set_file_name("TwitchPing_poll.csv")
                    .save_file()
                {
                    fs::write(p, csv).map_err(err)?;
                    send(web, "toast", json!("CSV сохранён"))
                }
            }
            "open" if obs => {
                let path = if v["poll"] == true { "poll" } else { "overlay" };
                std::process::Command::new("explorer.exe")
                    .arg(format!("http://127.0.0.1:18765/{path}"))
                    .spawn()
                    .map_err(err)?;
            }
            _ => {}
        }
        Ok(())
    }
    fn network(&mut self, ch: String, token: Arc<AtomicBool>, line: Line, t: f64) {
        let multi = self.workers.len() > 1;
        let Some(worker) = self.workers.get_mut(&ch) else {
            return;
        };
        if !Arc::ptr_eq(&worker.token, &token) {
            return;
        }
        let s = &self.cfg;
        match line {
            Line::Status(text) => self.status[&ch] = json!(text),
            Line::Message {
                login,
                name,
                id,
                text,
            } => {
                if s["vote_all_channels"] == true || ch == self.primary {
                    self.poll.vote(t, &login, &name, &text);
                }
                let user = if multi {
                    format!("#{ch} · {name}")
                } else {
                    name
                };
                self.chat
                    .add(&s["overlay"], t, &ch, &login, &id, &user, &text);
                if s["sound_enabled"] == true && worker.gate.accept(t, s) {
                    audio::play(&self.player, s)
                }
            }
            Line::Delete(id) => self.chat.remove(&ch, Some(&id), None),
            Line::Clear(login) => self.chat.remove(&ch, None, login.as_deref()),
            _ => {}
        }
    }
}
fn finish(flow: &mut ControlFlow) {
    *flow = ControlFlow::Exit;
    // Wake the native message loop even if the last window was hidden.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
    }
}
fn main() {
    let test = std::env::args().any(|s| s == "--smoke-test");
    let base = if test {
        std::env::current_dir().unwrap().join("smoke")
    } else {
        PathBuf::from(std::env::var_os("APPDATA").unwrap()).join("TwitchPing")
    };
    fs::create_dir_all(&base).unwrap();
    let path = base.join("settings-rust.json");
    let data: V = fs::read(if path.exists() {
        path.clone()
    } else {
        base.join("settings.json")
    })
    .ok()
    .and_then(|b| serde_json::from_slice(&b).ok())
    .unwrap_or_default();
    let mut cfg = defaults();
    merge(&mut cfg, &data);
    if data["overlay"]["stripe_color"].is_null() {
        cfg["overlay"]["stripe_color"] = cfg["overlay"]["border_color"].clone();
    }
    if data["overlay"]["gradient_opacity"].is_null() {
        cfg["overlay"]["gradient_opacity"] = cfg["overlay"]["opacity"].clone();
    }
    let event_loop = EventLoopBuilder::<EventMsg>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    if data["overlay"]["nick_size"].is_null() && data["overlay"]["font_size"].is_number() {
        cfg["overlay"]["nick_size"] = cfg["overlay"]["font_size"].clone();
    }
    let mut app = App {
        path,
        cfg,
        poll: Poll::restore(&data["voting_result"]),
        chat: Chat::default(),
        player: audio::player(proxy.clone()),
        primary: String::new(),
        workers: HashMap::new(),
        connected: false,
        status: json!({}),
        proxy: proxy.clone(),
    };
    let icon = |size| {
        tao::window::Icon::from_resource(1, Some(tao::dpi::PhysicalSize::new(size, size))).ok()
    };
    let start_hidden = std::env::args().any(|s| s == "--tray");
    let win = WindowBuilder::new()
        .with_window_icon(icon(32))
        .with_taskbar_icon(icon(64))
        .with_title(format!("Twitch Ping {}", update::VERSION))
        .with_theme(Some(tao::window::Theme::Dark))
        .with_inner_size(LogicalSize::new(
            if test {
                std::env::var("TWITCHPING_TEST_WIDTH")
                    .ok()
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or(1080.)
            } else {
                1080.
            },
            790.,
        ))
        .with_min_inner_size(LogicalSize::new(580., 480.))
        .with_visible(!test && !start_hidden)
        .build(&event_loop)
        .unwrap();
    let mut tray = (!test).then(|| tray::Tray::new(&win, proxy.clone()));
    let mut hidden =
        std::env::args().any(|x| x == "--tray") && tray.as_ref().is_some_and(|t| t.active);
    if !test && start_hidden && !hidden {
        win.set_visible(true)
    }
    let mut context = WebContext::new(Some(base.join("WebView")));
    let pages: Pages = Default::default();
    let obs = serve(pages.clone());
    let html = include_str!("../ui/index.html")
        .replace("/*STYLE*/", include_str!("../ui/style.css"))
        .replace("/*CHAT*/", CHAT)
        .replace(
            "/*APP*/",
            concat!(
                include_str!("../ui/app.js"),
                "\n",
                include_str!("../ui/fonts.js")
            ),
        )
        .replace(
            "/*COLOR*/",
            concat!(
                include_str!("../ui/update.js"),
                "\n",
                include_str!("../ui/color.js")
            ),
        )
        .replace("/*TEST*/", if test { "window.smoke=true;" } else { "" });
    let tx = proxy.clone();
    let web = WebViewBuilder::new_with_web_context(&mut context)
        .with_background_color((18, 19, 24, 255))
        .with_html(html)
        .with_navigation_handler({
            let first = std::cell::Cell::new(true);
            move |url| first.replace(false) || url == "about:blank"
        })
        .with_ipc_handler(move |req| {
            if let Ok(v) = serde_json::from_str(req.body()) {
                let _ = tx.send_event(EventMsg::Action(v));
            }
        })
        .build(&win)
        .unwrap();
    let mut desktop: Option<Desktop> = None;
    let start = Instant::now();
    let mut dirty = true;
    let mut last_poll = V::Null;
    let mut last_render = Instant::now();
    let mut ready = false;
    let mut monitor = None;
    let mut pending = false;
    let mut requested = false;
    let reconnect = std::env::args().any(|v| v == "--reconnect");
    let version = format!("v{}", update::VERSION);

    event_loop.run(move |event, target, flow| {
        let t = start.elapsed().as_secs_f64();
        if app.poll.tick(t) {
            dirty = true;
            if let Err(e) = app.save() {
                send(&web, "toast", json!(e))
            }
        }
        match event {
            Event::LoopDestroyed => {
                if let Some(icon) = tray.as_mut() {
                    icon.remove()
                }
                return;
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } if window_id == win.id() => {
                if app.cfg["close_to_tray"] == true && tray.as_ref().is_some_and(|t| t.active) {
                    if let Err(e) = app.save() {
                        send(&web, "toast", json!(e));
                        return;
                    }
                    hidden = true;
                    win.set_visible(false);
                    return;
                }
                if let Err(e) = app.save() {
                    rfd::MessageDialog::new()
                        .set_title("Настройки не сохранены")
                        .set_description(e)
                        .show();
                }
                if let Some(icon) = tray.as_mut() {
                    icon.remove()
                }
                finish(flow);
                return;
            }
            Event::UserEvent(msg) => {
                dirty = true;
                match msg {
                    EventMsg::Tray(command) => {
                        let hide = app.cfg["close_to_tray"] == true;
                        let choice = match command {
                            "menu" => tray.as_ref().map_or(0, |t| t.menu(app.connected, hide)),
                            "restore" => 1,
                            "recreate" => {
                                if let Some(t) = tray.as_mut() {
                                    t.register();
                                    if !t.active && hidden {
                                        hidden = false;
                                        tray::restore(&win);
                                    }
                                }
                                0
                            }
                            _ => 0,
                        };
                        if choice != 0 {
                            let _ = proxy.send_event(EventMsg::TrayChoice(choice));
                        }
                    }
                    EventMsg::TrayChoice(choice) => {
                        let hide = app.cfg["close_to_tray"] == true;
                        match choice {
                            1 | 3 | 5 => {
                                hidden = false;
                                tray::restore(&win);
                                if choice == 3 {
                                    send(&web, "openSettings", V::Null)
                                }
                                if choice == 5 {
                                    let _ =
                                        proxy.send_event(EventMsg::Action(json!({"cmd":"check"})));
                                }
                            }
                            2 => {
                                if let Err(e) =
                                    app.action(json!({"cmd":"toggle"}), t, &web, &win, obs)
                                {
                                    hidden = false;
                                    tray::restore(&win);
                                    send(&web, "toast", json!(e))
                                }
                            }
                            4 => {
                                app.cfg["close_to_tray"] = json!(!hide);
                                send(&web, "trayChanged", json!(!hide));
                                if let Err(e) = app.save() {
                                    hidden = false;
                                    tray::restore(&win);
                                    send(&web, "toast", json!(e))
                                }
                            }
                            6 => {
                                if let Err(e) = app.save() {
                                    hidden = false;
                                    tray::restore(&win);
                                    send(&web, "toast", json!(e))
                                } else {
                                    if let Some(icon) = tray.as_mut() {
                                        icon.remove()
                                    }
                                    finish(flow);
                                    return;
                                }
                            }
                            _ => {}
                        }
                    }
                    EventMsg::Action(v) => {
                        if v["cmd"] == "obsStart" || v["cmd"] == "ready" {
                            let helper = std::env::current_exe()
                                .unwrap()
                                .with_file_name("TwitchPingUpdater.exe");
                            if !test && v["cmd"] == "obsStart" {
                                if let Some(on) = v["enabled"].as_bool() {
                                    if let Err(reason) = obs_start::set(&helper, on) {
                                        send(&web, "toast", json!(reason));
                                    }
                                }
                            }
                            send(
                                &web,
                                "obsStartChanged",
                                json!(!test && obs_start::enabled(&helper)),
                            );
                        }
                        if test && v["cmd"] == "done" {
                            let mut report = v;
                            report["chat"] = json!(
                                app.chat.view(&app.cfg["overlay"])["messages"]
                                    .as_array()
                                    .unwrap()
                                    .len()
                            );
                            fs::write(base.join("result.json"), report.to_string()).unwrap();
                            *flow = ControlFlow::Exit;
                            return;
                        }
                        if v["cmd"] == "ready" {
                            if !ready && !test {
                                if reconnect {
                                    app.connected = true;
                                    if app.sync().is_err() {
                                        app.connected = false
                                    }
                                }
                                if std::env::current_exe().is_ok_and(|x| {
                                    x.file_name()
                                        .is_some_and(|x| x.eq_ignore_ascii_case("TwitchPing.exe"))
                                }) {
                                    match update::monitor(proxy.clone()) {
                                        Ok(w) => monitor = Some(w),
                                        Err(e) => send(&web, "toast", json!(e)),
                                    }
                                }
                            }
                            send(&web, "updateLabel", json!(version));
                            ready = true;
                            last_poll = V::Null
                        }
                        if v["cmd"] == "check" {
                            if pending {
                                send(
                                    &web,
                                    "toast",
                                    json!("Патч загружен. Установка после голосования."),
                                );
                            } else {
                                let result = match monitor.as_mut() {
                                    Some(tx) => tx.send("check"),
                                    None => update::monitor(proxy.clone())
                                        .map(|watcher| monitor = Some(watcher)),
                                };
                                match result {
                                    Ok(()) => {
                                        requested = true;
                                        send(&web, "checking", json!(true))
                                    }
                                    Err(e) => send(&web, "toast", json!(e)),
                                }
                            }
                        }
                        if let Err(e) = app.action(v, t, &web, &win, obs) {
                            send(&web, "toast", json!(e))
                        }
                    }
                    EventMsg::Network(c, k, l) => app.network(c, k, l, t),
                    EventMsg::Error(e) => send(&web, "toast", json!(e)),
                    EventMsg::Ready => {}
                    EventMsg::WatcherClosed => {
                        monitor = None;
                        pending = false;
                        requested = false;
                        send(&web, "checking", json!(false));
                        send(
                            &web,
                            "updateLabel",
                            json!(format!("{version} · апдейтер остановлен")),
                        );
                    }
                    EventMsg::Update(result) => {
                        let label = match result {
                            Ok(Some(v)) => {
                                pending = true;
                                format!("{version} → v{v} после голосования")
                            }
                            Ok(None) => {
                                if requested {
                                    send(&web, "toast", json!("Установлена последняя версия"))
                                }
                                version.clone()
                            }
                            Err(e) => {
                                if requested {
                                    send(&web, "toast", json!(e))
                                }
                                format!("{version} · проверка недоступна")
                            }
                        };
                        requested = false;
                        send(&web, "checking", json!(false));
                        send(&web, "updateLabel", json!(label))
                    }
                }
            }
            Event::MainEventsCleared => {
                if pending && !app.poll.active {
                    pending = false;
                    match app.save().and_then(|_| {
                        monitor
                            .as_mut()
                            .ok_or_else(|| "Апдейтер отключён".to_string())?
                            .apply(app.connected, hidden)
                    }) {
                        Ok(()) => {
                            if let Some(icon) = tray.as_mut() {
                                icon.remove()
                            }
                            finish(flow);
                            return;
                        }
                        Err(e) => {
                            send(
                                &web,
                                "toast",
                                json!(format!("Не удалось установить обновление. {e}")),
                            );
                            send(&web, "updateLabel", json!(version));
                        }
                    }
                }
                dirty |= app.chat.advance(&app.cfg["overlay"], t);
                if app.poll.active && last_render.elapsed() >= Duration::from_millis(200) {
                    dirty = true
                }
                if dirty {
                    let chat = app.chat.view(&app.cfg["overlay"]);
                    let poll = app.poll.view(&app.cfg["voting"], t);
                    if chat["settings"]["desktop_enabled"] == true
                        && desktop.is_none()
                        && app.chat.busy()
                        && !test
                    {
                        match Desktop::new(target, &mut context, proxy.clone()) {
                            Ok(d) => desktop = Some(d),
                            Err(e) => send(&web, "toast", json!(e)),
                        }
                    }
                    if let Some(d) = &desktop {
                        d.update(&chat)
                    }
                    let mut lock = pages.write().unwrap();
                    lock[0] = chat.to_string();
                    lock[1] = poll.to_string();
                    drop(lock);
                    if ready {
                        let state = json!({
                        "connected":app.connected,"status":app.status,
                        "messages":chat["messages"],"testing":app.chat.testing(),
                        "queued":chat["queued"],"dropped":chat["dropped"]
                        });
                        send(&web, "statusUpdate", state);
                        if poll != last_poll {
                            send(&web, "showPoll", poll.clone());
                            last_poll = poll;
                        }
                    }
                    last_render = Instant::now();
                    dirty = false;
                }
            }
            _ => {}
        }
        *flow = if app.chat.busy() || app.poll.active || test {
            ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(if app.chat.busy() { 50 } else { 200 }),
            )
        } else {
            ControlFlow::Wait
        };
        if test && t > 15. {
            *flow = ControlFlow::Exit
        }
    });
}
#[cfg(test)]
mod tests;
