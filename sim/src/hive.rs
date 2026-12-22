//! Разум улья. Стратегии в игре нет: донесения уходят ИИ-агенту (Qwen или Claude), его приказы исполняют стаи.
use crate::game::*;
use crate::world::*;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

#[derive(Clone, Debug)]
pub enum Event {
    Sight { g: usize, at: Cell, slime: bool, gun: bool },
    Lost { at: Cell, dir: [f32; 2] },
    Noise { what: &'static str, at: Cell, g: usize, near: bool },
    Trace { g: usize, at: Cell, what: &'static str },
    Silent { g: usize, at: Cell, told: bool },
    Done { g: usize, what: String, search: bool },
}
impl Event {
    fn urgent(&self) -> bool {
        match self {
            Event::Done { .. } => false,
            Event::Noise { what, .. } => !matches!(*what, "шаги" | "скрип двери"),
            _ => true,
        }
    }
}

const SQ: i32 = 128;
pub fn square(x: i32, z: i32) -> String {
    format!("{}{}", (b'A' + (x / SQ).clamp(0, 7) as u8) as char, (z / SQ).clamp(0, 7) + 1)
}
fn compass(d: [f32; 2]) -> &'static str {
    if d[0].hypot(d[1]) < 0.4 {
        return "стоял на месте";
    }
    let a = (d[0].atan2(-d[1]).to_degrees() + 382.5) % 360.0;
    ["уходил на север", "уходил на северо-восток", "уходил на восток", "уходил на юго-восток", "уходил на юг", "уходил на юго-запад", "уходил на запад", "уходил на северо-запад"][(a / 45.0) as usize % 8]
}
impl Game {
    pub fn spot(&self, c: Cell) -> String {
        let sq = square(c[0], c[2]);
        match self.c.place_at(c) {
            Some(k) => format!("{sq}, внутри здания {} ({}), этаж {}", k + 1, self.c.places[k].name, (c[1] - G - 1).max(0) / FLOOR + 1),
            None => format!("{sq}, снаружи у точки {},{}", c[0], c[2]),
        }
    }

