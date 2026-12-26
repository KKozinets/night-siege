//! Особенные здания: вокзал, торговый центр, банк, автосервис, почтамт и баня есть в каждом городе,
//! из музея, цирка, элеватора, бизнес-центра и следственного изолятора сид выбирает три.
//!
//! Здесь выбор места, записки и общие детали чертежей; сами здания в `station`, `trade` и `rare`.
use crate::army::toward;
use crate::city::*;
use crate::roads::*;
use crate::rooms::*;
use world::*;

/// Здание с вывеской. Порядок совпадает со строками картинки `assets/signs.png`: новые только в конец.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Civic {
    Station,
    Mall,
    Bank,
    Service,
    Post,
    Bath,
    Museum,
    Circus,
    Grain,
    Office,
    Jail,
}
impl Civic {
    pub const ALL: [Civic; 11] = [Civic::Station, Civic::Mall, Civic::Bank, Civic::Service, Civic::Post, Civic::Bath, Civic::Museum, Civic::Circus, Civic::Grain, Civic::Office, Civic::Jail];
    /// Стоят в каждом городе. Вокзал ставится отдельно: ему нужны рельсы.
    pub const ALWAYS: [Civic; 6] = [Civic::Station, Civic::Mall, Civic::Bank, Civic::Service, Civic::Post, Civic::Bath];
    /// Из них сид выбирает три.
    pub const SOME: [Civic; 5] = [Civic::Museum, Civic::Circus, Civic::Grain, Civic::Office, Civic::Jail];

    /// Имя места, как его видят карта и улей.
    pub fn name(self) -> &'static str {
        match self {
            Civic::Station => "вокзал",
            Civic::Mall => "торговый центр",
            Civic::Bank => "банк",
            Civic::Service => "автосервис",
            Civic::Post => "почтамт",
            Civic::Bath => "баня",
            Civic::Museum => "краеведческий музей",
            Civic::Circus => "цирк",
            Civic::Grain => "элеватор",
            Civic::Office => "бизнес-центр",
            Civic::Jail => "следственный изолятор",
        }
    }
    pub fn kind(self) -> Kind {
        match self {
            Civic::Station => Kind::Station,
            Civic::Mall => Kind::Mall,
            Civic::Bank => Kind::Bank,
            Civic::Service => Kind::Service,
            Civic::Post => Kind::Post,
            Civic::Bath => Kind::Bath,
            Civic::Museum => Kind::Museum,
            Civic::Circus => Kind::Circus,
            Civic::Grain => Kind::Grain,
            Civic::Office => Kind::Office,
            Civic::Jail => Kind::Jail,
        }
    }
    /// Ширина и глубина участка.
    fn size(self) -> (i32, i32) {
        match self {
            Civic::Station => crate::station::SIZE,
            Civic::Mall => (38, 30),
            Civic::Bank => (23, 19),
            Civic::Service => (29, 21),
            Civic::Post => (27, 20),
            Civic::Bath => (25, 18),
            Civic::Museum => (31, 18),
            Civic::Circus => (31, 37),
            Civic::Grain => (31, 16),
            Civic::Office => (22, 18),
            Civic::Jail => (36, 30),
        }
    }
    /// Районы по порядку: сначала первый, следующий, если там не нашлось места. Большие участки сперва ищут там,
    /// где мало квартир: торговый центр на бывшем заводе или у частного сектора жильё не вытесняет.
    fn homes(self) -> &'static [District] {
        use District::*;
        match self {
            Civic::Station => &[],
            Civic::Mall | Civic::Jail => &[Industry, Village, Panel],
            Civic::Circus => &[Village, Industry, Panel],
            Civic::Service | Civic::Grain => &[Industry, Village, Panel],
            Civic::Bath => &[Village, Old, Panel],
            Civic::Bank | Civic::Post | Civic::Office => &[Center, Old],
            Civic::Museum => &[Old, Center],
        }
    }
}

