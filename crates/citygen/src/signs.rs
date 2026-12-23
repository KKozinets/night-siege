//! Адреса и всё, что написано на домах: номера вдоль улиц, таблички, вывески магазинов и учреждений, надписи краской.
//!
//! Номера растут вдоль улицы: по одну сторону нечётные, по другую чётные. Дом во дворе получает номер того, что стоит перед
//! ним у дороги, и корпус: «7к2». Поэтому табличка на любом доме говорит, куда идти за нужным адресом.
//! Блоков здесь не меняется: вывески висят на готовых стенах, рисует их клиент (`src/signs.rs`).
//!
//! Правила для новых надписей (Q-10): кто-то писал это на стене второпях, одному человеку или соседям. Обещать можно только то, что в городе
//! правда есть. Каждая надпись встречается в городе один раз.
use crate::city::*;
use world::*;

/// Чем торгует магазин на первом этаже.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Trade {
    Food,
    /// Хозяйственный: доски, ломы, топоры.
    Tools,
    Clothes,
    Cafe,
    /// Рюмочная: бутылки.
    Bar,
    Drugs,
    Hair,
}

/// Что пишут на вывесках. Номер строки лежит в `Fitting::Shop`.
pub const SHOPS: [(Trade, &str); 21] = [
    (Trade::Food, "ПРОДУКТЫ"),
    (Trade::Food, "ГАСТРОНОМ"),
    (Trade::Food, "БАКАЛЕЯ"),
    (Trade::Food, "УНИВЕРСАМ"),
    (Trade::Tools, "ХОЗТОВАРЫ"),
    (Trade::Tools, "ИНСТРУМЕНТ"),
    (Trade::Tools, "СТРОЙТОВАРЫ"),
    (Trade::Clothes, "ОДЕЖДА"),
    (Trade::Clothes, "КУРТКИ И СУМКИ"),
    (Trade::Cafe, "КАФЕ"),
    (Trade::Cafe, "СТОЛОВАЯ"),
    (Trade::Cafe, "ПЕЛЬМЕННАЯ"),
    (Trade::Cafe, "ЧЕБУРЕЧНАЯ"),
    (Trade::Cafe, "БЛИННАЯ"),
    (Trade::Cafe, "КУЛИНАРИЯ"),
    (Trade::Bar, "РЮМОЧНАЯ"),
    (Trade::Bar, "ПИВНАЯ"),
    (Trade::Drugs, "АПТЕКА"),
    (Trade::Drugs, "АПТЕКА 24 ЧАСА"),
    (Trade::Hair, "ПАРИКМАХЕРСКАЯ"),
    (Trade::Hair, "СТРИЖКА"),
];

/// Здания, на которых написано, что это такое: начало названия места и надпись. У зданий из `Civic` доски свои.
const TITLES: [(&str, &str); 23] = [
    ("больница", "БОЛЬНИЦА"),
    ("поликлиника", "ПОЛИКЛИНИКА"),
    ("полиция", "ПОЛИЦИЯ"),
    ("опорный пункт полиции", "ОПОРНЫЙ ПУНКТ ПОЛИЦИИ"),
    ("школа", "ШКОЛА"),
    ("детский сад", "ДЕТСКИЙ САД"),
    ("техникум", "ТЕХНИКУМ"),
    ("институт", "ИНСТИТУТ"),
    ("супермаркет", "СУПЕРМАРКЕТ"),
    ("продукты", "ПРОДУКТЫ"),
    ("хозтовары", "ХОЗТОВАРЫ"),
    ("крытый рынок", "РЫНОК"),
    ("заправка", "АЗС"),
    ("гостиница", "ГОСТИНИЦА"),
    ("кинотеатр", "КИНОТЕАТР"),
    ("театр", "ТЕАТР"),
    ("библиотека", "БИБЛИОТЕКА"),
    ("бассейн", "БАССЕЙН"),
    ("пожарная часть", "ПОЖАРНАЯ ЧАСТЬ"),
    ("автовокзал", "АВТОВОКЗАЛ"),
    ("ратуша", "РАТУША"),
    ("общежитие", "ОБЩЕЖИТИЕ"),
    ("котельная", "КОТЕЛЬНАЯ"),
];

