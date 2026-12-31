//! Раскадровка финальной сцены: какой план идёт на какой секунде, где в нём самолёт и камера. Здесь только счёт:
//! один и тот же город и одна и та же секунда всегда дают один и тот же кадр. Ставит кадр на экран `finale`.
use bevy::prelude::*;
use citygen::{City, Rect};
use sim::{BAR, Seat, Takeoff};
use std::f32::consts::{PI, TAU};
use world::{B, G, NX, NY, NZ, World};

/// Планы по порядку.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Shot {
    /// Прямо из боя: стоянка, самолёт трогается, люди прыгают в дверь, зомби там, где их застал последний миг осады.
    Wheel,
    /// Издали в лоб: самолёт и толпа за ним.
    Nose,
    /// Разбег сбоку.
    Side,
    /// Из-под крыла назад: толпа отстаёт.
    Wing,
    /// Отрыв над забором.
    Fence,
    /// Те, кто остался, смотрят вслед.
    Left,
    /// Из кабины через дверь: рассвет над городом.
    Door,
    /// Разворот над домом, где началась партия.
    Home,
    /// Тот же дом с земли.
    Yard,
    /// К стене, город позади.
    Wall,
    /// Камера осталась на стене. Имена.
    Names,
}
/// План и сколько тактов он длится.
const PLAN: [(Shot, u32); 11] = [(Shot::Wheel, 3), (Shot::Nose, 2), (Shot::Side, 3), (Shot::Wing, 2), (Shot::Fence, 3), (Shot::Left, sim::STAY), (Shot::Door, 4), (Shot::Home, 4), (Shot::Yard, 3), (Shot::Wall, 4), (Shot::Names, 7)];

/// Какой план идёт на секунде t и сколько он уже идёт.
pub fn cue(f: &Takeoff, t: f32) -> (Shot, f32) {
    let mut from = 0.0;
    let mut last = (Shot::Wheel, 0.0);
    for (shot, bars) in PLAN.into_iter().filter(|p| p.0 != Shot::Left || f.left()) {
        if t < from {
            break;
        }
        last = (shot, t - from);
        from += bars as f32 * BAR;
    }
    last
}
/// На какой секунде начинается план.
pub fn start(f: &Takeoff, shot: Shot) -> f32 {
    PLAN.into_iter().filter(|p| p.0 != Shot::Left || f.left()).take_while(|p| p.0 != shot).map(|p| p.1 as f32 * BAR).sum()
}

/// Скорость отрыва и самый крутой набор высоты, м/с.
const TAKEOFF: f32 = 24.0;
const CLIMB: f32 = 9.0;

/// Полоса: откуда бежит самолёт, куда, сколько метров и какой она ширины.
#[derive(Clone, Copy, Debug)]
pub struct Strip {
    pub from: Vec3,
    pub dir: Vec3,
    pub long: f32,
    pub wide: f32,
}

/// Всё, что сцене нужно знать о городе.
#[derive(Clone, Debug)]
pub struct Place {
    pub strip: Strip,
    /// Стоянка: где самолёт простоял осаду и куда смотрел.
    park: (Vec3, Vec3),
    /// На сколько метров над полосой надо подняться, чтобы пройти над тем, что стоит за её концом.
    rise: f32,
    /// И с какой скоростью подниматься дальше, м/с.
    climb: f32,
    /// Насколько выше обычного набора уходит самолёт в кадре, где на него смотрят с полосы: под ним дома.
    extra: f32,
    /// Дом, где началась партия: середина, крыша и название.
    pub home: Vec3,
    pub roof: f32,
    /// Высота, на которой самолёт проходит над двором: выше всех крыш на своём пути.
    pub over: f32,
    /// То же для круга над домом.
    pub ring: f32,
    pub name: String,
    /// Откуда дом видно с земли и куда смотреть.
    yard: (Vec3, Vec3),
    /// Место на стене, мимо которого улетают, и в какую сторону по X.
    pub wall: Vec3,
    pub out: f32,
    /// Куда светит заря: по земле, на солнце.
    pub sun: Vec3,
    /// Откуда сбоку снимают разбег: сколько метров вправо от полосы и на какой высоте.
    bank: (f32, f32),
    /// Ниже какой высоты камера не опускается в каждом плане: там на её пути ветки или стена. На весь план она одна, иначе кадр прыгает.
    floors: [f32; PLAN.len()],
    /// Вечер вместо утра.
    pub dusk: bool,
    /// Взлетают утром, когда солнце уже встало: заря в сцене позже, чтобы из дня не прыгать обратно в рассвет.
    late: bool,
    /// Между первым планом, который идёт в час партии, и следующим прошло время: на склейке кадр гаснет.
    pub gap: bool,
    pub seed: u64,
}

/// Место, вокруг которого город нужен подробным.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub at: Vec3,
    /// На сколько метров вокруг.
    pub near: f32,
    /// В этом плане камера рядом. Иначе место только готовится.
    pub now: bool,
}

/// Самолёт в кадре. Место — точка на земле между колёсами, углы в радианах.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fly {
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    /// Метров в секунду.
    pub speed: f32,
}
impl Fly {
    pub fn place(&self) -> Transform {
        Transform::from_translation(self.at).with_rotation(Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, self.roll))
    }
}
/// Кадр: самолёт, глаза, угол обзора.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub plane: Fly,
    pub eye: Transform,
    pub fov: f32,
    /// Часы, по которым светит небо.
    pub clock: f32,
    /// Докуда видно, метров. None — как в партии.
    pub reach: Option<f32>,
}

