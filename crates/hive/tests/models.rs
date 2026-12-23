//! Связь с моделями на поддельном сервере: настоящую модель тесты не зовут.
use hive::{Act, *};
use horde::Event;
use serde_json::{Value, json};
use sim::*;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use world::*;

const KEY: &str = "sk-test-0123456789";
const DT: f32 = 1.0 / 30.0;

/// Сервер, который отвечает заготовленным по очереди; None — принимает запрос и молчит. Возвращает адрес и запросы: заголовки и тело.
fn server(replies: Vec<Option<(u16, String)>>) -> (String, Receiver<(String, Value)>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("порт");
    let url = format!("http://{}", l.local_addr().expect("адрес"));
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut hold = vec![];
        for r in replies {
            let Ok((mut s, _)) = l.accept() else { return };
            let mut raw = vec![];
            let mut part = [0; 4096];
            let (head, body) = loop {
                let n = s.read(&mut part).expect("запрос читается");
                raw.extend_from_slice(&part[..n]);
                let text = String::from_utf8_lossy(&raw).into_owned();
                if let Some((h, b)) = text.split_once("\r\n\r\n") {
                    let h = h.to_lowercase();
                    let len: usize = h.lines().find_map(|l| l.strip_prefix("content-length: ")).and_then(|v| v.parse().ok()).expect("длина");
                    if b.len() >= len {
                        break (h, b.to_string());
                    }
                }
            };
            let _ = tx.send((head, serde_json::from_str(&body).expect("тело — JSON")));
            match r {
                Some((status, body)) => {
                    let _ = write!(s, "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
                }
                None => hold.push(s),
            }
        }
        // Молчащие соединения живут, пока жив тест.
        std::thread::sleep(Duration::from_secs(5));
    });
    (url, rx)
}

fn orders() -> String {
    json!({ "thought": "он в больнице", "notes": "помню", "orders": [{ "pack": 1, "act": "guard", "place": "M1", "floor": null }], "voice": "" }).to_string()
}
fn claude(text: &str, stop: &str) -> String {
    json!({
        "type": "message", "role": "assistant", "stop_reason": stop,
        "content": [{ "type": "thinking", "thinking": "", "signature": "x" }, { "type": "text", "text": text }],
        "usage": { "input_tokens": 2000, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 6000, "output_tokens": 1000 }
    })
    .to_string()
}
fn ask(url: &str) -> Answer {
    Claude::new(url, KEY, Duration::from_secs(1)).ask("правила", "донесение")
}
fn failure(a: Answer) -> String {
    a.text.expect_err("должна быть ошибка")
}

#[test]
fn claude_request_and_answer() {
    let (url, got) = server(vec![Some((200, claude(&orders(), "end_turn")))]);
    let a = ask(&url);
    let r = Reply::parse(&a.text.expect("ответ")).expect("ответ по схеме");
    assert_eq!(r.orders, vec![Ok(Order::new(0, Act::Guard, "M1"))]);
    // 2000 × 0,10 + 6000 × 0,01 + 1000 × 0,50 долларов за миллион.
    assert!((a.usage.usd - 0.00076).abs() < 1e-9, "{:?}", a.usage);
    assert_eq!((a.usage.input, a.usage.cached, a.usage.output), (8000, 6000, 1000));
    let (head, body) = got.recv().expect("запрос");
    assert!(head.starts_with("post /v1/messages ") && head.contains(&format!("x-api-key: {KEY}")) && head.contains("anthropic-version: 2026-10-21"), "{head}");
    assert_eq!(body["model"], "claude-haiku-5-5");
    assert_eq!(body["system"][0]["cache_control"]["type"], "ephemeral");
    assert_eq!(body["messages"], json!([{ "role": "user", "content": "донесение" }]));
    assert_eq!(body["output_config"]["format"], json!({ "type": "json_schema", "schema": schema() }));
    assert!(body.get("temperature").is_none() && !body.to_string().contains(KEY));
}

