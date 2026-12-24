//! Где лежат ключи от квартир и что об этом написано на дверях. Места готовит город, см. `citygen::Hiding`, а который из них
//! настоящий, решает случай партии: он зависит от тайны сервера, и по номеру города ключ не найти.
//! Записка всегда говорит правду: её вешают, когда место уже выбрано.
use crate::*;

/// Где лежит ключ.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Spot {
    Mat,
    Mail,
    Neighbour,
    Body,
    Trunk,
}

/// Записки на дверях: где ключ и что в них сказано. {кв} — номер соседней квартиры.
const SIGNS: [(Spot, &str); 16] = [
    (Spot::Neighbour, "Серёжа, ключ у тёти Вали в {кв}-й. Мы с Катей у бабушки, телефон там не ловит. Мама"),
    (Spot::Neighbour, "Дядь Миш, ваш ключ я отдал в {кв}-ю. Кота накормил. Лёша"),
    (Spot::Neighbour, "Слава! Ждали тебя до шести, больше нельзя. Ключ у Фоминых, квартира {кв}. Догоняй по Объездной"),
    (Spot::Neighbour, "Врачу. Я плохо слышу, не стучите. Ключ в {кв}-й, входите сами. Орлова"),
    (Spot::Neighbour, "Наташа, замок заедает, дверь тяни на себя. Ключ у Рашида, квартира {кв}"),
    (Spot::Neighbour, "Паша, я оставил ключ в {кв}-й, у них не заперто. Самих увезли во вторник"),
    (Spot::Mail, "Оля, ключ бросил в почтовый ящик внизу. Дверцу я отогнул. Папа"),
    (Spot::Mail, "Ира, мой ключ в почтовом ящике. Вернёшься раньше меня, полей фикус. Юля"),
    (Spot::Mail, "Хозяину. Съезжаем, ключ в почтовом ящике, как договаривались. За ноябрь мы в расчёте"),
    (Spot::Mail, "Витя, домофон умер, ключ внизу в почтовом ящике. Я у мамы"),
    (Spot::Mat, "Костик, ключ где всегда. И вытирай ноги"),
    (Spot::Mat, "Соцработнику. Ключ под ковриком, я сплю до обеда, звонок сломан. Зинаида Павловна"),
    (Spot::Trunk, "Андрей, ключ от квартиры в багажнике, машина у дома. Аккумулятор сел, ушли пешком. Лена"),
    (Spot::Trunk, "Дима, жду в машине до темноты. Если уйду без тебя, ключ будет в багажнике"),
    (Spot::Body, "Вышел к соседям за водой, вернусь через пять минут. Ключ при мне. Гена"),
    (Spot::Body, "Мам, я курю на лестнице. Дверь захлопнулась, ключ у меня. Стёпа"),
];

impl Game {
    pub(crate) fn hide_keys(&mut self) {
        let odds = self.rules.keys.clone();
        let mut signs = SIGNS.to_vec();
        let r = &mut self.rng;
        for h in &self.c.hiding {
            for l in h.locked.iter().filter(|l| self.c.w.get(l.door).locked()) {
                if !r.chance(odds.share) {
                    continue;
                }
                let s = &odds.spots;
                let mut order = [(Spot::Mat, s.mat), (Spot::Mail, s.mail), (Spot::Neighbour, s.neighbour), (Spot::Body, s.body), (Spot::Trunk, s.trunk)].map(|(k, w)| (r.f() / w.max(1e-3), k));
                order.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (_, spot) in order {
                    let mut flat = 0;
                    let at = match spot {
                        Spot::Mat => l.mat.filter(|c| !self.keys.contains_key(c)),
                        Spot::Mail => h.mail,
                        // К соседям заносят на своём этаже или на соседнем.
                        Spot::Neighbour => {
                            let can: Vec<&(Cell, u32, Vec<Cell>)> = h.open.iter().filter(|o| (o.0[1] - l.door[1]).abs() <= FLOOR).collect();
                            (!can.is_empty()).then(|| {
                                let o = can[r.range(0, can.len() as i32) as usize];
                                flat = o.1;
                                r.pick(&o.2)
                            })
                        }
                        Spot::Body => l.body,
                        Spot::Trunk => (!h.trunks.is_empty()).then(|| r.pick(&h.trunks)),
                    };
                    let Some(at) = at else { continue };
                    self.keys.entry(at).or_default().push(l.door);
                    if r.chance(odds.sign) {
                        // Из подходящих по месту любая, а не первая.
                        let all: Vec<usize> = (0..signs.len()).filter(|&k| signs[k].0 == spot).collect();
                        if !all.is_empty() {
                            let k = r.pick(&all);
                            self.signs.insert(l.door, signs.remove(k).1.replace("{кв}", &flat.to_string()));
                        }
                    }
                    break;
                }
            }
            // Управдом не ушёл: на поясе связка от всего дома.
            if let Some(at) = h.keeper.filter(|_| r.chance(odds.bundle)) {
                let wooden = h.locked.iter().map(|l| l.door).filter(|d| self.c.w.get(*d) == B::Locked).collect();
                self.keys.insert(at, wooden);
            }
        }
        for c in &self.c.field.keys {
            self.keys.entry(*c).or_default().extend(&self.c.field.armory);
        }
        self.keys.values_mut().for_each(|v| v.sort_unstable());
    }
}
