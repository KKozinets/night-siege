//! Кому какая комната: назначение решает то, как комнаты соединены дверями, а не только их размер.
//!
//! Дверь квартиры ведёт в прихожую или в большую общую комнату. Санузел всегда тупиковый и не бывает у порога.
//! Через спальню не ходят: проходная комната — гостиная, кухня или вторая прихожая. Те же правила проверяет тест `real`.
use crate::city::*;
use crate::rooms::*;
use world::*;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Больше этого прихожая уже комната.
const HALL: i32 = 20;
/// Больше этого санузла не бывает.
const WASH: i32 = 24;

/// Что за жильё чертят.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Home {
    /// Всё на одном этаже: и кухня, и спальни.
    Flat,
    /// Комнаты сдают порознь, кухня общая.
    Shared,
    /// Нижний этаж своего дома: спят наверху.
    Down,
    Up,
}

/// Комната готового города и её назначение.
#[derive(Clone, Copy, Debug)]
pub struct Chart {
    /// Угловая клетка и противоположный угол.
    pub at: Cell,
    pub to: (i32, i32),
    pub role: Role,
    /// Чем живут хозяева: по этому выбирают отделку и мебель. У всех комнат жилья одно.
    pub taste: Taste,
    /// Номер жилья: у комнат одной квартиры или этажа своего дома он общий.
    pub home: u32,
}
impl Chart {
    pub fn has(&self, c: Cell) -> bool {
        c[1] == self.at[1] && c[0] >= self.at[0] && c[0] <= self.to.0 && c[2] >= self.at[2] && c[2] <= self.to.1
    }
    pub(crate) fn area(&self) -> i32 {
        (self.to.0 - self.at[0] + 1) * (self.to.1 - self.at[2] + 1)
    }
}

/// Комнаты, до которых от from не дойти, если закрыть комнату shut. Номер за последней комнатой не закрывает ничего.
fn beyond(near: &[Vec<usize>], from: usize, shut: usize) -> Vec<usize> {
    let mut seen = vec![false; near.len() + 1];
    seen[shut] = true;
    let mut q = if from == shut { vec![] } else { vec![from] };
    q.iter().for_each(|&i| seen[i] = true);
    while let Some(i) = q.pop() {
        for &n in &near[i] {
            if !seen[n] {
                seen[n] = true;
                q.push(n);
            }
        }
    }
    (0..near.len()).filter(|&i| !seen[i]).collect()
}

impl City {
    /// Чем была комната, где стоит эта клетка. Санузел в углу большой комнаты меньше её, поэтому берётся меньшая.
    pub fn role_at(&self, c: Cell) -> Option<Role> {
        self.room_at(c).map(|r| r.role)
    }
    pub fn room_at(&self, c: Cell) -> Option<&Chart> {
        self.rooms.iter().filter(|r| r.has(c)).min_by_key(|r| r.area())
    }
    /// Записывает комнаты одного жилья.
    pub(crate) fn chart(&mut self, p: Pen, y: i32, rooms: &[Room], taste: Taste) {
        let home = self.rooms.last().map_or(0, |r| r.home + 1);
        for rm in rooms {
            let q = p.rect((rm.r.x0, rm.r.z0), (rm.r.x1, rm.r.z1));
            self.rooms.push(Chart { at: [q.x0, y, q.z0], to: (q.x1, q.z1), role: rm.role, taste, home });
        }
    }
    /// То же в осях чертежа, пока дом строится: смотрит только на последние комнаты.
    pub(crate) fn wet_room(&self, p: Pen, u: i32, y: i32, v: i32) -> bool {
        let (x, z) = p.at(u, v);
        self.rooms.iter().rev().take(80).filter(|r| r.has([x, y, z])).min_by_key(|r| r.area()).is_some_and(|r| r.role == Role::Bath)
    }

