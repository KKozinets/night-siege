//! Как звук идёт по городу: по комнатам через двери и окна, сквозь стены и перекрытия, а на улице свободно (N-01).
//! Дорога измеряется в клетках слышимости: клетка пути стоит одну, преграда — столько, сколько написано в data/hearing.ron.
use crate::*;

/// Числа слуха: data/hearing.ron. Сколько каждого вида зверь слышит дальше других, решает `Breeds`.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Hearing {
    pub muffle: Muffle,
    pub act: Acts,
    /// На какую долю дороги звука тело ошибается местом: чем дальше и чем больше стен, тем сильнее.
    pub blur: f32,
    /// Дальше этого след не виден, в клетках.
    pub marks: Marks,
}

/// Преграда съедает .0 клеток слышимости и ещё долю .1 от радиуса звука.
type Toll = (f32, f32);

#[derive(Deserialize, Clone, Copy, Debug, Default)]
pub struct Muffle {
    pub door: Toll,
    pub glass: Toll,
    pub wall: Toll,
    pub floor: Toll,
    /// Дом между источником и слушателем на улице: звук огибает его.
    pub corner: Toll,
}

/// Что делает тело, если до него дошло не меньше from клеток слышимости. most — сколько тел так ответит на один звук.
#[derive(Deserialize, Clone, Copy, Debug, Default)]
pub struct Acts {
    pub check: Act,
    pub run: Act,
    pub gather: Act,
    /// Очень громкий звук поднимает свободных тел на столько клеток вокруг.
    pub district: f32,
}
#[derive(Deserialize, Clone, Copy, Debug, Default)]
pub struct Act {
    pub from: f32,
    pub most: usize,
}

/// С какого расстояния заметен каждый след.
#[derive(Deserialize, Clone, Copy, Debug, Default)]
pub struct Marks {
    pub window: f32,
    pub breach: f32,
    pub boards: f32,
    pub blood: f32,
    pub shells: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bar {
    Free,
    Door,
    Glass,
    Wall,
}

/// Чем блок служит звуку. Мебель, заборы, машины и листва ему не мешают.
fn bar(b: B) -> Bar {
    match b {
        B::Door | B::Locked | B::Boards | B::Planks | B::Steel | B::SteelLocked => Bar::Door,
        B::Glass | B::Grate => Bar::Glass,
        B::Air | B::DoorOpen | B::Water | B::Ladder | B::Rail | B::Candle | B::Flowers | B::Crop | B::Cloth | B::Slime => Bar::Free,
        B::SteelOpen | B::Prop | B::Mat | B::Puddle | B::Sash | B::Rope => Bar::Free,
        B::Fence | B::Iron | B::Picket | B::Profile | B::Hedge | B::Leaves | B::Pine | B::Log | B::Post | B::Lamp | B::Bin | B::Cross => Bar::Free,
        B::Bed | B::Sofa | B::Table | B::Tv | B::Bath | B::Stove | B::Sink | B::Toilet | B::Chair | B::Bench | B::CarBody | B::CarGlass => Bar::Free,
        b if b.loot() || b.thing() => Bar::Free,
        _ => Bar::Wall,
    }
}

/// Окрестность, которую звук проходит по клеткам: столько в каждую сторону и столько вверх и вниз.
const WIDE: i32 = 36;
const TALL: i32 = 20;
const SIDE: i32 = WIDE * 2 + 1;
const HIGH: i32 = TALL * 2 + 1;
/// Больше стольких клеток один звук не обходит.
const MOST: usize = 14_000;
/// Стену толще этого звук не проходит.
const THICK: i32 = 3;
/// Ухо выше ног.
const EAR: f32 = 1.5;
/// Дальше стольких клеток от уха окно или дверь на улицу не ищут.
const EXIT: f32 = 11.0;
/// Выход рядом с другим, более громким, ничего не меняет.
const SAME: f32 = 2.0;
const UNSEEN: u8 = u8::MAX;

#[derive(Clone, Copy, Default)]
struct Spot {
    mark: u32,
    /// Дорога звука до клетки.
    cost: f32,
    /// Последний проём или стена на дороге, от источника: дальше звук расходится от них.
    from: [i8; 3],
    base: f32,
}

/// Рабочая память одного звука. Между звуками в ней ничего нужного нет.
#[derive(Default)]
pub(crate) struct Echo {
    mark: u32,
    seen: Vec<Spot>,
    /// Очередь по полклетки дороги.
    queue: Vec<Vec<(Cell, f32)>>,
    /// Верхняя стена или крыша столбца; UNSEEN — ещё не смотрели. Верно, пока в городе столько же изменённых клеток.
    tops: Vec<u8>,
    edits: usize,
    /// Где звук вышел под открытое небо и во что это обошлось.
    leaks: Vec<(f32, V3)>,
    mid: Cell,
    r: f32,
    law: Muffle,
}

impl Echo {
    /// Звук радиуса r в точке at. far — дорога, дальше которой его уже никто не услышит.
    pub(crate) fn spread(&mut self, w: &World, at: V3, r: f32, far: f32, law: &Muffle) {
        self.leaks.clear();
        self.mark = self.mark.wrapping_add(1);
        if self.seen.is_empty() || self.mark == 0 {
            self.seen.clear();
            self.seen.resize((SIDE * SIDE * HIGH) as usize, Spot::default());
            self.mark = 1;
        }
        if self.tops.is_empty() || self.edits != w.edits.len() {
            self.tops.clear();
            self.tops.resize((NX * NZ) as usize, UNSEEN);
            self.edits = w.edits.len();
        }
        (self.r, self.law) = (r, *law);
        let foot = cell(at);
        // Звук идёт на высоте груди. Если там преграда, он слышен по обе её стороны: в дверь стучат, окно разбивают.
        self.mid = [foot[0], foot[1] + 1, foot[2]];
        let here = [self.mid, foot].into_iter().find(|&c| bar(w.get(c)) == Bar::Free);
        if let Some(c) = here {
            if self.open(w, c) {
                self.leaks.push((0.0, [at[0], c[1] as f32 + 0.5, at[2]]));
                return;
            }
            self.push(c, 0.0, c, 0.0, far);
        } else {
            for d in SIDES {
                let c: Cell = std::array::from_fn(|k| self.mid[k] + d[k]);
                if bar(w.get(c)) == Bar::Free {
                    self.push(c, 1.0, c, 1.0, far);
                }
            }
        }
        let mut left = MOST;
        let mut k = 0;
        while k < self.queue.len() {
            while let Some((c, cost)) = self.queue[k].pop() {
                let s = self.seen[slot(self.mid, c).expect("в очереди только ближние клетки")];
                if s.cost < cost {
                    continue;
                }
                if left == 0 {
                    continue;
                }
                left -= 1;
                if left == 0 && self.leaks.is_empty() {
                    // Дом огромный и глухой: дальше звук идёт как сквозь ещё одну стену.
                    let t = self.toll(Bar::Wall, false);
                    self.leaks.push((cost + t, middle(c)));
                }
                if self.open(w, c) {
                    self.leak(cost, middle(c));
                    continue;
                }
                self.step(w, c, s, far);
            }
            k += 1;
        }
    }