/// Предупреждения на доме, где есть гнездо. `{эт}` — его этаж.
const NESTS: [&str; 8] = [
    "Не ходи!\n{эт} этаж",
    "Тихо. Они\nна {эт} этаже",
    "Саша, домой\nнельзя, они на\n{эт} этаже. Мама",
    "Кто пошёл на\n{эт} этаж, тот\nтам и стоит",
    "Дети! В этот\nдом не ходить.\n{эт} этаж",
    "{эт} этаж весь\nв слизи.\nОбходите",
    "Стоят на\n{эт} этаже. Стёкла\nне бить!",
    "Мы вышли,\nНикита нет.\n{эт} этаж",
];

/// Остальное пишут где придётся: что-то ещё до беды, что-то уже после.
const WALLS: [&str; 26] = [
    "Оля, мы у бабы\nНины. Ждём до\nпятницы. Папа",
    "Ира, 9-го был.\n11-го был.\n14-го был",
    "Звали голосом\nжены.\nНе открывайте",
    "В больницу не\nсуйтесь. Было\nнас пятеро. Гена",
    "Автобусов нет,\nя ждал трое\nсуток",
    "Света, искал\nтебя два дня.\nКостя",
    "Катя, ключ\nтам же, где\nвсегда",
    "Битое стекло\nони слышат\nза квартал",
    "Дядя Вова,\nушли пешком\nк тёте Рае",
    "Мама, я с Димой.\nНе плачь. Юля",
    "Говорит хором?\nЭто уже\nне сосед",
    "Кто взял мою\nтележку? Мне\nотца везти",
    "Марат, собаку\nя забрал. Лёня",
    "Полиция не едет.\nЗвоним с пяти\nутра",
    "Рита, я тебя\nвидел. Ты\nне обернулась",
    "Под окнами\nмашины\nне ставить!",
    "Борисыч,\nверни лестницу",
    "Наш двор 3:1\nкирпичные",
    "Паша, отдай\nвелик!",
    "Пропал рыжий\nкот. Персик,\nкв. 14",
    "Юля, выходи\nза меня!",
    "Кто спилил\nкачели?",
    "Куплю гараж.\nСпросить Гурама",
    "Тут курит\n8 «Б»",
    "Выгул собак\nза домом!",
    "Тимоха + Лиза",
];

/// С какой строки `WALLS` начинаются дворовые дела: их пишут только у жилых домов.
const YARD: usize = 15;

/// Магазин, пока город строится: чертёж, пол, витрина от и до, дверь и чем торгует.
#[derive(Clone, Copy)]
pub(crate) struct Shop {
    pub p: Pen,
    pub y: i32,
    pub span: (i32, i32),
    pub door: i32,
    pub trade: Trade,
}

/// Куда смотрит сторона дома: 0 север, 1 юг, 2 запад, 3 восток.
const OUT: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];

/// Ровный кусок стены: клетка перед ним с меньшей координатой и длина.
#[derive(Clone, Copy)]
struct Span {
    at: Cell,
    len: i32,
    dir: usize,
}
impl Span {
    /// Клетка через k вдоль стены.
    fn cell(&self, k: i32) -> Cell {
        shift(self.at, self.dir, k)
    }
    /// Кусок длиной w, середина которого ближе всего к месту to вдоль стены.
    fn cut(&self, w: i32, to: i32) -> Span {
        let w = w.min(self.len);
        let from = along(self.at, self.dir);
        Span { at: self.cell((to - from - (w - 1) / 2).clamp(0, self.len - w)), len: w, dir: self.dir }
    }
}
fn along(c: Cell, dir: usize) -> i32 {
    if dir < 2 { c[0] } else { c[2] }
}
fn shift(c: Cell, dir: usize, k: i32) -> Cell {
    if dir < 2 { [c[0] + k, c[1], c[2]] } else { [c[0], c[1], c[2] + k] }
}
/// На k клеток от стены.
fn off(c: Cell, dir: usize, k: i32) -> Cell {
    [c[0] + OUT[dir].0 * k, c[1], c[2] + OUT[dir].1 * k]
}
/// На такую стену вешают табличку и пишут краской.
fn wall(b: B) -> bool {
    crate::stories::outer_wall(b) || matches!(b, B::Wood | B::WoodD | B::Log | B::Metal)
}
/// Сколько клеток занимает надпись на вывеске в одну клетку высотой.
fn room(text: &str) -> i32 {
    (text.chars().count() as f32 * 0.31 + 0.7).ceil() as i32
}