    /// Постоянная часть: правила и карта города.
    pub fn briefing(&self) -> String {
        let mut s = String::from(
            "Ты — единое сознание, которое захватило город. Почти все люди стали твоими телами. В городе остался один свободный человек. Твоя цель: найти его и схватить, пока он не сбежал.\n\
Ты знаешь только то, что видят и слышат тела. Тела сами ходят, смотрят, идут на близкий шум и гонятся за тем, кого видят; остальные стаи без твоего приказа не двинутся. Думай как охотник: куда он мог уйти за это время, чего он хочет, где его перехватить. Человеку нужны еда и вода, он обыскивает здания; рано или поздно попытается уехать из города. Он может нарочно шуметь брошенной бутылкой, прятаться, убивать одиночек, мазаться твоей слизью и переплывать реку. Тела не плавают и ходят через мосты, не лазят по пожарным лестницам и шахтам лифта; запертые двери выламывают, это долго и шумно. Идущее тело проходит около 3 клеток в секунду, бегущий человек 5.6, но быстро устаёт.\n\n\
Отвечай ТОЛЬКО одним объектом JSON без пояснений вокруг:\n\
{\"мысль\": \"коротко: что произошло, где он сейчас вероятнее всего и почему, что делаю\", \"заметки\": \"всё, что надо помнить дальше: его привычки, что проверено, мой план; заменяет прошлые заметки\", \"приказы\": [{\"стая\": 3, \"дело\": \"обыскать\", \"где\": \"12\"}], \"голос\": \"фраза, которую скажут тела рядом с человеком, или пустая строка\"}\n\
Дела: \"идти\" (дойти и ждать), \"обыскать\" (обойти здание по комнатам или квадрат по улицам; можно добавить \"этаж\": 2), \"сторожить\" (ходить вокруг места), \"засада\" (замереть внутри здания или в месте, лучше слышат), \"окружить\" (встать кольцом вокруг здания), \"разделить\" (половина стаи станет новой стаей, \"где\" не нужно), \"слить\" (\"где\" = номер стаи, к которой присоединиться).\n\
\"где\": номер здания \"12\", квадрат \"C4\", мост \"M2\" или точка \"130,210\". Приказывай только тем стаям, которым меняешь дело; остальные продолжают своё. Голос звучит как одно «мы», жутко и по делу: говори о том, что правда знаешь, или блефуй, до 15 слов.\n\n",
        );
        s += &format!("КАРТА. Город {NX} на {NZ} клеток, x растёт на восток, z на юг. Квадраты по {SQ} клеток: буквы A-H с запада на восток, цифры 1-8 с севера на юг. Город стоит посередине (x и z от 192 до 832), вокруг леса, озёра и деревни. По краю области глухая стена, выехать можно только через ворота в конце шоссе и только протаранив их на машине.\nРайоны:");
        for z in 0..8 {
            s += "\n";
            for x in 0..8 {
                s += &format!("{}{} {}; ", (b'A' + x as u8) as char, z + 1, self.c.district(x * SQ + SQ / 2, z * SQ + SQ / 2));
            }
        }
        s += "\nРека течёт с севера на юг и делит город:";
        for z in 0..8 {
            s += &format!(" при z={} x={};", z * SQ + SQ / 2, self.c.river_x(z * SQ + SQ / 2));
        }
        s += "\nМосты:";
        for (i, b) in self.c.bridges.iter().enumerate() {
            s += &format!(" M{} {} точка {},{};", i + 1, square(b[0], b[2]), b[0], b[2]);
        }
        s += "\nВорота:";
        for g in &self.c.gates {
            s += &format!(" точка {},{};", g[0].clamp(8, NX - 9), g[2].clamp(8, NZ - 9));
        }
        s += "\nЗдания (номер, квадрат, что это, этажей):";
        for (i, p) in self.c.places.iter().enumerate() {
            s += &format!("\n{} {} {}, {}", i + 1, square((p.r.x0 + p.r.x1) / 2, (p.r.z0 + p.r.z1) / 2), p.name, p.floors);
        }
        s
    }
}

pub enum Link {
    /// Сервер с адресом /v1/chat/completions: seppia или llama-server.
    Qwen(Vec<u16>),
    /// Обмен файлами: донесение кладём, приказы ждём. Так подключается Claude.
    Files(PathBuf),
}

enum Got {
    Answer(String),
    Fail(String),
}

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
    sight: Option<(f32, Cell, [f32; 2])>,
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
            Link::Files(_) => ("Claude", 40.0),
        };
        if let Link::Files(d) = &link {
            let _ = std::fs::create_dir_all(d);
            for f in ["orders.json", "report.txt", "seen.txt"] {
                let _ = std::fs::remove_file(d.join(f));
            }
            let _ = std::fs::write(d.join("briefing.txt"), g.briefing());
        }
        std::thread::spawn(move || {
            let mut talk: Vec<Value> = vec![];
            let mut n = 0;
            while let Ok((brief, report)) = rx.recv() {
                n += 1;
                let r = match &link {
                    Link::Qwen(ports) => qwen(ports, &brief, &mut talk, &report),
                    Link::Files(d) => files(d, n, &report),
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
            sight: None,
            brief: g.briefing(),
            quiet,
            n: 0,
        }
    }

    /// Каждый кадр: собрать события, отправить донесение, исполнить ответ.
    pub fn tick(&mut self, g: &mut Game) {
        g.progress();
        for e in std::mem::take(&mut g.events) {
            match &e {
                Event::Sight { at, .. } => self.sight = Some((g.time, *at, [0.0; 2])),
                Event::Lost { at, dir } => self.sight = Some((g.time, *at, *dir)),
                Event::Done { what, search: true, .. } => {
                    self.searched.insert(what.clone(), g.time);
                }
                _ => {}
            }
            self.events.push((g.time, e));
        }
        if g.time - g.seen_t < 1.0 {
            self.sight = Some((g.seen_t, cell(g.seen_at), g.seen_dir));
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
        let gap = if !self.error.is_empty() { 5.0 } else if urgent { 3.0 } else { self.quiet };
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
        let part = if g.sun() > 0.6 { "светло" } else if g.sun() > 0.1 { "сумерки" } else { "темно, тела видят втрое хуже" };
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
                Event::Sight { g: k, at, slime, gun } => format!("ВИДИМ ЧЕЛОВЕКА! {}. Заметила стая {}{}{}", g.spot(at), k + 1, if slime { ", он измазан нашей слизью" } else { "" }, if gun { ", у него пистолет" } else { "" }),
                Event::Lost { at, dir } => format!("потеряли человека из виду: {}, {}", g.spot(at), compass(dir)),
                Event::Noise { what, at, g: k, near } => {
                    if near {
                        format!("{what}: {} (рядом стая {})", g.spot(at), k + 1)
                    } else {
                        let f = |v: i32| (v + 6) / 12 * 12;
                        format!("{what} примерно у точки {},{} ({}), услышала стая {}", f(at[0]), f(at[2]), square(at[0], at[2]), k + 1)
                    }
                }
                Event::Trace { g: k, at, what } => format!("след: {what}. {} (стая {})", g.spot(at), k + 1),
                Event::Silent { g: k, at, told } => {
                    if told { format!("тело стаи {} убито человеком: {}", k + 1, g.spot(at)) } else { format!("тело стаи {} замолчало, что случилось, не видели; было в квадрате {}", k + 1, square(at[0], at[2])) }
                }
                Event::Done { g: k, what, search } => format!("стая {} {}: {what}", k + 1, if search { "обыскала и никого не нашла" } else { "на месте" }),
            };
            s += &format!("\n- {} с назад: {what}", ago(t));
        }
        s += "\nЧЕЛОВЕК: ";
        s += &match self.sight {
            None => "ещё ни разу не видели.".into(),
            Some((t, _, _)) if ago(t) < 3 => format!("видим прямо сейчас, {}, гонится тел: {}.", g.spot(cell(g.seen_at)), g.hunted()),
            Some((t, at, d)) => format!("последний раз видели {} с назад, {}, {}.", ago(t), g.spot(at), compass(d)),
        };
        s += "\nСТАИ (номер: тел, где, что делает):";
        for k in 0..g.groups.len() {
            let n = g.count(k);
            if n == 0 {
                continue;
            }
            let (mut x, mut z) = (0.0, 0.0);
            let (mut chase, mut look) = (0, 0);
            for b in g.bodies.iter().filter(|b| b.group == k && b.alive()) {
                x += b.p[0] / n as f32;
                z += b.p[2] / n as f32;
                match b.mode {
                    Mode::Chase => chase += 1,
                    Mode::Look { .. } => look += 1,
                    _ => {}
                }
            }
            let gr = &g.groups[k];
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
        done.sort_by(|a, b| b.1.total_cmp(a.1));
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
            match g.command(o) {
                Ok(s) => self.orders.push(s),
                Err(e) => self.replies.push(format!("{o}: {e}")),
            }
        }
    }
}