    fn step(&mut self, w: &World, c: Cell, s: Spot, far: f32) {
        let here = bar(w.get(c));
        for d in SIDES {
            let next = |n: i32| -> Cell { std::array::from_fn(|k| c[k] + d[k] * n) };
            let n = next(1);
            let b = if inside(n) { bar(w.get(n)) } else { continue };
            match b {
                // Из двери в её же верхнюю половину звук не проходит преграду второй раз.
                b if b == Bar::Free || b == here => {
                    // Не короче прямой от последнего проёма, но и углы даром не даются.
                    let cost = (s.base + gap(self.place(s.from), n)).max(s.cost + 0.58);
                    self.push(n, cost, self.place(s.from), s.base, far);
                }
                Bar::Wall => {
                    let Some(k) = (2..=THICK + 1).find(|&k| inside(next(k)) && bar(w.get(next(k))) != Bar::Wall) else { continue };
                    let m = next(k);
                    if bar(w.get(m)) == Bar::Free {
                        let cost = s.cost + k as f32 + self.toll(Bar::Wall, d[1] != 0);
                        self.push(m, cost, m, cost, far);
                    }
                }
                b => {
                    let cost = s.cost + 1.0 + self.toll(b, false);
                    self.push(n, cost, n, cost, far);
                }
            }
        }
    }

    fn push(&mut self, c: Cell, cost: f32, from: Cell, base: f32, far: f32) {
        let Some(i) = slot(self.mid, c).filter(|_| cost < far) else { return };
        let s = &mut self.seen[i];
        if s.mark == self.mark && s.cost <= cost {
            return;
        }
        *s = Spot { mark: self.mark, cost, from: std::array::from_fn(|k| (from[k] - self.mid[k]) as i8), base };
        let k = (cost * 2.0) as usize;
        if self.queue.len() <= k {
            self.queue.resize_with(k + 1, Vec::new);
        }
        self.queue[k].push((c, cost));
    }