impl Place {
    /// Улица и номер. None, если адреса у места нет.
    pub fn address(&self) -> Option<(&str, &str)> {
        let (street, no) = self.name.split_once(", ")?.1.rsplit_once(' ')?;
        no.starts_with(|c: char| c.is_ascii_digit()).then_some((street, no))
    }
    /// Что написано на здании.
    fn title(&self) -> Option<&'static str> {
        let what = self.name.split_once(", ").map_or(&self.name[..], |n| n.0);
        TITLES.iter().find(|t| t.0 == what).map(|t| t.1)
    }
}

impl City {
    /// Надпись на вывеске или на стене; у таблички — улица и номер, каждые в своей строке.
    pub fn words(&self, f: Fitting) -> Option<String> {
        match f {
            Fitting::Plate(i) => self.places[i as usize].address().map(|(s, n)| format!("{s}\n{n}")),
            Fitting::Shop(n, _) => Some(SHOPS[n as usize].1.into()),
            Fitting::Title(i, ..) => self.places[i as usize].title().map(Into::into),
            Fitting::Village(n) => Some(crate::lanes::VILLAGES[n as usize].0.to_uppercase()),
            Fitting::Scrawl(n, 0) => Some(WALLS[n as usize].into()),
            Fitting::Scrawl(n, f) => Some(NESTS[n as usize].replace("{эт}", &f.to_string())),
            _ => None,
        }
    }

    // ---------- Номера ----------

    /// Раздаёт номера домам. До этого в названии места стоит только улица.
    pub(crate) fn number_houses(&mut self) {
        let mut streets: Vec<(String, Vec<usize>)> = vec![];
        for (i, p) in self.places.iter().enumerate() {
            let Some((_, s)) = p.name.split_once(", ") else { continue };
            match streets.iter_mut().find(|(n, _)| n == s) {
                Some((_, v)) => v.push(i),
                None => streets.push((s.into(), vec![i])),
            }
        }
        for (street, all) in streets {
            // Куски одной улицы, которую разорвала река, идут подряд.
            let line: Vec<&[[f32; 2]]> = self.plan.roads.iter().filter(|r| r.name == street).map(|r| &r.line[..]).collect();
            let mut spots: Vec<Spot> = all.iter().map(|&i| Spot::new(i, self.places[i].r, &line)).collect();
            if line.is_empty() {
                // Деревня: улица идёт с запада на восток посередине.
                let mid = |i: usize| self.places[i].r.z0 + self.places[i].r.z1;
                let (lo, hi) = (all.iter().map(|&i| mid(i)).min().unwrap_or(0), all.iter().map(|&i| mid(i)).max().unwrap_or(0));
                spots.iter_mut().for_each(|s| s.even = hi - lo > 30 && mid(s.place) * 2 > lo + hi);
            }
            spots.sort_by(|a, b| a.t.total_cmp(&b.t).then(a.place.cmp(&b.place)));
            for even in [false, true] {
                let side: Vec<&Spot> = spots.iter().filter(|s| s.even == even).collect();
                // Дом во дворе: перед ним, ближе к дороге, стоит другой.
                let front = |s: &Spot| side.iter().filter(|f| f.near + 9.0 < s.near && (f.t - s.t).abs() < f.half).min_by(|a, b| (a.t - s.t).abs().total_cmp(&(b.t - s.t).abs())).map(|f| f.place);
                let mut given: Vec<(usize, i32, i32)> = vec![];
                for s in side.iter().filter(|s| front(s).is_none()) {
                    let n = given.len() as i32 * 2 + if even { 2 } else { 1 };
                    given.push((s.place, n, 1));
                    self.places[s.place].name += &format!(" {n}");
                }
                for s in &side {
                    // Перед двором бывает ещё один двор: ищем дом у самой дороги.
                    let mut at = front(s);
                    while let Some(g) = at.filter(|p| !given.iter().any(|g| g.0 == *p)) {
                        at = side.iter().find(|f| f.place == g).and_then(|f| front(f));
                    }
                    if let Some(g) = at.and_then(|p| given.iter_mut().find(|g| g.0 == p)) {
                        g.2 += 1;
                        self.places[s.place].name += &format!(" {}к{}", g.1, g.2);
                    }
                }
            }
        }
    }

    // ---------- Стены ----------

