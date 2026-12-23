//! Что делает компьютер создателя партии: разум улья, автосохранение, рекорды.
//! Всё это живёт на сервере, гостям по сети о разуме не приходит ничего, кроме слов, которые говорят тела (U-13).
use hive::{Claude, Limit, Local, Mind, Model};
use net::Hosting;
use save::{AUTO_EVERY, Blocks, Meta, Records, Seat, Shelf, Slot};
use sim::{End, Game, Mode, Rules, Setup, Summary};
use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

/// Дольше ждать нет смысла: приказ устареет (U-08).
pub const WAIT: Duration = Duration::from_secs(20);
/// На таком расстоянии слышно, что говорят тела.
pub const EARSHOT: f32 = 30.0;
/// Память улья в сохранении.
const BLOCK: &str = "hive";

/// Кто думает за улей.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Head {
    /// Правила в коде.
    #[default]
    Own,
    /// Модель на своём компьютере.
    Local,
    Claude,
}
/// Выбор создателя партии. Хранится только на его компьютере.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Brain {
    pub head: Head,
    pub url: String,
    pub model: String,
}
impl Brain {
    /// Три строки: кто, адрес, имя модели.
    pub fn parse(s: &str) -> Self {
        // Блокнот иногда ставит в начало файла невидимый знак.
        let mut l = s.trim_start_matches('\u{feff}').lines().map(|l| l.trim().to_string());
        let head = match l.next().as_deref() {
            Some("local") => Head::Local,
            Some("claude") => Head::Claude,
            _ => Head::Own,
        };
        Brain { head, url: l.next().unwrap_or_default(), model: l.next().unwrap_or_default() }
    }
    pub fn text(&self) -> String {
        let head = match self.head {
            Head::Own => "own",
            Head::Local => "local",
            Head::Claude => "claude",
        };
        format!("{head}\n{}\n{}\n", self.url, self.model)
    }
    /// Что надо знать о выбранном разуме.
    pub fn about(&self) -> String {
        match self.head {
            Head::Own => "Правила внутри игры. Ничего ставить не нужно, интернет не нужен".into(),
            Head::Local if self.url.is_empty() => "Нужна программа с моделью на этом компьютере: LM Studio или Ollama".into(),
            Head::Local => format!("Модель {} по адресу {}", self.model, self.url),
            Head::Claude if std::env::var("ANTHROPIC_API_KEY").is_ok_and(|k| !k.trim().is_empty()) => "Ключ найден. Партия тратит деньги с вашего счёта Anthropic, не больше доллара".into(),
            Head::Claude => "Нет ключа: задайте переменную окружения ANTHROPIC_API_KEY. Без неё думают правила внутри игры".into(),
        }
    }
    fn model(&self) -> Result<Option<Box<dyn Model>>, String> {
        Ok(match self.head {
            Head::Own => None,
            Head::Local => Some(Box::new(Local::new([self.url.as_str()], &self.model, WAIT))),
            Head::Claude => Some(Box::new(Claude::from_env()?)),
        })
    }
}

/// Сохранения, новые сверху; те, что не открыть, — в конце: о них игрок должен знать и может их удалить.
pub fn saves() -> Vec<Slot> {
    Shelf::default().list().unwrap_or_else(|e| {
        bevy::log::warn!("сохранения: {e}");
        vec![]
    })
}
/// Когда сохранено, словами. at — секунды с начала 1970 года.
pub fn ago(at: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    match now.saturating_sub(at) / 60 {
        0..=1 => "сохранено только что".into(),
        n @ 2..=59 => format!("сохранено {n} мин назад"),
        n @ 60..=2879 => format!("сохранено {} ч назад", n / 60),
        n => format!("сохранено {} дн. назад", n / 1440),
    }
}

/// Что видно создателю на паузе.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Report {
    /// Кто думал последним и как быстро, или почему модель молчит.
    pub mind: String,
    /// Когда сохранено или почему не вышло.
    pub save: String,
    /// Карта улья для отладки, см. `debug`.
    #[cfg(feature = "dev")]
    pub glass: crate::debug::Glass,
}
pub type Shared = Arc<Mutex<Report>>;

/// Замок не отравляем: упавший разум не должен ронять экран.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
struct Desk {
    mind: Option<Mind>,
    /// Память улья из сохранения, ждёт начала партии.
    memory: Option<Vec<u8>>,
    /// Когда сохраняли, секунды прожитого.
    saved: f64,
    /// Ячейка этой партии. Свободная берётся при первой записи.
    slot: Option<String>,
}

