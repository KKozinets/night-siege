//! Какими путями попадают в здание и выходят из него: двери, подвал со двора, пожарная лестница, окна, соседний дом.
//! По этому счёту генератор добавляет домам недостающие входы (`entries`), а тесты проверяют, что из дома есть второй выход.
use crate::*;
use world::*;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Сколько в здании путей каждого вида.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Hash)]
pub struct Exits {
    /// Двери на улицу и во двор, открытые, запертые и заколоченные. Двустворчатая считается за одну.
    pub open: u32,
    pub locked: u32,
    pub boarded: u32,
    /// Проёмы без двери: пролом, ворота, недостроенный этаж.
    pub holes: u32,
    /// Окна первого этажа.
    pub windows: u32,
    /// Спуски со двора в подвал.
    pub cellar: u32,
    /// Лестницы по стене и сколько с них выходов на балконы и в двери этажей.
    pub ladders: u32,
    pub decks: u32,
    /// Дверь с крыши внутрь.
    pub roof: bool,
    /// Проходы в соседнее здание: проломы, доски между крышами.
    pub links: u32,
}
impl Exits {
    pub fn doors(&self) -> u32 {
        self.open + self.locked + self.boarded
    }
    /// Пути, которые не зависят друг от друга. Окно надо бить, поэтому все окна вместе не считаются.
    pub fn ways(&self) -> u32 {
        self.doors() + self.holes + self.cellar + u32::from(self.ladders > 0 && (self.roof || self.decks > 0)) + u32::from(self.links > 0)
    }
}

/// Клетки под открытым небом, куда доходят с улиц, не открывая дверей: улица, двор, траншея у подвала, крыльцо.
pub struct Outside {
    r: Rect,
    on: Vec<bool>,
    /// Высота улицы в каждом столбце: отсюда считаются клетки.
    level: Vec<u8>,
}
/// На столько клеток ниже улицы опускается примерка.
const DEEP: i32 = 4;
const TALL: i32 = 10;
impl Outside {
    pub fn new(c: &City) -> Self {
        let mut s = Outside::blank(&c.w, Rect::new(0, 0, NX - 1, NZ - 1));
        s.flood(&c.w, c.gates.iter().chain(&c.bridges).copied().collect());
        s
    }
    /// То же вокруг одного дома, быстрее обхода всего города: улицей считается всё, что доходит до края примерки.
    pub(crate) fn near(w: &World, r: Rect) -> Self {
        let r = Rect::new((r.x0 - 6).max(0), (r.z0 - 6).max(0), (r.x1 + 6).min(NX - 1), (r.z1 + 6).min(NZ - 1));
        let mut s = Outside::blank(w, r);
        let rim = (r.x0..=r.x1).flat_map(|x| [(x, r.z0), (x, r.z1)]).chain((r.z0..=r.z1).flat_map(|z| [(r.x0, z), (r.x1, z)]));
        s.flood(w, rim.map(|(x, z)| [x, w.level(x, z) + 1, z]).collect());
        s
    }
    fn blank(w: &World, r: Rect) -> Self {
        let level = (r.z0..=r.z1).flat_map(|z| (r.x0..=r.x1).map(move |x| w.level(x, z) as u8)).collect();
        Outside { r, on: vec![false; (r.w() * r.d() * TALL) as usize], level }
    }
    fn flood(&mut self, w: &World, from: Vec<Cell>) {
        let mut q: Vec<Cell> = from.into_iter().filter(|&c| self.fits(w, c)).collect();
        q.iter().for_each(|&c| self.mark(c));
        while let Some(o) = q.pop() {
            for (x, z) in SIDES {
                // Встать можно только на одной из трёх высот: опора одной — потолок другой.
                for y in [0, 1, -1] {
                    let n = [o[0] + x, o[1] + y, o[2] + z];
                    if self.has(n) {
                        break;
                    }
                    if !self.fits(w, n) {
                        continue;
                    }
                    // На ступень выше поднимаются, если над головой пусто; вниз сходят так же.
                    let head = if y > 0 { [o[0], o[1] + 2, o[2]] } else { [n[0], n[1] + 2, n[2]] };
                    if y == 0 || w.get(head).pass() {
                        self.mark(n);
                        q.push(n);
                    }
                    break;
                }
            }
        }
    }
    fn at(&self, c: Cell) -> Option<usize> {
        if !self.r.has(c[0], c[2]) {
            return None;
        }
        let k = (c[2] - self.r.z0) * self.r.w() + c[0] - self.r.x0;
        let y = c[1] - self.level[k as usize] as i32 + DEEP;
        (0..TALL).contains(&y).then_some((k * TALL + y) as usize)
    }
    pub fn has(&self, c: Cell) -> bool {
        self.at(c).is_some_and(|i| self.on[i])
    }
    fn mark(&mut self, c: Cell) {
        if let Some(i) = self.at(c) {
            self.on[i] = true;
        }
    }
    fn fits(&self, w: &World, c: Cell) -> bool {
        if self.at(c).is_none() || !w.stand(c) || shut(w.get(c)) || w.get(c) == B::Ladder {
            return false;
        }
        // Под крышей на полу комнаты уже не улица. Под аркой и балконом пол уличный.
        let under = w.get([c[0], c[1] - 1, c[2]]);
        let roof = |to: i32| (c[1] + 2..=to).any(|y| w.get([c[0], y, c[2]]).solid());
        let street = w.level(c[0], c[2]);
        if c[1] <= street { !roof(street) } else { !(under.floor() || matches!(under, B::Roof | B::Slime | B::Burnt) || under == B::Concrete && c[1] == street + 1) || !roof(c[1] + 16) }
    }
}

