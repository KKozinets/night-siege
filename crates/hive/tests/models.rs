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

const KEY: &str = "sk-test-0123456789";
const DT: f32 = 1.0 / 30.0;

/// Сервер, который отвечает заготовленным по очереди; None — принимает запрос и молчит. Возвращает адрес и запросы: заголовки и тело.
fn server(replies: Vec<Option<(u16, String)>>) -> (String, Receiver<(String, Value)>) {
    slow_server(replies, Duration::ZERO)
}
/// То же, но думает перед каждым ответом.
fn slow_server(replies: Vec<Option<(u16, String)>>, think: Duration) -> (String, Receiver<(String, Value)>) {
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
                    std::thread::sleep(think);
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
        Answer { text, usage: Usage { input: 10, cached: 0, output: 5, usd: 0.4, more: 0 }, asked: vec![] }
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
                self.g.events.push(Event::Noise { what: "звон".into(), g: 0, at: [500, self.g.c.w.level(500, 400) + 1, 400], near: false, quiet: false, err: 5.0 });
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
        g.events.push(Event::Silent { g: 0, at: [500, g.c.w.level(500, 400) + 1, 400], told: true });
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

/// Стол справок настоящей партии.
fn desk() -> Desk {
    let mut g = Game::new(4);
    g.players[0].p = [12.5, 40.0, 12.5];
    let mut m = Mind::new(&g);
    m.tick(&mut g);
    let d = m.desk(&g);
    // План города готов заранее: сроки в тестах короткие, а машина бывает занята.
    assert!(d.answer("house", &json!({ "number": 1 })).is_ok());
    d
}
/// Claude спрашивает: раздумья и вопросы (имя, параметры).
fn claude_asks(calls: &[(&str, Value)]) -> String {
    let mut content = vec![json!({ "type": "thinking", "thinking": "", "signature": "подпись" })];
    content.extend(calls.iter().enumerate().map(|(i, (name, input))| json!({ "type": "tool_use", "id": format!("toolu_{i}"), "name": name, "input": input })));
    json!({ "type": "message", "role": "assistant", "stop_reason": "tool_use", "content": content, "usage": { "input_tokens": 1000, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 6000, "output_tokens": 100 } }).to_string()
}
fn local_asks(name: &str, args: Value) -> String {
    json!({ "choices": [{ "finish_reason": "tool_calls", "message": { "role": "assistant", "content": null, "tool_calls": [{ "id": "call_1", "type": "function", "function": { "name": name, "arguments": args.to_string() } }] } }], "usage": { "prompt_tokens": 500, "completion_tokens": 20 } }).to_string()
}
fn local_says(text: &str) -> String {
    json!({ "choices": [{ "finish_reason": "stop", "message": { "role": "assistant", "content": text } }], "usage": { "prompt_tokens": 900, "completion_tokens": 100 } }).to_string()
}

/// U-09: Claude спрашивает о городе, получает ответы и отдаёт приказы.
#[test]
fn claude_asks_before_the_orders() {
    let calls = [("house", json!({ "number": 12 })), ("house", json!({ "number": 99999 })), ("houses", json!({ "square": "C4" })), ("route", json!({ "from": "M1", "to": "C4" })), ("house", json!({ "number": 13 }))];
    let (url, got) = server(vec![Some((200, claude_asks(&calls))), Some((200, claude(&orders(), "end_turn")))]);
    let d = desk();
    let a = Claude::new(&url, KEY, Duration::from_secs(5)).talk("правила", "донесение", &d);
    assert!(Reply::parse(&a.text.expect("ответ")).is_ok());
    // Расход обоих запросов.
    assert_eq!((a.usage.input, a.usage.cached, a.usage.output, a.usage.more), (15000, 12000, 1100, 1));
    assert!((a.usage.usd - 0.00097).abs() < 1e-9, "{:?}", a.usage);
    assert_eq!(a.asked, ["здание 12", "здание 99999", "квадрат C4", "дорога M1 → C4"]);
    let (_, first) = got.recv().expect("запрос");
    let (_, second) = got.recv().expect("второй запрос");
    for t in first["tools"].as_array().expect("инструменты") {
        let s = &t["input_schema"];
        assert!(t["strict"] == true && s["additionalProperties"] == false && s["required"].as_array().map(Vec::len) == s["properties"].as_object().map(|p| p.len()), "{t}");
    }
    assert_eq!(first["tool_choice"]["type"], "auto");
    // Начало запроса то же самое, значит и кэш тот же.
    assert_eq!((&first["tools"], &first["system"], &first["output_config"]), (&second["tools"], &second["system"], &second["output_config"]));
    let m = second["messages"].as_array().expect("разговор");
    assert_eq!((m.len(), &m[0]), (3, &first["messages"][0]));
    // Слова модели возвращаются без правки, вместе с подписью раздумий.
    assert_eq!(m[1], json!({ "role": "assistant", "content": serde_json::from_str::<Value>(&claude_asks(&calls)).expect("json")["content"] }));
    let r = m[2]["content"].as_array().expect("ответы");
    assert_eq!(r.len(), calls.len());
    for (i, r) in r.iter().enumerate() {
        assert_eq!((&r["type"], &r["tool_use_id"]), (&json!("tool_result"), &json!(format!("toolu_{i}"))));
        assert_eq!(r["is_error"], json!(i == 1 || i == 4), "{r}");
    }
    assert!(r[0]["content"].as_str().is_some_and(|t| t.starts_with("Здание 12 ")) && r[4]["content"].as_str().is_some_and(|t| t.contains("не больше 4")));
}

/// Кругов вопросов два, дальше только приказы; кто спрашивает и тогда, остаётся без хода.
#[test]
fn questions_end() {
    let more = || Some((200, claude_asks(&[("house", json!({ "number": 12 }))])));
    let (url, got) = server(vec![more(), more(), Some((200, claude(&orders(), "end_turn"))), more(), more(), more()]);
    let d = desk();
    let mut m = Claude::new(&url, KEY, Duration::from_secs(5));
    let a = m.talk("правила", "донесение", &d);
    assert!(a.text.is_ok() && a.usage.more == 2);
    let choice: Vec<Value> = got.try_iter().map(|q| q.1["tool_choice"]["type"].clone()).collect();
    assert_eq!(choice, ["auto", "auto", "none"]);
    let a = m.talk("правила", "донесение", &d);
    assert!(a.text.is_err() && a.usage.more == 2, "{:?}", a.asked);
}

/// U-08: вопросы укладываются в тот же срок, а медленной модели спрашивать не дают.
#[test]
fn questions_stay_inside_the_time_limit() {
    let more = || Some((200, claude_asks(&[("house", json!({ "number": 12 }))])));
    let done = || Some((200, claude(&orders(), "end_turn")));
    let d = desk();
    let (url, got) = slow_server(vec![more(), done(), done()], Duration::from_millis(800));
    let mut m = Claude::new(&url, KEY, Duration::from_secs(2));
    // На второй круг и ответ после него времени уже нет.
    assert!(m.talk("правила", "донесение", &d).text.is_ok());
    // На вопрос и ответ хватает: по 0,8 с из двух.
    assert!(m.talk("правила", "донесение", &d).text.is_ok());
    let choice: Vec<Value> = got.try_iter().map(|q| q.1["tool_choice"]["type"].clone()).collect();
    assert_eq!(choice, ["auto", "none", "auto"]);
    // Замолчала посреди разговора: общий срок один на все запросы.
    let (url, _got) = slow_server(vec![more(), None], Duration::from_millis(400));
    let t = Instant::now();
    let a = Claude::new(&url, KEY, Duration::from_secs(1)).talk("правила", "донесение", &d);
    assert!(a.usage.usd > 0.0, "оплаченный вопрос не попал в расход");
    assert!(failure(a).contains("не ответила вовремя"));
    assert!(t.elapsed() < Duration::from_millis(1500), "разговор длился {:?}", t.elapsed());
}

/// U-12: вопросы идут в тот же лимит. Денег на второй запрос нет — вопросов тоже нет.
#[test]
fn questions_stay_inside_the_budget() {
    let more = || Some((200, claude_asks(&[("house", json!({ "number": 12 }))])));
    let done = || Some((200, claude(&orders(), "end_turn")));
    let mut d = desk();
    d.left = Limit { requests: 1, tokens: 1_000_000, usd: 1.0 };
    let (url, got) = server(vec![done(), done(), more(), done()]);
    let mut m = Claude::new(&url, KEY, Duration::from_secs(5));
    assert!(m.talk("правила", "донесение", &d).text.is_ok());
    // Прошлый ответ стоил 0,00076: на два таких не хватит.
    d.left = Limit { requests: 10, tokens: 1_000_000, usd: 0.001 };
    assert!(m.talk("правила", "донесение", &d).text.is_ok());
    let choice: Vec<Value> = got.try_iter().map(|q| q.1["tool_choice"]["type"].clone()).collect();
    assert_eq!(choice, ["none", "none"]);
    // Первый вопрос съел всё: второго запроса не будет.
    d.left.usd = 0.0001;
    let a = Claude::new(&url, KEY, Duration::from_secs(5)).talk("правила", "донесение", &d);
    assert!(a.usage.usd > 0.0 && a.usage.more == 0);
    assert!(failure(a).contains("лимит"));
    assert_eq!(got.try_iter().count(), 1);
}

/// Своя модель тоже спрашивает. Схема ответа уходит только с последним запросом: с ней серверы не дают вызвать инструмент.
#[test]
fn local_model_asks_too() {
    let fenced = format!("```json\n{}\n```", orders());
    let (url, got) = server(vec![Some((200, local_asks("house", json!({ "number": 12 })))), Some((200, local_says(&fenced)))]);
    let d = desk();
    let a = Local::new([url.as_str()], "qwen3", Duration::from_secs(5)).talk("правила", "донесение", &d);
    assert!(Reply::parse(&a.text.expect("ответ")).is_ok());
    assert_eq!((a.usage.input, a.usage.output, a.usage.more, a.asked.as_slice()), (1400, 120, 1, ["здание 12".to_string()].as_slice()));
    let first = got.recv().expect("запрос").1;
    assert!(first["tools"][0]["function"]["name"] == "houses" && first.get("response_format").is_none());
    let m = got.recv().expect("второй запрос").1["messages"].clone();
    assert_eq!((&m[2]["tool_calls"][0]["id"], &m[3]["role"], &m[3]["tool_call_id"]), (&json!("call_1"), &json!("tool"), &json!("call_1")));
    assert!(m[3]["content"].as_str().is_some_and(|t| t.starts_with("Здание 12 ")));
}

/// Модель или сервер без инструментов работают как раньше: одна заминка, дальше запрос со схемой и без вопросов.
#[test]
fn local_model_without_tools_works_as_before() {
    let d = desk();
    let refusal = json!({ "error": { "message": "model does not support tools" } }).to_string();
    for first in [(400, refusal.clone()), (500, refusal), (200, local_says("Думаю, он в больнице."))] {
        let good = || Some((200, local_says(&orders())));
        let (url, got) = server(vec![Some(first), good(), good()]);
        let mut m = Local::new([url.as_str()], "qwen3", Duration::from_secs(5));
        for _ in 0..2 {
            assert!(Reply::parse(&m.talk("правила", "донесение", &d).text.expect("ответ")).is_ok());
        }
        let all: Vec<Value> = got.try_iter().map(|q| q.1).collect();
        let tools: Vec<bool> = all.iter().map(|b| b.get("tools").is_some()).collect();
        assert_eq!(tools, [true, false, false]);
        for b in &all[1..] {
            assert_eq!(b["messages"], json!([{ "role": "system", "content": "правила" }, { "role": "user", "content": "донесение" }]));
            assert_eq!(b["response_format"]["json_schema"]["schema"], schema());
        }
    }
    // Сломался сам сервер, а не вопросы: когда он вернётся, спрашивать снова можно.
    let (url, got) = server(vec![Some((500, "{}".into())), Some((500, "{}".into())), Some((200, local_says(&orders())))]);
    let mut m = Local::new([url.as_str()], "qwen3", Duration::from_secs(5));
    assert!(m.talk("", "", &d).text.is_err() && m.talk("", "", &d).text.is_ok());
    assert!(got.try_iter().last().is_some_and(|q| q.1.get("tools").is_some()));
}

/// Модель, которая перед каждым ответом спрашивает.
struct Curious(Arc<Mutex<Vec<String>>>);
impl Model for Curious {
    fn name(&self) -> &'static str {
        "любопытная"
    }
    fn ask(&mut self, _: &str, _: &str) -> Answer {
        Ok(orders()).into()
    }
    fn talk(&mut self, _: &str, _: &str, desk: &Desk) -> Answer {
        self.0.lock().expect("журнал").push(desk.answer("house", &json!({ "number": 5 })).expect("ответ"));
        Answer { text: Ok(orders()), usage: Usage { more: 1, ..Usage::default() }, asked: vec!["здание 5".into()] }
    }
}

