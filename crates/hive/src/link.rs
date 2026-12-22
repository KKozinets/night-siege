//! Связь с моделью: общий интерфейс `Model` и поток, в котором она думает, пока игра идёт дальше.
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
    fn ask(&mut self, brief: &str, report: &str) -> Result<String, String>;
}

/// Модель в своём потоке. Одновременно не больше одного запроса.
pub(crate) struct Line {
    pub name: &'static str,
    timeout: Duration,
    ask: Sender<(u32, String)>,
    got: Receiver<(u32, Result<String, String>)>,
    n: u32,
    wait: Option<(u32, Instant)>,
}

impl Line {
    pub fn new(mut model: Box<dyn Model>, brief: String) -> Self {
        let (ask, rx) = channel::<(u32, String)>();
        let (tx, got) = channel();
        let (name, timeout) = (model.name(), model.timeout());
        std::thread::spawn(move || {
            while let Ok((n, report)) = rx.recv() {
                if tx.send((n, model.ask(&brief, &report))).is_err() {
                    return;
                }
            }
        });
        Line { name, timeout, ask, got, n: 0, wait: None }
    }
    pub fn waiting(&self) -> bool {
        self.wait.is_some()
    }
    pub fn send(&mut self, report: String) {
        self.n += 1;
        self.wait = Some((self.n, Instant::now()));
        // Поток жив, пока жив Line. Если модель в нём упала, это заметит poll.
        let _ = self.ask.send((self.n, report));
    }
    /// Ответ на последнее донесение, отказ или молчание дольше срока. Ответы на отменённые донесения выбрасываются.
    pub fn poll(&mut self) -> Option<Result<String, String>> {
        let (n, since) = self.wait?;
        loop {
            match self.got.try_recv() {
                Ok((k, r)) if k == n => {
                    self.wait = None;
                    return Some(r);
                }
                Ok(_) => {}
                Err(TryRecvError::Disconnected) => {
                    self.wait = None;
                    return Some(Err("связь с моделью оборвалась".into()));
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        // Секунда сверху: обычно модель сама вернёт более понятную причину.
        if since.elapsed() > self.timeout + Duration::from_secs(1) {
            self.wait = None;
            return Some(Err(format!("модель не ответила за {} с", self.timeout.as_secs())));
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
    fn ask(&mut self, brief: &str, report: &str) -> Result<String, String> {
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