/// Верх самого высокого в столбце, считая деревья. За краем мира земля ровная.
pub fn top(w: &World, x: f32, z: f32) -> f32 {
    let (x, z) = (x.floor() as i32, z.floor() as i32);
    if !(0..NX).contains(&x) || !(0..NZ).contains(&z) {
        return (G + 1) as f32;
    }
    (0..NY).rev().find(|y| w.get([x, *y, z]) != B::Air).map_or(0.0, |y| (y + 1) as f32)
}
/// Где стоят ноги: пол под открытым небом не выше пятого блока над землёй.
pub fn land(w: &World, x: f32, z: f32) -> f32 {
    let (x, z) = (x.floor() as i32, z.floor() as i32);
    if !(0..NX).contains(&x) || !(0..NZ).contains(&z) {
        return (G + 1) as f32;
    }
    let mut y = top(w, x as f32, z as f32) as i32;
    while y > 1 && !(w.get([x, y - 1, z]).solid() && w.get([x, y, z]).pass() && w.get([x, y + 1, z]).pass()) {
        y -= 1;
    }
    y as f32
}
/// Самое высокое в прямоугольнике вокруг точки.
fn crest(w: &World, at: Vec3, r: i32) -> f32 {
    (-r..=r).step_by(2).flat_map(|x| (-r..=r).step_by(2).map(move |z| (x, z))).map(|(x, z)| top(w, at.x + x as f32, at.z + z as f32)).fold(0.0, f32::max)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Меньшее из двух, но без излома: на k вокруг равенства одно плавно переходит в другое.
fn under(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}
/// Рыскание, при котором нос (−Z) смотрит вдоль d.
fn heading(d: Vec3) -> f32 {
    (-d.x).atan2(-d.z)
}
fn right(d: Vec3) -> Vec3 {
    d.cross(Vec3::Y).normalize_or(Vec3::X)
}
/// Рука оператора: плавное дрожание, метры или радианы.
fn hand(t: f32, k: f32, seed: f32) -> Vec3 {
    let w = |a: f32, b: f32| ((t * a + seed).sin() + (t * b + seed * 2.3).sin() * 0.6 + (t * (a + b) * 1.7 + seed * 0.7).sin() * 0.3) * k;
    Vec3::new(w(1.1, 2.7), w(1.4, 3.1), w(0.9, 2.2))
}

impl Place {
    pub fn new(c: &City, clock: f32) -> Self {
        let w = &c.w;
        // Днём и под вечер вылетают на закат, ночью и утром на рассвет.
        let dusk = (10.5..23.0).contains(&clock);
        let out = if dusk { -1.0 } else { 1.0 };
        let sun = Vec3::new(out, 0.0, 0.42).normalize();
        let strip = strip(c);
        let side = right(strip.dir);
        let floor = strip.from.y;
        // Что стоит на пути за концом полосы: у самого конца это забор, дальше дома города.
        let high = |d: f32| (-5..=5).map(|b| strip.from + strip.dir * (strip.long + d) + side * b as f32 * 2.0).map(|p| top(w, p.x, p.z) - floor).fold(0.0, f32::max);
        let mut rise = (-4..14).map(|d| high(d as f32)).fold(1.5, f32::max) + 2.0;
        let mut climb = 6.0f32;
        for d in (14..96).step_by(2) {
            let need = high(d as f32) + 4.0;
            let secs = d as f32 / TAKEOFF;
            climb = climb.max(((need - rise) / secs).min(CLIMB));
            rise = rise.max(need - CLIMB * secs);
        }
        let start = c.start;
        let (r, name) = c.place_at(start).map_or((Rect::new(start[0] - 4, start[2] - 4, start[0] + 4, start[2] + 4), String::new()), |k| (c.places[k].r, c.places[k].name.clone()));
        let mid = Vec3::new((r.x0 + r.x1 + 1) as f32 / 2.0, 0.0, (r.z0 + r.z1 + 1) as f32 / 2.0);
        let roof = (r.x0..=r.x1).flat_map(|x| (r.z0..=r.z1).map(move |z| (x, z))).map(|(x, z)| top(w, x as f32, z as f32)).fold(0.0, f32::max);
        // Земля у дома: рядом с ним бывает и спуск в подвал, и пристройка.
        let foot = land(w, mid.x, r.z0 as f32 - 2.0);
        let home = mid.with_y(if (foot - (G + 1) as f32).abs() < 3.0 { foot } else { (G + 1) as f32 });
        // Стену проходят напротив дома, но не у ворот и не над холмом.
        let edge = c.gates.get(if out > 0.0 { 3 } else { 2 }).map_or(if out > 0.0 { NX as f32 - 1.0 } else { 1.0 }, |g| g[0] as f32 + if out > 0.0 { 1.0 } else { 0.0 });
        let gate = c.gates.iter().find(|g| (g[0] as f32 - edge).abs() < 8.0).map_or(-1e3, |g| g[2] as f32);
        let spot = (-12..=12).map(|k| (mid.z + k as f32 * 24.0).clamp(120.0, NZ as f32 - 120.0)).filter(|z| (z - gate).abs() > 40.0);
        let flat = |z: f32| (0..14).flat_map(|k| (-3..=3).map(move |j| (k, j))).map(|(k, j)| top(w, edge - out * (3.0 + k as f32 * 2.0), z + j as f32 * 4.0) - (G + 1) as f32).sum::<f32>();
        let z = spot.min_by(|a, b| (flat(*a) + (a - mid.z).abs() * 0.01).total_cmp(&(flat(*b) + (b - mid.z).abs() * 0.01))).unwrap_or(mid.z);
        let wall = Vec3::new(edge, top(w, edge, z), z);
        let (at, yaw) = crate::airfield::stand(&c.field);
        let park = (at, Quat::from_rotation_y(yaw) * Vec3::NEG_Z);
        let yard = yard(w, r, home, roof, sun);
        let over = (0..=60).map(|k| pass(yard, k as f32 / 10.0)).flat_map(|p| [(0.0, 0.0), (5.0, 0.0), (-5.0, 0.0), (0.0, 5.0), (0.0, -5.0)].map(|(x, z)| top(w, p.x + x, p.z + z))).fold(roof + 8.0, |a, h| a.max(h + 5.0));
        // Круг над домом выше всего, что стоит под самолётом и под камерой снаружи круга.
        let ring = (0..180).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 180.0)).flat_map(|d| [68.0, 74.0, 80.0, 87.0].map(|r| top(w, mid.x + d.x * r, mid.z + d.y * r))).fold(roof + 34.0, |a, h| a.max(h + 6.0));
        let mut p = Place { bank: (0.0, 1.4), floors: [0.0; PLAN.len()], over, ring, strip, park, rise, climb, extra: 0.0, home, roof, name, yard, wall, out, sun, dusk, late: (6.2..10.5).contains(&clock), gap: !(20.2..21.4).contains(&clock) && !(4.9..6.9).contains(&clock), seed: c.w.edits.len() as u64 ^ (start[0] as u64) << 20 ^ start[2] as u64 };
        p.bank = p.bank(w);
        p.extra = (0..=40).map(|k| k as f32 * 0.2).map(|s| (s, p.fly(Shot::Left, s).at)).map(|(s, a)| (crest(w, a, 8) + 3.0 - a.y) / smooth(0.0, 2.4, s).max(0.05)).fold(0.0, f32::max).min(40.0);
        p.floors = PLAN.map(|(shot, bars)| {
            // На борту камере мешать нечему.
            if matches!(shot, Shot::Wing | Shot::Door) {
                return 0.0;
            }
            (0..(bars as f32 * BAR * 30.0) as i32).map(|k| p.frame(shot, k as f32 / 30.0).eye.translation).filter(|e| p.stuck(w, shot, *e)).map(|e| crest(w, e, 1) + 0.6).fold(0.0, f32::max)
        });
        p
    }

    /// Камера внутри ветки или вплотную к стене. Сбоку она пролетает мимо стволов за три кадра, поэтому там важна только своя клетка.
    fn stuck(&self, w: &World, shot: Shot, eye: Vec3) -> bool {
        let c = world::cell(eye.into());
        let at = |x: i32, y: i32, z: i32| Some([c[0] + x, c[1] + y, c[2] + z]).filter(|q| world::inside(*q)).map_or(B::Air, |q| w.get(q));
        at(0, 0, 0) != B::Air || shot != Shot::Side && [[0, 1, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]].iter().any(|d| at(d[0], d[1], d[2]).solid())
    }

    /// На сколько метров вправо от полосы стоит камера, которая снимает разбег сбоку.
    pub fn lens(&self) -> f32 {
        self.bank.0
    }
    /// Место камеры сбоку от разбега на секунде s.
    fn beside(&self, (bank, high): (f32, f32), s: f32) -> Vec3 {
        (self.fly(Shot::Side, s).at + self.strip.dir * (7.5 - 2.4 * s) + right(self.strip.dir) * bank).with_y(self.strip.from.y + high)
    }
    /// Против солнца, шагах в шестнадцати. У полосы растут деревья: берём место, откуда они меньше всего закрывают самолёт.
    /// Отдаёт вынос вбок и высоту: выше роста человека поднимаемся, только если внизу мешает забор.
    fn bank(&self, w: &World) -> (f32, f32) {
        let lit = if self.sun.dot(right(self.strip.dir)) > 0.0 { -1.0 } else { 1.0 };
        let cost = |(bank, high): (f32, f32)| {
            // Шаг мелкий: на ходу камера проскакивала тонкий забор между пробами.
            let shut = (0..150).map(|k| {
                let s = k as f32 * 0.04;
                let (eye, to) = (self.beside((bank, high), s), self.fly(Shot::Side, s).at + Vec3::Y * 2.2);
                let c = world::cell(eye.into());
                let tight = (-1..=1).any(|x| (-1..=1).any(|z| w.get([c[0] + x, c[1], c[2] + z]) != B::Air));
                let stuck = w.get(c) != B::Air || w.get([c[0], c[1] + 1, c[2]]) != B::Air;
                let d = to - eye;
                let blind = k % 5 == 0 && w.ray(eye.into(), d.normalize().into(), d.length() - 2.0, |b| b != B::Air).is_some();
                f32::from(stuck) * 100.0 + f32::from(tight) * 0.6 + f32::from(blind)
            }).sum::<f32>();
            shut + (bank.abs() - 16.5).abs() * 0.2 + if bank * lit > 0.0 { 0.0 } else { 4.0 } + (high - 1.4) * 6.0
        };
        let spots = |high: f32| (0..=28).flat_map(move |k| [1.0, -1.0].map(|side| (side * lit * (10.0 + k as f32 * 0.5), high)));
        let best = |high: &[f32]| high.iter().copied().flat_map(spots).map(|b| (cost(b), b)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f32::MAX, (16.5 * lit, 1.4)));
        // Между деревьями у земли прохода нет: едем над кронами.
        let low = best(&[1.4, 2.4, 3.4]);
        if low.0 < 100.0 { low.1 } else { Some(best(&[5.4, 7.4, 9.4, 11.4])).filter(|b| b.0 < low.0).unwrap_or(low).1 }
    }

    /// Точка полосы: вдоль, вправо, вверх.
    pub fn on(&self, along: f32, side: f32, up: f32) -> Vec3 {
        self.strip.from + self.strip.dir * along + right(self.strip.dir) * side + Vec3::Y * up
    }

    /// Самолёт на секунде s этого плана.
    pub fn fly(&self, shot: Shot, s: f32) -> Fly {
        let k = self.strip.long / 150.0;
        let run = |along: f32, up: f32, speed: f32, pitch: f32| Fly { at: self.on(along * k, 0.0, up), yaw: heading(self.strip.dir), pitch, roll: 0.0, speed };
        // На неровной полосе машина переваливается на стойках, тем заметнее, чем быстрее катится. Быстрой тряски от мотора нет
        // нарочно: на концах крыльев она выходила в несколько точек за кадр, и дрожала вся модель.
        let sway = |speed: f32| ((s * 5.1).sin() + (s * 8.3 + 1.0).sin() * 0.5) * 0.0026 * smooth(0.0, 9.0, speed);
        const TAIL: f32 = crate::plane::REST;
        match shot {
            Shot::Wheel => {
                let go = (s - 2.2).max(0.0);
                Fly { at: self.park.0 + self.park.1 * 0.62 * go * go, yaw: heading(self.park.1), pitch: TAIL, roll: sway(1.24 * go), speed: 1.24 * go }
            }
            Shot::Nose => Fly { roll: sway(8.0), ..run(16.0 + 8.0 * s + 1.05 * s * s, 0.0, 8.0 + 2.1 * s, TAIL * (1.0 - smooth(0.4, 3.0, s)) + 0.4 * sway(8.0)) },
            Shot::Side => Fly { roll: sway(15.0), ..run(20.0 + 15.0 * s + 0.8 * s * s, 0.0, 15.0 + 1.6 * s, 0.01 + 0.4 * sway(15.0)) },
            Shot::Wing => Fly { roll: sway(21.0), ..run(48.0 + 20.0 * s, 0.0, 21.0, 0.4 * sway(21.0)) },
            Shot::Fence => {
                const SPEED: f32 = TAKEOFF;
                const UP: f32 = 5.4;
                let pass = 62.0 / SPEED;
                let lift = (pass - (2.0 * self.rise / UP).sqrt()).max(0.15);
                let a = 2.0 * self.rise / (pass - lift).powi(2);
                let h = |s: f32| if s < lift { 0.0 } else if s < pass { 0.5 * a * (s - lift).powi(2) } else { self.rise + self.climb * (s - pass) };
                let along = self.strip.long - 62.0 + SPEED * s;
                Fly { at: self.on(along, 0.0, h(s)), yaw: heading(self.strip.dir), pitch: 0.17 * smooth(lift - 0.2, lift + 0.8, s), roll: 0.05 * (s * 1.3).sin() * smooth(lift, lift + 1.0, s), speed: SPEED }
            }
            Shot::Left => {
                // Уходит с креном вправо: виден размах крыльев, а не точка в хвост.
                const SPEED: f32 = 23.0;
                let turn = |s: f32| 0.85 * smooth(0.8, 7.5, s);
                let (mut d, mut b) = (5.0, 0.0);
                for k in 0..(s * 20.0) as i32 {
                    let a = turn(k as f32 / 20.0);
                    d += SPEED / 20.0 * a.cos();
                    b += SPEED / 20.0 * a.sin();
                }
                let rest = s - ((s * 20.0) as i32).max(0) as f32 / 20.0;
                // Остаток шага идёт тем же курсом, что и весь шаг: иначе на его конце самолёт сдвигался вбок на сантиметр.
                let last = turn(((s * 20.0) as i32).max(0) as f32 / 20.0);
                (d, b) = (d + SPEED * rest * last.cos(), b + SPEED * rest * last.sin());
                let up = self.rise + (5.0 + SPEED * s) / TAKEOFF * self.climb + self.extra * smooth(0.0, 2.4, s);
                Fly { at: self.on(self.strip.long + d, b, up), yaw: heading(self.strip.dir) - turn(s), pitch: 0.12, roll: -0.34 * smooth(0.3, 2.6, s) + 0.03 * (s * 0.8).sin(), speed: SPEED }
            }
            Shot::Door => {
                // Солнце слева, за дверью. Летим мимо города, он между нами и зарёй.
                let d = self.sun.cross(Vec3::Y);
                let mid = Vec3::new(NX as f32 / 2.0, 0.0, NZ as f32 / 2.0) - self.sun * 285.0;
                Fly { at: mid + d * (s - 3.8) * 40.0 + Vec3::Y * (G as f32 + 62.0 + 1.2 * s), yaw: heading(d), pitch: 0.03, roll: 0.03 * (s * 0.7).sin(), speed: 40.0 }
            }
            Shot::Home => {
                let (r, w) = (74.0, 0.40);
                // Круг против часовой стрелки, если смотреть сверху: дом слева под крылом.
                let a = self.sun.z.atan2(self.sun.x) + 1.9 - w * s;
                let at = self.home.with_y(self.ring) + Vec3::new(a.cos(), 0.0, a.sin()) * r;
                let d = Vec3::new(a.sin(), 0.0, -a.cos());
                Fly { at, yaw: heading(d), pitch: 0.04, roll: 0.46, speed: r * w }
            }
            Shot::Yard => {
                Fly { at: pass(self.yard, s).with_y(self.over), yaw: heading(pass(self.yard, 1.0) - pass(self.yard, 0.0)), pitch: 0.03, roll: -0.10, speed: 27.0 }
            }
            Shot::Wall => {
                let d = Vec3::X * self.out;
                let x = -205.0 + 36.0 * s;
                Fly { at: self.wall + d * x + Vec3::Y * (30.0 + 0.8 * s), yaw: heading(d), pitch: 0.03, roll: 0.05 * (s * 0.9).sin(), speed: 36.0 }
            }
            Shot::Names => {
                let d = Vec3::new(self.out, 0.0, 0.30).normalize();
                Fly { at: self.wall + d * (26.0 + 34.0 * s) + Vec3::Y * (15.0 + 1.9 * s + 0.12 * s * s), yaw: heading(d), pitch: 0.06, roll: -0.12 * smooth(0.0, 5.0, s), speed: 34.0 }
            }
        }
    }

    /// Кадр плана на секунде s.
    pub fn frame(&self, shot: Shot, s: f32) -> Frame {
        let plane = self.fly(shot, s);
        let body = plane.place();
        let lit = (self.sun.dot(right(self.strip.dir)) > 0.0) as i32 as f32 * 2.0 - 1.0;
        let see = |eye: Vec3, at: Vec3| Transform::from_translation(eye).looking_at(at, Vec3::Y);
        let k = self.strip.long / 150.0;
        let (eye, fov, clock, reach) = match shot {
            Shot::Wheel => {
                // У хвоста, у самой земли, слева: видно дверь, колесо и винт против зари.
                let at = self.fly(shot, 0.0).place();
                let eye = at.transform_point(Vec3::new(-3.9 - 0.10 * s, 0.75 + 0.05 * s, 8.4 - 0.35 * s));
                (see(eye + hand(s * 2.0, 0.012, 1.0), body.transform_point(Vec3::new(-0.6, 1.9, 0.6))), 56.0, 5.42, None)
            }
            Shot::Nose => {
                let eye = self.on(82.0 * k, -2.6 * lit, 1.0);
                (see(eye + hand(s * 1.5, 0.02, 2.0), plane.at + Vec3::Y * 2.3), 21.0 + 2.0 * s, 5.46, None)
            }
            Shot::Side => {
                // Против солнца: силуэт и пыль.
                (see(self.beside(self.bank, s) + hand(s * 4.0, 0.03, 3.0), plane.at + Vec3::Y * 2.2 - self.strip.dir * 1.0), 48.0, 5.5, None)
            }
            Shot::Wing => {
                let eye = body.transform_point(Vec3::new(-4.4, 2.5, 0.4) + hand(s * 2.5, 0.010, 4.0));
                (see(eye, body.transform_point(Vec3::new(-1.5, 0.7, 14.0))), 62.0, 5.53, None)
            }
            Shot::Fence => {
                let eye = self.on(self.strip.long - 10.0, -6.5 * lit, 1.2);
                // Камера не успевает за самолётом.
                let mut lag = self.fly(shot, s - 0.10).at + Vec3::Y * 2.2;
                // Вслед смотрим так, чтобы в кадре остались земля и руки.
                let far = (lag - eye).with_y(0.0).length();
                let most = 0.95 - 0.68 * smooth(2.7, 4.3, s);
                lag.y = under(lag.y, eye.y + (far * most).max(0.6), 2.5);
                (see(eye + hand(s * 3.0, 0.03, 5.0), lag), 62.0 - 8.0 * smooth(3.0, 5.6, s), 5.58, Some(420.0))
            }
            Shot::Left => {
                // Из-за спины того, кто остался, вслед самолёту.
                let eye = self.on(56.0 * k - 5.2 - 0.55 * s, -1.6, 1.75 + 0.12 * s);
                let far = (plane.at - eye).with_y(0.0).length();
                let low = eye + (plane.at - eye).with_y(0.0) + Vec3::Y * far * 0.10;
                (see(eye + hand(s, 0.02, 6.0), low.lerp(plane.at, 0.30)), 42.0 - 1.2 * s, 5.62, Some(900.0))
            }
            Shot::Door => {
                let eye = body.transform_point(Vec3::new(0.62, 2.62, 4.55 - 0.05 * s) + hand(s * 1.6, 0.012, 7.0));
                (see(eye, body.transform_point(Vec3::new(-6.0, 1.95, 3.95 + 0.10 * s))), 60.0, 5.72, Some(1000.0))
            }
            Shot::Home => {
                // Снаружи круга, выше и чуть позади: дом под крылом.
                let back = self.fly(shot, s - 0.42).at;
                let far = (back - self.home).with_y(0.0).normalize_or(Vec3::X);
                let eye = back + far * 13.0 + Vec3::Y * 7.0;
                let look = self.home.with_y(self.roof - 4.0).lerp(plane.at, 0.42);
                (see(eye + hand(s, 0.08, 8.0), look), 50.0 - 1.2 * s, 5.95, Some(900.0))
            }
            Shot::Yard => {
                let (eye, look) = self.yard;
                // Сперва двор и окна, потом взгляд уходит вверх за самолётом.
                let up = smooth(1.0, 2.9, s);
                let to = look.lerp(look.with_y(self.over - 6.0), up * 0.88);
                (see(eye + hand(s, 0.015, 9.0), to), 60.0, 6.0, None)
            }
            Shot::Wall => {
                let d = Vec3::X * self.out;
                let eye = plane.at + d * (24.0 - 1.1 * s) + Vec3::new(0.0, 5.0 + 0.5 * s, 9.5 - 0.9 * s);
                (see(eye + hand(s, 0.07, 10.0), plane.at - d * 22.0 - Vec3::Y * 6.0), 54.0, 6.08, Some(1000.0))
            }
            Shot::Names => {
                let d = Vec3::new(self.out, 0.0, 0.30).normalize();
                let eye = self.wall - d * 25.0 + Vec3::Y * 5.6;
                (see(eye + hand(s * 0.7, 0.012, 11.0), eye + d * 60.0 + Vec3::Y * (-13.0 + 17.0 * smooth(0.3, 6.5, s))), 54.0 - 0.6 * s, 6.12 + 0.012 * s, Some(1000.0))
            }
        };
        let mut eye = eye;
        eye.translation.y = eye.translation.y.max(self.floors[PLAN.iter().position(|p| p.0 == shot).unwrap_or(0)]);
        // На закате часы идут вперёд, как и утром: на полосе солнце ещё над деревьями, у стены садится.
        let clock = if self.dusk { evening(shot) + 0.008 * s } else if self.late { clock + 0.35 } else { clock };
        Frame { plane, eye, fov: fov.to_radians(), clock, reach }
    }

    /// Середина пути к стене. Место одно на весь план: следом за камерой дома внизу менялись бы на глазах.
    fn along(&self) -> Vec3 {
        self.fly(Shot::Wall, 3.2).at
    }
    /// Места, мимо которых камера проходит близко: полоса, дом, стена.
    pub fn stay(&self, shot: Shot) -> Vec<Spot> {
        let ground = matches!(shot, Shot::Wheel | Shot::Nose | Shot::Side | Shot::Wing | Shot::Fence | Shot::Left);
        vec![
            Spot { at: self.park.0, near: 160.0, now: ground },
            Spot { at: self.on(self.strip.long, 0.0, 0.0), near: 96.0, now: ground },
            Spot { at: self.home, near: 112.0, now: matches!(shot, Shot::Home | Shot::Yard) },
            Spot { at: self.wall, near: 96.0, now: matches!(shot, Shot::Wall | Shot::Names) },
        ]
    }

    /// Вокруг каких мест строить город подробно на секунде t: где камера сейчас и где она скоро будет.
    pub fn foci(&self, f: &Takeoff, t: f32) -> Vec<Vec3> {
        let (now, _) = cue(f, t);
        let mut v = match now {
            Shot::Home | Shot::Yard => vec![self.home],
            Shot::Wall => vec![self.along()],
            Shot::Names => vec![self.wall],
            Shot::Door => vec![],
            // Полоса длиннее, чем видно на слабых настройках: ведём вдоль неё.
            Shot::Fence => vec![self.on(self.strip.long, 0.0, 0.0)],
            Shot::Left => vec![self.on(self.strip.long * 0.45, 0.0, 0.0)],
            // Стоянка и начало полосы: столбы вокруг человека уже стоят с осады.
            Shot::Wheel => vec![self.park.0, self.on(self.strip.long * 0.35, 0.0, 0.0)],
            _ => vec![self.on(self.strip.long * 0.35, 0.0, 0.0)],
        };
        let near = |s: Shot, before: f32| t < start(f, s) && t > start(f, s) - before;
        if near(Shot::Home, 60.0) {
            v.push(self.home);
        }
        if near(Shot::Wall, 13.0) {
            v.push(self.along());
        }
        if near(Shot::Names, 6.0) {
            v.push(self.wall);
        }
        if near(Shot::Fence, 14.0) {
            v.push(self.on(self.strip.long, 0.0, 0.0));
        }
        v
    }
}

