//! Партия глазами клиента. Единственный модуль, который знает о `sim::Game`: вызывает шаг и меняет игру.
//! Остальные модули берут отсюда снимки `View`, изменённые блоки и события звука. Чтобы играть по сети,
//! достаточно заполнять те же снимки тем, что прислал сервер.
use bevy::prelude::Resource;
use sim::{Game, ITEMS, Input, Item};
use world::{Cell, FLOOR, Fx, G, V3, World};

pub use sim::End;

/// Человек для рисования.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    pub p: V3,
    pub yaw: f32,
    pub pitch: f32,
    pub crouch: bool,
    pub moving: bool,
    pub running: bool,
    pub light: bool,
    pub down: bool,
    pub weapon: Option<Item>,
    /// Сколько секунд осталось до следующего удара.
    pub swing: f32,
}

/// Тело улья для рисования. Номер в списке постоянный: тела не удаляются.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walker {
    pub p: V3,
    pub yaw: f32,
    pub hp: f32,
    /// Фаза шага.
    pub walk: f32,
    pub speed: f32,
    /// Замах: сколько секунд до удара, 0 — не бьёт.
    pub windup: f32,
    /// Оглушено ударом.
    pub stun: f32,
    pub hunting: bool,
    pub dead: bool,
}

/// Состояние своего человека для интерфейса.
#[derive(Clone, Debug, Default)]
pub struct Me {
    pub hp: f32,
    pub food: f32,
    pub water: f32,
    pub stamina: f32,
    pub slime: f32,
    /// 1 сразу после ранения, гаснет до 0.
    pub hurt: f32,
    /// Насколько заметен для улья: около 0.05 ночью вприсядку, до 1.35 на бегу днём.
    pub visible: f32,
    pub bag: [u32; ITEMS],
    pub weapon: Option<Item>,
    /// Начатое действие: подпись и доля сделанного.
    pub act: Option<(String, f32)>,
    pub hint: Option<String>,
    /// Последние сообщения: время и текст.
    pub log: Vec<(f32, String)>,
    pub journal: Vec<(String, Option<Cell>)>,
    pub down: bool,
}

/// Снимок партии после шага.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub time: f32,
    /// Часы 0..24.
    pub clock: f32,
    /// Какой идёт день, с первого.
    pub day: u32,
    /// 1 днём, 0 глубокой ночью.
    pub sun: f32,
    pub people: Vec<Person>,
    pub bodies: Vec<Walker>,
    pub bottles: Vec<V3>,
    pub me: Me,
    pub kills: u32,
    pub end: Option<End>,
}

/// Что подставить в партию для проверочного снимка.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    /// Место ног и взгляд: x, y, z, yaw, pitch.
    pub at: Option<[f32; 5]>,
    pub hour: Option<f32>,
    /// Поставить тело на столько блоков впереди, второе рядом лежит.
    pub body: Option<f32>,
    /// Дать вещи, записку и ранение, чтобы интерфейс был не пустым.
    pub kit: bool,
}

#[derive(Resource)]
pub struct Session {
    game: Game,
    me: usize,
    was: View,
    now: View,
}

impl Session {
    /// Новая партия на одного. Город строится несколько секунд, поэтому зовут из фонового потока.
    pub fn new(seed: u64) -> Self {
        let game = Game::new(seed);
        let now = view(&game, 0);
        Session { game, me: 0, was: now.clone(), now }
    }

    /// Шаг партии с вводом своего игрока.
    pub fn step(&mut self, dt: f32, i: Input) {
        let mut inputs: Vec<Input> = self.game.players.iter().map(Input::idle).collect();
        inputs[self.me] = i;
        self.game.step(dt, &inputs);
        // События для разума улья забирает hive; без него список не должен расти.
        self.game.events.clear();
        self.was = std::mem::replace(&mut self.now, view(&self.game, self.me));
    }