impl City {
    /// Ставит особенные здания: вокзал у железной дороги, остальные в кварталы, где ещё нет ничего приметного.
    pub(crate) fn civic(&mut self, blocks: &[Block], used: &mut [bool]) {
        // Случай у них свой: от убранства вокзала остальной город не меняется.
        let own = Rng::new(self.r.next());
        let main = std::mem::replace(&mut self.r, own);
        self.station();
        let mut some = Civic::SOME.to_vec();
        for _ in 0..2 {
            let i = self.r.range(0, some.len() as i32) as usize;
            some.remove(i);
        }
        // Крупные первыми: им труднее найти место.
        let mut list: Vec<Civic> = Civic::ALWAYS[1..].iter().copied().chain(some).collect();
        list.sort_by_key(|c| {
            let (w, d) = c.size();
            -w * d
        });
        for c in list {
            let (w, d) = c.size();
            let rank = |d: District| c.homes().iter().position(|h| *h == d).unwrap_or(c.homes().len());
            // Просторные кварталы оставляем домам-колодцам и галерейным: им нужен целый двор.
            let mut can: Vec<(bool, usize, bool, u64, usize)> = (0..blocks.len())
                .filter(|&i| blocks[i].area > 900 && self.blocks[i].1 != District::Park)
                .map(|i| (used[i], rank(self.blocks[i].1), blocks[i].area > 1500, self.r.next(), i))
                .collect();
            can.sort_unstable();
            for (.., i) in can {
                if let Some((lot, face)) = self.best(&blocks[i], w, d, 1, 14) {
                    self.raise(c, lot, face);
                    used[i] = true;
                    break;
                }
            }
        }
        self.r = main;
    }

    fn raise(&mut self, c: Civic, lot: Rect, face: u8) {
        let p = Pen::new(lot, face);
        let size = c.size();
        self.build(lot);
        let floors = match c {
            Civic::Station => return,
            Civic::Mall => self.mall(p, size),
            Civic::Bank => self.bank(p, size),
            Civic::Service => self.service(p, size),
            Civic::Post => self.post(p, size),
            Civic::Bath => self.bath(p, size),
            Civic::Museum => self.museum(p, size),
            Civic::Circus => self.circus(p, size),
            Civic::Grain => self.elevator(p, size),
            Civic::Office => self.tower(p, size),
            Civic::Jail => self.jail(p, size),
        };
        self.sign(lot, face, c.kind(), floors, c.name());
    }

    // ---------- Детали чертежей ----------