/// Час плана, если взлетают днём или вечером: солнце садится на полосе, а с высоты его ещё видно.
fn evening(shot: Shot) -> f32 {
    match shot {
        Shot::Wheel | Shot::Nose => 20.95,
        Shot::Side => 20.97,
        Shot::Wing | Shot::Fence => 21.0,
        Shot::Left | Shot::Door => 20.95,
        Shot::Home | Shot::Yard => 21.0,
        Shot::Wall => 21.12,
        Shot::Names => 21.2,
    }
}

/// Полоса аэродрома: разбег от карантинной стены к городу.
fn strip(c: &City) -> Strip {
    let [a, b] = c.field.run.map(|c| Vec3::from(world::mid(c)));
    let r = c.field.strip[0];
    let dir = (b - a).with_y(0.0).normalize_or(Vec3::X);
    Strip { from: a.with_y((G + 1) as f32), dir, long: a.distance(b), wide: r.w().min(r.d()) as f32 }
}

/// Где самолёт над двором на секунде s: над краем крыши, поперёк кадра и немного от нас. Высота здесь не считается.
fn pass((eye, look): (Vec3, Vec3), s: f32) -> Vec3 {
    let view = (look - eye).with_y(0.0).normalize_or(Vec3::X);
    look + view * 5.0 + (view * 0.35 + right(view)).normalize() * (s - 3.5) * 27.0
}

