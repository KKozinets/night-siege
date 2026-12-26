//! Сценки: в городе каждая одна. Вещи расставлены так, как сказано в записке, поэтому по комнате видно, что здесь было.
//!
//! Записка лежит у тела или в ящике рядом. Правила для текстов те же, что в `tales` (Q-10): кто пишет, где и что случилось.
//! Место ищут в готовом городе. Вещи ставят на свободный пятачок, вокруг которого остаётся проход, так что дорогу они не
//! закрывают. Не нашлось места — сценки в этом городе нет. Случай свой, остальной город от сценок не меняется.
use crate::city::*;
use world::*;

/// Что стоит на месте и что написано. Проверка смотрит, что вещи из `props` правда рядом с запиской.
pub struct Scene {
    pub name: &'static str,
    pub props: &'static [(B, usize)],
    pub text: &'static str,
}
pub const SCENES: [Scene; 15] = [
    Scene {
        name: "шахматы",
        props: &[(B::Table, 1), (B::Chair, 2)],
        text: "«Доску сожгли, играем по памяти. Аркадий сходил ладьёй на е5 и ушёл за водой. Жду второй вечер. Ефим Львович».",
    },
    Scene {
        name: "собрание",
        props: &[(B::Toys, 3), (B::Candle, 1)],
        text: "«Собрание игрушек. Решали, кто пойдёт за водой. Выбрали меня. Кирилл, 8 лет».",
    },
    Scene {
        name: "три холста",
        props: &[(B::Easel, 3)],
        text: "«Рисую двор из окна, по картине в день. На первой они стоят спиной, на второй боком, на третьей смотрят на меня. Вера Павловна».",
    },
    Scene {
        name: "вешалки",
        props: &[(B::Hanger, 3)],
        text: "«Не стреляйте, это пальто на вешалках. С порога кажется, что нас тут много. Михеев».",
    },
    Scene {
        name: "часовщик",
        props: &[(B::Clock, 6)],
        text: "«Завожу часы каждый вечер. Если стоят, значит, меня больше нет, берите, что пригодится. Зельдин».",
    },
    Scene {
        name: "аквариумы",
        props: &[(B::Aquarium, 3)],
        text: "«Если зайдёте, покормите рыб. Воду отсюда не пейте, меня рвало до утра. Толик».",
    },
    Scene {
        name: "унитаз на крыше",
        props: &[(B::Toilet, 1), (B::Crate, 1)],
        text: "«Воды в доме нет, поэтому туалет теперь на крыше. Идёте сюда, кашляйте на лестнице. Семён».",
    },
    Scene {
        name: "барабанщик",
        props: &[(B::Barrel, 6)],
        text: "«Наташа, я на крыше, бью в бочки. Они пойдут на стук, а вы с детьми бегите через двор. Игорь».",
    },
    Scene {
        name: "концерт",
        props: &[(B::Piano, 2), (B::Chair, 1)],
        text: "«Играл для пятерых. Потом подошли эти, человек тридцать, и мои ушли. Пока играю, не трогают. Лев Наумович».",
    },
    Scene {
        name: "таксофон",
        props: &[(B::Booth, 2)],
        text: "«Гудок в трубке есть. Звоню домой, там занято. А живу я один. Коля».",
    },
    Scene {
        name: "спор",
        props: &[(B::Bike, 2)],
        text: "«Спорим с Гришей на ящик тушёнки, что я на велосипеде перелечу на соседнюю крышу. Артём».",
    },
    Scene {
        name: "заезд",
        props: &[(B::Wheelchair, 3)],
        text: "«Гонки по коридору, приз: банка персиков. Первым пришёл Палыч из травмы. Судья Стас».",
    },
    Scene {
        name: "пинг-понг",
        props: &[(B::PingPong, 2)],
        text: "«Играем без мяча, на стук они приходят. Счёт 214:209, веду я. Валентин».",
    },
    Scene {
        name: "автомат",
        props: &[(B::Vending, 2)],
        text: "«Автомат съел сотню и не отдал батончик. Третий час сижу, без него не уйду. Гоша».",
    },
    Scene {
        name: "касса",
        props: &[(B::Till, 1)],
        text: "«Взяла в долг: гречка два пакета, спички, шоколад. Заплачу, когда откроетесь. Зиновьева, дом напротив».",
    },
];

/// Сколько мест пробует каждая сценка.
const TRIES: usize = 90;

