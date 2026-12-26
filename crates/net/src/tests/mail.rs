//! Отчёт об ошибке от гостя к создателю: доходит целым, игре не мешает, лишнего не пускает.
use super::*;
use crate::far::fake::{Fake, Road};
use crate::far::{Door, Far};
use std::collections::VecDeque;

type Box_ = Arc<Mutex<Vec<(String, Vec<u8>)>>>;
fn keeper(h: Hosting) -> (Hosting, Box_) {
    let all = Box_::default();
    let to = all.clone();
    let mail: Mail = Arc::new(move |l: Letter| {
        to.lock().unwrap().push((l.from, l.data));
        Ok(())
    });
    (Hosting { mail: Some(mail), ..h }, all)
}
fn blob(n: usize) -> Vec<u8> {
    let mut r = Rng::new(7);
    (0..n).map(|_| r.range(0, 256) as u8).collect()
}
/// Гость ходит, создатель стоит.
fn walk(k: usize) -> Input {
    Input { go: [0.0, (k == 1) as u8 as f32], yaw: 1.0, ..Default::default() }
}
fn done(c: &mut Client) -> Option<Result<(), Reject>> {
    if let Some(Posting::Done(r)) = c.posting() { Some(r) } else { None }
}
/// Ждать конца отправки: чем кончилась, сколько длилась и какой была самая большая задержка.
fn post(cs: &mut [Client], secs: f32) -> (Result<(), Reject>, f32, f32) {
    let (t0, mut worst, mut end) = (Instant::now(), 0f32, None);
    let ok = spin(cs, secs, walk, |cs| {
        worst = worst.max(cs[1].traffic().rtt);
        end = done(&mut cs[1]);
        end.is_some()
    });
    assert!(ok, "отчёт не дошёл за {secs} с: {:?}, {:?}", cs[1].posting(), cs[1].phase());
    (end.unwrap(), t0.elapsed().as_secs_f32(), worst)
}

#[test]
fn report_reaches_the_host() {
    let (h, got) = keeper(Inside::default().hosting("отчёты", 2));
    let s = Server::start(h).unwrap();
    let mut cs = vec![join(&s, "Аня"), join(&s, "Боря")];
    begin(&mut cs);
    let data = blob(300_000);
    cs[1].report(data.clone());
    let was = cs[1].traffic();
    let (r, secs, worst) = post(&mut cs, 60.0);
    let t = cs[1].traffic();
    println!("домашняя сеть: {secs:.1} с, задержка до {:.0} мс, поправок {} из {}", worst * 1e3, t.fixes - was.fixes, t.checks - was.checks);
    assert_eq!((r, got.lock().unwrap().as_slice()), (Ok(()), &[("Боря".to_string(), data)][..]));
    assert!(worst < 0.15 && t.checks > was.checks + 100);
    // Следующий сразу за ним не берут, а сосед своё место не занимал.
    cs[1].report(blob(1000));
    assert_eq!(post(&mut cs, 10.0).0, Err(Reject::Often));
    cs[0].report(blob(1000));
    wait(&mut cs, "отчёт Ани", |cs| done(&mut cs[0]) == Some(Ok(())));
    assert_eq!(got.lock().unwrap().len(), 2);
    assert_eq!(all_in(&cs, Phase::Playing), true);
}

#[test]
fn strange_letters_are_refused() {
    let (h, got) = keeper(Inside::default().hosting("чужое", 2));
    let s = Server::start(h).unwrap();
    let mut cs = vec![join(&s, "Аня"), join(&s, "Боря")];
    begin(&mut cs);
    // Больше предела, больше обещанного и кусок без начала.
    cs[1].report(blob(save::report::MOST + 1));
    assert_eq!(post(&mut cs, 20.0).0, Err(Reject::Broken));
    cs[1].ask(&Ask::Piece(vec![1; PIECE]));
    cs[1].ask(&Ask::Report { size: 10 });
    cs[1].ask(&Ask::Piece(vec![1; 11]));
    spin(&mut cs, 1.0, still, |_| false);
    assert!(all_in(&cs, Phase::Playing) && got.lock().unwrap().is_empty());
    // Кому отчёты складывать некуда, тот так и отвечает. Сам создатель сети не занимает.
    let mut solo = [Client::solo("Аня", Inside::default().hosting("один", 2)).unwrap()];
    wait(&mut solo, "партия", |c| all_in(c, Phase::Playing));
    assert!(solo[0].hosts() && !cs[1].hosts());
    solo[0].report(blob(100));
    wait(&mut solo, "отказ", |c| done(&mut c[0]) == Some(Err(Reject::Nobody)));
}

