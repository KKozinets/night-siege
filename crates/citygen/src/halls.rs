//! Просторные комнаты, которым чертёж не дал вещей: коридоры школ и участков, холлы коттеджей, комнаты разорённых квартир.
//! Ставит лавки, стулья, столы и диваны вдоль стен. Обыскивать в них нечего, поэтому добыча города не меняется.
use crate::city::*;
use world::*;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

impl City {
    pub(crate) fn halls(&mut self) {
        // Свой генератор: остальной город от этих вещей не сдвигается.
        let mut r = Rng::new(self.r.0 ^ 0x4A11);
        for i in 0..self.places.len() {
            let (area, kind, floors) = (self.places[i].r, self.places[i].kind, self.places[i].floors);
            let home = match kind {
                Kind::Flat | Kind::Village => true,
                Kind::School | Kind::Police | Kind::Hospital | Kind::Army => false,
                _ => continue,
            };
            for f in 0..floors.max(1) {
                let y = G + 1 + f * FLOOR;
                let mut seen = vec![false; (area.w() * area.d()) as usize];
                for z in area.z0..=area.z1 {
                    for x in area.x0..=area.x1 {
                        let room = self.chamber(area, y, (x, z), &mut seen);
                        if room.len() >= 12 {
                            self.fill_hall(y, &room, kind, home, &mut r);
                        }
                    }
                }
            }
        }
    }

    /// Свободная клетка комнаты: под ногами настеленный пол, над головой потолок.
    fn walkable(&self, y: i32, (x, z): (i32, i32)) -> bool {
        self.w.get([x, y - 1, z]).floor() && self.w.get([x, y, z]) == B::Air && self.w.get([x, y + 1, z]) == B::Air && (y + 2..=y + FLOOR).any(|h| self.w.get([x, h, z]).solid())
    }
    /// Комната, в которой лежит клетка, если её ещё не обошли.
    fn chamber(&self, area: Rect, y: i32, from: (i32, i32), seen: &mut [bool]) -> Vec<(i32, i32)> {
        let slot = |c: (i32, i32)| ((c.1 - area.z0) * area.w() + c.0 - area.x0) as usize;
        let mut room = vec![];
        if seen[slot(from)] || !self.walkable(y, from) {
            return room;
        }
        seen[slot(from)] = true;
        room.push(from);
        let mut k = 0;
        while k < room.len() {
            for d in SIDES {
                let n = (room[k].0 + d.0, room[k].1 + d.1);
                if area.has(n.0, n.1) && !seen[slot(n)] && self.walkable(y, n) {
                    seen[slot(n)] = true;
                    room.push(n);
                }
            }
            k += 1;
        }
        room
    }

    fn fill_hall(&mut self, y: i32, room: &[(i32, i32)], kind: Kind, home: bool, r: &mut Rng) {
        let get = |c: &City, x: i32, h: i32, z: i32| c.w.get([x, y + h, z]);
        let near = |c: &City, ok: &dyn Fn(B) -> bool| room.iter().flat_map(|c| SIDES.map(|d| (c.0 + d.0, c.1 + d.1))).filter(|n| (0..2).any(|h| ok(get(c, n.0, h, n.1)))).collect::<Set<_>>().len();
        let things = near(self, &|b| b.solid() && (b.loot() || matches!(b, B::Bed | B::Sofa | B::Table | B::Tv | B::Bath | B::Stove | B::Sink | B::Toilet | B::Chair | B::Bench)));
        // Площадка подъезда пустая и должна быть. Комната без окна — тёмный коридор.
        let landing = kind == Kind::Flat && near(self, &|b| matches!(b, B::Stair | B::Ladder)) > 0 || kind == Kind::Flat && get(self, room[0].0, -1, room[0].1) == B::Tile;
        if landing || things * 12 > room.len() || near(self, &|b| b == B::Glass) == 0 {
            return;
        }
        let mut free: Vec<(i32, i32)> = room.to_vec();
        for _ in 0..(room.len() / 9).clamp(1, 6) {
            let set: &[B] = match (home, r.range(0, 5)) {
                (true, 0 | 1) => &[B::Sofa, B::Sofa],
                (true, 2 | 3) => &[B::Table, B::Chair],
                (false, 0 | 1 | 2) => &[B::Bench, B::Bench],
                (false, 3) => &[B::Table, B::Chair],
                _ => &[B::Chair],
            };
            // Место у глухой стены, перед ним проход в три клетки: комната остаётся одним куском, двери не загорожены.
            let can: Vec<Vec<(i32, i32)>> = free
                .iter()
                .flat_map(|&(x, z)| {
                    SIDES.map(|back| {
                        let along = (back.1.abs(), back.0.abs());
                        (0..set.len() as i32).map(|n| (x + along.0 * n, z + along.1 * n)).map(move |s| (s, back, along)).collect::<Vec<_>>()
                    })
                })
                .filter(|v| {
                    v.iter().all(|&((x, z), back, along)| {
                        let wall = (0..2).all(|h| {
                            let b = get(self, x + back.0, h, z + back.1);
                            // Шкаф или ящик — не стена: к нему нужен подход.
                            b.solid() && !b.loot() && !matches!(b, B::Door | B::Locked | B::Boards)
                        });
                        let front = (-1..=1).all(|n| free.contains(&(x - back.0 + along.0 * n, z - back.1 + along.1 * n)));
                        let door = (-1..=1).map(|n| get(self, x + along.0 * n, 0, z + along.1 * n)).any(|b| b.loot() || matches!(b, B::Door | B::DoorOpen | B::Locked | B::Boards | B::Ladder | B::Stair));
                        // Проход перед местом не должен быть и проходом к двери напротив.
                        let past = matches!(get(self, x - 2 * back.0, 0, z - 2 * back.1), B::Door | B::Locked | B::Ladder | B::Stair);
                        // К ящику сбоку остаётся другой подход.
                        let shut = SIDES.iter().map(|d| (x + d.0, z + d.1)).any(|n| {
                            get(self, n.0, 0, n.1).loot() && !SIDES.iter().map(|d| (n.0 + d.0, n.1 + d.1)).any(|a| self.w.stand([a.0, y, a.1]) && !v.iter().any(|s| s.0 == a))
                        });
                        free.contains(&(x, z)) && wall && front && !door && !past && !shut && [x, y, z] != self.start
                    })
                })
                .map(|v| v.into_iter().map(|s| s.0).collect())
                .collect();
            if can.is_empty() {
                return;
            }
            let spots = &can[r.range(0, can.len() as i32) as usize];
            for (&(x, z), &b) in spots.iter().zip(set) {
                self.w.put(x, y, z, b);
                // Вещи стоят порознь: рядом с занятой клеткой следующую не ставят.
                free.retain(|c| (c.0 - x).abs() + (c.1 - z).abs() > 1);
            }
        }
    }
}