fn number(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.trim().parse().ok())
}

impl Game {
    fn command(&mut self, o: &Value) -> Result<String, String> {
        let k = number(&o["стая"]).ok_or("нет номера стаи")? - 1;
        if k < 0 || k as usize >= self.groups.len() || self.count(k as usize) == 0 {
            return Err("такой стаи нет".into());
        }
        let k = k as usize;
        let act = o["дело"].as_str().unwrap_or("").to_lowercase();
        let at = match &o["где"] {
            Value::String(s) => s.trim().to_uppercase(),
            v => number(v).map(|n| n.to_string()).unwrap_or_default(),
        };
        // Русские буквы вместо похожих латинских.
        let at: String = at.chars().map(|c| match c { 'А' => 'A', 'В' => 'B', 'С' => 'C', 'Е' => 'E', 'М' => 'M', 'Н' => 'H', 'Д' => 'D', c => c }).collect();
        if act.starts_with("раздел") {
            let n = self.count(k);
            if n < 2 {
                return Err("делить некого".into());
            }
            let new = self.groups.len();
            let half: Vec<usize> = (0..self.bodies.len()).filter(|&i| self.bodies[i].group == k && self.bodies[i].alive()).step_by(2).collect();
            for i in half {
                self.bodies[i].group = new;
            }
            let o = &self.groups[k];
            let n = Group::new(Task::Guard, String::new(), o.spots.clone(), o.place, true);
            self.groups.push(n);
            return Ok(format!("стая {} разделилась, новая стая {}", k + 1, new + 1));
        }
        if act.starts_with("сли") {
            let to = at.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).filter(|&t| t < self.groups.len() && t != k && self.count(t) > 0).ok_or("не к кому присоединять")?;
            self.bodies.iter_mut().filter(|b| b.group == k).for_each(|b| b.group = to);
            return Ok(format!("стая {} влилась в {}", k + 1, to + 1));
        }
        let mut place = None;
        let (label, center) = if let Some(b) = at.strip_prefix('M').and_then(|n| n.trim().parse::<usize>().ok()) {
            (format!("мост M{b}"), *b.checked_sub(1).and_then(|b| self.c.bridges.get(b)).ok_or("такого моста нет")?)
        } else if let Some((x, z)) = at.split_once(',') {
            let f = |s: &str| s.trim().parse::<i32>().map_err(|_| "точка не понята");
            let (x, z) = (f(x)?, f(z)?);
            (format!("точка {x},{z}"), [x, G + 1, z])
        } else if let Ok(n) = at.parse::<usize>() {
            let p = n.checked_sub(1).and_then(|n| self.c.places.get(n)).ok_or("такого здания нет")?;
            place = Some(n - 1);
            (format!("здание {n}"), [(p.r.x0 + p.r.x1) / 2, G + 1, (p.r.z0 + p.r.z1) / 2])
        } else if at.len() == 2 && (b'A'..=b'H').contains(&at.as_bytes()[0]) && (b'1'..=b'8').contains(&at.as_bytes()[1]) {
            let b = at.as_bytes();
            (format!("квадрат {at}"), [(b[0] - b'A') as i32 * SQ + SQ / 2, G + 1, (b[1] - b'1') as i32 * SQ + SQ / 2])
        } else {
            return Err(format!("место «{at}» не понято"));
        };
        let node = self.reach(center).ok_or("туда не дойти")?;
        let ring = |g: &Game, gap: i32| -> Vec<u32> {
            let Some(p) = place.map(|p| g.c.places[p].r) else { return vec![] };
            let (x0, z0, x1, z1) = (p.x0 - gap, p.z0 - gap, p.x1 + gap, p.z1 + gap);
            let mut line: Vec<Cell> = (x0..x1).map(|x| [x, G + 1, z0]).collect();
            line.extend((z0..z1).map(|z| [x1, G + 1, z]));
            line.extend((x0 + 1..=x1).rev().map(|x| [x, G + 1, z1]));
            line.extend((z0 + 1..=z1).rev().map(|z| [x0, G + 1, z]));
            line.iter().step_by(3).filter_map(|&c| g.nav.at(c).filter(|&n| g.main(n))).collect()
        };
        let (task, spots) = if act.starts_with("обыск") {
            let floor = number(&o["этаж"]);
            let mut seen = HashSet::new();
            let left: Vec<u32> = (0..self.nav.cells.len() as u32)
                .filter(|&n| {
                    let c = self.nav.cells[n as usize];
                    let (fit, step) = match place {
                        Some(p) => (self.c.places[p].r.has(c[0], c[2]) && (c[1] - G - 1) % FLOOR == 0 && floor.is_none_or(|f| (c[1] - G - 1) / FLOOR + 1 == f as i32), 3),
                        None => (c[1] == G + 1 && (c[0] - center[0]).abs() <= SQ / 2 && (c[2] - center[2]).abs() <= SQ / 2 && self.c.place_at(c).is_none(), 14),
                    };
                    fit && self.main(n) && seen.insert((c[0] / step, c[1], c[2] / step))
                })
                .collect();
            if left.is_empty() {
                return Err("там нечего обыскивать".into());
            }
            let r = ring(self, 2);
            (Task::Search { total: left.len(), left }, if r.is_empty() { self.around(node, 24, 4) } else { r })
        } else if act.starts_with("окруж") {
            let r = ring(self, 3);
            (Task::Surround, if r.is_empty() { self.around(node, 24, 12) } else { r })
        } else if act.starts_with("засад") {
            (Task::Ambush, self.around(node, 24, if place.is_some() { 5 } else { 3 }))
        } else if act.starts_with("сторож") {
            let r = ring(self, 3);
            (Task::Guard, if r.is_empty() { self.around(node, 40, 6) } else { r })
        } else if act.starts_with("идти") || act.starts_with("ид") {
            (Task::Go, self.around(node, 24, 3))
        } else {
            return Err(format!("дело «{act}» не понято"));
        };
        let floor = number(&o["этаж"]).map(|f| format!(", этаж {f}")).unwrap_or_default();
        let say = format!("стая {} {} {label}{floor}", k + 1, act);
        self.order(k, task, format!("{label}{floor}"), spots, place);
        Ok(say)
    }

    /// Клетка, до которой можно дойти по городу, а не островок на крыше или дереве.
    pub fn main(&self, n: u32) -> bool {
        self.links[n as usize] != FAR
    }
    fn reach(&self, c: Cell) -> Option<u32> {
        for r in 0..30i32 {
            for x in -r..=r {
                for z in -r..=r {
                    if x.abs().max(z.abs()) == r {
                        for y in [0, 1, -1] {
                            if let Some(n) = self.nav.at([c[0] + x, c[1] + y, c[2] + z]).filter(|&n| self.main(n)) {
                                return Some(n);
                            }
                        }
                    }
                }
            }
        }
        None
    }
}