    /// Клетка перед ровной стеной: сама пустая, и ничто не висит прямо перед ней.
    fn flat(&self, c: Cell, dir: usize) -> bool {
        self.w.get(c) == B::Air && self.w.get(off(c, dir, 1)) == B::Air && wall(self.w.get(off(c, dir, -1)))
    }
    /// Ровные куски стены вокруг дома со стороны dir на высоте y, где rows рядов подряд свободны.
    fn spans(&self, r: Rect, dir: usize, y: i32, rows: i32, taken: &Set<Cell>) -> Vec<Span> {
        let (from, to) = if dir < 2 { (r.x0, r.x1) } else { (r.z0, r.z1) };
        // Плоскость фасада, от неё наружу выступы, внутрь срезанные углы.
        let edge = [r.z0, r.z1, r.x0, r.x1][dir];
        let start = |a: i32| off(if dir < 2 { [a, y, edge] } else { [edge, y, a] }, dir, 4);
        let mut out: Vec<Span> = vec![];
        for a in from..=to {
            let mut c = start(a);
            // Снаружи внутрь до первого препятствия.
            let Some(k) = (0..8).find(|k| self.w.get(off(start(a), dir, -k)) != B::Air).filter(|k| *k > 1) else { continue };
            c = off(c, dir, 1 - k);
            if !(0..rows).all(|h| { let c = [c[0], c[1] + h, c[2]]; self.flat(c, dir) && !taken.contains(&c) }) {
                continue;
            }
            match out.last_mut() {
                Some(s) if shift(s.at, dir, s.len) == c => s.len += 1,
                _ => out.push(Span { at: c, len: 1, dir }),
            }
        }
        out
    }
    /// Стороны дома по порядку: сначала та, что смотрит на его улицу.
    fn faces(&self, i: usize) -> [usize; 4] {
        let p = &self.places[i];
        let r = p.r;
        let mid = [(r.x0 + r.x1) as f32 * 0.5 + 0.5, (r.z0 + r.z1) as f32 * 0.5 + 0.5];
        let line: Vec<&[[f32; 2]]> = p.address().map_or(vec![], |(s, _)| self.plan.roads.iter().filter(|r| r.name == s).map(|r| &r.line[..]).collect());
        let mut all = [0, 1, 2, 3];
        // В деревне улица у калитки, а дом стоит к ней дверью.
        let doors = |dir: usize| self.doors(r, dir).len() as f32;
        let cost = |dir: usize| {
            let half = if dir < 2 { r.d() } else { r.w() } as f32 * 0.5;
            let at = [mid[0] + OUT[dir].0 as f32 * half, mid[1] + OUT[dir].1 as f32 * half];
            if line.is_empty() { -doors(dir) } else { nearest(at, &line).0 }
        };
        all.sort_by(|a, b| cost(*a).total_cmp(&cost(*b)));
        all
    }
    /// Наружные двери стороны: клетка перед каждой.
    fn doors(&self, r: Rect, dir: usize) -> Vec<Cell> {
        let (from, to) = if dir < 2 { (r.x0, r.x1) } else { (r.z0, r.z1) };
        let edge = [r.z0, r.z1, r.x0, r.x1][dir];
        (from..=to)
            .filter_map(|a| {
                let start = off(if dir < 2 { [a, G + 1, edge] } else { [edge, G + 1, a] }, dir, 3);
                let k = (0..6).find(|k| self.w.get(off(start, dir, -k)).solid())?;
                matches!(self.w.get(off(start, dir, -k)), B::Door | B::Locked | B::Boards).then(|| off(start, dir, 1 - k))
            })
            .collect()
    }

    /// Развешивает всё, что написано на домах. Город уже готов.
    pub(crate) fn signs(&mut self) {
        // Случай свой: от надписей остальной город не меняется.
        let mut r = Rng::new(self.r.0 ^ 0x51_6E5);
        let mut used = Set::default();
        for s in std::mem::take(&mut self.shops) {
            if let Some((n, at)) = self.shop_sign(&s, &used, &mut r) {
                self.hang(Fitting::Shop(n, at.len as u8), at, 1, &mut used);
            }
        }
        for i in 0..self.places.len() {
            if let Some((at, rows)) = self.places[i].title().and_then(|t| self.title_spot(i, t, &used)) {
                self.hang(Fitting::Title(i as u32, at.len as u8, rows as u8), at, rows, &mut used);
            }
        }
        for i in 0..self.places.len() {
            if let Some(at) = self.plate_spot(i, &used) {
                self.hang(Fitting::Plate(i as u32), at, 1, &mut used);
            }
        }
        for (f, at) in self.scrawls(&used, &mut r) {
            self.hang(f, at, 2, &mut used);
        }
    }
    fn hang(&mut self, f: Fitting, s: Span, rows: i32, used: &mut Set<Cell>) {
        for c in (0..s.len).map(|k| s.cell(k)) {
            (0..rows).for_each(|h| { used.insert([c[0], c[1] + h, c[2]]); });
        }
        self.fittings.push((f, s.at, s.dir as u8));
    }

