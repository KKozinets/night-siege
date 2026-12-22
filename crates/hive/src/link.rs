//! Связь с ИИ-агентом: локальный сервер с API OpenAI (Qwen) или обмен файлами (Claude Code).
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::time::{Duration, Instant};


pub(crate) fn qwen(ports: &[u16], brief: &str, talk: &mut Vec<Value>, report: &str) -> Result<String, String> {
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
    let mut s = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(400)).map_err(|e| format!("нет связи: {e}"))?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(180)));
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

pub(crate) fn files(d: &std::path::Path, n: u32, report: &str, timeout: Duration) -> Result<String, String> {
    let f = d.join("orders.json");
    let _ = std::fs::remove_file(&f);
    let tmp = d.join("report.tmp");
    std::fs::write(&tmp, format!("{n}\n{report}")).and_then(|_| std::fs::rename(&tmp, d.join("report.txt"))).map_err(|e| e.to_string())?;
    let start = Instant::now();
    while start.elapsed() < timeout {
        if let Ok(t) = std::fs::read_to_string(&f) {
            if t.trim_end().ends_with('}') {
                let _ = std::fs::remove_file(&f);
                return Ok(t);
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Err(format!("агент не ответил за {} с", timeout.as_secs()))
}