impl City {
    pub(crate) fn scenes(&mut self) {
        let own = Rng::new(self.r.0 ^ 0x5CE7E);
        let main = std::mem::replace(&mut self.r, own);
        for (n, s) in SCENES.iter().enumerate() {
            let at = match n {
                0 => self.in_flat(3, 2, true, |c, o| {
                    for (u, v, b) in [(0, 0, B::Chair), (1, 0, B::Table), (2, 0, B::Chair)] {
                        c.drop_at(o, u, v, b);
                    }
                    c.body(o, 0, 1)
                }),
                1 => self.in_flat(3, 2, false, |c, o| {
                    for (u, v) in [(0, 0), (2, 0), (1, 1)] {
                        c.drop_at(o, u, v, B::Toys);
                    }
                    c.drop_at(o, 1, 0, B::Candle);
                    None
                }),
                2 => self.in_flat(3, 1, false, |c, o| {
                    (0..3).for_each(|u| c.drop_at(o, u, 0, B::Easel));
                    None
                }),
                3 => self.in_flat(3, 1, false, |c, o| {
                    (0..3).for_each(|u| c.drop_at(o, u, 0, B::Hanger));
                    None
                }),
                4 => self.by_walls(B::Clock, 3),
                5 => self.by_walls(B::Aquarium, 3),
                6 => self.on_roof(2, 1, |c, o| {
                    c.drop_at(o, 0, 0, B::Toilet);
                    c.drop_at(o, 1, 0, B::Crate);
                    Some(c.boxed(o, 1, 0, B::Crate))
                }),
                7 => self.on_roof(3, 2, |c, o| {
                    // Бочки в два ряда: верхние и нижние звучат по-разному.
                    for u in 0..3 {
                        c.drop_at(o, u, 0, B::Barrel);
                        let p = o.at(u, 0);
                        c.w.put(p[0], p[1] + 1, p[2], B::Barrel);
                    }
                    c.body(o, 1, 1)
                }),
                8 => self.concert(),
                9 => self.next_to(B::Booth),
                10 => self.under_roof(),
                11 => self.in_hall(Kind::Hospital, 3, 1, false, |c, o| {
                    (0..3).for_each(|u| c.drop_at(o, u, 0, B::Wheelchair));
                    None
                }),
                12 => self.next_to(B::PingPong),
                13 => self.next_to(B::Vending),
                _ => self.at_till(),
            };
            if let Some(c) = at {
                self.notes.insert(c, (s.text.into(), None));
            }
        }
        self.r = main;
    }

    fn drop_at(&mut self, o: Spot, u: i32, v: i32, b: B) {
        let c = o.at(u, v);
        self.w.put(c[0], c[1], c[2], b);
    }
    fn boxed(&mut self, o: Spot, u: i32, v: i32, b: B) -> Cell {
        let c = o.at(u, v);
        self.put_box(c, b, Kind::Flat, Theme::Plain);
        c
    }
    fn body(&mut self, o: Spot, u: i32, v: i32) -> Option<Cell> {
        Some(self.boxed(o, u, v, B::Remains))
    }