    // ---------- Решётки ----------

    /// Решётки на окнах первого этажа: у кого стояли, у того и остались. Хотя бы одно окно в доме всегда без решётки.
    pub(crate) fn bars(&mut self) {
        let mut r = Rng::new(self.r.0 ^ 0xBA_25);
        for i in 0..self.places.len() {
            let (q, kind) = (self.places[i].r, self.places[i].kind);
            let odds = match kind {
                // В бедных домах внизу боятся за вещи, в новых ставят сигнализацию.
                Kind::Flat => [0.4, 0.3, 0.15][self.wealth((q.x0 + q.x1) / 2, (q.z0 + q.z1) / 2).min(2) as usize],
                Kind::Police | Kind::Bank => 0.75,
                Kind::Post | Kind::Hospital | Kind::School => 0.2,
                _ => continue,
            };
            let mut all: Vec<Vec<Cell>> = vec![];
            for dir in 0..4 {
                let (from, to) = if dir < 2 { (q.x0 - 1, q.x1 + 1) } else { (q.z0 - 1, q.z1 + 1) };
                let edge = [q.z0, q.z1, q.x0, q.x1][dir];
                for a in from..=to {
                    let start = off(if dir < 2 { [a, G + 2, edge] } else { [edge, G + 2, a] }, dir, 3);
                    let Some(k) = (0..6).find(|k| self.w.get(off(start, dir, -k)) != B::Air) else { continue };
                    let c = off(start, dir, -k);
                    // Окно с подоконником; витрина от самой земли не в счёт.
                    let window = (0..2).all(|h| self.w.get([c[0], c[1] + h, c[2]]) == B::Glass) && self.w.get([c[0], c[1] - 1, c[2]]) != B::Glass;
                    if k == 0 || !window {
                        continue;
                    }
                    match all.last_mut() {
                        Some(v) if v.last().is_some_and(|l| shift(*l, dir, 1) == c) => v.push(c),
                        _ => all.push(vec![c]),
                    }
                }
            }
            if all.len() < 2 {
                continue;
            }
            let free = r.range(0, all.len() as i32) as usize;
            // Соседние окна обычно одной квартиры: решётки ставили сразу на все.
            let mut on = false;
            for (n, v) in all.iter().enumerate() {
                if n % 2 == 0 {
                    on = r.chance(odds);
                }
                if on && n != free {
                    v.iter().for_each(|c| (0..2).for_each(|h| self.w.put(c[0], c[1] + h, c[2], B::Grate)));
                }
            }
        }
    }

    // ---------- Вывески ----------

    /// Вывеска над витриной.
    fn shop_sign(&self, s: &Shop, taken: &Set<Cell>, r: &mut Rng) -> Option<(u8, Span)> {
        let ((x0, z0), (x1, z1)) = (s.p.at(s.span.0, 0), s.p.at(s.span.1, 0));
        let dir = crate::army::toward(s.p, (0, -1)) as usize;
        let door = s.p.at(s.door, 0);
        let door = along([door.0, 0, door.1], dir);
        let first = [x0.min(x1), 0, z0.min(z1)];
        let n = (x1 - x0).abs() + (z1 - z0).abs() + 1;
        // Ряд клеток на высоте y, на k клеток от стены.
        let row = |y: i32, k: i32, ok: &dyn Fn(Cell) -> bool| {
            let mut best: Option<Span> = None;
            let mut run = 0;
            for a in 0..=n {
                let c = off(shift([first[0], y, first[2]], dir, a), dir, k);
                if a < n && ok(c) && !taken.contains(&c) {
                    run += 1;
                } else if run > 0 {
                    if best.is_none_or(|b| b.len < run) {
                        best = Some(Span { at: shift(c, dir, -run), len: run, dir });
                    }
                    run = 0;
                }
            }
            best
        };
        // Прямо над стеклом, на эркере или на краю балкона и навеса, если они закрыли стену; потом рядом выше.
        let on = |c: Cell| self.flat(c, dir) || self.w.get(c) == B::Air && self.w.get(off(c, dir, -1)) == B::Cloth;
        let can = [(3, 1), (3, 2), (3, 3), (4, 1), (4, 2)].map(|(y, k)| row(s.y + y, k, &on));
        let need = |t: &str| (room(t) as f32 * 0.72).ceil() as i32;
        let names: Vec<u8> = (0..SHOPS.len()).filter(|&k| SHOPS[k].0 == s.trade).map(|k| k as u8).collect();
        let least = names.iter().map(|k| need(SHOPS[*k as usize].1)).min()?;
        let at = can.iter().flatten().find(|c| c.len >= 5).or_else(|| can.iter().flatten().max_by_key(|c| c.len)).filter(|c| c.len >= least)?;
        let names: Vec<u8> = names.into_iter().filter(|k| need(SHOPS[*k as usize].1) <= at.len).collect();
        let k = r.pick(&names);
        Some((k, at.cut(room(SHOPS[k as usize].1), door)))
    }