    /// Заполняет коробку от a до b по высоте от y0 до y1.
    pub(crate) fn solid(&mut self, p: Pen, a: (i32, i32), b: (i32, i32), (y0, y1): (i32, i32), with: B) {
        for u in a.0.min(b.0)..=a.0.max(b.0) {
            for v in a.1.min(b.1)..=a.1.max(b.1) {
                for y in y0..=y1 {
                    self.put(p, u, y, v, with);
                }
            }
        }
    }
    /// Только стены коробки.
    pub(crate) fn ring(&mut self, p: Pen, a: (i32, i32), b: (i32, i32), y: (i32, i32), with: B) {
        self.solid(p, a, (b.0, a.1), y, with);
        self.solid(p, (a.0, b.1), b, y, with);
        self.solid(p, a, (a.0, b.1), y, with);
        self.solid(p, (b.0, a.1), b, y, with);
    }
    /// Этажи под плоской крышей с парапетом. skin(сторона, место вдоль стены, этаж, высота) даёт блок стены.
    /// Стороны: 0 фасад, 1 зад, 2 левая, 3 правая.
    pub(crate) fn storeys(&mut self, p: Pen, a: (i32, i32), b: (i32, i32), floors: i32, (floor, trim): (B, B), skin: &dyn Fn(u8, i32, i32, i32) -> B) {
        for u in a.0..=b.0 {
            for v in a.1..=b.1 {
                let side = if v == a.1 {
                    Some((0, u - a.0))
                } else if v == b.1 {
                    Some((1, u - a.0))
                } else if u == a.0 {
                    Some((2, v - a.1))
                } else if u == b.0 {
                    Some((3, v - a.1))
                } else {
                    None
                };
                self.put(p, u, G, v, floor);
                for f in 0..floors {
                    let y = G + 1 + f * FLOOR;
                    for h in 0..3 {
                        self.put(p, u, y + h, v, side.map_or(B::Air, |(s, k)| skin(s, k, f, h)));
                    }
                    self.put(p, u, y + 3, v, if side.is_some() { trim } else if f == floors - 1 { B::Roof } else { floor });
                }
                if side.is_some() {
                    self.put(p, u, G + 1 + floors * FLOOR, v, trim);
                }
            }
        }
    }
    /// Перегородка высотой в этаж.
    pub(crate) fn screen(&mut self, p: Pen, a: (i32, i32), b: (i32, i32), y: i32) {
        self.solid(p, a, b, (y, y + 2), B::Wallpaper);
    }
    /// Проём без двери.
    pub(crate) fn opening(&mut self, p: Pen, a: (i32, i32), b: (i32, i32), y: i32, h: i32) {
        self.solid(p, a, b, (y, y + h - 1), B::Air);
    }
    /// Расставляет вещи вдоль стен.
    pub(crate) fn goods(&mut self, p: Pen, y: i32, rm: &Room, list: &[B], kind: Kind) {
        for &b in list {
            self.wallside(p, y, rm, b, kind);
        }
    }
    /// Лестничная клетка до крыши: внутри 6 на 3 с угла (u, v). Двери на каждом этаже и на крыше выходят к фасаду в столбце u + 5.
    pub(crate) fn shaft(&mut self, p: Pen, (u, v): (i32, i32), floors: i32, wall: B) {
        for f in 0..=floors {
            let y = G + 1 + f * FLOOR;
            for a in u - 1..=u + 6 {
                for b in v - 1..=v + 3 {
                    let edge = a == u - 1 || a == u + 6 || b == v - 1 || b == v + 3;
                    for h in 0..3 {
                        if !edge {
                            self.put(p, a, y + h, b, B::Air);
                        } else if f == floors {
                            self.put(p, a, y + h, b, wall);
                        } else if self.look(p, a, y + h, b) == B::Air {
                            self.put(p, a, y + h, b, B::Wallpaper);
                        }
                    }
                    if !edge || f == floors {
                        self.put(p, a, y + 3, b, B::Concrete);
                    }
                }
            }
            self.door(p, u + 5, y, v - 1);
        }
        for f in 0..floors {
            let y = G + 1 + f * FLOOR;
            if f % 2 == 0 { self.flight(p, y, (u + 1, v + 2), (1, 0)) } else { self.flight(p, y, (u + 4, v), (-1, 0)) }
        }
    }
    /// Марш из подвала на первый этаж. Под ступенями глухо: туда не заглянуть.
    pub(crate) fn upstairs(&mut self, p: Pen, at: (i32, i32), d: (i32, i32)) {
        self.flight(p, G - 3, at, d);
        for i in 1..3 {
            let s = (at.0 + d.0 * i, at.1 + d.1 * i);
            self.solid(p, s, s, (G - 3, G - 4 + i), B::Concrete);
        }
    }
    /// Спуск со двора: четыре ступени от (u, v) в сторону d. С последней шагают дальше на глубине подвала.
    pub(crate) fn descend(&mut self, p: Pen, (u, v): (i32, i32), d: (i32, i32)) {
        for i in 1..=4 {
            for k in 0..=i {
                self.put(p, u + d.0 * i, G - k, v + d.1 * i, if k == i { B::Stair } else { B::Air });
            }
        }
    }
    /// Подвал под первым этажом: стены, пол и пустота.
    pub(crate) fn below(&mut self, p: Pen, a: (i32, i32), b: (i32, i32), (wall, floor): (B, B)) {
        self.solid(p, a, b, (G - 4, G - 4), floor);
        self.ring(p, a, b, (G - 3, G - 1), wall);
        self.solid(p, (a.0 + 1, a.1 + 1), (b.0 - 1, b.1 - 1), (G - 3, G - 1), B::Air);
    }
    /// Пожарная лестница по задней стене d - 1 с дверью на каждом этаже выше первого.
    pub(crate) fn fire_stair(&mut self, p: Pen, u: i32, d: i32, floors: i32) {
        self.escape(p, u, d, floors);
        if self.look(p, u, G + 1, d) == B::Ladder {
            for f in 1..floors {
                self.door(p, u, G + 1 + f * FLOOR, d - 1);
            }
        }
    }
    /// Вывеска: at — клетка перед стеной, y — высота её середины, out — куда смотрит.
    pub(crate) fn board(&mut self, p: Pen, c: Civic, at: (i32, i32), y: i32, out: (i32, i32)) {
        self.fitting(p, Fitting::Board(c), at, y, out);
    }
    pub(crate) fn fitting(&mut self, p: Pen, f: Fitting, at: (i32, i32), y: i32, out: (i32, i32)) {
        let (x, z) = p.at(at.0, at.1);
        self.fittings.push((f, [x, y, z], toward(p, out)));
    }

