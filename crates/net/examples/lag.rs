//! Как партия выглядит у гостя: что показывает задержка, сколько ввод ждёт ответа, замирают ли чужие движения.
//! lag <секунд> — три связи (провод, Wi-Fi, плохой Wi-Fi), в каждой гости со 144, 60 и 30 кадрами в секунду.
//! Перед ними по серверу ходит тело с постоянной скоростью: всё, что на экране идёт не так, добавила сеть.
use net::*;
use sim::{Input, Rules};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};
use world::{Rng, V3, dist};

const SPEED: f32 = 4.0;

/// Связь, которая иногда замирает и потом отдаёт накопленное разом: так ведёт себя Wi-Fi, когда карта ищет сети или эфир занят.
/// Стоит между гостем и сервером отдельным потоком: кадры гостя на неё не влияют. Возвращает адрес, куда гостю стучаться.
fn gusty(server: SocketAddr, seed: u64, lag: f32, jitter: f32, hush: f32) -> SocketAddr {
    let bind = || UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("порт");
    let (near, far) = (bind(), bind());
    let at = near.local_addr().expect("адрес");
    for s in [&near, &far] {
        s.set_nonblocking(true).expect("сокет");
    }
    std::thread::spawn(move || {
        let (mut r, mut until, mut next) = (Rng::new(seed), Instant::now(), Instant::now());
        let (mut guest, mut air, mut buf) = (None, Vec::<(Instant, bool, Vec<u8>)>::new(), [0; 2048]);
        loop {
            let now = Instant::now();
            if hush > 0.0 && now > next {
                until = now + Duration::from_secs_f32(hush * (0.3 + 0.7 * r.f()));
                next = now + Duration::from_secs_f32(1.0 + 2.0 * r.f());
            }
            for (sock, up) in [(&near, true), (&far, false)] {
                while let Ok((n, from)) = sock.recv_from(&mut buf) {
                    if up {
                        guest = Some(from);
                    }
                    air.push((now.max(until) + Duration::from_secs_f32(lag + jitter * r.f()), up, buf[..n].to_vec()));
                }
            }
            while let Some(k) = air.iter().position(|p| p.0 <= now) {
                let (_, up, b) = air.remove(k);
                _ = if up { far.send_to(&b, server) } else { near.send_to(&b, guest.expect("гость писал первым")) };
            }
            std::thread::sleep(Duration::from_micros(500));
        }
    });
    at
}

/// Тело ходит туда и обратно перед первым игроком.
fn mind() -> MakeMind {
    Box::new(|g| {
        let me = g.players[0].p;
        let mut n = 0u32;
        Box::new(move |g| {
            g.events.clear();
            g.horde.bodies.truncate(1);
            for p in &mut g.players {
                p.hp = 100.0;
            }
            let Some(b) = g.horde.bodies.first_mut() else { return };
            n += 1;
            let x = (n as f32 * DT * SPEED) % 24.0;
            (b.hp, b.stun, b.hit, b.mode) = (1e6, 0.0, 0.0, sim::Mode::Duty);
            b.p = [me[0] + if x < 12.0 { x - 6.0 } else { 18.0 - x }, me[1], me[2] - 10.0];
        })
    })
}

fn play(mut c: Client, fps: f32, secs: f32) -> String {
    let frame = Duration::from_secs_f32(1.0 / fps);
    let (mut last, mut began) = (Instant::now(), None::<Instant>);
    let (mut was, mut frozen, mut jump, mut walked): (Option<V3>, f32, f32, f32) = (None, 0.0, 0.0, 0.0);
    let (mut rtt, mut wait, mut frames) = (0.0, 0.0, 0u32);
    let mut start = Traffic::default();
    loop {
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        // Гость ходит по кругу: видно, сходится ли его место с сервером.
        let on = began.map_or(0.0, |b| b.elapsed().as_secs_f32());
        c.poll(dt, &Input { go: [0.0, if began.is_some() { 1.0 } else { 0.0 }], yaw: on * 1.5 % std::f32::consts::TAU, ..Default::default() });
        match c.phase() {
            Phase::Lobby => {
                if !c.members().get(c.my_index()).is_some_and(|m| m.ready) {
                    c.ready(true);
                }
                if c.members().len() == 3 && c.can_start() {
                    c.start();
                }
            }
            Phase::Lost(w) => return format!("связь пропала: {w}"),
            Phase::Playing if c.view().time > 3.0 => {
                let t = *began.get_or_insert_with(|| {
                    start = c.traffic();
                    Instant::now()
                });
                if t.elapsed().as_secs_f32() > secs {
                    break;
                }
                let n = c.traffic();
                (rtt, wait, frames) = (rtt + n.rtt, wait + n.wait, frames + 1);
                let now = c.view().bodies.first().map(|b| b.p);
                if let (Some(a), Some(b)) = (was, now) {
                    let moved = dist(a, b);
                    walked += dt;
                    if moved < 0.2 * SPEED * dt {
                        frozen += dt;
                    }
                    jump = jump.max(moved - SPEED * dt);
                }
                was = now;
            }
            _ => {}
        }
        std::thread::sleep(frame.saturating_sub(last.elapsed()));
    }
    let n = c.traffic();
    let k = frames.max(1) as f32;
    format!("{fps:>4.0} к/с: задержка {:>4.0} мс, ввод ждёт ответа {:>4.0} мс, тело стоит {:>4.1}% времени, самый большой скачок {jump:.2} м, поправок {} из {}, вместе {:.2} м", rtt / k * 1e3, wait / k * 1e3, frozen / walked.max(0.01) * 100.0, n.fixes - start.fixes, n.checks - start.checks, n.slid - start.slid)
}

fn main() {
    let secs = std::env::args().nth(1).map_or(20.0, |v| v.parse().expect("секунды"));
    let all: Vec<_> = [("провод", 0.0005, 0.0005, 0.0), ("Wi-Fi", 0.002, 0.008, 0.06), ("плохой Wi-Fi", 0.004, 0.02, 0.2)]
        .into_iter()
        .map(|(name, lag, jitter, hush)| {
            std::thread::spawn(move || {
                let rules = Rules::standard();
                let s = Server::start(Hosting { setup: sim::Setup::new(13, &rules), port: Some(0), mind: Some(mind()), ..Default::default() }).expect("сервер");
                let to: SocketAddr = (Ipv4Addr::LOCALHOST, s.port()).into();
                let guests: Vec<_> = [144.0, 60.0, 30.0]
                    .into_iter()
                    .enumerate()
                    .map(|(k, fps)| {
                        let c = Client::join(gusty(to, k as u64 + 1, lag, jitter, hush), &format!("Гость {k}"), Rules::standard()).expect("порт");
                        std::thread::spawn(move || play(c, fps, secs))
                    })
                    .collect();
                let lines: Vec<String> = guests.into_iter().map(|g| g.join().expect("гость")).collect();
                format!("{name}\n  {}\n  сервер: худший тик {:.1} мс", lines.join("\n  "), s.stats().tick_max.as_secs_f32() * 1e3)
            })
        })
        .collect();
    for t in all {
        println!("{}", t.join().expect("партия"));
    }
}
