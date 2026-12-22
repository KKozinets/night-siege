//! Разум улья. Стратегии в игре нет: донесения уходят ИИ-агенту (Qwen или Claude), его приказы исполняют стаи.
//! Тела и их рефлексы — в крейте `horde`, правила игры — в `sim`.
mod brief;
mod link;
mod orders;

pub use brief::{SQ, briefing, spot, square};

use brief::compass;
use horde::{Event, Mode, Task};
use serde_json::Value;
use sim::Game;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use world::*;

pub enum Link {
    /// Сервер с адресом /v1/chat/completions: seppia или llama-server.
    Qwen(Vec<u16>),
    /// Обмен файлами: донесение кладём, приказы ждём не дольше timeout. Так подключается Claude.
    Files { dir: PathBuf, timeout: Duration },
}
impl Link {
    /// Обмен файлами с обычным сроком ответа.
    pub fn files(dir: PathBuf) -> Self {
        Link::Files { dir, timeout: Duration::from_secs(120) }
    }
}

enum Got {
    Answer(String),
    Fail(String),
}

/// Что улей знает о человеке: когда, где и куда он уходил.
type Seen = Option<(f32, Cell, [f32; 2])>;

pub struct Mind {
    ask: Sender<(String, String)>,
    got: Receiver<Got>,
    pub name: &'static str,
    pub waiting: bool,
    pub thought: String,
    pub notes: String,
    pub voice: Option<String>,
    /// Не пусто, если агент не отвечает.
    pub error: String,
    pub turns: u32,
    /// Сколько секунд агент думал в последний раз.
    pub took: f32,
    pub orders: Vec<String>,
    replies: Vec<String>,
    events: Vec<(f32, Event)>,
    searched: HashMap<String, f32>,
    last: f32,
    answered: f32,
    /// По номеру игрока.
    sight: Vec<Seen>,
    brief: String,
    quiet: f32,
    n: u32,
}

impl Mind {
    pub fn new(link: Link, g: &Game) -> Self {
        let (ask, rx) = channel::<(String, String)>();
        let (tx, got) = channel();
        let (name, quiet) = match link {
            Link::Qwen(_) => ("Qwen", 20.0),
            Link::Files { .. } => ("Claude", 40.0),
        };
        if let Link::Files { dir, .. } = &link {
            let _ = std::fs::create_dir_all(dir);
            for f in ["orders.json", "report.txt", "seen.txt"] {
                let _ = std::fs::remove_file(dir.join(f));
            }
            let _ = std::fs::write(dir.join("briefing.txt"), briefing(g));
        }
        std::thread::spawn(move || {
            let mut talk: Vec<Value> = vec![];
            let mut n = 0;
            while let Ok((brief, report)) = rx.recv() {
                n += 1;
                let r = match &link {
                    Link::Qwen(ports) => link::qwen(ports, &brief, &mut talk, &report),
                    Link::Files { dir, timeout } => link::files(dir, n, &report, *timeout),
                };
                if tx.send(r.map_or_else(Got::Fail, Got::Answer)).is_err() {
                    return;
                }
            }
        });
        Mind {
            ask,
            got,
            name,
            waiting: false,
            thought: String::new(),
            notes: String::new(),
            voice: None,
            error: String::new(),
            turns: 0,
            took: 0.0,
            orders: vec![],
            replies: vec![],
            events: vec![],
            searched: HashMap::new(),
            last: -99.0,
            answered: -99.0,
            sight: vec![None; g.players.len()],
            brief: briefing(g),
            quiet,
            n: 0,
        }
    }