/// Откуда смотреть на дом с земли: открытое место в полутора десятках метров, лучше со стороны, где окна заколочены и светит солнце.
fn yard(w: &World, r: Rect, home: Vec3, roof: f32, sun: Vec3) -> (Vec3, Vec3) {
    let mut best: Option<(f32, Vec3, Vec3)> = None;
    for (n, (dx, dz)) in [(0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)].into_iter().enumerate() {
        let n = n as f32;
        let out = Vec3::new(dx, 0.0, dz);
        let along = right(out);
        let (half, width) = if dx == 0.0 { ((r.d() as f32) / 2.0, r.w() as f32) } else { (r.w() as f32 / 2.0, r.d() as f32) };
        let face = home + out * half;
        // Доски на этой стороне.
        let mut boards = 0.0;
        let mut mid = Vec3::ZERO;
        for a in 0..=width as i32 {
            for y in 0..14 {
                for d in -1..=1 {
                    let p = face + along * (a as f32 - width / 2.0) + out * d as f32 + Vec3::Y * y as f32;
                    let q = world::cell(p.into());
                    if world::inside(q) && matches!(w.get(q), B::Planks | B::Boards) {
                        boards += 1.0;
                        mid += p;
                    }
                }
            }
        }
        let look = if boards > 0.0 { mid / boards } else { face + Vec3::Y * 2.6 };
        for a in -9..=9 {
            for far in [16.0, 20.0, 24.0, 28.0, 12.0, 33.0, 39.0, 46.0] {
                let p = face + out * far + along * a as f32 * 2.5;
                let y = land(w, p.x, p.z);
                let eye = p.with_y(y + 1.5);
                // Под кроной снимать можно, под крышей нечего.
                let over = world::cell(eye.into());
                let roofed = (over[1] + 1..NY).any(|y| world::inside([over[0], y, over[2]]) && w.get([over[0], y, over[2]]).solid() && !crate::blocks::leafy(w.get([over[0], y, over[2]])));
                if (y - home.y).abs() > 3.0 || roofed || !world::inside(over) || w.get(over) != B::Air {
                    continue;
                }
                // Сколько лучей от камеры доходит до фасада и до крыши.
                let open = [(-0.3, 1.5), (0.0, 1.5), (0.3, 1.5), (0.0, 5.0), (-0.3, 5.0), (0.3, 5.0), (0.0, (roof - home.y).min(16.0))]
                    .iter()
                    .filter(|(b, h)| {
                        let to = face + along * *b * width + out * 0.6 + Vec3::Y * *h;
                        let d = to - eye;
                        w.ray(eye.into(), d.normalize().into(), d.length() - 0.5, |b| b != B::Air).is_none()
                    })
                    .count() as f32;
                if open < 3.0 {
                    continue;
                }
                let score = open * 2.0 - if top(w, p.x, p.z) > y + 0.5 { 1.5 } else { 0.0 } + (boards.min(8.0)) * 0.6 + sun.dot(out) * 2.0 - (far - 9.0 - (roof - home.y) * 0.6).abs() * 0.12 - (a as f32).abs() * 0.2 - n * 0.01;
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, eye, look));
                }
            }
        }
    }
    best.map_or((home + sun * 24.0 + Vec3::Y * (roof - home.y + 6.0), home.with_y(roof)), |b| (b.1, b.2))
}

