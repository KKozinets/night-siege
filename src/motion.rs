//! Плавность движений: пружины, путь через опорные позы и переход между позами без скачка.
//! Всё считается по времени, а не по кадрам: на 30 и на 144 кадрах в секунду движение одно и то же.
use bevy::prelude::*;

/// Пружина без качания: толкнули — ушла и вернулась. rate — насколько жёсткая.
#[derive(Clone, Copy, Default, Debug)]
pub struct Spring {
    pub at: Vec3,
    v: Vec3,
}
impl Spring {
    pub fn step(&mut self, rate: f32, dt: f32) {
        let (k, e) = (self.v + self.at * rate, (-rate * dt).exp());
        self.at = (self.at + k * dt) * e;
        self.v = (self.v - k * rate * dt) * e;
    }
    /// Толкнуть так, чтобы отклонилась на by.
    pub fn push(&mut self, by: Vec3, rate: f32) {
        self.v += by * rate * std::f32::consts::E;
    }
    /// Догонять to: разгоняется и тормозит плавно, без рывка в начале.
    pub fn chase(&mut self, to: Vec3, rate: f32, dt: f32) {
        self.at -= to;
        self.step(rate, dt);
        self.at += to;
    }
}

/// То же для одного числа.
#[derive(Clone, Copy, Default, Debug)]
pub struct Soft {
    pub x: f32,
    v: f32,
}
impl Soft {
    pub fn new(x: f32) -> Self {
        Soft { x, v: 0.0 }
    }
    pub fn chase(&mut self, to: f32, rate: f32, dt: f32) -> f32 {
        let (y, e) = (self.x - to, (-rate * dt).exp());
        let k = self.v + y * rate;
        self.x = to + (y + k * dt) * e;
        self.v = (self.v - k * rate * dt) * e;
        self.x
    }
}

/// Плавный ход от 0 к 1.
pub fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}
/// Доля пути от a до b, плавная.
pub fn part(t: f32, a: f32, b: f32) -> f32 {
    soft((t - a) / (b - a))
}

/// Путь через опорные точки. Проходит каждую, не останавливаясь на промежуточных и не вылетая за них:
/// наклон в точке — среднее гармоническое соседних отрезков, а там, где путь разворачивается, ноль.
pub fn path<const N: usize>(t: f32, k: &[(f32, [f32; N])]) -> [f32; N] {
    let n = k.len();
    if n == 1 || t <= k[0].0 {
        return k[0].1;
    }
    if t >= k[n - 1].0 {
        return k[n - 1].1;
    }
    let j = k.iter().position(|k| k.0 > t).unwrap_or(n - 1).max(1);
    let h = |i: usize| (k[i + 1].0 - k[i].0).max(1e-5);
    let x = (t - k[j - 1].0) / h(j - 1);
    std::array::from_fn(|c| {
        let d = |i: usize| (k[i + 1].1[c] - k[i].1[c]) / h(i);
        let slope = |i: usize| {
            if i == 0 || i == n - 1 {
                return 0.0;
            }
            let (a, b) = (d(i - 1), d(i));
            if a * b <= 0.0 {
                return 0.0;
            }
            let (p, q) = (2.0 * h(i) + h(i - 1), h(i) + 2.0 * h(i - 1));
            (p + q) / (p / a + q / b)
        };
        let (a, b, m, n) = (k[j - 1].1[c], k[j].1[c], slope(j - 1) * h(j - 1), slope(j) * h(j - 1));
        let (x2, x3) = (x * x, x * x * x);
        a * (2.0 * x3 - 3.0 * x2 + 1.0) + m * (x3 - 2.0 * x2 + x) + b * (3.0 * x2 - 2.0 * x3) + n * (x3 - x2)
    })
}
/// То же для поз. Повороты идут через соседние положения, между двумя соседними не больше полуоборота.
pub fn poses(t: f32, k: &[(f32, Transform)]) -> Transform {
    let mut last = k[0].1.rotation;
    let all: Vec<(f32, [f32; 7])> = k
        .iter()
        .map(|(t, p)| {
            let q = if last.dot(p.rotation) < 0.0 { -p.rotation } else { p.rotation };
            last = q;
            (*t, [p.translation.x, p.translation.y, p.translation.z, q.x, q.y, q.z, q.w])
        })
        .collect();
    let v = path(t, &all);
    Transform::from_xyz(v[0], v[1], v[2]).with_rotation(Quat::from_xyzw(v[3], v[4], v[5], v[6]).normalize())
}