    /// Каждый кадр после шага игры: собрать события, отправить донесение, исполнить ответ.
    pub fn tick(&mut self, g: &mut Game) {
        self.sight.resize(g.players.len(), None);
        for e in std::mem::take(&mut g.events) {
            match &e {
                Event::Sight { who, at, .. } => self.sight[*who] = Some((g.time, *at, [0.0; 2])),
                Event::Lost { who, at, dir } => self.sight[*who] = Some((g.time, *at, *dir)),
                Event::Done { what, search: true, .. } => {
                    self.searched.insert(what.clone(), g.time);
                }
                _ => {}
            }
            self.events.push((g.time, e));
        }
        for (k, s) in g.horde.seen.iter().enumerate() {
            if g.time - s.t < 1.0 {
                self.sight[k] = Some((s.t, cell(s.at), s.dir));
            }
        }
        if let Ok(r) = self.got.try_recv() {
            self.waiting = false;
            self.answered = g.time;
            self.took = g.time - self.last;
            match r {
                Got::Answer(a) => {
                    self.error.clear();
                    self.turns += 1;
                    self.obey(g, &a);
                }
                Got::Fail(e) => self.error = e,
            }
        }
        let urgent = self.events.iter().any(|e| e.1.urgent());
        let gap = if !self.error.is_empty() {
            5.0
        } else if urgent {
            3.0
        } else {
            self.quiet
        };
        let idle = !urgent && self.events.iter().filter(|e| matches!(e.1, Event::Done { .. })).count() >= 3 && g.time - self.answered > 8.0;
        if !self.waiting && (g.time - self.answered > gap || idle || self.n == 0) {
            let r = self.report(g);
            self.waiting = true;
            self.last = g.time;
            self.n += 1;
            let _ = self.ask.send((self.brief.clone(), r));
        }
    }