/// Строка о городе и времени: ею подписано сохранение в списке. В сетевой партии ещё и с кем играли.
pub fn label(m: &Meta) -> String {
    let city = format!("Город {}, день {}", crate::menu::city(&m.setup), m.day);
    // Создатель в списке первый, и это он сам.
    let mates: Vec<&str> = m.seats.iter().skip(1).map(|s| s.name.as_str()).collect();
    if mates.is_empty() { city } else { format!("{city}, с вами {}", mates.join(", ")) }
}

fn write(g: &Game, seats: &[Seat], d: &mut Desk, shelf: &Shelf, report: &Shared) {
    let mut blocks = Blocks::new();
    if let Some(m) = &d.mind {
        blocks.insert(BLOCK.into(), m.store());
    }
    let slot = d.slot.get_or_insert_with(|| shelf.free());
    let r = shelf.write(slot, g, "", seats, &blocks);
    d.saved = g.lived;
    lock(report).save = match r {
        Ok(()) => "Партия сохранена".into(),
        Err(e) => e.to_string(),
    };
}

/// Так в журнале начинаются слова улья. По ним же клиент узнаёт, что пора подать голос.
const SAY: &str = "Они говорят: «";
/// Что сказал улей, если строка журнала об этом.
pub fn words(line: &str) -> Option<&str> {
    line.strip_prefix(SAY)?.strip_suffix('»')
}

/// Слова улья слышит тот, рядом с кем стоит тело. Засада молчит и слов не передаёт.
pub fn speak(g: &mut Game, v: &str) {
    for k in 0..g.players.len() {
        let me = g.players[k].p;
        let near = |p: world::V3| (0..3).map(|i| (p[i] - me[i]).powi(2)).sum::<f32>() < EARSHOT * EARSHOT;
        if g.players[k].up() && g.horde.bodies.iter().enumerate().any(|(i, b)| b.mode != Mode::Dead && !b.asleep && near(b.p) && !g.horde.silent(i)) {
            g.say(k, format!("{SAY}{}»", v.trim_matches(['«', '»', '"', ' '])));
        }
    }
}

/// Какую партию держать. Сохраняется и одиночная, и сетевая: раз в `AUTO_EVERY` секунд, на паузе и при выходе.
/// `load` — ячейка и описание сохранения, с которого продолжаем.
pub fn hosting(name: &str, setup: Setup, brain: &Brain, lan: bool, load: Option<(String, Meta)>, shelf: Shelf, report: &Shared) -> Hosting {
    *lock(report) = Report::default();
    let desk = Arc::new(Mutex::new(Desk { slot: load.as_ref().map(|l| l.0.clone()), ..Desk::default() }));
    let resume = load.map(|(slot, meta)| {
        let (desk, shelf) = (desk.clone(), shelf.clone());
        let open = move |rules: Rules| {
            let l = shelf.read(&slot, rules).map_err(|e| e.to_string())?;
            let mut d = lock(&desk);
            d.memory = l.blocks.get(BLOCK).cloned();
            let mut g = l.game;
            if l.older {
                for k in 0..g.players.len() {
                    g.say(k, "Последнее сохранение повреждено, открыто предыдущее");
                }
            }
            Ok(g)
        };
        net::Resume { seats: meta.seats, open: Arc::new(open) }
    });
    let keep: net::Keep = {
        let (desk, report) = (desk.clone(), report.clone());
        Box::new(move |g: &Game, seats: &[Seat], stop: bool| {
            let mut d = lock(&desk);
            // У партии на одного мест нет: по ним сохранения и различаются.
            let seats = if lan { seats } else { &[] };
            if g.summary().is_some() {
                // Конченую партию продолжать нечем.
                if let Some(slot) = d.slot.take() {
                    _ = shelf.remove(&slot);
                }
            } else if stop || g.lived - d.saved > AUTO_EVERY {
                write(g, seats, &mut d, &shelf, &report);
            }
        })
    };
    let (brain, report) = (brain.clone(), report.clone());
    let mind: net::MakeMind = Box::new(move |g| {
        let (model, mut trouble) = match brain.model() {
            Ok(m) => (m, None),
            Err(e) => (None, Some(e)),
        };
        let mut d = lock(&desk);
        d.saved = g.lived;
        let mut m = match d.memory.take() {
            // Память не подошла: партия важнее, улей начнёт поиск заново.
            Some(b) => Mind::restore(g, model, &b).unwrap_or_else(|e| {
                trouble = Some(e);
                begin(g, brain.model().unwrap_or(None))
            }),
            None => begin(g, model),
        };
        if brain.head == Head::Local {
            // Своя модель бесплатна, обрывать её посреди долгой партии незачем.
            m.limit = Limit { requests: u32::MAX, tokens: u64::MAX, usd: f64::MAX };
        }
        d.mind = Some(m);
        drop(d);
        let (desk, report, head) = (desk.clone(), report.clone(), brain.head);
        let mut turns = None;
        #[cfg(feature = "dev")]
        let mut probe = crate::debug::Probe::default();
        Box::new(move |g| {
            let mut d = lock(&desk);
            let Some(m) = &mut d.mind else { return };
            #[cfg(feature = "dev")]
            probe.listen(g);
            {
                #[cfg(feature = "trace")]
                let _span = bevy::log::info_span!("разум улья").entered();
                m.tick(g);
            }
            #[cfg(feature = "dev")]
            probe.publish(g, m, &report);
            if let Some(v) = m.voice.take() {
                speak(g, &v);
            }
            // Чему улей научился, узнают все и сразу: это правило партии, а не чьи-то слова.
            if let Some(l) = m.lesson.take() {
                for k in 0..g.players.len() {
                    g.say(k, format!("День {}. {l}", g.day));
                }
            }
            let now = (m.turns, m.fails);
            if turns != Some(now) {
                turns = Some(now);
                let text = describe(head, m, trouble.as_deref());
                lock(&report).mind = text;
            }
        })
    });
    Hosting { name: name.into(), setup, mind: Some(mind), resume, keep: Some(keep), ..Default::default() }
}
fn begin(g: &Game, model: Option<Box<dyn Model>>) -> Mind {
    match model {
        Some(m) => Mind::with_model(g, m),
        None => Mind::new(g),
    }
}

