//! Вход по коду целиком: туннель, гости и край вместо Cloudflare.
use super::fake::{Fake, Road};
use super::*;
use crate::wire::{HERE, Wire};
use std::time::{Duration, Instant};

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let t0 = Instant::now();
    while !done() {
        assert!(t0.elapsed() < Duration::from_secs(30), "не дождались: {what}");
        std::thread::sleep(Duration::from_millis(3));
    }
}
fn code(g: &Gate) -> Code {
    until("код", || matches!(g.door(), Door::Open(_)));
    let Door::Open(c) = g.door() else { unreachable!() };
    c
}
/// Пакет дошёл до сервера, ответ на него — до гостя.
fn echo(host: &mut GateWire, far: &mut Far, word: &[u8]) -> bool {
    far.send(HERE, word);
    std::thread::sleep(Duration::from_millis(5));
    while let Some((at, b)) = host.recv() {
        host.send(at, &b);
    }
    std::iter::from_fn(|| far.recv()).any(|b| b.1 == word)
}
fn meet(f: &Fake) -> (GateWire, Far) {
    let mut host = GateWire(Gate::default());
    host.0.open(f.route.clone());
    let c = code(&host.0);
    let mut far = Far::dial(&c, f.route.clone()).unwrap();
    until("ответ", || echo(&mut host, &mut far, b"hello"));
    assert_eq!(far.eye().state(), Dialed::Ready);
    (host, far)
}
fn failed(c: &Code, route: &Route) -> Fail {
    let far = Far::dial(c, route.clone()).unwrap();
    until("отказ", || matches!(far.eye().state(), Dialed::Failed(_)));
    let Dialed::Failed(f) = far.eye().state() else { unreachable!() };
    f
}

#[test]
fn guest_comes_by_code() {
    let f = Fake::new(Road::default());
    let (host, far) = meet(&f);
    assert_eq!(host.0.guests(), (1, 0));
    let good = code(&host.0);
    // Неверная тайна, неверный адрес.
    let t0 = Instant::now();
    assert_eq!(failed(&Code { secret: "222222".into(), ..good.clone() }, &f.route), Fail::Wrong);
    assert!(t0.elapsed() > Duration::from_millis(900), "подбирать тайну можно слишком быстро");
    assert_eq!(failed(&Code { place: "no-such-road".into(), ..good.clone() }, &f.route), Fail::Gone);
    // Создатель закрыл партию: по коду больше никого.
    drop(host);
    assert_eq!(failed(&good, &f.route), Fail::Gone);
    drop(far);
}

/// Два гостя для сервера — разные адреса, и чужих пакетов никто не получает.
#[test]
fn guests_are_told_apart() {
    let f = Fake::new(Road::default());
    let (mut host, mut a) = meet(&f);
    let mut b = Far::dial(&code(&host.0), f.route.clone()).unwrap();
    until("второй", || echo(&mut host, &mut b, b"second"));
    a.send(HERE, b"from a");
    b.send(HERE, b"from b");
    let mut got = vec![];
    until("оба пакета", || {
        got.extend(host.recv().filter(|p| p.1.starts_with(b"from")));
        got.len() == 2
    });
    assert_ne!(got[0].0, got[1].0);
    for (at, w) in &got {
        host.send(*at, w);
    }
    for (far, want) in [(&mut a, b"from a"), (&mut b, b"from b")] {
        let mut l = vec![];
        // Раньше могли прийти запоздавшие ответы знакомства.
        until("ответ", || {
            l.extend(far.recv());
            l.iter().any(|x| x.1 == want)
        });
        assert!(l.iter().all(|x| !x.1.starts_with(b"from") || x.1 == want));
    }
    // Девятый и дальше: мест на проводе нет, но прежние играют.
    let more: Vec<Far> = (0..6).map(|_| Far::dial(&code(&host.0), f.route.clone()).unwrap()).collect();
    until("полно", || more.iter().all(|m| m.eye().state() == Dialed::Ready));
    assert_eq!(failed(&code(&host.0), &f.route), Fail::Full);
    until("первый жив", || echo(&mut host, &mut a, b"still"));
}

/// Связь с краем рвётся и возвращается: код прежний, гость для сервера тот же.
#[test]
fn both_come_back_after_a_cut() {
    let f = Fake::new(Road::default());
    let (mut host, mut far) = meet(&f);
    let was = code(&host.0);
    far.send(HERE, b"before");
    let mut at = None;
    until("до обрыва", || {
        at = at.or(host.recv().map(|p| p.0));
        at.is_some()
    });
    f.dark(true);
    until("создатель видит обрыв", || host.0.door() == Door::Lost(was.clone()));
    std::thread::sleep(Duration::from_secs(1));
    f.dark(false);
    until("снова вместе", || echo(&mut host, &mut far, b"after"));
    assert_eq!((code(&host.0), f.made()), (was, 1));
    far.send(HERE, b"same");
    let mut now = None;
    until("после обрыва", || {
        now = now.or(host.recv().filter(|p| p.1 == b"same").map(|p| p.0));
        now.is_some()
    });
    assert_eq!(at, now, "сервер видит того же гостя");
}

