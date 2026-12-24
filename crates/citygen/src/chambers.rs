//! Счёт комнат готового города: сколько в каждой клеток пола вместе с мебелью. По нему видно, не тесно ли в домах.
use crate::*;
use world::*;

/// Меньше этого комнат в доме не бывает (просьба автора от 24.12.2026: «хотя бы по площади блоков 12-15»).
pub const ROOMY: i32 = 12;

/// Помещение между стенами и дверями.
#[derive(Clone, Debug)]
pub struct Chamber {
    pub place: usize,
    /// Угловая клетка.
    pub at: Cell,
    /// Клеток пола, занятые мебелью тоже считаются.
    pub area: i32,
    /// Из них свободных.
    pub free: i32,
    /// Самая длинная сторона и вторая.
    pub long: i32,
    pub short: i32,
    /// Лестничная клетка, холл или коридор подъезда: сюда выходят двери квартир или идёт марш.
    pub stairs: bool,
}

/// Стена, окно или дверь: за ней другая комната.
fn edge(b: B) -> bool {
    b.partition() || b.bearing() || b.door() || b.sealed() || matches!(b, B::Glass | B::Grate | B::Planks | B::Sash | B::Fence | B::Iron | B::Rail | B::Roof | B::RoofR)
}

/// Все помещения надземных этажей зданий, под крышей.
pub fn chambers(c: &City) -> Vec<Chamber> {
    let mut out = vec![];
    for (place, p) in c.places.iter().enumerate() {
        // Частный дом бывает поднят на блок.
        for y in (0..p.floors).flat_map(|f| [0, 1].map(|k| G + 1 + f * FLOOR + k)).filter(|y| p.kind == Kind::Village || (y - G - 1) % FLOOR == 0) {
            let r = p.r;
            let (w, n) = (r.w(), (r.w() * r.d()) as usize);
            let id = |x: i32, z: i32| ((z - r.z0) * w + x - r.x0) as usize;
            let floor = |x: i32, z: i32| {
                let b = c.w.get([x, y, z]);
                // У низкой мебели стены выше нет, у шкафа тоже: стена видна по виду блока.
                let low = c.w.get([x, y - 1, z]);
                // Штабель досок и головешки не выше пояса — вещь, а не стена.
                let wall = edge(b) && !((b.planking() || b == B::Burnt) && c.w.get([x, y + 1, z]) == B::Air);
                // Пол бывает прогоревшим, в слизи или под водой.
                !wall && (low.floor() || b == B::Crop || matches!(low, B::Slime | B::Burnt | B::Moss)) && (y + 1..y + 3 * FLOOR).any(|h| c.w.get([x, h, z]) != B::Air)
            };
            let mut seen = vec![false; n];
            for z in r.z0..=r.z1 {
                for x in r.x0..=r.x1 {
                    if seen[id(x, z)] || !floor(x, z) {
                        continue;
                    }
                    seen[id(x, z)] = true;
                    let mut q = vec![(x, z)];
                    let (mut k, mut free, mut stairs) = (0, 0, false);
                    while k < q.len() {
                        let (x, z) = q[k];
                        k += 1;
                        free += i32::from(c.w.get([x, y, z]).pass());
                        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            let (a, b) = (x + dx, z + dz);
                            // Проём марша, который пришёл снизу.
                            stairs |= r.has(a, b) && c.w.get([a, y, b]) == B::Air && matches!(c.w.get([a, y - 1, b]), B::Air | B::Stair);
                            stairs |= c.w.get([a, y, b]) == B::Stair || c.flats.contains_key(&[a, y, b]) && out_of(c, [x, y, z], [a, y, b]);
                            if r.has(a, b) && !seen[id(a, b)] && floor(a, b) {
                                seen[id(a, b)] = true;
                                q.push((a, b));
                            }
                        }
                    }
                    // Одна клетка — дно лифтовой шахты или место за трубой, это не комната.
                    if q.len() == 1 {
                        continue;
                    }
                    let (x0, x1) = (q.iter().map(|a| a.0).min().unwrap_or(x), q.iter().map(|a| a.0).max().unwrap_or(x));
                    let (z0, z1) = (q.iter().map(|a| a.1).min().unwrap_or(z), q.iter().map(|a| a.1).max().unwrap_or(z));
                    let (a, b) = (x1 - x0 + 1, z1 - z0 + 1);
                    out.push(Chamber { place, at: [x0, y, z0], area: q.len() as i32, free, long: a.max(b), short: a.min(b), stairs });
                }
            }
        }
    }
    out
}

/// Клетка у двери квартиры снаружи: на площадке плитка, а в квартире к двери не выходят двери соседей.
fn out_of(c: &City, from: Cell, door: Cell) -> bool {
    // Со стороны площадки рядом ступень или вторая дверь квартиры не дальше восьми шагов.
    let mut seen = std::collections::BTreeSet::from([from]);
    let mut q = std::collections::VecDeque::from([(from, 0)]);
    while let Some((a, n)) = q.pop_front() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let b = [a[0] + dx, a[1], a[2] + dz];
            if b != door && c.flats.contains_key(&b) || c.w.get(b) == B::Stair {
                return true;
            }
            if n < 14 && !edge(c.w.get(b)) && seen.insert(b) {
                q.push_back((b, n + 1));
            }
        }
    }
    false
}
