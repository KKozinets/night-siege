//! Модели по HTTP: Claude через его API и любая другая через сервер, совместимый с OpenAI (Qwen и подобные на своём компьютере).
//! Каждый разговор самостоятельный: постоянная часть, одно донесение, при нужде вопросы о городе, ответ по схеме.
//! Помнит модель только свои заметки.
use crate::asks::{Desk, Habit, Talk, tools};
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
    habit: Habit,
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
        Claude { url: url.trim_end_matches('/').into(), key: Key(key.into()), agent: agent(timeout, url), timeout, habit: Habit::default() }
    }

    /// ask — None, если вопросов в разговоре нет совсем, иначе можно ли спрашивать сейчас. Список инструментов стоит в запросе
    /// и тогда, когда спрашивать поздно: без него пропал бы кэш брифа.
    fn body(brief: &str, messages: &[Value], ask: Option<bool>) -> Value {
        let mut b = json!({
            "model": CLAUDE_MODEL,
            "max_tokens": MAX_TOKENS,
            "system": [{ "type": "text", "text": brief, "cache_control": { "type": "ephemeral" } }],
            "messages": messages,
            "output_config": { "effort": "low", "format": { "type": "json_schema", "schema": schema() } }
        });
        if let Some(ask) = ask {
            b["tools"] = tools().into_iter().map(|(name, about, args)| json!({ "name": name, "description": about, "strict": true, "input_schema": args })).collect();
            b["tool_choice"] = json!({ "type": if ask { "auto" } else { "none" } });
        }
        b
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
        self.run(brief, report, None)
    }
    fn talk(&mut self, brief: &str, report: &str, desk: &Desk) -> Answer {
        self.run(brief, report, Some(desk))
    }
}
impl Claude {
    fn run(&mut self, brief: &str, report: &str, desk: Option<&Desk>) -> Answer {
        let mut habit = self.habit;
        let mut talk = Talk::new(desk, &mut habit, self.timeout);
        let text = self.turns(brief, report, &mut talk).map_err(|e| self.key.hide(&e));
        let answer = Answer { text, usage: talk.used, asked: talk.asked };
        self.habit = habit;
        answer
    }
    fn turns(&self, brief: &str, report: &str, talk: &mut Talk) -> Result<String, String> {
        let head = [("x-api-key", self.key.0.as_str()), ("anthropic-version", CLAUDE_VERSION)];
        let mut messages = vec![json!({ "role": "user", "content": report })];
        loop {
            let (left, start) = (talk.time()?, Instant::now());
            let ask = talk.may_ask();
            if ask {
                talk.prepare();
            }
            let body = Self::body(brief, &messages, talk.desk.map(|_| ask));
            let r = post(&self.agent, &format!("{}/v1/messages", self.url), &head, &body, left);
            talk.spent(start.elapsed(), r.as_ref().ok().map(Self::usage));
            let mut v = r.map_err(|e| e.text)?;
            if v["stop_reason"] != "tool_use" || !ask {
                return Self::read(&v);
            }
            // Ответ возвращается слово в слово, с раздумьями: иначе сервер его не примет.
            let said = v["content"].take();
            let calls: Vec<&Value> = said.as_array().into_iter().flatten().filter(|b| b["type"] == "tool_use").collect();
            if calls.is_empty() {
                return Err("модель хотела спросить, но не спросила".into());
            }
            let asks: Vec<(String, Value)> = calls.iter().map(|c| (c["name"].as_str().unwrap_or_default().into(), c["input"].clone())).collect();
            let results: Vec<Value> = calls
                .iter()
                .zip(talk.answer(&asks))
                .map(|(c, a)| {
                    let bad = a.is_err();
                    json!({ "type": "tool_result", "tool_use_id": c["id"], "content": a.unwrap_or_else(|e| e), "is_error": bad })
                })
                .collect();
            messages.push(json!({ "role": "assistant", "content": said }));
            messages.push(json!({ "role": "user", "content": results }));
        }
    }
    fn usage(v: &Value) -> Usage {
        let n = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
        let (input, written, read, output) = (n("input_tokens"), n("cache_creation_input_tokens"), n("cache_read_input_tokens"), n("output_tokens"));
        let usd = [input, written, read, output].iter().zip(CLAUDE_PRICE).map(|(n, p)| *n as f64 * p / 1e6).sum();
        Usage { input: input + written + read, cached: read, output, usd, more: 0 }
    }
}

/// Модель за адресом, совместимым с OpenAI: llama.cpp, vLLM, LM Studio, Ollama и другие.
pub struct Local {
    /// Адреса до /chat/completions, например http://127.0.0.1:8099/v1. Работает первый, который ответил.
    urls: Vec<String>,
    model: String,
    agents: Vec<Agent>,
    timeout: Duration,
    habit: Habit,
    /// Умеет ли модель спрашивать. Пока не ошиблась, считаем, что да.
    curious: bool,
}

