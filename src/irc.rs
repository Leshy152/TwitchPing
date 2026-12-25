use super::*;
use std::{
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    sync::atomic::{AtomicBool, Ordering},
};
pub struct Worker {
    pub token: Arc<AtomicBool>,
    pub gate: Gate,
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.token.store(true, Ordering::Release)
    }
}
pub enum Line {
    Status(String),
    Ping(String),
    Reconnect,
    Joined,
    Message {
        login: String,
        name: String,
        id: String,
        text: String,
    },
    Delete(String),
    Clear(Option<String>),
}
pub fn parse(raw: &str, ch: &str) -> Option<Line> {
    let (tags, s) = raw
        .strip_prefix('@')
        .and_then(|x| x.split_once(' '))
        .unwrap_or(("", raw));
    let tag = |key| {
        tags.split(';')
            .filter_map(|x| x.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|x| x.1)
            .unwrap_or("")
    };
    let (prefix, s) = s
        .strip_prefix(':')
        .and_then(|x| x.split_once(' '))
        .unwrap_or(("", s));
    let (head, text) = s.split_once(" :").unwrap_or((s, ""));
    let mut parts = head.split_whitespace();
    let command = parts.next()?;
    let target = parts.next().unwrap_or("").trim_start_matches('#');
    Some(match command {
        "PING" => Line::Ping(if text.is_empty() { target } else { text }.into()),
        "RECONNECT" => Line::Reconnect,
        "NOTICE" => Line::Status(format!("Twitch · {text}")),
        "JOIN" | "366" => Line::Joined,
        "PRIVMSG" if target == ch => {
            let login = prefix.split('!').next()?;
            let name = tag("display-name");
            Line::Message {
                login: login.into(),
                name: if name.is_empty() { login } else { name }.into(),
                id: tag("id").into(),
                text: text.into(),
            }
        }
        "CLEARMSG" if target == ch => Line::Delete(tag("target-msg-id").into()),
        "CLEARCHAT" if target == ch => Line::Clear((!text.is_empty()).then(|| text.into())),
        _ => return None,
    })
}
pub fn listen(ch: String, proxy: Proxy) -> Worker {
    let channel = ch.clone();
    spawn(ch, move |token, line| {
        let _ = proxy.send_event(EventMsg::Network(channel.clone(), token, line));
    })
}
#[test]
#[ignore]
fn twitch_connection() {
    let (tx, rx) = std::sync::mpsc::channel();
    let _worker = spawn("twitch".into(), move |_, line| {
        if let Line::Status(s) = line {
            let _ = tx.send(s);
        }
    });
    for _ in 0..3 {
        let status = rx.recv_timeout(Duration::from_secs(25)).unwrap();
        if status.starts_with("Слушаю") {
            return;
        }
        println!("{status}")
    }
    panic!("No JOIN")
}
fn spawn(ch: String, callback: impl Fn(Arc<AtomicBool>, Line) + Send + 'static) -> Worker {
    let token = Arc::new(AtomicBool::new(false));
    let stop = token.clone();
    thread::spawn(move || {
        let emit = |line| {
            callback(stop.clone(), line);
        };
        let stopped = || stop.load(Ordering::Acquire);
        let mut delay = 2;
        while !stopped() {
            emit(Line::Status("Подключение…".into()));
            let result = (|| -> Result<(), Box<dyn std::error::Error>> {
                let host = "irc.chat.twitch.tv";
                let timeout = Duration::from_secs(10);
                let raw = (host, 6697)
                    .to_socket_addrs()?
                    .find_map(|a| TcpStream::connect_timeout(&a, timeout).ok())
                    .ok_or("Twitch недоступен")?;
                raw.set_read_timeout(Some(timeout))?;
                raw.set_write_timeout(Some(timeout))?;
                let mut tls = native_tls::TlsConnector::new()?.connect(host, raw)?;
                tls.get_ref()
                    .set_read_timeout(Some(Duration::from_secs(1)))?;
                let id = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .subsec_nanos();
                write!(
                    tls,
                    "CAP REQ :twitch.tv/tags twitch.tv/commands\r\nPASS SCHMOOPIIE\r\nNICK justinfan{id:09}\r\nJOIN #{ch}\r\n"
                )?;
                let mut reader = BufReader::new(tls);
                let mut joined = false;
                let start = Instant::now();
                let mut last = start;
                let mut bytes = vec![];
                while !stopped() {
                    if (!joined && start.elapsed().as_secs() > 20) || last.elapsed().as_secs() > 360
                    {
                        return Err("Нет ответа от Twitch".into());
                    }
                    match reader.by_ref().take(1048576).read_until(b'\n', &mut bytes) {
                        Ok(0) => return Err("Соединение закрыто".into()),
                        Err(e)
                            if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) =>
                        {
                            continue;
                        }
                        Err(e) => return Err(e.into()),
                        _ => {}
                    }
                    if bytes.len() >= 1048576 {
                        return Err("Слишком длинный ответ".into());
                    }
                    last = Instant::now();
                    match parse(
                        String::from_utf8_lossy(&bytes).trim_end_matches(['\r', '\n']),
                        &ch,
                    ) {
                        Some(Line::Ping(p)) => write!(reader.get_mut(), "PONG :{p}\r\n")?,
                        Some(Line::Reconnect) => return Err("Переподключение".into()),
                        Some(Line::Joined) => {
                            joined = true;
                            delay = 2;
                            emit(Line::Status(format!("Слушаю #{ch}")))
                        }
                        Some(line) => emit(line),
                        None => {}
                    }
                    bytes.clear()
                }
                Ok(())
            })();
            if let Err(e) = result {
                emit(Line::Status(format!("{e} · повтор через {delay} с")))
            }
            for _ in 0..delay * 10 {
                if stopped() {
                    return;
                }
                thread::sleep(Duration::from_millis(100))
            }
            delay = (delay * 2).min(60);
        }
    });
    Worker {
        token,
        gate: Gate::default(),
    }
}