/// Cloudflare забыл туннель: создатель сам берёт новый, старый код говорит, что он старый.
#[test]
fn dead_tunnel_is_replaced() {
    let f = Fake::new(Road::default());
    let (mut host, far) = meet(&f);
    let old = code(&host.0);
    f.forget();
    until("новый код", || matches!(host.0.door(), Door::Open(c) if c != old));
    let new = code(&host.0);
    assert_eq!((f.made(), &new.secret), (2, &old.secret));
    assert_eq!(failed(&old, &f.route), Fail::Gone);
    let mut again = Far::dial(&new, f.route.clone()).unwrap();
    until("по новому коду", || echo(&mut host, &mut again, b"new"));
    drop(far);
}

#[test]
fn host_is_told_what_is_wrong() {
    let f = Fake::new(Road::default());
    f.busy(true);
    let g = Gate::default();
    g.open(f.route.clone());
    until("отказ", || matches!(g.door(), Door::Broken(_)));
    assert!(matches!(g.door(), Door::Broken(s) if s.contains("Слишком много кодов")));
    // Та же кнопка ещё раз.
    f.busy(false);
    g.open(f.route.clone());
    code(&g);
    g.close();
    assert_eq!(g.door(), Door::Shut);
    let mut nowhere = f.route.clone();
    nowhere.api = "http://127.0.0.1:9/tunnel".into();
    g.open(nowhere);
    until("нет сети", || matches!(g.door(), Door::Broken(_)));
    assert!(matches!(g.door(), Door::Broken(s) if s.contains("не отвечает")));
}

/// Прямой путь находится сам, а когда его перекрыли, пакеты снова идут через туннель.
#[test]
fn direct_way_is_found_and_lost() {
    let f = Fake::new(Road { lag: Duration::from_millis(40), ..Road::default() });
    let route = Route { direct: true, ..f.route.clone() };
    let mut host = GateWire(Gate::default());
    host.0.open(route.clone());
    let mut far = Far::dial(&code(&host.0), route).unwrap();
    until("прямой путь", || echo(&mut host, &mut far, b"x") && far.eye().straight() && host.0.guests() == (1, 1));
    let t0 = Instant::now();
    until("ответ напрямую", || echo(&mut host, &mut far, b"quick"));
    assert!(t0.elapsed() < Duration::from_millis(60), "дорога через край занимает 160 мс, а вышло {:?}", t0.elapsed());
    // Туннель упал, прямой путь держит игру.
    f.dark(true);
    for _ in 0..200 {
        assert!(far.eye().straight());
        echo(&mut host, &mut far, b"y");
    }
    assert!(echo(&mut host, &mut far, b"alive") || echo(&mut host, &mut far, b"alive"));
}

/// Мусор вместо кадров, путей и пакетов: создатель жив, остальные гости не замечают.
#[test]
fn garbage_does_not_hurt() {
    use std::io::{Read, Write};
    let f = Fake::new(Road::default());
    let (mut host, mut far) = meet(&f);
    let c = code(&host.0);
    let mut r = world::Rng::new(9);
    for n in 0..30 {
        let mut s = std::net::TcpStream::connect(&f.route.front).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        // Половина знает тайну и шлёт кадры мусора, остальные стучатся куда попало.
        let path = if n % 2 == 0 { format!("/{}/{:x}", c.secret, n) } else { format!("/{}", "a/".repeat(n)) };
        write!(s, "GET {path} HTTP/1.1\r\nHost: {}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==\r\n\r\n", c.host()).unwrap();
        if n % 2 == 0 {
            _ = s.read(&mut [0; 500]);
            for _ in 0..20 {
                let len = r.range(0, 100) as usize;
                let junk: Vec<u8> = (0..len).map(|k| if k == 0 { r.range(0, 8) as u8 } else { r.range(0, 256) as u8 }).collect();
                // Верный кадр с мусором внутри, а в конце мусор вместо кадра.
                _ = s.write_all(&[&[0x82, 0x80 | len as u8, 0, 0, 0, 0][..], &junk].concat());
            }
            _ = s.write_all(&[0xFF; 300]);
        }
    }
    until("гость играет", || echo(&mut host, &mut far, b"fine"));
}