/// Где обычно слушают LM Studio, Ollama, llama.cpp и серверы вроде vLLM.
pub const PORTS: [u16; 5] = [1234, 11434, 8080, 8099, 8003];

impl Local {
    /// Первая модель, которую назвал сервер на этом компьютере: адрес и имя.
    pub fn find(ports: &[u16]) -> Option<(String, String)> {
        std::thread::scope(|s| {
            let asks: Vec<_> = ports.iter().map(|p| s.spawn(move || Self::list(&format!("http://127.0.0.1:{p}/v1")))).collect();
            asks.into_iter().filter_map(|a| a.join().ok().flatten()).next()
        })
    }
    fn list(url: &str) -> Option<(String, String)> {
        let mut r = agent(Duration::from_secs(3), url).get(format!("{url}/models")).call().ok()?;
        let v: Value = serde_json::from_str(&r.body_mut().with_config().limit(BODY).read_to_string().ok()?).ok()?;
        // Модели для поиска по смыслу тоже стоят в списке, но разговаривать не умеют.
        let name = v["data"].as_array()?.iter().filter_map(|m| m["id"].as_str()).find(|n| !n.contains("embed"))?;
        Some((url.into(), name.into()))
    }
    /// Пробный приказ. Сколько секунд модель думала или почему она не годится.
    pub fn check(url: &str, model: &str, wait: Duration) -> Result<f32, String> {
        let start = Instant::now();
        let brief = "Ты командуешь зомби в игре. Ответь одним объектом JSON по схеме. Если приказывать нечего, список приказов пустой.";
        let text = Self::new([url], model, wait).ask(brief, "Стая 1 стоит у моста, 12 тел. Человека никто не видел.").text?;
        crate::Reply::parse(&text)?;
        Ok(start.elapsed().as_secs_f32())
    }
    /// Адреса из HIVE_MODEL_URL через запятую и имя модели из HIVE_MODEL; без них Qwen на обычных портах этого компьютера.
    pub fn from_env() -> Self {
        let get = |k: &str, d: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty()).unwrap_or(d.into());
        let urls = get("HIVE_MODEL_URL", "http://127.0.0.1:8099/v1,http://127.0.0.1:8003/v1");
        Self::new(urls.split(','), &get("HIVE_MODEL", "qwen"), TIMEOUT)
    }
    pub fn new<'a>(urls: impl IntoIterator<Item = &'a str>, model: &str, timeout: Duration) -> Self {
        let urls: Vec<String> = urls.into_iter().map(|u| u.trim().trim_end_matches('/').to_string()).collect();
        let agents = urls.iter().map(|u| agent(timeout, u)).collect();
        Local { urls, model: model.into(), agents, timeout, habit: Habit::default(), curious: true }
    }

    fn body(&self, messages: &[Value], ask: bool) -> Value {
        let mut b = json!({
            "model": self.model,
            "max_tokens": MAX_TOKENS,
            "messages": messages,
            // Долгие раздумья не укладываются в срок. Серверы, которые этого не понимают, поле пропускают.
            "chat_template_kwargs": { "enable_thinking": false }
        });
        if ask {
            b["tools"] = tools().into_iter().map(|(name, about, args)| json!({ "type": "function", "function": { "name": name, "description": about, "parameters": args } })).collect();
        } else {
            b["response_format"] = json!({ "type": "json_schema", "json_schema": { "name": "orders", "strict": true, "schema": schema() } });
        }
        b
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
        self.run(brief, report, None)
    }
    fn talk(&mut self, brief: &str, report: &str, desk: &Desk) -> Answer {
        let desk = self.curious.then_some(desk);
        self.run(brief, report, desk)
    }
}
impl Local {
    fn run(&mut self, brief: &str, report: &str, desk: Option<&Desk>) -> Answer {
        let mut habit = self.habit;
        let mut talk = Talk::new(desk, &mut habit, self.timeout);
        let text = self.turns(brief, report, &mut talk);
        let answer = Answer { text, usage: talk.used, asked: talk.asked };
        self.habit = habit;
        answer
    }
    /// Пока спрашивать можно, схема ответа не посылается: многие серверы по ней запрещают модели всё, кроме самого ответа.
    /// Не умеет модель или сервер спрашивать — дальше разговор идёт по схеме и без вопросов, как с любой другой.
    fn turns(&mut self, brief: &str, report: &str, talk: &mut Talk) -> Result<String, String> {
        let first = vec![json!({ "role": "system", "content": brief }), json!({ "role": "user", "content": report })];
        let mut messages = first.clone();
        // Сервер отказал запросу с вопросами. Если откажет и без них, дело не в вопросах.
        let mut doubt = false;
        loop {
            let (left, start) = (talk.time()?, Instant::now());
            let ask = self.curious && talk.may_ask();
            if ask {
                talk.prepare();
            }
            let r = self.send(&self.body(&messages, ask), left);
            talk.spent(start.elapsed(), r.as_ref().ok().map(Self::usage));
            let v = match r {
                Ok(v) => v,
                Err(e) => {
                    if ask && matches!(e.status, 400 | 422 | 500 | 501) {
                        (self.curious, doubt) = (false, true);
                        messages = first.clone();
                        continue;
                    }
                    // Молчала весь срок: с вопросами она не успевает.
                    let slow = ask && e.reached && e.status == 0;
                    self.curious = doubt || self.curious && !slow;
                    return Err(e.text);
                }
            };
            let said = &v["choices"][0]["message"];
            let calls: Vec<&Value> = said["tool_calls"].as_array().into_iter().flatten().collect();
            if !ask || calls.is_empty() {
                let text = Self::read(&v);
                if !ask {
                    return text;
                }
                if let Some(t) = text.ok().and_then(|t| bare(&t)) {
                    return Ok(t);
                }
                // Без схемы ответ не вышел.
                self.curious = false;
                continue;
            }
            let asks: Vec<(String, Value)> = calls
                .iter()
                .map(|c| {
                    let args = &c["function"]["arguments"];
                    let args = args.as_str().and_then(|a| serde_json::from_str(a).ok()).unwrap_or(args.clone());
                    (c["function"]["name"].as_str().unwrap_or_default().into(), args)
                })
                .collect();
            messages.push(json!({ "role": "assistant", "content": said["content"].as_str().unwrap_or_default(), "tool_calls": calls }));
            let answers = talk.answer(&asks);
            messages.extend(calls.iter().zip(answers).map(|(c, a)| json!({ "role": "tool", "tool_call_id": c["id"], "content": a.unwrap_or_else(|e| format!("Ошибка: {e}")) })));
        }
    }
    /// Первый адрес, который ответил. Дальше спрашиваем сразу его.
    fn send(&mut self, body: &Value, left: Duration) -> Result<Value, Fail> {
        let start = Instant::now();
        let mut why = Fail { text: "не задан адрес модели".into(), reached: false, status: 0 };
        for i in 0..self.urls.len() {
            let Some(left) = left.checked_sub(start.elapsed()).filter(|t| !t.is_zero()) else { break };
            match post(&self.agents[i], &format!("{}/chat/completions", self.urls[i]), &[], body, left) {
                Ok(v) => {
                    self.urls.swap(0, i);
                    self.agents.swap(0, i);
                    return Ok(v);
                }
                Err(e) => {
                    why = e;
                    // Сервер есть, но ответил ошибкой или молчал весь срок: другой адрес не поможет.
                    if why.reached {
                        break;
                    }
                }
            }
        }
        Err(why)
    }
    fn usage(v: &Value) -> Usage {
        let n = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
        Usage { input: n("prompt_tokens"), cached: v["usage"]["prompt_tokens_details"]["cached_tokens"].as_u64().unwrap_or(0), output: n("completion_tokens"), usd: 0.0, more: 0 }
    }
}