    /// С какими комнатами соединена каждая: дверью, аркой или без стены.
    pub(crate) fn links(&self, p: Pen, y: i32, rooms: &[Room]) -> Vec<Vec<usize>> {
        let of = |c: (i32, i32)| rooms.iter().position(|r| r.has(c));
        let pass = |c: (i32, i32)| (0..2).all(|h| matches!(self.look(p, c.0, y + h, c.1), B::Air | B::Door | B::Locked));
        let mut out = vec![vec![]; rooms.len()];
        for (i, rm) in rooms.iter().enumerate() {
            for u in rm.r.x0..=rm.r.x1 {
                for v in rm.r.z0..=rm.r.z1 {
                    if !rm.has((u, v)) || !pass((u, v)) {
                        continue;
                    }
                    for d in SIDES {
                        let (n, m) = ((u + d.0, v + d.1), (u + 2 * d.0, v + 2 * d.1));
                        if rm.has(n) || !pass(n) {
                            continue;
                        }
                        let to = of(n).or_else(|| if pass(m) { of(m) } else { None });
                        if let Some(j) = to.filter(|j| *j != i)
                            && !out[i].contains(&j) {
                                out[i].push(j);
                            }
                    }
                }
            }
        }
        out
    }
    fn first_room(rooms: &[Room], e: &Entry) -> usize {
        rooms.iter().position(|r| r.has(e.at)).unwrap_or(0)
    }
    fn size_of(rm: &Room) -> i32 {
        rm.r.w() * rm.r.d() - rm.not.map_or(0, |n| (n.w() + 1) * (n.d() + 1))
    }
    /// Тупиковые комнаты, годные под санузел.
    fn nooks(rooms: &[Room], near: &[Vec<usize>], from: usize) -> Vec<usize> {
        (0..rooms.len()).filter(|&i| i != from && near[i].len() == 1 && !matches!(rooms[i].role, Role::Hall | Role::Salon) && Self::size_of(&rooms[i]) <= WASH).collect()
    }
    /// Есть куда поставить ванну, не проходя через неё.
    pub(crate) fn washable(&self, p: Pen, y: i32, rooms: &[Room], e: &Entry) -> bool {
        !Self::nooks(rooms, &self.links(p, y, rooms), Self::first_room(rooms, e)).is_empty()
    }
    /// Чертёж похож на жильё: до всех комнат есть путь, есть место под санузел, проходных комнат не больше двух.
    pub(crate) fn livable(&self, p: Pen, y: i32, rooms: &[Room], e: &Entry, open: bool) -> bool {
        let (near, from) = (self.links(p, y, rooms), Self::first_room(rooms, e));
        let hall = open || e.inner || rooms[from].role == Role::Hall || Self::size_of(&rooms[from]) <= HALL;
        let through = (0..rooms.len()).filter(|&i| i != from && rooms[i].role != Role::Hall && !beyond(&near, from, i).is_empty()).count();
        let reach = beyond(&near, from, rooms.len());
        let small = rooms.len() == 1 && rooms[0].r.w() * rooms[0].r.d() < 40;
        hall && reach.is_empty() && through <= 2 && (small || !Self::nooks(rooms, &near, from).is_empty())
    }

