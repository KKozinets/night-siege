//! Движение тел в партии числами: рывки поворота, бег на месте, скольжение, дрожание, прыжки, стены, теснота.
//! gait <сид> <минут>
use hive::Mind;
use sim::scout::{Scout, Style};
use sim::*;
use std::collections::BTreeMap;
use world::*;

fn main() {
    let a: Vec<f32> = std::env::args().skip(1).map(|v| v.parse().expect("число")).collect();
    let rules = Rules::standard();
    let mut g = Game::start(Setup::new(a[0] as u64, &rules), rules).expect("город");
    let mut m = Mind::new(&g);
    let mut bot = Scout::new(Style::Bold);
    const DT: f32 = 0.05;
    let mut n: BTreeMap<(String, &str), (u32, String)> = BTreeMap::new();
    let mut was: BTreeMap<usize, (V3, f32, f32, f32)> = BTreeMap::new();
    while g.time < a[1] * 60.0 && g.end.is_none() {
        let me = g.players[0].p;
        let i = bot.drive(&g, 0, DT);
        g.players[0].hp = 100.0;
        g.step(DT, &[i]);
        m.tick(&mut g);
        g.fx.clear();
        for (i, b) in g.horde.bodies.iter().enumerate() {
            if !b.alive() || b.asleep || dist(b.p, me) > 45.0 {
                was.remove(&i);
                continue;
            }
            let mode = match b.mode { Mode::Chase => "погоня", Mode::Look { .. } => "ищет", _ => "дела" }.to_string();
            let mut add = |what: &'static str| {
                let e = n.entry((mode.clone(), what)).or_default();
                e.0 += 1;
                if e.1.is_empty() {
                    e.1 = format!("тело {i} в {:?} на {:.1} с", b.p.map(|v| (v * 10.0).round() / 10.0), g.time);
                }
            };
            add("всего");
            if let Some(&(p, yaw, _, turn)) = was.get(&i) {
                let v = [b.p[0] - p[0], b.p[2] - p[2]];
                let l = math::hypot(v[0], v[1]) / DT;
                let up = b.p[1] - p[1];
                let mut d = (b.yaw - yaw) % std::f32::consts::TAU;
                if d > std::f32::consts::PI { d -= std::f32::consts::TAU }
                if d < -std::f32::consts::PI { d += std::f32::consts::TAU }
                if b.speed > 0.0 { add("идёт") }
                if d.abs() / DT > 7.0 { add("рывок поворота >400°/с") }
                if d * turn < 0.0 && d.abs() > 0.1 && turn.abs() > 0.1 { add("дёргает туда-сюда") }
                if b.speed > 0.3 && l < b.speed * 0.4 && up.abs() < 0.01 { add("ноги идут, тело стоит") }
                if b.speed == 0.0 && l > 0.9 { add("едет стоя") }
                if l > 7.0 { add("скачок вбок") }
                if up.abs() > 0.35 { add("скачок по высоте") }
                if b.speed > 0.3 && l > 0.3 {
                    let to = math::atan2(-v[0], -v[1]);
                    let mut o = (to - b.yaw) % std::f32::consts::TAU;
                    if o > std::f32::consts::PI { o -= std::f32::consts::TAU }
                    if o < -std::f32::consts::PI { o += std::f32::consts::TAU }
                    if o.abs() > 1.2 { add("идёт боком или спиной") }
                }
                was.insert(i, (b.p, b.yaw, b.speed, d));
            } else {
                was.insert(i, (b.p, b.yaw, b.speed, 0.0));
            }
            let c = cell([b.p[0], b.p[1] + 0.1, b.p[2]]);
            if g.c.w.get([c[0], c[1] + 1, c[2]]).solid() && !g.c.w.get([c[0], c[1] + 1, c[2]]).door() { add("голова в стене") }
            if g.horde.bodies.iter().enumerate().any(|(j, o)| j != i && o.alive() && !o.asleep && dist(o.p, b.p) < 0.4) { add(if b.speed > 0.0 { "на ходу внутри другого" } else { "стоит внутри другого" });
            }
        }
    }
    println!("сид {}, {:.0} с", a[0], g.time);
    let mut all = BTreeMap::new();
    for ((m, w), v) in &n { if *w == "всего" { all.insert(m.clone(), v.0); } }
    for ((m, w), v) in &n { println!("{m:8} {w:28} {:7} {:5.2}%  {}", v.0, 100.0 * v.0 as f32 / all[m] as f32, v.1); }
}