#[test]
fn claude_failures_are_named_and_the_key_stays_secret() {
    let error = |t: &str| json!({ "type": "error", "error": { "type": t, "message": format!("bad key {KEY}") } }).to_string();
    let (url, _got) = server(vec![
        Some((429, error("rate_limit_error"))),
        Some((500, error("api_error"))),
        Some((529, "<html>".into())),
        Some((401, error("authentication_error"))),
        Some((200, "не json".into())),
        Some((200, claude(&orders(), "max_tokens"))),
        Some((200, claude("", "refusal"))),
        None,
    ]);
    for want in ["слишком много запросов (429)", "сбой на сервере модели (500)", "перегружен (529)", "ключ не принят (401)", "не JSON", "оборван", "отказалась"] {
        let e = failure(ask(&url));
        assert!(e.contains(want) && !e.contains(KEY), "ждали «{want}», получили «{e}»");
    }
    let t = Instant::now();
    assert!(failure(ask(&url)).contains("не ответила вовремя"));
    assert!(t.elapsed() < Duration::from_secs(3), "молчание сервера держит дольше срока");
    // Оборванный ответ тоже оплачен.
    let (url, _got) = server(vec![Some((200, claude("", "max_tokens")))]);
    assert!(ask(&url).usage.usd > 0.0);
}

#[test]
fn garbage_text_is_not_a_reply() {
    assert!(Reply::parse("Я думаю, он в больнице").is_err());
    assert!(Reply::parse("{\"orders\": 5}").is_err());
    // Один плохой приказ не портит остальные.
    let r = Reply::parse(&json!({ "thought": "", "notes": "", "voice": "", "orders": [{ "pack": 1, "act": "fly", "place": "1", "floor": null }, { "pack": 2, "act": "Search", "place": "C4", "floor": 2 }] }).to_string()).expect("разбирается");
    assert!(r.orders[0].as_ref().is_err_and(|e| e.contains("fly")));
    assert_eq!(r.orders[1], Ok(Order { pack: 2, act: Act::Search, place: "C4".into(), floor: Some(2) }));
}

#[test]
fn local_model_through_openai_address() {
    let text = format!("<think>хм</think>\n{}", orders());
    let reply = json!({ "choices": [{ "finish_reason": "stop", "message": { "role": "assistant", "content": text } }], "usage": { "prompt_tokens": 900, "completion_tokens": 100 } }).to_string();
    let (url, got) = server(vec![Some((200, reply.clone())), Some((200, reply)), Some((500, "{}".into())), None]);
    // Первый адрес не отвечает, работает второй и дальше спрашивают сразу его.
    let dead = TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("свободный порт");
    let mut m = Local::new([format!("http://{dead}/v1").as_str(), format!("{url}/v1/").as_str()], "qwen3", Duration::from_secs(1));
    for _ in 0..2 {
        let a = m.ask("правила", "донесение");
        assert!(Reply::parse(&a.text.expect("ответ")).is_ok());
        assert_eq!((a.usage.input, a.usage.output, a.usage.usd), (900, 100, 0.0));
    }
    let (head, body) = got.recv().expect("запрос");
    assert!(head.starts_with("post /v1/chat/completions "), "{head}");
    assert_eq!((&body["model"], &body["messages"][0]["role"], &body["response_format"]["json_schema"]["schema"]), (&json!("qwen3"), &json!("system"), &schema()));
    assert!(failure(m.ask("", "")).contains("500"));
    assert!(failure(m.ask("", "")).contains("не ответила вовремя"));
}