/// Кто сейчас думает за улей. Самих мыслей здесь нет: создатель тоже играет.
fn describe(head: Head, m: &Mind, trouble: Option<&str>) -> String {
    let who = match head {
        Head::Own => return String::new(),
        Head::Local => "Своя модель",
        Head::Claude => "Claude",
    };
    if let Some(e) = trouble {
        format!("{who} не подключается, улей ведут правила игры: {e}")
    } else if m.fails > 0 {
        format!("{who} не отвечает, улей ведут правила игры: {}", m.error)
    } else if m.turns.0 == 0 {
        format!("{who} думает над первым ходом")
    } else {
        let cost = if head == Head::Claude { format!(". Партия стоила примерно ${}", format!("{:.2}", m.spend().usd).replace('.', ",")) } else { String::new() };
        format!("Улей ведёт {}, последний ответ за {:.0} с{cost}", if head == Head::Local { "ваша модель" } else { "Claude" }, m.took.max(1.0))
    }
}

/// Записать итог в таблицу рекордов и сказать, чем он стал.
pub fn score(s: &Summary, span: impl Fn(f64) -> String) -> Option<String> {
    let path = Records::path();
    let place = Records::load(&path).and_then(|mut r| {
        let p = r.add(s.clone(), save::now());
        r.save(&path).map(|()| p)
    });
    match place {
        Err(e) => Some(format!("Рекорд не записан. {e}")),
        Ok(p) if s.end == End::Won => p.best().then(|| "Быстрее всех прошлых побегов с такими настройками".into()),
        Ok(p) => match p.before {
            Some(b) if p.best() => Some(format!("Рекорд. Прошлый был {}", span(b))),
            Some(b) => Some(format!("Лучший результат с такими настройками: {}", span(b))),
            None => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brain_survives_the_file() {
        let b = Brain { head: Head::Local, url: "http://127.0.0.1:1234/v1".into(), model: "qwen3-14b".into() };
        assert_eq!(Brain::parse(&b.text()), b);
        assert_eq!(Brain::parse(""), Brain::default());
        assert_eq!(Brain::parse("мусор"), Brain::default());
    }

    /// Слова улья доходят только до того, рядом с кем есть тело.
    #[test]
    fn words_need_a_mouth() {
        let mut g = Game::new(3);
        let me = g.players[0].p;
        g.horde.bodies.iter_mut().for_each(|b| b.p = [me[0] + 200.0, me[1], me[2]]);
        g.players[0].log.clear();
        speak(&mut g, "мы слышим");
        assert!(g.players[0].log.is_empty());
        g.horde.bodies[0].p = [me[0] + 5.0, me[1], me[2]];
        speak(&mut g, "«мы слышим»");
        assert_eq!(g.players[0].log.back().map(|l| l.1.as_str()), Some("Они говорят: «мы слышим»"));
        // Клиент узнаёт в этой строке те же слова.
        assert_eq!(g.players[0].log.back().and_then(|l| words(&l.1)), Some("мы слышим"));
        assert_eq!(words("Не влезло: доска"), None);
    }
}