/// Подпись над домом: сколько дней назад оттуда вышли.
pub fn since(day: u32) -> String {
    let n = day.saturating_sub(1);
    match n {
        0 => "Отсюда вы вышли сегодня утром".into(),
        1 => "Отсюда вы вышли вчера".into(),
        n => {
            let word = match (n % 10, n % 100) {
                (1, k) if k != 11 => "день",
                (2..=4, k) if !(12..=14).contains(&k) => "дня",
                _ => "дней",
            };
            format!("Отсюда вы вышли {n} {word} назад")
        }
    }
}

/// Имена по спискам: улетели, остались, погибли.
pub fn roll(f: &Takeoff, names: &[String]) -> [Vec<String>; 3] {
    let of = |s: Seat| f.who.iter().zip(names).filter(|w| *w.0 == s).map(|w| w.1.clone()).collect();
    [of(Seat::Aboard), of(Seat::Stayed), of(Seat::Dead)]
}

/// Случайное число по номеру, 0..1.
pub fn dice(k: i32, n: u32) -> f32 {
    let h = ((k as u32).wrapping_mul(0x9E37_79B1) ^ n.wrapping_mul(0x85EB_CA77)).wrapping_mul(0x2C1B_3C6D);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65536.0
}
/// Поворот от a к b по короткой стороне, не быстрее step.
pub fn turn(a: f32, b: f32, step: f32) -> f32 {
    a + ((b - a + PI).rem_euclid(TAU) - PI).clamp(-step, step)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn takeoff(left: bool) -> Takeoff {
        Takeoff::new(&[Seat::Aboard, if left { Seat::Stayed } else { Seat::Dead }])
    }

    /// Планы закрывают сцену целиком, и длину её партия и клиент считают одинаково.
    #[test]
    fn shots_fill_the_scene() {
        for left in [false, true] {
            let f = takeoff(left);
            let bars: u32 = PLAN.iter().filter(|p| left || p.0 != Shot::Left).map(|p| p.1).sum();
            assert_eq!(bars, f.bars());
            assert_eq!(cue(&f, 0.0), (Shot::Wheel, 0.0));
            assert_eq!(cue(&f, f.length()).0, Shot::Names);
            assert_eq!((0..700).any(|t| cue(&f, t as f32 / 10.0).0 == Shot::Left), left);
            assert!((start(&f, Shot::Names) + 7.0 * BAR - f.length()).abs() < 1e-3);
        }
    }

    /// В каждом кадре камера смотрит на свежий воздух, самолёт не летит сквозь дома, и всё это — числа.
    #[test]
    fn camera_is_free_and_plane_clears_the_city() {
        for (seed, clock) in [(1, 2.0), (2, 14.0), (3, 5.0), (5, 22.0)] {
            let c = City::shared(seed, sim::Size::default());
            let p = Place::new(&c, clock);
            for left in [false, true] {
                let f = takeoff(left);
                for k in 0..(f.length() * 5.0) as i32 {
                    let (shot, s) = cue(&f, k as f32 / 5.0);
                    let v = p.frame(shot, s);
                    assert!(v.eye.is_finite() && v.plane.at.is_finite(), "{seed} {shot:?} {s}");
                    if !matches!(shot, Shot::Wing | Shot::Door) {
                        let e = world::cell(v.eye.translation.into());
                        assert!(!world::inside(e) || !c.w.get(e).solid(), "{seed} {shot:?} {s}: камера в {:?}", c.w.get(e));
                    }
                    if matches!(shot, Shot::Door | Shot::Home | Shot::Yard | Shot::Wall | Shot::Names | Shot::Left) {
                        let a = v.plane.at;
                        assert!(a.y > top(&c.w, a.x, a.z), "{seed} {shot:?} {s}: самолёт в доме");
                    }
                }
            }
        }
    }

    /// Самолёт в кадре не дрожит: на экране в 1440 строк при 60 кадрах в секунду нос, хвост, верх и концы крыльев идут плавно,
    /// их скорость от кадра к кадру меняется меньше чем на две точки.
    #[test]
    fn plane_does_not_tremble() {
        const DT: f32 = 1.0 / 60.0;
        let marks = [[0.0, 2.1, -4.5], [0.0, 2.5, 7.5], [0.0, 4.0, 1.0], [-9.0, 3.8, 0.0], [9.0, 3.8, 0.0]].map(Vec3::from);
        let mut worst = std::collections::BTreeMap::new();
        for seed in [1, 2, 5] {
            let c = City::shared(seed, sim::Size::default());
            let p = Place::new(&c, 5.0);
            for (shot, bars) in PLAN {
                // У конца полосы самолёт проходит прямо над камерой.
                let near = if shot == Shot::Fence { 20.0 } else { 0.0 };
                let see = |s: f32| -> [Option<Vec2>; 5] {
                    let v = p.frame(shot, s);
                    let (body, eye) = (v.plane.place(), v.eye.compute_affine().inverse());
                    marks.map(|m| {
                        let q = eye.transform_point3(body.transform_point(m));
                        // Точки экрана от его середины. Что за краем кадра, того не видно.
                        let at = Vec2::new(q.x, q.y) / -q.z * 720.0 / (v.fov / 2.0).tan();
                        (q.z < -0.5 && v.plane.at.distance(v.eye.translation) > near && at.x.abs() < 1280.0 && at.y.abs() < 720.0).then_some(at)
                    })
                };
                for k in 1..(bars as f32 * BAR / DT) as i32 {
                    let [a, b, c] = [k - 1, k, k + 1].map(|k| see(k as f32 * DT));
                    for i in 0..5 {
                        if let (Some(a), Some(b), Some(c)) = (a[i], b[i], c[i]) {
                            let w = worst.entry(format!("{shot:?}")).or_insert((0.0, 0, 0.0));
                            let d = (a + c - b * 2.0).length();
                            if d > w.0 {
                                *w = (d, seed, k as f32 * DT);
                            }
                        }
                    }
                }
            }
        }
        println!("{worst:?}");
        assert!(worst.values().all(|w| w.0 < 2.0), "{worst:?}");
    }

    /// Двор у дома нашёлся почти везде, а не пришлось снимать с крыши; самолёт в кадре провожающих виден и не меньше птицы.
    #[test]
    fn yard_is_found_and_leaving_plane_is_seen() {
        let (mut roofs, mut all) = (0, 0);
        for seed in 1..=8 {
            let c = City::shared(seed, sim::Size::default());
            let p = Place::new(&c, 14.0);
            all += 1;
            println!("{seed}: {} дом {:?}, крыша {}, двор {:?}", p.name, p.home, p.roof, p.yard);
            roofs += i32::from(p.yard.0.y > p.home.y + 8.0);
            for k in 0..=7 {
                let v = p.frame(Shot::Left, k as f32);
                let to = v.eye.compute_affine().inverse().transform_point3(v.plane.at + Vec3::Y * 2.0);
                let (up, side) = ((to.y / -to.z).atan(), (to.x / -to.z).atan());
                assert!(to.z < 0.0 && up.abs() < v.fov * 0.42 && side.abs() < v.fov * 0.7, "{seed}, {k} с: самолёт вне кадра {to:?}");
                assert!(to.length() < 330.0, "{seed}, {k} с: до самолёта {}", to.length());
            }
        }
        println!("дворов снято с крыши {roofs} из {all}");
        assert!(roofs * 5 <= all, "{roofs} из {all}");
    }

    #[test]
    fn days_are_russian() {
        assert_eq!([1, 2, 3, 6, 12, 22].map(since), ["сегодня утром", "вчера", "2 дня назад", "5 дней назад", "11 дней назад", "21 день назад"].map(|s| format!("Отсюда вы вышли {s}")));
    }
}