/// Модель ищется сама: молчащие порты и модели для поиска по смыслу пропускаются.
#[test]
fn model_is_found_and_checked() {
    let l = TcpListener::bind("127.0.0.1:0").expect("порт");
    let port = l.local_addr().expect("адрес").port();
    let dead = TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("свободный порт").port();
    std::thread::spawn(move || {
        let (mut s, _) = l.accept().expect("запрос");
        let n = s.read(&mut [0; 4096]).expect("запрос читается");
        assert!(n > 0);
        let body = json!({ "data": [{ "id": "nomic-embed-text" }, { "id": "qwen3:14b" }] }).to_string();
        write!(s, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).expect("ответ");
    });
    assert_eq!(Local::find(&[dead, port]), Some((format!("http://127.0.0.1:{port}/v1"), "qwen3:14b".into())));
    assert_eq!(Local::find(&[dead]), None);

    let say = |t: &str| Some((200, json!({ "choices": [{ "finish_reason": "stop", "message": { "content": t } }] }).to_string()));
    let (url, _got) = server(vec![say(&orders()), say("Привет! Чем помочь?")]);
    assert!(Local::check(&url, "qwen3:14b", Duration::from_secs(3)).is_ok());
    assert!(Local::check(&url, "qwen3:14b", Duration::from_secs(3)).is_err());
}

/// Все места схемы, где Claude требует закрытый объект со всеми полями.
#[test]
fn schema_is_strict() {
    fn walk(v: &Value) {
        if v["type"] == "object" {
            let keys: Vec<&String> = v["properties"].as_object().expect("поля").keys().collect();
            let need = v["required"].as_array().expect("обязательные");
            assert_eq!(v["additionalProperties"], false);
            assert!(keys.len() == need.len() && keys.iter().all(|k| need.contains(&json!(k))));
        }
        match v {
            Value::Object(o) => o.values().for_each(walk),
            Value::Array(a) => a.iter().for_each(walk),
            _ => {}
        }
    }
    walk(&schema());
}