/// U-06: вопросы — тоже запросы, и с ними их не больше 600 в час даже в самой горячей погоне.
#[test]
fn questions_count_as_requests() {
    let seen = Arc::new(Mutex::new(vec![]));
    let mut g = Game::new(4);
    g.players[0].p = [12.5, 40.0, 12.5];
    let m = Mind::with_model(&g, Box::new(Curious(seen.clone())));
    let mut a = Match { g, m, seen, sent: vec![] };
    a.g.time = 1.0;
    let start = a.g.time;
    for _ in 0..1800 {
        a.g.time += DT;
        a.g.events.push(Event::Noise { what: "звон".into(), g: 0, at: [500, a.g.c.w.level(500, 400) + 1, 400], near: false, quiet: false, err: 5.0 });
        a.m.tick(&mut a.g);
        // Игра ждёт ответа, чтобы время в тесте не зависело от машины.
        let t = Instant::now();
        while a.m.waiting() {
            assert!(t.elapsed() < Duration::from_secs(10), "модель молчит");
            std::thread::sleep(Duration::from_millis(1));
            a.m.tick(&mut a.g);
        }
    }
    let n = a.m.spend().requests as f32;
    println!("запросов за минуту {n}, спросила {:?}", a.m.questions);
    assert!((6.0..=12.0).contains(&(n * 60.0 / (a.g.time - start))));
    assert_eq!(a.m.questions, ["здание 5"]);
    assert!(a.m.turns.0 > 0 && a.m.turns.1 == 0);
}