    fn report(&mut self, g: &Game) -> String {
        let ago = |t: f32| (g.time - t).max(0.0) as i32;
        let many = g.players.len() > 1;
        // В партии на одного «человек» без номера.
        let who = |k: usize| if many { format!(" {}", k + 1) } else { String::new() };
        let part = if g.sun() > 0.6 {
            "светло"
        } else if g.sun() > 0.1 {
            "сумерки"
        } else {
            "темно, тела видят втрое хуже"
        };
        let mut s = format!("ДОНЕСЕНИЕ {}. Время {:02}:{:02}, {part}.", self.n + 1, g.clock as i32, (g.clock.fract() * 60.0) as i32);
        if self.last > 0.0 {
            s += &format!(" Прошло {} с.", ago(self.last));
        }
        s += "\nСОБЫТИЯ:";
        if self.events.is_empty() {
            s += " тихо.";
        }
        let skip = self.events.len().saturating_sub(16);
        for (t, e) in self.events.drain(..).skip(skip) {
            let what = match e {
                Event::Sight { who: p, g: k, at, slime, gun } => format!("ВИДИМ ЧЕЛОВЕКА{}! {}. Заметила стая {}{}{}", who(p), spot(g, at), k + 1, if slime { ", он измазан нашей слизью" } else { "" }, if gun { ", у него пистолет" } else { "" }),
                Event::Lost { who: p, at, dir } => format!("потеряли человека{} из виду: {}, {}", who(p), spot(g, at), compass(dir)),
                Event::Noise { what, at, g: k, near, .. } => {
                    if near {
                        format!("{what}: {} (рядом стая {})", spot(g, at), k + 1)
                    } else {
                        let f = |v: i32| (v + 6) / 12 * 12;
                        format!("{what} примерно у точки {},{} ({}), услышала стая {}", f(at[0]), f(at[2]), square(at[0], at[2]), k + 1)
                    }
                }
                Event::Trace { g: k, at, what } => format!("след: {what}. {} (стая {})", spot(g, at), k + 1),
                Event::Silent { g: k, at, told } => {
                    if told {
                        format!("тело стаи {} убито человеком: {}", k + 1, spot(g, at))
                    } else {
                        format!("тело стаи {} замолчало, что случилось, не видели; было в квадрате {}", k + 1, square(at[0], at[2]))
                    }
                }
                Event::Done { g: k, what, search } => format!("стая {} {}: {what}", k + 1, if search { "обыскала и никого не нашла" } else { "на месте" }),
            };
            s += &format!("\n- {} с назад: {what}", ago(t));
        }
        for (k, p) in g.players.iter().enumerate() {
            s += &format!("\nЧЕЛОВЕК{}: ", who(k));
            let seen = &g.horde.seen[k];
            s += &match self.sight[k] {
                _ if p.down => "схвачен.".into(),
                None => "ещё ни разу не видели.".into(),
                Some((t, _, _)) if ago(t) < 3 => format!("видим прямо сейчас, {}, гонится тел: {}.", spot(g, cell(seen.at)), g.horde.hunting(k)),
                Some((t, at, d)) => format!("последний раз видели {} с назад, {}, {}.", ago(t), spot(g, at), compass(d)),
            };
        }
        s += "\nСТАИ (номер: тел, где, что делает):";
        let h = &g.horde;
        for k in 0..h.groups.len() {
            let n = h.count(k);
            if n == 0 {
                continue;
            }
            let (mut x, mut z) = (0.0, 0.0);
            let (mut chase, mut look) = (0, 0);
            for b in h.bodies.iter().filter(|b| b.group == k && b.alive()) {
                x += b.p[0] / n as f32;
                z += b.p[2] / n as f32;
                match b.mode {
                    Mode::Chase => chase += 1,
                    Mode::Look { .. } => look += 1,
                    _ => {}
                }
            }
            let gr = &h.groups[k];
            let mut what = gr.task.name().to_string();
            if !gr.what.is_empty() {
                what += &format!(" {}", gr.what);
            }
            if let Task::Search { left, total } = &gr.task {
                what += &format!(", осталось {}%", left.len() * 100 / (*total).max(1));
            }
            if chase > 0 {
                what = format!("гонится за человеком, {chase} тел");
            } else if look > 0 {
                what += &format!(" (проверяют шум: {look})");
            }
            s += &format!("\n{}: {n}, {} {},{}, {what}", k + 1, square(x as i32, z as i32), x as i32, z as i32);
        }
        let mut done: Vec<_> = self.searched.iter().collect();
        // Свежие сверху; при равном времени — по названию, чтобы донесение не зависело от порядка в таблице.
        done.sort_by(|a, b| b.1.total_cmp(a.1).then(a.0.cmp(b.0)));
        if !done.is_empty() {
            s += "\nПУСТО ПРИ ОБЫСКЕ: ";
            s += &done.iter().take(14).map(|(w, t)| format!("{w} ({} с назад)", ago(**t))).collect::<Vec<_>>().join("; ");
        }
        if !self.replies.is_empty() {
            s += &format!("\nНЕ ВЫПОЛНЕНО: {}", self.replies.drain(..).collect::<Vec<_>>().join("; "));
        }
        s += &format!("\nТВОИ ЗАМЕТКИ: {}", if self.notes.is_empty() { "пока нет" } else { &self.notes });
        s
    }

    fn obey(&mut self, g: &mut Game, text: &str) {
        let body = text.rsplit("</think>").next().unwrap_or(text);
        let cut = match (body.find('{'), body.rfind('}')) {
            (Some(a), Some(b)) if a < b => &body[a..=b],
            _ => {
                self.replies.push("ответ был без JSON".into());
                return;
            }
        };
        let v: Value = match serde_json::from_str(cut) {
            Ok(v) => v,
            Err(e) => {
                self.replies.push(format!("ошибка в JSON: {e}"));
                return;
            }
        };
        let str = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
        self.thought = str("мысль");
        if v["заметки"].is_string() {
            self.notes = str("заметки").chars().take(1500).collect();
        }
        let voice = str("голос");
        if !voice.is_empty() {
            self.voice = Some(voice.chars().take(160).collect());
        }
        self.orders.clear();
        for o in v["приказы"].as_array().into_iter().flatten().take(30) {
            match orders::command(g, o) {
                Ok(s) => self.orders.push(s),
                Err(e) => self.replies.push(format!("{o}: {e}")),
            }
        }
    }
}