/// Переход без скачка: когда меняется то, что ведёт руку, разница с прошлым кадром не пропадает, а тает.
#[derive(Clone, Copy, Debug, Default)]
pub struct Blend {
    id: u32,
    /// Что было на экране в прошлом кадре.
    last: Option<Transform>,
    shift: Vec3,
    twist: Quat,
    left: f32,
    len: f32,
}
impl Blend {
    /// `id` — чем сейчас ведётся движение; когда оно меняется, на переход уходит secs.
    pub fn ease(&mut self, id: u32, to: Transform, secs: f32, dt: f32) -> Transform {
        if id != self.id {
            if let Some(was) = self.last {
                (self.shift, self.twist) = (was.translation - to.translation, was.rotation * to.rotation.inverse());
                if self.twist.w < 0.0 {
                    self.twist = -self.twist;
                }
                (self.left, self.len) = (secs, secs);
            }
            self.id = id;
        }
        self.left = (self.left - dt).max(0.0);
        let k = if self.left > 0.0 { soft(self.left / self.len) } else { 0.0 };
        let out = if k > 0.0 { Transform { translation: to.translation + self.shift * k, rotation: Quat::IDENTITY.slerp(self.twist, k) * to.rotation, scale: to.scale } } else { to };
        self.last = Some(out);
        out
    }
    pub fn forget(&mut self) {
        *self = Blend { id: self.id, ..default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Пружина приходит туда же, на скольких бы кадрах её ни считали.
    #[test]
    fn springs_do_not_depend_on_frames() {
        let run = |fps: u32| {
            let (mut s, mut v) = (Soft::default(), Spring::default());
            v.push(Vec3::X, 20.0);
            for _ in 0..fps / 5 {
                s.chase(1.0, 9.0, 1.0 / fps as f32);
                v.step(20.0, 1.0 / fps as f32);
            }
            (s.x, v.at.x)
        };
        let (a, b) = (run(30), run(240));
        assert!((a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3, "{a:?} {b:?}");
    }

    /// Путь проходит через точки, нигде не ломается и на промежуточных не стоит.
    #[test]
    fn path_flows_through_knots() {
        let k = [(0.0, [0.0]), (0.2, [1.0]), (0.5, [3.0]), (0.7, [3.0]), (1.0, [0.0])];
        for (t, v) in k {
            assert!((path(t, &k)[0] - v[0]).abs() < 1e-4);
        }
        let v = |t: f32| (path(t + 5e-4, &k)[0] - path(t - 5e-4, &k)[0]) / 1e-3;
        assert!(v(0.2) > 3.0 && v(0.6).abs() < 1e-3);
        for n in 1..995 {
            let t = n as f32 / 1000.0;
            assert!((v(t + 1e-3) - v(t)).abs() < 0.4 && path(t, &k)[0] < 3.0001, "{t}");
        }
    }

    /// Поза сменилась разом, а на экране ушла плавно и пришла точно.
    #[test]
    fn blend_hides_the_jump() {
        let mut b = Blend::default();
        let (one, two) = (Transform::from_xyz(0.0, 0.0, 0.0), Transform::from_xyz(1.0, 0.0, 0.0).with_rotation(Quat::from_rotation_y(1.0)));
        b.ease(1, one, 0.2, 0.01);
        let mut was = one;
        for _ in 0..25 {
            let now = b.ease(2, two, 0.2, 0.01);
            assert!(now.translation.distance(was.translation) < 0.1);
            was = now;
        }
        assert!(was.translation.distance(two.translation) < 1e-5 && was.rotation.angle_between(two.rotation) < 1e-3);
    }
}