// ---------- Связь ----------

fn qwen(ports: &[u16], brief: &str, talk: &mut Vec<Value>, report: &str) -> Result<String, String> {
    // Старое выбрасываем редко и помногу: начало разговора остаётся в кэше модели.
    if talk.len() >= 32 {
        talk.drain(..20);
    }
    talk.push(json!({"role": "user", "content": report}));
    let mut msgs = vec![json!({"role": "system", "content": brief})];
    msgs.extend(talk.iter().cloned());
    let body = json!({"model": "qwen", "messages": msgs, "temperature": 0.7, "max_tokens": 2200, "thinking_budget_tokens": 500, "stream": false}).to_string();
    let mut last = String::from("модель не запущена");
    for &p in ports {
        match post(p, &body) {
            Ok(t) => {
                let v: Value = serde_json::from_str(&t).map_err(|e| format!("ответ модели не понят: {e}"))?;
                let Some(a) = v["choices"][0]["message"]["content"].as_str() else {
                    talk.pop();
                    return Err(format!("модель ответила ошибкой: {}", v.to_string().chars().take(120).collect::<String>()));
                };
                talk.push(json!({"role": "assistant", "content": a}));
                return Ok(a.to_string());
            }
            Err(e) => {
                if !e.starts_with("нет связи") {
                    last = e;
                }
            }
        }
    }
    talk.pop();
    Err(last)
}

