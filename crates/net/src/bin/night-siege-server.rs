//! Сервер партии без графики: лобби видно всем в локальной сети, создатель — первый вошедший.
//! night-siege-server [--name название] [--port порт] [--seed сид] [--data папка с data/*.ron]
use net::{Hosting, Server};
use sim::Rules;
use std::io::BufRead;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

fn hosting() -> Result<Hosting, String> {
    let mut s = Hosting { name: "Сервер Night Siege".into(), ..Default::default() };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let v = args.next().ok_or(format!("после {a} нужно значение"))?;
        let bad = |_| format!("{a}: {v} — не число");
        match a.as_str() {
            "--name" => s.name = v,
            "--port" => s.port = Some(v.parse().map_err(bad)?),
            "--seed" => (s.setup.seed, s.same_city) = (v.parse().map_err(bad)?, true),
            "--data" => s.rules = Rules::load(v.as_ref())?,
            _ => return Err(format!("неизвестный ключ {a}. Есть --name, --port, --seed, --data")),
        }
    }
    Ok(s)
}

fn main() -> Result<(), String> {
    let s = hosting()?;
    println!("Лобби «{}»", s.name);
    let server = Server::start(s).map_err(|e| format!("сервер не запустился: {e}"))?;
    println!("Порт UDP {}. Напишите «стоп», чтобы закончить.", server.port());
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                return;
            }
        }
        // Ввод закрыт (запуск без окна): сервер работает, пока его не завершат.
        loop {
            std::thread::park();
        }
    });
    let mut shown = String::new();
    while server.alive() {
        match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(l) if ["стоп", "stop"].contains(&l.trim()) => return Ok(()),
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        let s = server.stats();
        let line = if !s.playing {
            format!("в лобби, игроков {}", s.players)
        } else if s.ticks % 300 < 30 {
            format!("партия {} с, игроков {}, тик в среднем {:.2} мс, худший {:.1} мс", s.ticks / net::HZ, s.players, s.tick_avg.as_secs_f32() * 1e3, s.tick_max.as_secs_f32() * 1e3)
        } else {
            continue;
        };
        if line != shown {
            println!("{line}");
            shown = line;
        }
    }
    Err("сервер упал, причина выше".into())
}
