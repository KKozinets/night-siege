//! Модели по HTTP: Claude через его API и любая другая через сервер, совместимый с OpenAI (Qwen и подобные на своём компьютере).
//! Каждый запрос самостоятельный: постоянная часть, одно донесение, ответ по схеме. Помнит модель только свои заметки.
use crate::link::{Answer, Model, Usage};
use crate::orders::schema;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use ureq::Agent;

/// Дольше ждать нет смысла: приказ устареет (U-08).
const TIMEOUT: Duration = Duration::from_secs(20);
/// Ответ больше этого точно не наш.
const BODY: u64 = 1 << 20;
/// Хватает на раздумья и три десятка приказов.
const MAX_TOKENS: u32 = 4096;

const CLAUDE_URL: &str = "https://api.anthropic.com";
const CLAUDE_MODEL: &str = "claude-haiku-5-5";
const CLAUDE_VERSION: &str = "2026-10-21";
/// Доллары за миллион токенов: вход, запись в кэш, чтение из кэша, выход. Для запросов до 100 тысяч токенов, наши в десять раз меньше.
const CLAUDE_PRICE: [f64; 4] = [0.10, 0.125, 0.01, 0.50];

/// Ключ доступа. Не печатается ни в журнал, ни в отладочный вывод.
struct Key(String);
impl Key {
    /// Убрать ключ из чужого текста, если сервер вернул его в сообщении об ошибке.
    fn hide(&self, text: &str) -> String {
        if self.0.is_empty() { text.into() } else { text.replace(&self.0, "***") }
    }
}

/// Claude Haiku через API.
pub struct Claude {
    url: String,
    key: Key,
    agent: Agent,
    timeout: Duration,
}

impl Claude {
    /// Ключ берётся только из переменной окружения ANTHROPIC_API_KEY.
    pub fn from_env() -> Result<Self, String> {
        let key = std::env::var("ANTHROPIC_API_KEY").unwrap_or_default();
        if key.trim().is_empty() {
            return Err("нет ключа: задайте переменную окружения ANTHROPIC_API_KEY".into());
        }
        Ok(Self::new(CLAUDE_URL, key.trim(), TIMEOUT))
    }
    /// Другой адрес нужен для проверок и посредников.
    pub fn new(url: &str, key: &str, timeout: Duration) -> Self {
        Claude { url: url.trim_end_matches('/').into(), key: Key(key.into()), agent: agent(timeout, url), timeout }
    }

    fn body(brief: &str, report: &str) -> Value {
        json!({
            "model": CLAUDE_MODEL,
            "max_tokens": MAX_TOKENS,
            "system": [{ "type": "text", "text": brief, "cache_control": { "type": "ephemeral" } }],
            "messages": [{ "role": "user", "content": report }],
            "output_config": { "effort": "low", "format": { "type": "json_schema", "schema": schema() } }
        })
    }

    fn read(v: &Value) -> Result<String, String> {
        match v["stop_reason"].as_str() {
            Some("end_turn") => {}
            Some("max_tokens") => return Err("ответ не поместился и оборван".into()),
            Some("refusal") => return Err("модель отказалась отвечать".into()),
            s => return Err(format!("ответ закончился необычно: {}", s.unwrap_or("причина не указана"))),
        }
        // Перед ответом бывают блоки раздумий.
        let text = v["content"].as_array().and_then(|b| b.iter().rev().find(|b| b["type"] == "text"));
        text.and_then(|b| b["text"].as_str()).map(str::to_string).ok_or("в ответе нет текста".into())
    }
}

impl Model for Claude {
    fn name(&self) -> &'static str {
        "Claude Haiku"
    }
    fn timeout(&self) -> Duration {
        self.timeout
    }
    fn ask(&mut self, brief: &str, report: &str) -> Answer {
        let head = [("x-api-key", self.key.0.as_str()), ("anthropic-version", CLAUDE_VERSION)];
        match post(&self.agent, &format!("{}/v1/messages", self.url), &head, &Self::body(brief, report)) {
            Ok(v) => {
                let n = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
                let (input, written, read, output) = (n("input_tokens"), n("cache_creation_input_tokens"), n("cache_read_input_tokens"), n("output_tokens"));
                let usd = [input, written, read, output].iter().zip(CLAUDE_PRICE).map(|(n, p)| *n as f64 * p / 1e6).sum();
                Answer { text: Self::read(&v), usage: Usage { input: input + written + read, cached: read, output, usd } }
            }
            Err(e) => Err(self.key.hide(&e.text)).into(),
        }
    }
}

/// Модель за адресом, совместимым с OpenAI: llama.cpp, vLLM, LM Studio, Ollama и другие.
pub struct Local {
    /// Адреса до /chat/completions, например http://127.0.0.1:8099/v1. Работает первый, который ответил.
    urls: Vec<String>,
    model: String,
    agents: Vec<Agent>,
    timeout: Duration,
}

