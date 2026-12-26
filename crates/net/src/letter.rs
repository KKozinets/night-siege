//! Отчёт об ошибке в пути: от гостя к создателю, кусками в том же надёжном потоке, что и просьбы.
//!
//! Отчёт в сотни раз больше всего, что гость обычно шлёт, поэтому он уступает игре: едет в тех же пакетах, что ввод, и
//! сбавляет, как только задержка сети растёт. Что внутри, здесь не знают: это дело `save::report`.
use crate::link::Link;
use crate::proto::{Ask, PIECE};
use save::report::{MOST, Reject};
use std::sync::Arc;

/// Байт потока на пакет: с чего начать, меньше и больше чего не слать. Пакетов тридцать в секунду.
const START: f32 = 200.0;
const LEAST: f32 = 100.0;
const FULL: f32 = 900.0;
/// Столько секунд пути, сверх обычной задержки, занимают неподтверждённые байты: длиннее очередь в модеме не вырастет.
const QUEUE: f32 = 0.08;

/// Пришедший отчёт. Байты недоверенные, `from` — имя, под которым этот игрок в партии.
pub struct Letter {
    pub from: String,
    pub data: Vec<u8>,
}
/// Куда сервер отдаёт отчёты. Зовётся в отдельном потоке: разобрать снимок дольше, чем длится тик.
pub type Mail = Arc<dyn Fn(Letter) -> Result<(), Reject> + Send + Sync>;

/// Что с отправленным отчётом.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Posting {
    /// Какая доля ушла.
    Going(f32),
    Done(Result<(), Reject>),
}

/// Отчёт, который отправляют.
pub(crate) struct Outbox {
    data: Vec<u8>,
    /// Сколько уже в потоке. None — о самом отчёте ещё не сказано.
    at: Option<usize>,
    /// Байт на пакет сейчас и сколько их накопилось на следующий кусок.
    pace: f32,
    spare: f32,
    /// Самая короткая задержка за время отправки: с ней сравнивается нынешняя.
    calm: f32,
}
impl Outbox {
    pub fn new(data: Vec<u8>) -> Self {
        Outbox { data, at: None, pace: START, spare: 0.0, calm: 1e9 }
    }
    /// Связь поднялась заново: прежний поток пропал вместе со всем, что в нём было.
    pub fn restart(&mut self) {
        *self = Outbox::new(std::mem::take(&mut self.data));
    }
    pub fn part(&self) -> f32 {
        self.at.unwrap_or(0) as f32 / self.data.len().max(1) as f32
    }
    /// Перед каждым пакетом: поставить в поток столько, сколько сеть вынесет.
    pub fn feed(&mut self, l: &mut Link) {
        let at = self.at.get_or_insert_with(|| {
            l.push(&Ask::Report { size: self.data.len() as u32 });
            0
        });
        // Дорога бывает и другой, чем в начале: прежняя лучшая задержка понемногу забывается.
        self.calm = (self.calm * 1.002).min(l.rtt);
        // Задержка выросла — пакеты где-то копятся. Ждать потерь нельзя: их первым почувствует ввод.
        self.pace = if l.rtt > self.calm * 1.5 + 0.05 { (self.pace * 0.85).max(LEAST) } else { (self.pace + 12.0).min(FULL) };
        self.spare = (self.spare + self.pace).min(2.0 * PIECE as f32);
        let window = ((self.pace * crate::HZ as f32 * (self.calm + QUEUE)) as usize).max(3 * PIECE);
        while self.spare >= PIECE as f32 && l.waiting() + PIECE <= window && *at < self.data.len() {
            let to = (*at + PIECE).min(self.data.len());
            l.push(&Ask::Piece(self.data[*at..to].to_vec()));
            *at = to;
            self.spare -= PIECE as f32;
        }
    }
}

/// Отчёт, который принимают.
#[derive(Default)]
pub(crate) struct Inbox(Option<(usize, Vec<u8>)>);
impl Inbox {
    pub fn open(&mut self, size: u32) -> Result<(), Reject> {
        let size = size as usize;
        self.0 = (1..=MOST).contains(&size).then(|| (size, vec![]));
        self.0.as_ref().map(|_| ()).ok_or(Reject::Broken)
    }
    /// Кусок после отказа или без начала ничего не значит: он уже был в пути. Some — отчёт пришёл целиком или испорчен.
    pub fn take(&mut self, b: &[u8]) -> Option<Result<Vec<u8>, Reject>> {
        let (size, all) = self.0.as_mut()?;
        all.extend(b);
        let whole = all.len() == *size;
        if all.len() < *size && !b.is_empty() {
            return None;
        }
        let all = self.0.take()?.1;
        Some(if whole { Ok(all) } else { Err(Reject::Broken) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inbox_keeps_to_the_size() {
        let mut i = Inbox::default();
        assert_eq!(i.take(&[1, 2]), None);
        assert!(i.open(0).is_err() && i.open(MOST as u32 + 1).is_err() && i.open(u32::MAX).is_err());
        assert_eq!(i.take(&[1]), None);
        i.open(5).unwrap();
        assert_eq!(i.take(&[1, 2, 3]), None);
        assert_eq!(i.take(&[4, 5]), Some(Ok(vec![1, 2, 3, 4, 5])));
        assert_eq!(i.take(&[6]), None);
        // Больше обещанного и пустой кусок: иначе пустыми можно слать вечно.
        i.open(5).unwrap();
        assert_eq!(i.take(&[0; 6]), Some(Err(Reject::Broken)));
        i.open(5).unwrap();
        assert_eq!(i.take(&[]), Some(Err(Reject::Broken)));
    }
}