pub(crate) fn shut(b: B) -> bool {
    matches!(b, B::Door | B::DoorOpen | B::Locked | B::Boards)
}

/// Номер здания каждого столбца: верно первое, как в `place_at`.
pub fn plots(c: &City) -> Vec<u32> {
    let mut plan = vec![u32::MAX; (NX * NZ) as usize];
    for (i, p) in c.places.iter().enumerate().rev() {
        for z in p.r.z0.max(0)..=p.r.z1.min(NZ - 1) {
            for x in p.r.x0.max(0)..=p.r.x1.min(NX - 1) {
                plan[(z * NX + x) as usize] = i as u32;
            }
        }
    }
    plan
}

/// Сколько отдельных кучек в списке: соседние клетки — одна дверь, одно окно.
fn heaps(v: &mut Vec<Cell>) -> u32 {
    v.sort_unstable();
    v.dedup();
    let mut n = 0;
    while let Some(c) = v.pop() {
        n += 1;
        let mut q = vec![c];
        while let Some(c) = q.pop() {
            v.retain(|o| {
                let near = (o[0] - c[0]).abs() + (o[2] - c[2]).abs() <= 1 && (o[1] - c[1]).abs() <= 1;
                if near {
                    q.push(*o);
                }
                !near
            });
        }
    }
    n
}

/// Пути во все здания города, по порядку `places`.
pub fn exits(c: &City) -> Vec<Exits> {
    let (out, plan) = (Outside::new(c), plots(c));
    (0..c.places.len()).map(|i| exits_of(c, &out, &plan, i)).collect()
}