    fn place(&self, d: [i8; 3]) -> Cell {
        std::array::from_fn(|k| self.mid[k] + d[k] as i32)
    }

    fn toll(&self, b: Bar, down: bool) -> f32 {
        let t = match b {
            Bar::Free => return 0.0,
            Bar::Door => self.law.door,
            Bar::Glass => self.law.glass,
            Bar::Wall if down => self.law.floor,
            Bar::Wall => self.law.wall,
        };
        t.0 + t.1 * self.r
    }

    fn leak(&mut self, cost: f32, p: V3) {
        if self.leaks.iter().all(|l| l.0 + dist(l.1, p) > cost + SAME) {
            self.leaks.push((cost, p));
        }
    }

    /// Над клеткой нет ни крыши, ни балкона: звук уходит в небо и слышен по всей улице.
    fn open(&mut self, w: &World, c: Cell) -> bool {
        let t = &mut self.tops[(c[2] * NX + c[0]) as usize];
        if *t == UNSEEN {
            *t = w.column(c[0], c[2]).iter().rposition(|&b| bar(b) == Bar::Wall).unwrap_or(0) as u8;
        }
        c[1] > *t as i32
    }

    /// Дорога звука до ушей того, кто стоит в p. None — не слышно совсем.
    pub(crate) fn way(&mut self, w: &World, p: V3) -> Option<f32> {
        let ear = [p[0], p[1] + EAR, p[2]];
        let c = cell(ear);
        if !inside(c) {
            return None;
        }
        let inner = slot(self.mid, c).map(|i| self.seen[i]).filter(|s| s.mark == self.mark).map(|s| s.cost);
        if inner.is_some() {
            return inner;
        }
        // Ближе всех тот выход, от которого звук дойдёт громче.
        let (cost, from) = self.leaks.iter().map(|l| (l.0 + dist(l.1, ear), l.1)).min_by(|a, b| a.0.total_cmp(&b.0))?;
        let open = self.open(w, c);
        let exit = if open { 0.0 } else { self.exit(w, ear) };
        // Слушатель в доме: стену между ним и улицей уже посчитали.
        let l = dist(from, ear).max(1e-3);
        let shade = open && w.ray(from, std::array::from_fn(|k| (ear[k] - from[k]) / l), l, |b| bar(b) == Bar::Wall).is_some();
        Some(cost + exit + if shade { self.law.corner.0 + self.law.corner.1 * self.r } else { 0.0 })
    }

    /// Во что обходится звуку дорога с улицы до уха в доме: ближайшее окно, дверь или стена по восьми сторонам и вверх.
    fn exit(&mut self, w: &World, ear: V3) -> f32 {
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        const ROSE: [V3; 9] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [D, 0.0, D], [D, 0.0, -D], [-D, 0.0, D], [-D, 0.0, -D], [0.0, 1.0, 0.0]];
        // Из глубины дома и из подвала звук проходит две стены.
        let mut best = self.toll(Bar::Wall, false) + self.toll(Bar::Wall, true);
        for d in ROSE {
            let (mut sum, mut was, mut last) = (0.0, Bar::Free, cell(ear));
            for k in 1..=(EXIT * 2.0) as i32 {
                let far = k as f32 * 0.5;
                let c = cell(std::array::from_fn(|i| ear[i] + d[i] * far));
                if c == last {
                    continue;
                }
                last = c;
                if !inside(c) || sum + far >= best {
                    break;
                }
                let b = bar(w.get(c));
                if b != Bar::Free && b != was {
                    sum += self.toll(b, d[1] != 0.0);
                }
                was = b;
                if b == Bar::Free && self.open(w, c) {
                    best = best.min(sum + far);
                    break;
                }
            }
        }
        best
    }
}

const SIDES: [Cell; 6] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, 1, 0], [0, -1, 0]];

fn slot(mid: Cell, c: Cell) -> Option<usize> {
    let [x, y, z] = [c[0] - mid[0] + WIDE, c[1] - mid[1] + TALL, c[2] - mid[2] + WIDE];
    ((0..SIDE).contains(&x) && (0..HIGH).contains(&y) && (0..SIDE).contains(&z)).then_some(((z * SIDE + x) * HIGH + y) as usize)
}
fn gap(a: Cell, b: Cell) -> f32 {
    let [x, y, z]: Cell = std::array::from_fn(|k| a[k] - b[k]);
    ((x * x + y * y + z * z) as f32).sqrt()
}
fn middle(c: Cell) -> V3 {
    c.map(|v| v as f32 + 0.5)
}