    /// Раздаёт комнатам назначения.
    pub(crate) fn assign(&mut self, p: Pen, y: i32, rooms: &mut [Room], e: &Entry, home: Home) {
        use Role::*;
        let (near, from) = (self.links(p, y, rooms), Self::first_room(rooms, e));
        let size: Vec<i32> = rooms.iter().map(Self::size_of).collect();
        let lit: Vec<bool> = rooms.iter().map(|rm| {
            let r = rm.r;
            (r.x0 - 1..=r.x1 + 1).any(|u| (r.z0 - 1..=r.z1 + 1).any(|v| !r.has(u, v) && self.look(p, u, y + 1, v) == B::Glass))
        }).collect();
        // Что начерчено прихожей или общей комнатой с кухней, тем и остаётся. Остальным место назначат ниже.
        let mut role: Vec<Option<Role>> = rooms.iter().map(|r| matches!(r.role, Hall | Salon).then_some(r.role)).collect();
        // Тёмная комната скорее станет санузлом, чем такая же с окном.
        if let Some(i) = Self::nooks(rooms, &near, from).into_iter().min_by_key(|&i| size[i] * 2 + if lit[i] { 5 } else { 0 }) {
            role[i] = Some(Bath);
        }
        let has = |role: &[Option<Role>], what: &[Role]| role.iter().position(|r| r.is_some_and(|r| what.contains(&r)));
        let rest = |role: &[Option<Role>]| (0..role.len()).filter(|&i| role[i].is_none()).count() as i32;
        if role[from].is_none() {
            let others = rest(&role) - 1;
            role[from] = Some(match home {
                Home::Flat | Home::Shared | Home::Down if others == 0 && has(&role, &[Hall, Salon]).is_none() => if home == Home::Down { Salon } else { Studio },
                Home::Up if others == 0 => Sleep,
                Home::Up => if size[from] <= HALL { Hall } else { Living },
                // Дверь из холла своего дома: прихожая там уже была.
                _ if e.inner => if others < 2 && home == Home::Down { Salon } else { Living },
                _ if size[from] <= HALL => Hall,
                Home::Shared => Hall,
                _ => Salon,
            });
        }
        // Проходные комнаты.
        for i in 0..rooms.len() {
            if role[i].is_some() {
                continue;
            }
            let cut = beyond(&near, from, i);
            if cut.is_empty() {
                continue;
            }
            role[i] = Some(if size[i] <= 16 && cut.len() > 1 {
                Hall
            } else if home == Home::Shared && has(&role, &[Kitchen]).is_none() {
                Kitchen
            } else if has(&role, &[Living, Salon]).is_none() {
                Living
            } else if home != Home::Up && has(&role, &[Kitchen, Salon]).is_none() {
                Kitchen
            } else {
                Study
            });
        }
        let mut left: Vec<usize> = (0..rooms.len()).filter(|&i| role[i].is_none()).collect();
        left.sort_by_key(|&i| (size[i], i));
        if home != Home::Up && has(&role, &[Kitchen, Salon, Studio]).is_none() {
            // Кухня с окном, если такая есть, и не самая большая комната.
            let k = left.iter().position(|&i| lit[i]).unwrap_or(0);
            if left.is_empty() {
                let i = has(&role, &[Living]).unwrap_or(from);
                role[i] = Some(Salon);
            } else {
                let i = left.remove(k);
                role[i] = Some(Kitchen);
            }
        }
        match home {
            Home::Shared => left.iter().for_each(|&i| role[i] = Some(Lodger)),
            Home::Down => {
                if has(&role, &[Living, Salon]).is_none() && let Some(i) = left.pop() {
                    role[i] = Some(Living);
                }
                for i in left {
                    role[i] = Some(if size[i] < 16 { Pantry } else { Study });
                }
            }
            Home::Flat | Home::Up => {
                let flat = home == Home::Flat;
                if flat && left.is_empty() && has(&role, &[Studio]).is_none() {
                    // Спать негде: спят в единственной комнате.
                    if let Some(i) = has(&role, &[Living]) {
                        role[i] = Some(Single);
                    } else if let Some(i) = has(&role, &[Salon, Kitchen]) {
                        role[i] = Some(Studio);
                    }
                }
                if !flat && left.is_empty() && let Some(i) = has(&role, &[Living, Study]).or_else(|| has(&role, &[Hall])) {
                    // Наверху одна комната и санузел при ней: это спальня.
                    role[i] = Some(Sleep);
                }
                let lone = left.len() == 1 && has(&role, &[Living, Salon]).is_none();
                if flat && left.len() > 1 && has(&role, &[Living, Salon]).is_none() {
                    role[left.pop().unwrap_or(from)] = Some(Living);
                }
                for (n, &i) in left.iter().rev().enumerate() {
                    role[i] = Some(if n == 0 {
                        if lone && flat { Single } else { Sleep }
                    } else if size[i] < 16 && self.r.chance(0.35) {
                        Pantry
                    } else {
                        self.r.pick(&[Kids, Kids, Study, Sleep])
                    });
                }
            }
        }
        for (rm, r) in rooms.iter_mut().zip(role) {
            rm.role = r.unwrap_or(Hall);
        }
        // В санузел, спальню и кладовую ведёт дверь, а не арка.
        for i in 0..rooms.len() {
            if !matches!(rooms[i].role, Bath | Sleep | Kids | Lodger | Pantry) {
                continue;
            }
            let r = rooms[i].r;
            for s in (r.x0..=r.x1).flat_map(|u| (r.z0..=r.z1).map(move |v| (u, v))).filter(|s| rooms[i].has(*s)) {
                for d in SIDES {
                    let (n, m) = ((s.0 + d.0, s.1 + d.1), (s.0 + 2 * d.0, s.1 + 2 * d.1));
                    if self.look(p, n.0, y, n.1) == B::Air && !rooms.iter().any(|r| r.has(n)) && rooms.iter().any(|r| r.has(m)) {
                        self.way(p, y, n, false);
                    }
                }
            }
        }
    }
}