fn post(port: u16, body: &str) -> Result<String, String> {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(400)).map_err(|e| format!("нет связи: {e}"))?;
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(180)));
    write!(s, "POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).map_err(|e| e.to_string())?;
    let mut raw = vec![];
    s.read_to_end(&mut raw).map_err(|e| format!("модель не ответила: {e}"))?;
    let cut = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or("пустой ответ модели")?;
    let head = String::from_utf8_lossy(&raw[..cut]).to_lowercase();
    let mut data = &raw[cut + 4..];
    let mut out = vec![];
    if head.contains("transfer-encoding: chunked") {
        while let Some(e) = data.windows(2).position(|w| w == b"\r\n") {
            let n = usize::from_str_radix(String::from_utf8_lossy(&data[..e]).split(';').next().unwrap_or("0").trim(), 16).unwrap_or(0);
            if n == 0 || e + 2 + n > data.len() {
                break;
            }
            out.extend_from_slice(&data[e + 2..e + 2 + n]);
            data = &data[(e + 4 + n).min(data.len())..];
        }
    } else {
        out.extend_from_slice(data);
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

fn files(d: &std::path::Path, n: u32, report: &str) -> Result<String, String> {
    let f = d.join("orders.json");
    let _ = std::fs::remove_file(&f);
    let tmp = d.join("report.tmp");
    std::fs::write(&tmp, format!("{n}\n{report}")).and_then(|_| std::fs::rename(&tmp, d.join("report.txt"))).map_err(|e| e.to_string())?;
    loop {
        if let Ok(t) = std::fs::read_to_string(&f) {
            if t.trim_end().ends_with('}') {
                let _ = std::fs::remove_file(&f);
                return Ok(t);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
}