    /// Ровный пятачок w × d среди клеток, вокруг которого ещё клетка свободна.
    fn clearing(&mut self, cells: &[Cell], w: i32, d: i32) -> Option<Spot> {
        let has: Set<Cell> = cells.iter().copied().filter(|&c| self.w.get(c) == B::Air && self.w.stand(c) && !self.nests.contains(&c) && !self.by_relic(c)).collect();
        let can: Vec<Spot> = cells
            .iter()
            .flat_map(|&c| [true, false].map(|along| Spot { c, along }))
            .filter(|o| (-1..=w).all(|u| (-1..=d).all(|v| has.contains(&o.at(u, v)))))
            .collect();
        (!can.is_empty()).then(|| self.r.pick(&can))
    }
    /// Здесь лежит вещь для самолёта: сценка её не закрывает и подход к ней не занимает.
    fn by_relic(&self, c: Cell) -> bool {
        self.field.relics.iter().any(|r| r.at[1] == c[1] && (r.at[0] - c[0]).abs().max((r.at[2] - c[2]).abs()) <= 2)
    }
    /// Ящик без записки не дальше шести клеток от места.
    fn paper(&self, at: Cell) -> Option<Cell> {
        let far = |c: &Cell| (c[0] - at[0]).abs().max((c[2] - at[2]).abs());
        self.boxes.iter().map(|b| b.0).filter(|c| c[1] == at[1] && far(c) <= 6 && self.w.get(*c).loot() && !self.notes.contains_key(c)).min_by_key(|c| (far(c), *c))
    }
    /// Дома нужного рода в случайном порядке.
    fn some(&mut self, fits: impl Fn(&Place) -> bool) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.places.len()).filter(|&i| fits(&self.places[i])).collect();
        for i in (1..v.len()).rev() {
            v.swap(i, self.r.range(0, i as i32 + 1) as usize);
        }
        v.truncate(TRIES);
        v
    }
    /// Расставляет сценку. own — записка лежит в том, что ставит сама сценка, иначе ей нужен ящик в той же комнате.
    fn staged(&mut self, cells: &[Cell], w: i32, d: i32, own: bool, set: &impl Fn(&mut City, Spot) -> Option<Cell>) -> Option<Cell> {
        let o = self.clearing(cells, w, d)?;
        let page = if own { None } else { Some(self.paper(o.at(0, 0)).filter(|p| cells.iter().any(|c| c[1] == p[1] && (c[0] - p[0]).abs() + (c[2] - p[2]).abs() == 1))?) };
        set(self, o).or(page)
    }
    fn in_flat(&mut self, w: i32, d: i32, own: bool, set: impl Fn(&mut City, Spot) -> Option<Cell>) -> Option<Cell> {
        self.some(|p| p.kind == Kind::Flat).into_iter().find_map(|i| {
            // Где начинается партия, пол остаётся свободным.
            let (_, cells, _) = self.flat_of(i, 0).filter(|f| !f.1.contains(&self.start))?;
            self.staged(&cells, w, d, own, &set)
        })
    }
    fn in_hall(&mut self, kind: Kind, w: i32, d: i32, own: bool, set: impl Fn(&mut City, Spot) -> Option<Cell>) -> Option<Cell> {
        self.some(|p| p.kind == kind).into_iter().find_map(|i| {
            let f = self.r.range(0, self.places[i].floors);
            let cells = self.floor_cells(i, f);
            self.staged(&cells, w, d, own, &set)
        })
    }
    fn on_roof(&mut self, w: i32, d: i32, set: impl Fn(&mut City, Spot) -> Option<Cell>) -> Option<Cell> {
        self.some(|p| p.kind == Kind::Flat && p.floors >= 4).into_iter().find_map(|i| {
            let floors = self.places[i].floors;
            let mut cells = self.floor_cells(i, floors);
            cells.retain(|c| self.w.get([c[0], c[1] - 1, c[2]]) == B::Roof);
            self.staged(&cells, w, d, true, &set)
        })
    }
    /// n вещей вдоль стен одной комнаты, не в ванной и не в кухне: за каждой глухая стена, окна и проходы свободны.
    fn by_walls(&mut self, b: B, n: usize) -> Option<Cell> {
        self.some(|p| p.kind == Kind::Flat).into_iter().find_map(|i| {
            let (_, cells, _) = self.flat_of(i, 0).filter(|f| !f.1.contains(&self.start))?;
            let firm = |c: Cell| { let b = self.w.get(c); b == B::Wallpaper || b.bearing() };
            let wall = |c: &Cell| {
                let by = |h: i32| SIDES.map(|(x, z)| [c[0] + x, c[1] + h, c[2] + z]);
                (0..2).all(|h| by(h).into_iter().any(firm)) && by(1).into_iter().all(|c| self.w.get(c) != B::Glass) && self.w.get([c[0], c[1] + 1, c[2]]) == B::Air
            };
            let mut can: Vec<Cell> = cells.iter().copied().filter(|c| self.w.get([c[0], c[1] - 1, c[2]]) != B::Tile && self.spare(*c) && !self.nests.contains(c) && !self.by_relic(*c) && wall(c)).collect();
            // Все в одной комнате: первая вещь выбирает, остальные рядом.
            let first = (!can.is_empty()).then(|| self.r.pick(&can))?;
            let page = self.paper(first)?;
            can.retain(|c| (c[0] - first[0]).abs().max((c[2] - first[2]).abs()) <= 4 && self.w.sees([first[0] as f32 + 0.5, first[1] as f32 + 0.5, first[2] as f32 + 0.5], [c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5]));
            let mut put: Vec<Cell> = vec![];
            for c in can {
                // Через одну: вплотную они перегородили бы угол.
                if put.len() < n && self.spare(c) && put.iter().all(|p| (p[0] - c[0]).abs() + (p[2] - c[2]).abs() > 1) {
                    for h in 0..1 + i32::from(b.high()) {
                        self.w.put(c[0], c[1] + h, c[2], b);
                    }
                    put.push(c);
                }
            }
            if put.len() < n {
                for c in put {
                    for h in 0..1 + i32::from(b.high()) {
                        self.w.put(c[0], c[1] + h, c[2], B::Air);
                    }
                }
                return None;
            }
            Some(page)
        })
    }

    /// Где в городе стоит вещь: клетки пола у нижних её половин.
    fn all_of(&self, b: B, y: i32) -> Vec<Cell> {
        (1..NZ - 1).flat_map(|z| (1..NX - 1).map(move |x| [x, y, z])).filter(|c| self.w.get(*c) == b).collect()
    }
    /// Тело рядом с вещью, которая в городе уже есть.
    fn next_to(&mut self, b: B) -> Option<Cell> {
        let mut all = self.all_of(b, G + 1);
        while !all.is_empty() {
            let k = self.r.range(0, all.len() as i32) as usize;
            let c = all.swap_remove(k);
            let near: Vec<Cell> = SIDES.iter().map(|(x, z)| [c[0] + x, c[1], c[2] + z]).filter(|n| self.w.get(*n) == B::Air && self.w.stand(*n) && !self.by_door(n[0], n[1], n[2], 1) && !self.by_relic(*n) && self.aside_of(*n)).collect();
            if !near.is_empty() {
                let at = self.r.pick(&near);
                self.put_box(at, B::Remains, Kind::Flat, Theme::Plain);
                return Some(at);
            }
        }
        None
    }
    /// Тело здесь никому не загородит дорогу: вокруг просторно или оно у стены.
    fn aside_of(&self, c: Cell) -> bool {
        self.spare(c) || (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))).filter(|(x, z)| self.w.stand([c[0] + x, c[1], c[2] + z])).count() >= 7
    }
    /// Пианино на эстраде: спиной к задней стене, перед ним стул, рядом музыкант.
    fn concert(&mut self) -> Option<Cell> {
        let mut deck: Vec<Cell> = self.all_of(B::WoodD, G + 1).into_iter().map(|c| [c[0], c[1] + 1, c[2]]).filter(|c| self.w.get(*c) == B::Air && self.w.stand(*c) && !self.roofed_over(*c)).collect();
        // Эстраду узнают по скамейкам перед ней.
        let seats: Vec<Cell> = self.all_of(B::Bench, G + 1);
        deck.retain(|c| seats.iter().filter(|s| (s[0] - c[0]).abs() + (s[2] - c[2]).abs() <= 12).count() >= 8);
        let has: Set<Cell> = deck.iter().copied().collect();
        for c in deck {
            for (x, z) in SIDES {
                // Стена за спиной, сцена впереди.
                let (back, side) = ([c[0] - x, c[1], c[2] - z], [z.abs(), x.abs()]);
                let n = [c[0] + side[0], c[1], c[2] + side[1]];
                let front = |c: Cell| [c[0] + x, c[1], c[2] + z];
                let wall = |c: Cell| self.w.get(c).bearing();
                if wall(back) && wall([n[0] - x, n[1], n[2] - z]) && [n, front(c), front(n), front(front(c)), front(front(n))].iter().all(|c| has.contains(c)) {
                    for p in [c, n] {
                        self.w.put(p[0], p[1], p[2], B::Piano);
                    }
                    let seat = front(c);
                    self.w.put(seat[0], seat[1], seat[2], B::Chair);
                    let at = front(n);
                    self.put_box(at, B::Remains, Kind::Flat, Theme::Plain);
                    return Some(at);
                }
            }
        }
        None
    }
    fn roofed_over(&self, c: Cell) -> bool {
        self.roofed(c[0], c[2])
    }
    /// Велосипед и тело под стеной высокого дома с плоской крышей.
    fn under_roof(&mut self) -> Option<Cell> {
        self.some(|p| p.kind == Kind::Flat && p.floors >= 5).into_iter().find_map(|i| {
            let r = self.places[i].r;
            let cells: Vec<Cell> = (r.x0 - 6..=r.x1 + 6)
                .flat_map(|x| (r.z0 - 6..=r.z1 + 6).map(move |z| [x, G + 1, z]))
                .filter(|c| !r.has(c[0], c[2]) && self.w.get(*c) == B::Air && self.w.stand(*c) && !self.roofed(c[0], c[2]) && (1..5 * FLOOR).all(|h| self.w.get([c[0], c[1] + h, c[2]]) == B::Air) && !self.by_door(c[0], c[1], c[2], 3))
                .collect();
            let o = self.clearing(&cells, 3, 2)?;
            self.drop_at(o, 0, 0, B::Bike);
            self.drop_at(o, 1, 0, B::Bike);
            self.body(o, 2, 1)
        })
    }
    /// Долговая записка на полке у кассы.
    fn at_till(&mut self) -> Option<Cell> {
        let mut all = self.all_of(B::Till, G + 1);
        while !all.is_empty() {
            let k = self.r.range(0, all.len() as i32) as usize;
            let c = all.swap_remove(k);
            if let Some(p) = self.paper(c).filter(|p| self.w.get(*p) != B::Remains && (p[0] - c[0]).abs().max((p[2] - c[2]).abs()) <= 5) {
                return Some(p);
            }
        }
        None
    }
}

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Пятачок: угол и вдоль какой оси он вытянут.
#[derive(Clone, Copy, Debug)]
struct Spot {
    c: Cell,
    along: bool,
}
impl Spot {
    fn at(self, u: i32, v: i32) -> Cell {
        let (x, z) = if self.along { (u, v) } else { (v, u) };
        [self.c[0] + x, self.c[1], self.c[2] + z]
    }
}