    /// Номер своего игрока в `View::people`.
    pub fn me(&self) -> usize {
        self.me
    }
    /// Состояние после последнего шага.
    pub fn now(&self) -> &View {
        &self.now
    }
    /// Состояние шагом раньше: кадры между шагами рисуют плавный переход.
    pub fn was(&self) -> &View {
        &self.was
    }
    pub fn world(&self) -> &World {
        &self.game.c.w
    }
    /// Забрать изменённые блоки.
    pub fn take_dirty(&mut self) -> Vec<Cell> {
        std::mem::take(&mut self.game.c.w.dirty)
    }
    /// Забрать звуки и вспышки.
    pub fn take_fx(&mut self) -> Vec<(Fx, V3)> {
        std::mem::take(&mut self.game.fx)
    }
    /// Имя предмета, как его видит игрок.
    pub fn item_name(&self, i: Item) -> &str {
        &self.game.rules.item(i).name
    }
    /// Предмет можно взять в руки, съесть, выпить или наложить: ему нужна клавиша.
    pub fn usable(&self, i: Item) -> bool {
        self.game.rules.item(i).usable() || self.game.rules.weapon(i).is_some()
    }
    /// Патроны для оружия: сколько осталось, если оружие их тратит.
    pub fn ammo(&self, i: Item) -> Option<u32> {
        let a = self.game.rules.weapon(i)?.ammo?;
        Some(self.now.me.bag[a as usize])
    }
    /// Место из записки словами: дом, этаж, сколько идти и куда.
    pub fn place(&self, c: Cell) -> String {
        let city = &self.game.c;
        let name = city.place_at(c).map_or_else(|| city.district(c[0], c[2]).to_string(), |i| city.places[i].name.clone());
        let me = self.now.people[self.me].p;
        let (dx, dz) = (c[0] as f32 - me[0], c[2] as f32 - me[2]);
        let side = ["восток", "юго-восток", "юг", "юго-запад", "запад", "северо-запад", "север", "северо-восток"];
        let k = (dz.atan2(dx) / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.0) as usize % 8;
        let floor = (c[1] - G - 1).div_euclid(FLOOR) + 1;
        format!("{name}, этаж {floor}, {:.0} м на {}", (dx * dx + dz * dz).sqrt(), side[k])
    }
    /// Останавливается ли партия на паузе. По сети остальные продолжают играть.
    pub fn pausable(&self) -> bool {
        self.game.players.len() == 1
    }

    /// Расставить партию для проверочного снимка.
    pub fn stage(&mut self, s: &Stage) {
        let g = &mut self.game;
        if let Some(h) = s.hour {
            g.clock = h;
        }
        let p = &mut g.players[self.me];
        if let Some([x, y, z, yaw, pitch]) = s.at {
            (p.p, p.yaw, p.pitch) = ([x, y, z], yaw, pitch);
        }
        if s.kit {
            p.bag = [2, 3, 1, 1, 2, 4, 1, 1, 1, 12, 0, 1, 1, 3];
            p.weapon = Some(Item::Pistol);
            (p.hp, p.food, p.water, p.stamina) = (64.0, 38.0, 71.0, 85.0);
            p.journal.push(("«Мы на крыше, дом 14 по Речной. По пожарной лестнице они не лезут. Есть палатка и еда. Стучи три раза».".into(), Some([512, 40, 430])));
            p.journal.push(("«Ключи оставил у матери, третий этаж. Аккумулятор в гараже. Уезжайте без меня».".into(), None));
            g.say(self.me, "Нашли: консервы");
            g.say(self.me, "Нашли записку. J: читать");
        }
        if let Some(d) = s.body {
            let p = &g.players[self.me];
            let (dir, yaw) = (p.dir(), p.yaw);
            let l = (dir[0] * dir[0] + dir[2] * dir[2]).sqrt().max(1e-3);
            let (fx, fz) = (dir[0] / l, dir[2] / l);
            let at = p.p;
            let put = |f: f32, r: f32| [at[0] + fx * f - fz * r, at[1], at[2] + fz * f + fx * r];
            for (k, (f, r, turn, dead)) in [(d, 0.0, 3.0, false), (d + 1.2, 1.4, 2.4, false), (d + 0.6, -1.5, 0.7, true)].into_iter().enumerate() {
                let b = &mut g.horde.bodies[k];
                (b.p, b.yaw, b.walk, b.speed) = (put(f, r), yaw + turn, 1.1 + k as f32, 1.2);
                if dead {
                    b.mode = sim::Mode::Dead;
                }
            }
        }
        self.now = view(&self.game, self.me);
        self.was = self.now.clone();
    }
}

fn view(g: &Game, me: usize) -> View {
    let p = &g.players[me];
    View {
        time: g.time,
        clock: g.clock,
        // Партия начинается в девять утра.
        day: ((9.0 + g.time / sim::HOUR) / 24.0) as u32 + 1,
        sun: g.sun(),
        people: g
            .players
            .iter()
            .map(|p| Person { p: p.p, yaw: p.yaw, pitch: p.pitch, crouch: p.crouch, moving: p.moving, running: p.running, light: p.light, down: p.down, weapon: p.weapon, swing: p.swing })
            .collect(),
        bodies: g
            .horde
            .bodies
            .iter()
            .map(|b| Walker { p: b.p, yaw: b.yaw, hp: b.hp, walk: b.walk, speed: b.speed, windup: b.hit.max(0.0), stun: b.stun.max(0.0), hunting: b.mode == sim::Mode::Chase, dead: !b.alive() })
            .collect(),
        bottles: g.bottles.iter().map(|b| b.p).collect(),
        me: Me {
            hp: p.hp,
            food: p.food,
            water: p.water,
            stamina: p.stamina,
            slime: p.slime,
            hurt: p.hurt,
            visible: g.visible(me),
            bag: p.bag,
            weapon: p.weapon,
            act: p.act.map(|a| (a.job.label(&g.rules).to_string(), (a.done / a.need).clamp(0.0, 1.0))),
            hint: if p.down { None } else { g.hint(me) },
            log: p.log.iter().cloned().collect(),
            journal: p.journal.clone(),
            down: p.down,
        },
        kills: g.kills(),
        end: g.end,
    }
}
