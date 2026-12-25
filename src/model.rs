use super::*;
use std::collections::{HashMap, HashSet, VecDeque};
pub fn defaults() -> V {
    serde_json::from_str(include_str!("defaults.json")).unwrap()
}
pub fn string(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
pub fn num(v: &V) -> f64 {
    v.as_f64().unwrap_or_default()
}
pub fn merge(d: &mut V, v: &V) {
    match d {
        V::Object(o) => {
            for (k, x) in o {
                merge(x, &v[k])
            }
        }
        V::Number(_) => {
            if let Some(n) = v
                .as_f64()
                .or_else(|| string(v).replace(',', ".").parse().ok())
                .filter(|n| n.is_finite() && *n >= 0. && *n <= 86400.)
            {
                *d = json!(n)
            }
        }
        V::String(_) if v.is_string() => *d = v.clone(),
        V::Bool(_) if v.is_boolean() => *d = v.clone(),
        V::Array(_) if v.is_array() => *d = v.clone(),
        _ => {}
    }
}
pub fn channel(s: &str) -> Result<String, String> {
    let s = s
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, '\u{feff}' | '\u{200b}'))
        .to_ascii_lowercase();
    let url = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(&s);
    let name = if let Some(path) = ["twitch.tv/", "www.twitch.tv/", "m.twitch.tv/"]
        .iter()
        .find_map(|p| url.strip_prefix(p))
    {
        path.split(['?', '#']).next().unwrap().trim_matches('/')
    } else {
        s.trim_matches('/').trim_start_matches('#')
    };
    if !(1..=25).contains(&name.len())
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err("Введите логин или ссылку на канал Twitch".into());
    }
    Ok(name.into())
}
#[derive(Default)]
pub struct Gate {
    msg: Option<f64>,
    sound: Option<f64>,
}
impl Gate {
    pub fn accept(&mut self, t: f64, s: &V) -> bool {
        let prev = if s["mode"] == "После тишины" {
            self.msg
        } else {
            self.sound
        };
        self.msg = Some(t);
        if prev.is_none_or(|p| t - p >= num(&s["seconds"])) {
            self.sound = Some(t);
            true
        } else {
            false
        }
    }
}
struct Item {
    channel: String,
    login: String,
    id: String,
    msg: V,
    time: f64,
}
struct TestRun {
    user: String,
    next: f64,
    remaining: u8,
    local_only: bool,
}
#[derive(Default)]
pub struct Chat {
    active: VecDeque<Item>,
    pending: VecDeque<Item>,
    serial: u64,
    dropped: u64,
    test: Option<TestRun>,
}
impl Chat {
    pub fn start_test(&mut self, s: &V, t: f64, user: String) {
        // Only the generated samples have an empty channel.
        self.remove("", None, None);
        self.test = Some(TestRun {
            user,
            next: t,
            remaining: 5,
            local_only: s["enabled"] != true && s["desktop_enabled"] != true,
        });
    }
    pub fn testing(&self) -> bool {
        self.test.is_some()
    }
    pub fn remove(&mut self, ch: &str, id: Option<&str>, user: Option<&str>) {
        for q in [&mut self.active, &mut self.pending] {
            q.retain(|m| {
                m.channel != ch
                    || id.is_some_and(|v| m.id != v || v.is_empty())
                    || user.is_some_and(|v| !m.login.eq_ignore_ascii_case(v))
            })
        }
    }
    pub fn clear(&mut self) {
        self.test = None;
        self.active.clear();
        self.pending.clear()
    }
    pub fn advance(&mut self, s: &V, t: f64) -> bool {
        let mut changed = self.prune(s, t);
        if let Some(mut run) = self.test.take() {
            let local_only = s["enabled"] != true && s["desktop_enabled"] != true;
            if run.local_only != local_only {
                // Never send a local preview to a newly enabled output.
                self.remove("", None, None);
                self.prune(s, t);
                return true;
            }
            if run.remaining > 0 && t >= run.next {
                self.enqueue(s, t, "", "", "", &run.user, string(&s["sample_text"]));
                run.remaining -= 1;
                run.next = t + if s["animation"] == true {
                    (num(&s["speed"]) / 1000. + 0.05).max(0.45)
                } else {
                    0.45
                };
                changed = true;
            }
            if run.remaining > 0
                || self
                    .active
                    .iter()
                    .chain(&self.pending)
                    .any(|m| m.channel.is_empty())
            {
                self.test = Some(run);
            } else {
                changed = true;
            }
        }
        changed
    }
    fn prune(&mut self, s: &V, t: f64) -> bool {
        let before = (self.active.len(), self.pending.len());
        self.active.retain(|m| t - m.time < num(&s["duration"]));
        let cap = (num(&s["count"]) as usize).clamp(1, 20);
        while self.active.len() > cap {
            self.active.pop_front();
        }
        while self.pending.len() > num(&s["queue_limit"]) as usize
            || self
                .pending
                .front()
                .is_some_and(|m| t - m.time > num(&s["queue_age"]))
        {
            self.pending.pop_front();
            self.dropped += 1
        }
        while self.active.len() < cap {
            let Some(mut m) = self.pending.pop_front() else {
                break;
            };
            m.time = t;
            self.active.push_back(m)
        }
        before != (self.active.len(), self.pending.len())
    }
    pub fn add(&mut self, s: &V, t: f64, ch: &str, login: &str, id: &str, user: &str, text: &str) {
        if s["enabled"] != true && s["desktop_enabled"] != true {
            return;
        }
        self.advance(s, t);
        self.enqueue(s, t, ch, login, id, user, text);
    }
    fn enqueue(&mut self, s: &V, t: f64, ch: &str, login: &str, id: &str, user: &str, text: &str) {
        self.serial += 1;
        let m = Item {
            channel: ch.into(),
            login: login.into(),
            id: id.into(),
            msg: json!({"id":self.serial,"user":user.chars().take(120).collect::<String>(),"text":text.chars().take(2000).collect::<String>()}),
            time: t,
        };
        if self.active.len() >= num(&s["count"]) as usize && s["overflow"] == "Очередь" {
            self.pending.push_back(m)
        } else {
            self.active.push_back(m)
        }
        self.prune(s, t);
    }
    pub fn busy(&self) -> bool {
        !self.active.is_empty() || self.testing()
    }
    pub fn view(&self, s: &V) -> V {
        json!({"settings":s,"messages":self.active.iter().map(|x|&x.msg).collect::<Vec<_>>(),"queued":self.pending.len(),"dropped":self.dropped})
    }
}
#[derive(Default)]
pub struct Poll {
    session: V,
    counts: Vec<u64>,
    votes: HashMap<String, usize>,
    answers: VecDeque<(String, V)>,
    pub active: bool,
    deadline: Option<f64>,
    demo: bool,
    reason: &'static str,
    started: V,
}
fn fold(s: &str) -> String {
    s.trim().to_lowercase().replace('ß', "ss").replace('ς', "σ")
}
fn options(p: &V) -> Result<Vec<String>, String> {
    let opts: Vec<_> = p["options"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| string(v).trim().to_owned())
        .collect();
    if !(1..=200).contains(&string(&p["question"]).trim().chars().count()) {
        return Err("Введите вопрос до 200 символов".into());
    }
    if !(2..=10).contains(&opts.len())
        || opts.iter().any(|x| !(1..=100).contains(&x.chars().count()))
        || opts.iter().map(|x| fold(x)).collect::<HashSet<_>>().len() != opts.len()
    {
        return Err("Укажите 2–10 разных ответов до 100 символов каждый".into());
    }
    Ok(opts)
}
impl Poll {
    pub fn restore(v: &V) -> Self {
        if let Ok(opts) = options(&v["session"]) {
            let counts: Vec<_> = v["counts"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(V::as_u64)
                .filter(|&x| x <= u32::MAX as u64)
                .collect();
            if counts.len() == opts.len() {
                return Self {
                    session: v["session"].clone(),
                    counts,
                    demo: v["demo"] == true,
                    reason: "Восстановлены результаты",
                    started: v["started_at"].clone(),
                    ..Self::default()
                };
            }
        }
        Self::default()
    }
    pub fn archive(&self) -> V {
        if self.session.is_null() {
            V::Null
        } else {
            json!({"session":self.session,"counts":self.counts,"demo":self.demo,"started_at":self.started})
        }
    }
    pub fn start(&mut self, p: &V, t: f64, demo: bool) -> Result<(), String> {
        if self.active {
            return Err("Завершите текущее голосование".into());
        }
        let opts = options(p)?;
        let d = num(&p["duration"]);
        *self = Self {
            session: p.clone(),
            counts: (1..=opts.len() as u64)
                .map(|i| if demo { i * 2 } else { 0 })
                .collect(),
            active: true,
            deadline: (d > 0.).then_some(t + d),
            demo,
            started: json!(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
                    .to_string()
            ),
            ..Self::default()
        };
        self.session["options"] = json!(opts);
        Ok(())
    }
    pub fn stop(&mut self, reason: &'static str) {
        if self.active {
            self.active = false;
            self.reason = reason;
            self.deadline = None;
            self.votes.clear()
        }
    }
    pub fn tick(&mut self, t: f64) -> bool {
        if self.deadline.is_some_and(|d| t >= d) {
            self.stop("Время истекло");
            true
        } else {
            false
        }
    }
    pub fn vote(&mut self, t: f64, login: &str, name: &str, text: &str) -> bool {
        self.tick(t);
        if !self.active || self.demo || login.is_empty() {
            return false;
        }
        let answer = fold(text);
        let key = fold(login);
        let Some(i) = self.session["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|v| fold(string(v)) == answer)
        else {
            return false;
        };
        if let Some(&old) = self.votes.get(&key) {
            if old == i || self.session["allow_change"] != true {
                return false;
            }
            self.counts[old] -= 1;
            self.answers.retain(|(u, _)| u != &key)
        }
        self.counts[i] += 1;
        self.votes.insert(key.clone(), i);
        self.answers
            .push_back((key, json!({"user":name,"text":text.trim()})));
        if self.answers.len() > 200 {
            self.answers.pop_front();
        }
        true
    }
    pub fn view(&self, p: &V, t: f64) -> V {
        let total: u64 = self.counts.iter().sum();
        let max = self.counts.iter().max();
        let hidden = self.active && p["hide_results"] == true;
        let winners: Vec<_> = self
            .counts
            .iter()
            .enumerate()
            .filter(|(_, n)| !self.active && total > 0 && Some(*n) == max)
            .map(|(i, _)| i)
            .collect();
        let mut theme = p.clone();
        for key in [
            "options",
            "question",
            "duration",
            "allow_change",
            "show_web",
            "show_app",
            "show_answers",
            "hide_results",
        ] {
            theme.as_object_mut().unwrap().remove(key);
        }
        json!({"exists":!self.session.is_null(),"active":self.active,"demo":self.demo,"question":self.session["question"],"options":self.session["options"],"counts":(!hidden).then_some(&self.counts),"total":total,"hidden":hidden,"winners":winners,"answers":self.answers.iter().filter(|_|!hidden&&p["show_answers"]==true).map(|(_,v)|v).collect::<Vec<_>>(),"show_answers":p["show_answers"],"remaining":self.deadline.map(|d|(d-t).ceil().max(0.)as u64),"reason":self.reason,"show_app":p["show_app"],"show_web":p["show_web"],"appearance":theme,"width":p["width"],"font_size":p["font_size"]})
    }
    pub fn csv(&self) -> Result<String, String> {
        if self.counts.is_empty() {
            return Err("Сначала запустите голосование".into());
        }
        let safe = |v: &V| {
            let s = string(v);
            format!(
                "\"{}{}\"",
                if s.trim_start().starts_with(['=', '+', '-', '@']) {
                    "'"
                } else {
                    ""
                },
                s.replace('"', "\"\"")
            )
        };
        let mut out = format!(
            "\u{feff}Вопрос;{}\r\nРежим;{}\r\nНомер;Вариант;Голосов;Процент\r\n",
            safe(&self.session["question"]),
            if self.demo { "Демо" } else { "Чат" }
        );
        let total = self.counts.iter().sum::<u64>().max(1);
        for (i, n) in self.counts.iter().enumerate() {
            out += &format!(
                "{};{};{};{:.2}\r\n",
                i + 1,
                safe(&self.session["options"][i]),
                n,
                *n as f64 * 100. / total as f64
            )
        }
        Ok(out)
    }
}