    /// Место для названия над входом: в два ряда, если стена позволяет.
    fn title_spot(&self, i: usize, text: &str, taken: &Set<Cell>) -> Option<(Span, i32)> {
        let r = self.places[i].r;
        let mut best: Option<(i32, Span, i32)> = None;
        for (rank, dir) in self.faces(i).into_iter().enumerate() {
            let doors = self.doors(r, dir);
            let to = doors.get(doors.len() / 2).map_or_else(|| along([(r.x0 + r.x1) / 2, 0, (r.z0 + r.z1) / 2], dir), |d| along(*d, dir));
            for rows in [2, 1] {
                let need = (room(text) as f32 * if rows == 2 { 1.3 } else { 0.9 }).ceil() as i32;
                for y in G + 4..=G + 8 {
                    for s in self.spans(r, dir, y, rows, taken).into_iter().filter(|s| s.len >= need) {
                        let s = s.cut(need, to);
                        // Чем дальше от входа и чем выше, тем хуже; сторона без двери — в крайнем случае.
                        let cost = (along(s.at, dir) + (need - 1) / 2 - to).abs() + (y - G - 4) * 3 + rank as i32 * 25 + (2 - rows) * 6 + if doors.is_empty() { 60 } else { 0 };
                        if best.as_ref().is_none_or(|b| cost < b.0) {
                            best = Some((cost, s, rows));
                        }
                    }
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Место для таблички: две клетки стены над окнами первого этажа, ближе к углу дома и к его улице.
    fn plate_spot(&self, i: usize, taken: &Set<Cell>) -> Option<Span> {
        let p = &self.places[i];
        // На избушке в лесу табличке взяться неоткуда.
        p.address().filter(|a| a.0 != "опушка")?;
        let r = p.r;
        let rows = if p.floors > 1 { [G + 4, G + 3, G + 5] } else { [G + 3, G + 4, G + 5] };
        for dir in self.faces(i) {
            let (from, to) = if dir < 2 { (r.x0, r.x1) } else { (r.z0, r.z1) };
            for y in rows {
                let can = self.spans(r, dir, y, 1, taken).into_iter().filter(|s| s.len >= 2).flat_map(|s| [s.cut(2, from), s.cut(2, to)]);
                if let Some(s) = can.min_by_key(|s| { let a = along(s.at, dir); (a - from).min(to - 1 - a) }) {
                    return Some(s);
                }
            }
        }
        None
    }

    /// Надписи краской: каждая не больше раза на город, на глухой стене в полный рост.
    fn scrawls(&self, taken: &Set<Cell>, r: &mut Rng) -> Vec<(Fitting, Span)> {
        let mut out: Vec<(Fitting, Span)> = vec![];
        let mix = |r: &mut Rng, n: usize| {
            let mut v: Vec<usize> = (0..n).collect();
            (1..n).rev().for_each(|k| v.swap(k, r.range(0, k as i32 + 1) as usize));
            v
        };
        const WIDE: i32 = 4;
        // Место, куда человек подошёл и дотянулся: под стеной ровная земля.
        let spots = |i: usize| -> Vec<Span> {
            let behind = |s: &Span, k: i32, h: i32| self.w.get(off(shift([s.at[0], s.at[1] + h, s.at[2]], s.dir, k), s.dir, -1));
            // И стена под надписью одна, без заплат и заколоченных окон.
            let reach = |s: &Span| (0..WIDE).all(|k| { let c = s.cell(k); self.w.get([c[0], G + 1, c[2]]) == B::Air && self.w.get([c[0], G, c[2]]).solid() && (0..2).all(|h| behind(s, k, h) == behind(s, 0, 0)) });
            (0..4).flat_map(|dir| self.spans(self.places[i].r, dir, G + 2, 2, taken)).flat_map(|s| (0..=s.len - WIDE).map(move |k| Span { at: s.cell(k), len: WIDE, dir: s.dir })).filter(reach).collect()
        };
        let far = |out: &[(Fitting, Span)], c: Cell, d: i32| out.iter().all(|o| (o.1.at[0] - c[0]).abs() + (o.1.at[2] - c[2]).abs() > d);
        // Предупреждения: у входа в дом с гнездом.
        let mut words = mix(r, NESTS.len()).into_iter();
        for k in mix(r, self.nests.len()) {
            let nest = self.nests[k];
            let floor = (nest[1] - G - 1).div_euclid(FLOOR) + 1;
            let Some(i) = self.place_at(nest).filter(|_| (1..=30).contains(&floor)) else { continue };
            let doors: Vec<Cell> = (0..4).flat_map(|d| self.doors(self.places[i].r, d)).collect();
            let gap = |s: &Span| doors.iter().map(|d| (d[0] - s.at[0]).abs() + (d[2] - s.at[2]).abs()).min().unwrap_or(99);
            let Some(s) = spots(i).into_iter().filter(|s| far(&out, s.at, 60)).min_by_key(gap).filter(|s| gap(s) < 24) else { continue };
            let Some(n) = words.next() else { break };
            out.push((Fitting::Scrawl(n as u8, floor as u8), s));
        }
        let mut words = mix(r, WALLS.len());
        for i in mix(r, self.places.len()) {
            let home = matches!(self.places[i].kind, Kind::Flat | Kind::School);
            if !home && !matches!(self.places[i].kind, Kind::Factory | Kind::Garage) {
                continue;
            }
            // О дворе и соседях пишут у себя, а не на складе.
            let Some(k) = words.iter().position(|n| home || *n < YARD) else { continue };
            let can: Vec<Span> = spots(i).into_iter().filter(|s| far(&out, s.at, 60)).collect();
            if !can.is_empty() {
                out.push((Fitting::Scrawl(words.remove(k) as u8, 0), r.pick(&can)));
            }
        }
        out
    }
}

/// Где дом стоит на своей улице.
struct Spot {
    place: usize,
    /// Путь вдоль улицы, половина длины дома вдоль неё и расстояние от оси до ближней стены.
    t: f32,
    half: f32,
    near: f32,
    even: bool,
}
impl Spot {
    fn new(place: usize, r: Rect, line: &[&[[f32; 2]]]) -> Self {
        let mid = [(r.x0 + r.x1) as f32 * 0.5 + 0.5, (r.z0 + r.z1) as f32 * 0.5 + 0.5];
        if line.is_empty() {
            return Spot { place, t: mid[0], half: r.w() as f32 * 0.5, near: 0.0, even: false };
        }
        let (_, t, left) = nearest(mid, line);
        let near = [(r.x0, r.z0), (r.x1, r.z0), (r.x0, r.z1), (r.x1, r.z1)].map(|(x, z)| nearest([x as f32 + 0.5, z as f32 + 0.5], line).0).into_iter().fold(f32::MAX, f32::min);
        Spot { place, t, half: r.w().max(r.d()) as f32 * 0.5 + 1.0, near, even: left }
    }
}

/// Расстояние от точки до улицы, путь вдоль неё и по какую она сторону.
fn nearest(p: [f32; 2], line: &[&[[f32; 2]]]) -> (f32, f32, bool) {
    let mut best = (f32::MAX, 0.0, false);
    let mut way = 0.0;
    for q in line.iter().flat_map(|l| l.windows(2)) {
        let (a, b) = (q[0], q[1]);
        let (d, v) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let l = (d[0] * d[0] + d[1] * d[1]).max(1e-6);
        let t = ((v[0] * d[0] + v[1] * d[1]) / l).clamp(0.0, 1.0);
        let gap = ((v[0] - d[0] * t).powi(2) + (v[1] - d[1] * t).powi(2)).sqrt();
        if gap < best.0 {
            best = (gap, way + l.sqrt() * t, d[0] * v[1] - d[1] * v[0] < 0.0);
        }
        way += l.sqrt();
    }
    best
}