type Script = Box<dyn FnMut(&str) -> Result<String, String> + Send>;
/// Модель из функции; пишет донесения, которые получила.
struct Fake {
    seen: Arc<Mutex<Vec<String>>>,
    answer: Script,
}
impl Model for Fake {
    fn name(&self) -> &'static str {
        "подделка"
    }
    fn ask(&mut self, _: &str, report: &str) -> Answer {
        self.seen.lock().expect("журнал").push(report.into());
        let text = (self.answer)(report);
        Answer { text, usage: Usage { input: 10, cached: 0, output: 5, usd: 0.4 } }
    }
}
struct Match {
    g: Game,
    m: Mind,
    seen: Arc<Mutex<Vec<String>>>,
    /// Игровое время каждого отправленного донесения.
    sent: Vec<f32>,
}
impl Match {
    fn new(answer: impl FnMut(&str) -> Result<String, String> + Send + 'static) -> Self {
        let mut g = Game::new(4);
        g.players[0].p = [12.5, 40.0, 12.5];
        let seen = Arc::new(Mutex::new(vec![]));
        let mut m = Mind::with_model(&g, Box::new(Fake { seen: seen.clone(), answer: Box::new(answer) }));
        m.limit.usd = 100.0;
        Match { g, m, seen, sent: vec![] }
    }
    /// Игровые секунды без тел: здесь проверяется только расписание. noisy — срочное событие каждый кадр.
    fn run(&mut self, secs: f32, noisy: bool) {
        for _ in 0..(secs / DT) as usize {
            self.g.time += DT;
            if noisy {
                self.g.events.push(Event::Noise { what: "звон".into(), g: 0, at: [500, G + 1, 400], near: false, quiet: false, err: 5.0 });
            }
            let was = self.m.spend().requests;
            self.m.tick(&mut self.g);
            let now = self.m.spend().requests;
            assert!(now <= was + 1);
            if now > was {
                self.sent.push(self.g.time);
                // Модель отвечает в своём потоке; ждём её, чтобы время в тесте не зависело от машины.
                let t = Instant::now();
                while self.seen.lock().expect("журнал").len() < now as usize {
                    assert!(t.elapsed() < Duration::from_secs(5), "донесение не дошло");
                    std::thread::yield_now();
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

/// U-06: срочное сразу, но не чаще раза в 5 с; в тишине раз в 30–60 с.
#[test]
fn reports_follow_events() {
    let mut a = Match::new(|_| Ok(orders()));
    a.run(60.0, true);
    assert!(a.sent.len() >= 9 && a.sent.windows(2).all(|w| w[1] - w[0] >= 5.0), "{:?}", a.sent);
    let mut b = Match::new(|_| Ok(orders()));
    b.run(200.0, false);
    assert!(b.sent.len() >= 4 && b.sent.windows(2).all(|w| (29.9..60.0).contains(&(w[1] - w[0]))), "{:?}", b.sent);
    assert!(b.m.turns.0 >= 4 && b.m.turns.1 == 0, "модель отвечала, а решал встроенный разум");
}

/// U-06: пока модель думает, второе донесение не уходит.
#[test]
fn one_request_at_a_time() {
    let mut g = Game::new(4);
    let (tx, rx) = channel::<()>();
    let seen = Arc::new(Mutex::new(vec![]));
    let mut m = Mind::with_model(&g, Box::new(Fake { seen, answer: Box::new(move |_| rx.recv().map(|_| orders()).map_err(|e| e.to_string())) }));
    for _ in 0..600 {
        g.time += 0.1;
        g.events.push(Event::Silent { g: 0, at: [500, G + 1, 400], told: true });
        m.tick(&mut g);
    }
    assert_eq!(m.spend().requests, 1);
    tx.send(()).expect("модель ждёт");
}

/// U-08: отказ — решает встроенный разум; три подряд — модель проверяют редко; ответила — вернулась.
#[test]
fn builtin_takes_over_while_the_model_is_down() {
    let mut n = 0;
    let mut a = Match::new(move |_| {
        n += 1;
        if n <= 5 { Err("слишком много запросов (429)".into()) } else { Ok(orders()) }
    });
    a.run(1.0, true);
    assert_eq!((a.m.fails, a.m.author.as_str(), a.m.turns.0), (1, "встроенный разум", 0));
    assert!(!a.m.orders.is_empty() && a.m.error.contains("429"));
    a.run(300.0, true);
    assert!(a.sent[3] - a.sent[2] >= 59.0 && a.sent[4] - a.sent[3] >= 59.0, "после трёх отказов проверяют часто: {:?}", a.sent);
    assert!(a.m.turns.0 > 0 && a.m.fails == 0 && a.m.error.is_empty() && a.m.author == "подделка");
    let told = a.seen.lock().expect("журнал").last().cloned().expect("донесение");
    assert!(told.contains("ТВОИ ЗАМЕТКИ: помню"), "заметки модели потерялись: {told}");
}

/// U-07: причину отказа модель видит в следующем донесении.
#[test]
fn refused_order_comes_back_with_a_reason() {
    let bad = json!({ "thought": "", "notes": "", "voice": "", "orders": [{ "pack": 1, "act": "guard", "place": "M99", "floor": null }, { "pack": 999, "act": "go", "place": "C4", "floor": null }] }).to_string();
    let mut a = Match::new(move |_| Ok(bad.clone()));
    a.run(10.0, true);
    let told = a.seen.lock().expect("журнал")[1].clone();
    assert!(told.contains("такого моста нет") && told.contains("такой стаи нет"), "{told}");
}

/// U-12: лимит партии останавливает запросы, дальше решает встроенный разум.
#[test]
fn spending_stops_at_the_limit() {
    let mut a = Match::new(|_| Ok(orders()));
    a.m.limit.usd = 1.0;
    a.run(60.0, true);
    let s = a.m.spend();
    assert_eq!((s.requests, s.input, s.output), (3, 30, 15));
    assert!(a.m.error.contains("лимит") && a.m.turns.1 > 0 && a.m.author == "встроенный разум");
}

/// Донесение короткое: в запрос не уходит список всех зданий (U-09).
#[test]
fn brief_and_report_are_short() {
    let g = Game::new(4);
    let brief = briefing(&g.c, 1, false);
    let mut a = Match::new(|_| Ok(orders()));
    a.run(40.0, false);
    let report = a.seen.lock().expect("журнал").last().cloned().expect("донесение");
    println!("правила и карта {} знаков, донесение {}\n{report}", brief.chars().count(), report.chars().count());
    assert!(brief.chars().count() < 9000 && report.chars().count() < 9000);
}
