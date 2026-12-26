//! Что делает компьютер создателя партии: разум улья, автосохранение, рекорды.
//! Всё это живёт на сервере, гостям по сети о разуме не приходит ничего, кроме слов, которые говорят тела (U-13).
use hive::Mind;
use net::Hosting;
use save::{AUTO_EVERY, Blocks, Draft, Meta, Records, Seat, Shelf, Slot};
use sim::{End, Game, Mode, Rules, Setup, Summary};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

/// На таком расстоянии слышно, что говорят тела.
pub const EARSHOT: f32 = 30.0;
/// Папка с отчётами об ошибках.
pub const REPORTS: &str = "reports";
/// Память улья в сохранении.
const BLOCK: &str = "hive";

/// Сохранения, новые сверху; те, что не открыть, — в конце: о них игрок должен знать и может их удалить.
pub fn saves() -> Vec<Slot> {
    Shelf::default().list().unwrap_or_else(|e| {
        bevy::log::warn!("сохранения: {e}");
        vec![]
    })
}
/// Когда сохранено, словами. at — секунды с начала 1970 года.
pub fn ago(at: u64) -> String {
    match save::now().saturating_sub(at) / 60 {
        0..=1 => "сохранено только что".into(),
        n @ 2..=59 => format!("сохранено {n} мин назад"),
        n @ 60..=2879 => format!("сохранено {} ч назад", n / 60),
        n => format!("сохранено {} дн. назад", n / 1440),
    }
}

/// Последняя запись партии.
#[derive(Clone, Default, Debug, PartialEq)]
pub enum Saved {
    #[default]
    Never,
    /// Файл пишется.
    Now,
    /// Когда записано, секунды с начала 1970 года.
    At(u64),
    Failed(String),
}
impl Saved {
    /// Строка для паузы.
    pub fn words(&self) -> String {
        match self {
            Saved::Never => String::new(),
            Saved::Now => "Сохраняю".into(),
            Saved::At(t) => crate::session::capital(&ago(*t)),
            Saved::Failed(e) => format!("Не сохранилось. {e}"),
        }
    }
}

/// Что видно создателю на паузе.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Report {
    /// Когда сохранено или почему не вышло.
    pub save: Saved,
    /// Пришедшие отчёты об ошибках, о которых ещё не сказано: от кого и где лежит.
    pub mail: Vec<(String, PathBuf)>,
    /// Создатель нажал «Сохранить»: сервер запишет партию на ближайшем шаге.
    pub ask: bool,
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
    /// Файл дописывает отдельный поток: партия с друзьями его не ждёт.
    pen: Option<JoinHandle<()>>,
}
impl Desk {
    /// Прошлая запись кончилась. wait — дождаться её.
    fn free(&mut self, wait: bool) -> bool {
        if let Some(p) = self.pen.take_if(|p| wait || p.is_finished()) {
            _ = p.join();
        }
        self.pen.is_none()
    }
}

/// Строка о городе и времени: ею подписано сохранение в списке. В сетевой партии ещё и с кем играли.
pub fn label(m: &Meta) -> String {
    let city = format!("Город {}, день {}", crate::menu::city(&m.setup), m.day);
    // Создатель в списке первый, и это он сам.
    let mates: Vec<&str> = m.seats.iter().skip(1).map(|s| s.name.as_str()).collect();
    if mates.is_empty() { city } else { format!("{city}, с вами {}", mates.join(", ")) }
}

/// Снять партию и отдать запись другому потоку. wait — дождаться файла: партию сейчас закроют.
fn write(g: &Game, seats: &[Seat], d: &mut Desk, shelf: &Shelf, report: &Shared, wait: bool) {
    let mut blocks = Blocks::new();
    if let Some(m) = &d.mind {
        blocks.insert(BLOCK.into(), m.store());
    }
    let slot = d.slot.get_or_insert_with(|| shelf.free()).clone();
    d.saved = g.lived;
    let draft = Draft::new(g, &Meta { seats: seats.to_vec(), ..Meta::new(g, "", save::now()) }, &blocks);
    let (shelf, told) = (shelf.clone(), report.clone());
    let work = move || {
        let r = draft.and_then(Draft::file).and_then(|b| shelf.store(&slot, &b));
        lock(&told).save = r.map_or_else(|e| Saved::Failed(e.to_string()), |()| Saved::At(save::now()));
    };
    if wait {
        return work();
    }
    lock(report).save = Saved::Now;
    match std::thread::Builder::new().name("сохранение".into()).spawn(work) {
        Ok(p) => d.pen = Some(p),
        Err(e) => lock(report).save = Saved::Failed(e.to_string()),
    }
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

/// Какую партию держать. Сохраняется и одиночная, и сетевая: раз в `AUTO_EVERY` секунд, на паузе, при выходе и когда попросили (`Report::ask`).
/// `load` — ячейка и описание сохранения, с которого продолжаем.
pub fn hosting(name: &str, setup: Setup, lan: bool, load: Option<(String, Meta)>, shelf: Shelf, report: &Shared) -> Hosting {
    *lock(report) = Report::default();
    let desk = Arc::new(Mutex::new(Desk { slot: load.as_ref().map(|l| l.0.clone()), ..Desk::default() }));
    let mail: net::Mail = {
        let (dir, report) = (shelf.beside(REPORTS), report.clone());
        Arc::new(move |l: net::Letter| {
            let to = save::report::store(&dir, &l.data, &l.from)?;
            lock(&report).mail.push((l.from, to));
            Ok(())
        })
    };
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
                    d.free(true);
                    _ = shelf.remove(&slot);
                }
                return;
            }
            let asked = lock(&report).ask;
            if (stop || asked || g.lived - d.saved > AUTO_EVERY) && d.free(stop) {
                lock(&report).ask = false;
                write(g, seats, &mut d, &shelf, &report, stop);
            }
        })
    };
    #[cfg(feature = "dev")]
    let report = report.clone();
    let mind: net::MakeMind = Box::new(move |g| {
        let mut d = lock(&desk);
        d.saved = g.lived;
        // Память не подошла: партия важнее, улей начнёт поиск заново.
        d.mind = Some(d.memory.take().and_then(|b| Mind::restore(g, None, &b).ok()).unwrap_or_else(|| Mind::new(g)));
        drop(d);
        let desk = desk.clone();
        #[cfg(feature = "dev")]
        let report = report.clone();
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
        })
    });
    Hosting { name: name.into(), setup, mind: Some(mind), resume, keep: Some(keep), mail: Some(mail), ..Default::default() }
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