/// Приказы из ответа, который писали без схемы: модель любит обернуть JSON в кавычки кода. None — это не приказы.
fn bare(text: &str) -> Option<String> {
    let t = text.trim();
    let t = t.strip_prefix("```").and_then(|t| t.strip_suffix("```")).map_or(t, |t| t.strip_prefix("json").unwrap_or(t)).trim();
    crate::Reply::parse(t).ok().map(|_| t.into())
}

/// Почему запрос не удался. reached — сервер принял соединение.
struct Fail {
    text: String,
    reached: bool,
    /// Код ответа; 0, если ответа не было.
    status: u16,
}

fn agent(timeout: Duration, url: &str) -> Agent {
    let mut c = Agent::config_builder().timeout_global(Some(timeout)).timeout_connect(Some(timeout / 4)).http_status_as_error(false).max_redirects(0).user_agent("night-siege");
    // Свой сервер на этом компьютере или в домашней сети: посредник для выхода в интернет к нему не пропустит.
    if url.starts_with("http://") {
        c = c.proxy(None);
    }
    c.build().new_agent()
}

fn post(agent: &Agent, url: &str, head: &[(&str, &str)], body: &Value, left: Duration) -> Result<Value, Fail> {
    let fail = |text: String, reached| Fail { text, reached, status: 0 };
    let mut r = agent.post(url).header("content-type", "application/json");
    for (k, v) in head {
        r = r.header(*k, *v);
    }
    // На весь разговор один срок, этому запросу достаётся остаток.
    let mut r = r.config().timeout_global(Some(left)).timeout_connect(Some(left / 4)).build().send(body.to_string()).map_err(|e| {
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
        return Err(Fail { text: format!("{why} ({status}){more}"), reached: true, status });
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