pub fn exits_of(c: &City, out: &Outside, plan: &[u32], i: usize) -> Exits {
    let (w, p) = (&c.w, &c.places[i]);
    let r = p.r;
    // Высота улицы у дома. Со стороны улицы земля бывает выше или ниже, поэтому в столбце двора счёт свой.
    let g = w.level(r.x0, r.z0);
    let mut e = Exits::default();
    let own = |x: i32, z: i32| inside([x, 0, z]) && plan[(z * NX + x) as usize] == i as u32;
    // Крыльцо, тамбур и выступ бывают за чертой участка.
    let near = |x: i32, z: i32| own(x, z) || (-3..=3).any(|a| own(x + a, z) || own(x, z + a)) && inside([x, 0, z]) && plan[(z * NX + x) as usize] == u32::MAX;
    let (mut open, mut locked, mut boarded, mut holes, mut panes, mut cellar) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    for x in r.x0 - 3..=r.x1 + 3 {
        for z in r.z0 - 3..=r.z1 + 3 {
            if !near(x, z) {
                continue;
            }
            for y in g - 3..=g + 4 {
                let n = [x, y, z];
                let b = w.get(n);
                if out.has(n) || !(b.pass() || b == B::Glass || b.solid()) {
                    continue;
                }
                for (a, d) in SIDES {
                    let o = [x + a, y, z + d];
                    let step = (-1..=1).any(|h| out.has([o[0], y + h, o[2]]));
                    if !step {
                        continue;
                    }
                    let deep = [x - a, y, z - d];
                    if shut(b) && !shut(w.get([x, y - 1, z])) {
                        let to = [0, -1, 1].iter().any(|h| { let t = [deep[0], y + h, deep[2]]; w.stand(t) && !out.has(t) });
                        if to && y <= g {
                            cellar.push(n);
                        } else if to {
                            match b { B::Locked => &mut locked, B::Boards => &mut boarded, _ => &mut open }.push(n);
                        }
                    } else if w.stand(n) && !shut(b) && b != B::Ladder && out.has(o) && own(x, z) {
                        if y <= g { cellar.push(n) } else { holes.push(n) }
                    } else if b == B::Glass && y > g && out.has([o[0], y - 1, o[2]]) && w.get([x, y + 1, z]) == B::Glass && w.stand([deep[0], y - 1, deep[2]]) {
                        panes.push(n);
                    }
                }
            }
        }
    }
    e.open = heaps(&mut open);
    e.locked = heaps(&mut locked);
    e.boarded = heaps(&mut boarded);
    e.holes = heaps(&mut holes);
    e.windows = heaps(&mut panes);
    e.cellar = heaps(&mut cellar);
    // Лестницы снаружи: стоят у стены и поднимаются хотя бы на этаж.
    for x in r.x0 - 3..=r.x1 + 3 {
        for z in r.z0 - 3..=r.z1 + 3 {
            let Some(low) = (g + 1..=g + 3).find(|&y| w.get([x, y, z]) == B::Ladder) else { continue };
            if !near(x, z) || !SIDES.iter().any(|(a, b)| (-1..=0).any(|h| out.has([x + a, low + h, z + b]))) || w.get([x, low + 3, z]) != B::Ladder {
                continue;
            }
            e.ladders += 1;
            for f in 1..=p.floors {
                // Дом на цоколе выше на блок. На плоской крыше балкона нет, а на чердак ведёт дверца.
                e.decks += u32::from((0..2).map(|h| g + 1 + f * FLOOR + h).any(|y| {
                    w.get([x, y, z]) == B::Ladder
                        && SIDES.iter().any(|(a, b)| {
                            let n = [x + a, y, z + b];
                            w.stand(n) && w.get(n) != B::Ladder && (f < p.floors || shut(w.get(n)))
                        })
                }));
            }
        }
    }
    let top = g + 1 + p.floors * FLOOR;
    let mut link = vec![];
    for x in r.x0..=r.x1 {
        for z in r.z0..=r.z1 {
            e.roof |= own(x, z) && (top..top + 6).any(|y| shut(w.get([x, y, z])));
            if x > r.x0 && x < r.x1 && z > r.z0 && z < r.z1 {
                continue;
            }
            for (a, b) in SIDES {
                if r.has(x + a, z + b) || !inside([x + a, 0, z + b]) {
                    continue;
                }
                let j = plan[((z + b) * NX + x + a) as usize];
                for y in g - 3..=top {
                    let (n, o) = ([x, y, z], [x + a, y, z + b]);
                    if !w.stand(n) || !w.stand(o) || out.has(n) || out.has(o) {
                        continue;
                    }
                    // Доска висит в пустоте между крышами.
                    let plank = j == u32::MAX && w.get([o[0], y - 1, o[2]]) == B::WoodD && y > g + 4 && !w.get([o[0], y - 2, o[2]]).solid();
                    if (j != u32::MAX && j != i as u32 && y < top) || plank {
                        link.push(n);
                    }
                }
            }
        }
    }
    e.links = heaps(&mut link);
    e
}