/// Через туннель с потерями, посреди отправки Cloudflare пропадает на несколько секунд.
#[test]
fn report_survives_a_break() {
    let f = Fake::new(Road { lag: Duration::from_millis(35), jitter: Duration::from_millis(12), loss: 0.01 });
    let (h, got) = keeper(Inside::default().hosting("обрыв", 2));
    let mut cs = vec![Client::host("Аня", h).unwrap()];
    cs[0].invite_by(f.route.clone());
    let mut code = None;
    wait(&mut cs, "код", |cs| {
        code = if let Door::Open(c) = cs[0].door() { Some(c) } else { None };
        code.is_some()
    });
    cs.push(Client::through(Far::dial(&code.unwrap(), f.route.clone()).unwrap(), "Боря", Rules::standard(), None));
    wait(&mut cs, "гость вошёл", |cs| cs[1].phase() == Phase::Lobby && cs[0].members().len() == 2);
    begin(&mut cs);
    let data = blob(200_000);
    cs[1].report(data.clone());
    wait(&mut cs, "половина", |cs| matches!(cs[1].posting(), Some(Posting::Going(p)) if p > 0.4));
    f.dark(true);
    wait(&mut cs, "обрыв", |cs| cs[1].phase() == Phase::Returning);
    f.dark(false);
    let (r, secs, worst) = post(&mut cs, 90.0);
    println!("туннель: после обрыва {secs:.1} с, задержка до {:.0} мс", worst * 1e3);
    assert_eq!((r, &got.lock().unwrap()[0].1), (Ok(()), &data));
    // Создатель ушёл посреди отправки.
    cs[1].report(data);
    drop(cs.remove(0));
    wait(&mut cs, "отказ", |cs| done(&mut cs[0]) == Some(Err(Reject::Lost)));
}

/// Узкая дорога наружу: пакеты стоят в очереди, как в домашнем модеме.
struct Narrow {
    inner: Box<dyn Wire>,
    /// Байт в секунду и когда уйдёт последний из очереди.
    rate: f32,
    free: Instant,
    line: VecDeque<(Instant, SocketAddr, Vec<u8>)>,
}
impl Narrow {
    fn flush(&mut self) {
        while self.line.front().is_some_and(|p| p.0 <= Instant::now()) {
            let (_, to, b) = self.line.pop_front().unwrap();
            self.inner.send(to, &b);
        }
    }
}
impl Wire for Narrow {
    fn send(&mut self, to: SocketAddr, b: &[u8]) {
        self.free = self.free.max(Instant::now()) + Duration::from_secs_f32((b.len() + 28) as f32 / self.rate);
        self.line.push_back((self.free, to, b.to_vec()));
        self.flush();
    }
    fn recv(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        self.flush();
        self.inner.recv()
    }
}

/// На дороге в 200 кбит/с отчёт сбавляет сам: управление не вязнет в очереди.
#[test]
fn report_yields_to_the_game() {
    let (h, got) = keeper(Inside::default().hosting("узко", 2));
    let s = Server::start(h).unwrap();
    let wire = Narrow { inner: udp(), rate: 25_000.0, free: Instant::now(), line: VecDeque::new() };
    let mut cs = vec![join(&s, "Аня"), Client::over(Box::new(wire), local(&s), "Боря", Rules::standard(), None)];
    begin(&mut cs);
    let mut usual = 0f32;
    spin(&mut cs, 3.0, walk, |cs| {
        usual = usual.max(cs[1].traffic().rtt);
        false
    });
    let data = blob(120_000);
    cs[1].report(data.clone());
    let (r, secs, worst) = post(&mut cs, 60.0);
    println!("200 кбит/с: {secs:.1} с, задержка {:.0} мс, без отчёта {:.0}", worst * 1e3, usual * 1e3);
    assert_eq!((r, &got.lock().unwrap()[0].1), (Ok(()), &data));
    assert!(worst < usual + 0.12, "управление отстаёт на {worst} с");
}