    // ---------- Записки ----------

    /// Кладёт записки в особенное здание. false, если оно не особенное.
    pub(crate) fn civic_notes(&mut self, i: usize) -> bool {
        let Some(c) = Civic::ALL.into_iter().find(|c| c.kind() == self.places[i].kind) else { return false };
        for text in notes(c) {
            self.note(i, None, text.into(), None);
        }
        true
    }
}

/// Записки пишут разные люди: кто, где и что случилось. Всё, что в них названо, в здании есть.
fn notes(c: Civic) -> [&'static str; 2] {
    match c {
        Civic::Station => [
            "«Электричка пришла без машиниста, вышли человек тридцать и стоят на месте. Я спустилась в переход под путями. Дежурная Лаптева».",
            "«Марин, на площадь не выходи. Из зала есть подземный переход за пути. Сумка в камере хранения. Гена».",
        ],
        Civic::Mall => [
            "«Главный вход завалило. Выходите через разгрузку за магазинами, рядом служебная лестница на крышу. Охрана, Буров».",
            "«Лена, я на втором, за витриной. Урони что-нибудь внизу в четыре часа, они уйдут на шум, и я побегу к пожарной лестнице. Лера».",
        ],
        Civic::Bank => [
            "«Валера, докопали, дыра выходит прямо в хранилище, я заложил её досками. Деньги бери, консервы я забрал. Штырь».",
            "«Управляющему. Я вскрыла ячейки 14, 22 и 31, люди хранили там тушёнку и лекарства. Обе двери хранилища заперла. Кассир Орехова».",
        ],
        Civic::Service => [
            "«Андрюха, клиент с укусом упал в яму. Без фонаря туда не лезь. Инструмент в ящиках на дне. Толик».",
            "«Хозяину серой «Лады». Аккумулятор я забрал, везу детей. Взамен ящик с инструментом, он у задней стены. Иван».",
        ],
        Civic::Post => [
            "«Посылки не вскрывайте, в одной была собака. Мы с ней ушли через рампу, ворота опустить не смогла. Тамара Ильинична».",
            "«МАМА НЕ ПРИЕЗЖАЙ ГОРОД ЗАКРЫТ ЗПТ Я ЖИВ СИЖУ НА БАШНЕ ПОЧТАМТА ТЧК СЕРЁЖА».",
        ],
        Civic::Bath => [
            "«Котёл погасил. Ночью в бассейне плескался Рыжов, а его неделю назад похоронили. Ухожу через угольный спуск во двор. Кочегар Савельич».",
            "«Люда, в парную не ходи, я там мужа закрыла. Зоя».",
        ],
        Civic::Museum => [
            "«Третий «Б» вывела через хранилище в подвале, двадцать два человека. Идём к библиотеке. Экскурсовод Белкина».",
            "«Саблю из витрины взял я. Ночую на балконе под куполом, туда есть дверца с крыши. Сторож Кузьмич».",
        ],
        Civic::Circus => [
            "«Рита, медведя я выпустил. На манеж не выходи: публика с субботы так и сидит на трибунах. Паша».",
            "«Костюмы берите, они тёплые. Мы жили под куполом, лестница слева от манежа. Воды там больше нет. Савины».",
        ],
        Civic::Grain => [
            "«В угловом силосе зерном засыпало двоих. Мы пробили стенку, а они вылезли сами. Наверх идите по рабочей башне. Мастер Хомич».",
            "«Лена, взял мешок крупы, к вечеру вернусь. Если в галерее наверху горит фонарь, это я, а внизу кто-то ходит. Коля».",
        ],
        Civic::Office => [
            "«Лифт застрял, внутри Гриценко из бухгалтерии. Не открывайте. Скобы в шахте целые, лазить можно по ним. Дима, охрана».",
            "«Вертолёт повисел над крышей и улетел за стену. Больше не прилетал. Ксения, отдел кадров».",
        ],
        Civic::Jail => [
            "«Косой, пол в моей камере пробит, выход за стеной с задней стороны. Камера первая слева в дальнем ряду. Седой».",
            "«Приказали открыть камеры и уходить. Первый этаж открыл, второй не успел, там сорок один человек. Ключи на проходной. Старшина Репин».",
        ],
    }
}
