//! Связь с моделью: общий интерфейс `Model` и поток, в котором она думает, пока игра идёт дальше.
use crate::asks::Desk;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

/// Модель, которая читает донесение и отвечает приказами по схеме `orders::schema`.
pub trait Model: Send {
    fn name(&self) -> &'static str;
    /// Сколько ждать ответа. Обязана вернуться примерно за это время сама, но разум не ждёт дольше в любом случае.
    fn timeout(&self) -> Duration {
        Duration::from_secs(20)
    }
    /// brief — постоянная часть, report — донесение. Вызывается в отдельном потоке, по одному запросу за раз.
    fn ask(&mut self, brief: &str, report: &str) -> Answer;
    /// То же, но перед ответом можно спросить о городе у desk (U-09). Кто спрашивать не умеет, отвечает сразу.
    fn talk(&mut self, brief: &str, report: &str, _desk: &Desk) -> Answer {
        self.ask(brief, report)
    }
}

/// Ответ модели или причина, почему его нет, и сколько он стоил: оборванный ответ тоже стоит денег.
pub struct Answer {
    pub text: Result<String, String>,
    pub usage: Usage,
    /// О чём модель спросила перед ответом.
    pub asked: Vec<String>,
}
impl From<Result<String, String>> for Answer {
    fn from(text: Result<String, String>) -> Self {
        Answer { text, usage: Usage::default(), asked: vec![] }
    }
}

/// Расход одного запроса. input — все токены запроса, из них cached прочитано из кэша модели.
#[derive(Clone, Copy, Default, Debug)]
pub struct Usage {
    pub input: u64,
    pub cached: u64,
    pub output: u64,
    pub usd: f64,
    /// Запросов сверх первого: после каждого круга вопросов нужен ещё один.
    pub more: u32,
}
impl Usage {
    pub fn tokens(&self) -> u64 {
        self.input + self.output
    }
}

/// Расход за партию.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Spend {
    pub requests: u32,
    pub input: u64,
    pub cached: u64,
    pub output: u64,
    /// Примерно, по ценам на день, когда писался код. Своя модель бесплатна.
    pub usd: f64,
}
impl Spend {
    fn add(&mut self, u: Usage) {
        self.requests += u.more;
        self.input += u.input;
        self.cached += u.cached;
        self.output += u.output;
        self.usd += u.usd;
    }
    pub fn text(&self) -> String {
        format!("запросов {}, токенов {} (из кэша {}) и {} в ответах, примерно ${:.3}", self.requests, self.input, self.cached, self.output, self.usd)
    }
    /// Доллары за час такой игры. За первую минуту судить рано.
    pub fn hour(&self, secs: f32) -> Option<f64> {
        (secs >= 60.0).then(|| self.usd * 3600.0 / secs as f64)
    }
}

/// Сколько можно потратить за партию (U-12). Дальше решает встроенный разум.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Limit {
    pub requests: u32,
    pub tokens: u64,
    pub usd: f64,
}
impl Default for Limit {
    /// Часовая партия без перерыва в погонях укладывается с запасом.
    fn default() -> Self {
        Limit { requests: 1000, tokens: 12_000_000, usd: 1.0 }
    }
}
impl Limit {
    pub fn reached(&self, s: &Spend) -> bool {
        s.requests >= self.requests || s.input + s.output >= self.tokens || s.usd >= self.usd
    }
    /// Сколько ещё можно потратить.
    pub fn left(&self, s: &Spend) -> Limit {
        Limit { requests: self.requests.saturating_sub(s.requests), tokens: self.tokens.saturating_sub(s.input + s.output), usd: (self.usd - s.usd).max(0.0) }
    }
}

/// Модель в своём потоке. Одновременно не больше одного запроса.
pub(crate) struct Line {
    pub name: &'static str,
    timeout: Duration,
    ask: Sender<(u32, String, Desk)>,
    got: Receiver<(u32, Answer)>,
    n: u32,
    wait: Option<(u32, Instant)>,
}

impl Line {
    pub fn new(mut model: Box<dyn Model>, brief: String) -> Self {
        let (ask, rx) = channel::<(u32, String, Desk)>();
        let (tx, got) = channel();
        let (name, timeout) = (model.name(), model.timeout());
        std::thread::spawn(move || {
            while let Ok((n, report, desk)) = rx.recv() {
                if tx.send((n, model.talk(&brief, &report, &desk))).is_err() {
                    return;
                }
            }
        });
        Line { name, timeout, ask, got, n: 0, wait: None }
    }
    pub fn waiting(&self) -> bool {
        self.wait.is_some()
    }
    pub fn send(&mut self, report: String, desk: Desk) {
        self.n += 1;
        self.wait = Some((self.n, Instant::now()));
        // Поток жив, пока жив Line. Если модель в нём упала, это заметит poll.
        let _ = self.ask.send((self.n, report, desk));
    }
    /// Ответ на последнее донесение, отказ или молчание дольше срока. Ответы на отменённые донесения выбрасываются.
    pub fn poll(&mut self, spend: &mut Spend) -> Option<Answer> {
        let (n, since) = self.wait?;
        loop {
            match self.got.try_recv() {
                // Опоздавший ответ уже не нужен, но в расход идёт.
                Ok((k, r)) => {
                    spend.add(r.usage);
                    if k == n {
                        self.wait = None;
                        return Some(r);
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.wait = None;
                    return Some(Err("связь с моделью оборвалась".into()).into());
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        // Секунда сверху: обычно модель сама вернёт более понятную причину.
        if since.elapsed() > self.timeout + Duration::from_secs(1) {
            self.wait = None;
            return Some(Err(format!("модель не ответила за {} с", self.timeout.as_secs())).into());
        }
        None
    }
}

/// Инструмент разработчика: донесение кладётся в папку, приказы приносит бинарник `hive`, за улей ходит сессия Claude Code.
/// Для игры не годится: нужен человек, который держит сессию открытой.
pub struct Files {
    dir: PathBuf,
    timeout: Duration,
    n: u32,
}
impl Files {
    pub fn new(dir: PathBuf, timeout: Duration) -> Self {
        Files { dir, timeout, n: 0 }
    }
}
impl Model for Files {
    fn name(&self) -> &'static str {
        "Claude Code через файлы"
    }
    fn timeout(&self) -> Duration {
        self.timeout
    }
    fn ask(&mut self, brief: &str, report: &str) -> Answer {
        self.turn(brief, report).into()
    }
}
impl Files {
    fn turn(&mut self, brief: &str, report: &str) -> Result<String, String> {
        let (dir, orders) = (&self.dir, self.dir.join("orders.json"));
        let put = |name: &str, text: &str| {
            let tmp = dir.join("write.tmp");
            std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, dir.join(name))).map_err(|e| format!("{name}: {e}"))
        };
        if self.n == 0 {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            for f in ["report.txt", "seen.txt"] {
                let _ = std::fs::remove_file(dir.join(f));
            }
            put("briefing.txt", brief)?;
        }
        self.n += 1;
        let _ = std::fs::remove_file(&orders);
        put("report.txt", &format!("{}\n{report}", self.n))?;
        let start = Instant::now();
        while start.elapsed() < self.timeout {
            if let Ok(t) = std::fs::read_to_string(&orders)
                && t.trim_end().ends_with('}') {
                    let _ = std::fs::remove_file(&orders);
                    return Ok(t);
                }
            std::thread::sleep(Duration::from_millis(150));
        }
        Err(format!("агент не ответил за {} с", self.timeout.as_secs()))
    }
}