impl Local {
    /// Адреса из HIVE_MODEL_URL через запятую и имя модели из HIVE_MODEL; без них Qwen на обычных портах этого компьютера.
    pub fn from_env() -> Self {
        let get = |k: &str, d: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty()).unwrap_or(d.into());
        let urls = get("HIVE_MODEL_URL", "http://127.0.0.1:8099/v1,http://127.0.0.1:8003/v1");
        Self::new(urls.split(','), &get("HIVE_MODEL", "qwen"), TIMEOUT)
    }
    pub fn new<'a>(urls: impl IntoIterator<Item = &'a str>, model: &str, timeout: Duration) -> Self {
        let urls: Vec<String> = urls.into_iter().map(|u| u.trim().trim_end_matches('/').to_string()).collect();
        let agents = urls.iter().map(|u| agent(timeout, u)).collect();
        Local { urls, model: model.into(), agents, timeout }
    }

    fn body(&self, brief: &str, report: &str) -> Value {
        json!({
            "model": self.model,
            "max_tokens": MAX_TOKENS,
            "messages": [{ "role": "system", "content": brief }, { "role": "user", "content": report }],
            "response_format": { "type": "json_schema", "json_schema": { "name": "orders", "strict": true, "schema": schema() } },
            // Долгие раздумья не укладываются в срок. Серверы, которые этого не понимают, поле пропускают.
            "chat_template_kwargs": { "enable_thinking": false }
        })
    }

    fn read(v: &Value) -> Result<String, String> {
        let c = &v["choices"][0];
        if c["finish_reason"] == "length" {
            return Err("ответ не поместился и оборван".into());
        }
        let text = c["message"]["content"].as_str().ok_or("в ответе нет текста")?;
        // Некоторые серверы оставляют раздумья в тексте.
        Ok(text.rsplit_once("</think>").map_or(text, |t| t.1).trim().to_string())
    }
}

impl Model for Local {
    fn name(&self) -> &'static str {
        "локальная модель"
    }
    fn timeout(&self) -> Duration {
        self.timeout
    }
    fn ask(&mut self, brief: &str, report: &str) -> Answer {
        let (body, start) = (self.body(brief, report), Instant::now());
        let mut why = String::from("не задан адрес модели");
        for i in 0..self.urls.len() {
            match post(&self.agents[i], &format!("{}/chat/completions", self.urls[i]), &[], &body) {
                Ok(v) => {
                    // Дальше спрашиваем сразу того, кто ответил.
                    self.urls.swap(0, i);
                    self.agents.swap(0, i);
                    let n = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
                    return Answer { text: Self::read(&v), usage: Usage { input: n("prompt_tokens"), cached: v["usage"]["prompt_tokens_details"]["cached_tokens"].as_u64().unwrap_or(0), output: n("completion_tokens"), usd: 0.0 } };
                }
                Err(e) => {
                    why = e.text;
                    // Сервер есть, но ответил ошибкой или молчал весь срок: другой адрес не поможет.
                    if e.reached || start.elapsed() >= self.timeout {
                        break;
                    }
                }
            }
        }
        Err(why).into()
    }
}

/// Почему запрос не удался. reached — сервер принял соединение.
struct Fail {
    text: String,
    reached: bool,
}

fn agent(timeout: Duration, url: &str) -> Agent {
    let mut c = Agent::config_builder().timeout_global(Some(timeout)).timeout_connect(Some(timeout / 4)).http_status_as_error(false).max_redirects(0).user_agent("night-siege");
    // Свой сервер на этом компьютере или в домашней сети: посредник для выхода в интернет к нему не пропустит.
    if url.starts_with("http://") {
        c = c.proxy(None);
    }
    c.build().new_agent()
}

fn post(agent: &Agent, url: &str, head: &[(&str, &str)], body: &Value) -> Result<Value, Fail> {
    let fail = |text: String, reached| Fail { text, reached };
    let mut r = agent.post(url).header("content-type", "application/json");
    for (k, v) in head {
        r = r.header(*k, *v);
    }
    let mut r = r.send(body.to_string()).map_err(|e| {
        let reached = !matches!(e, ureq::Error::Io(_) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Timeout(ureq::Timeout::Connect | ureq::Timeout::Resolve));
        fail(reason(&e), reached)
    })?;
    let status = r.status().as_u16();
    let text = r.body_mut().with_config().limit(BODY).read_to_string().map_err(|e| fail(reason(&e), true))?;
    let v: Option<Value> = serde_json::from_str(&text).ok();
    if status != 200 {
        let why = match status {
            401 | 403 => "ключ не принят",
            404 => "нет такой модели или адреса",
            429 => "слишком много запросов",
            529 => "сервер модели перегружен",
            500.. => "сбой на сервере модели",
            _ => "сервер не принял запрос",
        };
        let more = v.as_ref().and_then(|v| v["error"]["message"].as_str()).map(|m| format!(": {}", m.chars().take(200).collect::<String>())).unwrap_or_default();
        return Err(fail(format!("{why} ({status}){more}"), true));
    }
    v.ok_or_else(|| fail("сервер ответил не JSON".into(), true))
}

fn reason(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "модель не ответила вовремя".into(),
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => "нет связи с сервером модели".into(),
        ureq::Error::Io(e) => format!("нет связи с сервером модели: {e}"),
        e => format!("запрос не удался: {e}"),
    }
}
