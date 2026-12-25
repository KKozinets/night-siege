//! Мышь и клавиатура: собирает действия и каждый кадр отдаёт готовый `sim::Input`. Какая клавиша что делает, знает `keys`.
//! Разовое нажатие отдаётся ровно один раз, дальше до шага партии его хранит `net::Client`.
use crate::{belt::{Grip, QUICK, next}, keys::{Action, SLOTS}, session::{Me, Session}, settings::Settings, ui::Fonts};
use bevy::{input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll}, prelude::*};
use sim::{Input, Item};
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Поворот на точку движения мыши при обычной скорости.
const TURN: f32 = 0.0022;

/// За один шаг партия принимает одну просьбу о вещи. Двух шагов между ними хватает, чтобы вторая не затёрла первую.
const GAP: f32 = 0.07;

/// Столько секунд колесо помнит, что уже выбрало: партия отвечает не сразу, а щелчки идут подряд.
const WISH: f32 = 0.4;

/// Обычные клавиши ячеек по порядку: их нажимает ряд на экране телефона.
pub const DIGITS: [KeyCode; QUICK] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9];

/// Клавиша на странице «Управление»: своя у действия или одна для всех.
pub enum Hold {
    Own(Action),
    Fixed(&'static str),
}
use Hold::{Fixed, Own};

/// Управление для экрана помощи.
pub const HELP: [(&[Hold], &str); 22] = [
    (&[Own(Action::Ahead), Own(Action::Left), Own(Action::Back), Own(Action::Right)], "Идти"),
    (&[Own(Action::Run)], "Бежать: быстро устаёте, вас слышно"),
    (&[Own(Action::Crouch)], "Пригнуться: хуже видно, шагов не слышно"),
    (&[Own(Action::Crawl)], "Ползти: видно хуже всего"),
    (&[Own(Action::Jump)], "Прыгнуть, перелезть, вверх по лестнице"),
    (&[Own(Action::Use)], "Открыть, взять. Держать: обыскать, взломать"),
    (&[Own(Action::Board), Own(Action::Way)], "Прибить доску. Открыть запертое другим способом"),
    (&[Own(Action::Light)], "Фонарик: видно вам, видно и вас"),
    (&[Own(Action::Sleep)], "Лечь спать"),
    (&[Own(Action::Look)], "Осмотреть себя и куда идти: держать"),
    (&[Own(Action::Strike)], "Ударить, выстрелить. Съесть, выпить, применить"),
    (&[Own(Action::Throw)], "Бросить бутылку, камень, гранату"),
    (&[Own(Action::Reload)], "Перезарядить, убрать осечку"),
    (&[Own(Action::Blast)], "Взорвать свои заряды"),
    (&[Own(Action::Slot1), Own(Action::Slot2), Own(Action::Slot3), Own(Action::Slot4), Own(Action::Slot5)], "Нижний ряд: что в ячейке, то и в руках"),
    (&[Fixed("Колесо")], "Перебрать ячейки нижнего ряда"),
    (&[Own(Action::Slot6), Own(Action::Slot7), Own(Action::Slot8), Own(Action::Slot9)], "Остальные ячейки ряда"),
    (&[Own(Action::Bag)], "Сумка: время идёт, пока она открыта"),
    (&[Own(Action::Drop)], "Выбросить то, что в руках или выбрано в сумке"),
    (&[Own(Action::Journal), Own(Action::List)], "Записки. Что нужно для побега"),
    (&[Own(Action::Map)], "Карта города: где вы и остальные"),
    (&[Fixed("Esc")], "Пауза"),
];

#[derive(Resource, Default)]
pub struct Controls {
    pub yaw: f32,
    pub pitch: f32,
    pub light: bool,
    go: [f32; 2],
    run: bool,
    crouch: bool,
    crawl: bool,
    jump: bool,
    hold: bool,
    /// Кнопку удара держат, и оружие это понимает.
    strike: bool,
    // Разовые нажатия ждут шага.
    hop: bool,
    press: bool,
    attack: bool,
    throw: bool,
    board: bool,
    switch: bool,
    sleep: bool,
    reload: bool,
    trigger: bool,
    // Их ставит в очередь и экран сумки, поэтому `release` их не трогает.
    orders: VecDeque<Order>,
    /// Сколько ещё ждать следующей просьбы из очереди.
    gap: f32,
    /// Взяться за эту ячейку.
    slot: Option<u8>,
    /// Какую ячейку выбрали последней и сколько ещё об этом помнить.
    wish: Option<(u8, f32)>,
}

/// Что сделать с вещью из ячейки.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Order {
    Use(usize, Item),
    Lay(usize, Item, u32),
    Scrap(usize, Item, u32),
    /// Переложить столько штук в другую ячейку.
    Move(usize, usize, u32),
}

impl Controls {
    /// Учесть один кадр ввода. Скорость и инверсия в `motion` уже учтены. По `me` видно, что сейчас на быстрых клавишах и в руках.
    pub fn feed(&mut self, acts: &ButtonInput<Action>, motion: Vec2, me: &Me) {
        self.yaw = (self.yaw - motion.x * TURN).rem_euclid(TAU);
        self.pitch = (self.pitch - motion.y * TURN).clamp(-FRAC_PI_2 + 0.02, FRAC_PI_2 - 0.02);
        let axis = |a: Action, b: Action| f32::from(u8::from(acts.pressed(b))) - f32::from(u8::from(acts.pressed(a)));
        self.go = [axis(Action::Left, Action::Right), axis(Action::Back, Action::Ahead)];
        self.run = acts.pressed(Action::Run);
        self.crouch = acts.pressed(Action::Crouch);
        self.crawl = acts.pressed(Action::Crawl);
        self.jump = acts.pressed(Action::Jump);
        self.hold = acts.pressed(Action::Use);
        self.hop |= acts.just_pressed(Action::Jump);
        self.press |= acts.just_pressed(Action::Use);
        self.board |= acts.just_pressed(Action::Board);
        self.switch |= acts.just_pressed(Action::Way);
        self.sleep |= acts.just_pressed(Action::Sleep);
        self.reload |= acts.just_pressed(Action::Reload);
        self.trigger |= acts.just_pressed(Action::Blast);
        let (hand, held) = (me.hand as usize, me.quick[me.hand as usize].map(|q| q.item));
        if let Some(i) = held.filter(|_| acts.just_pressed(Action::Drop)) {
            self.order(Order::Lay(hand, i, 1));
        }
        // Пока партия не ответила, в руках ещё прежняя ячейка: щелчок относится к той, что уже выбрали.
        let same = self.wish.is_none_or(|w| w.0 == me.hand);
        match me.grip {
            Grip::Hit => {
                self.attack |= acts.just_pressed(Action::Strike);
                self.throw |= acts.just_pressed(Action::Throw);
            }
            _ if !same => {}
            Grip::Throw => self.throw |= acts.any_just_pressed([Action::Strike, Action::Throw]),
            Grip::Use => {
                if let Some(i) = held.filter(|_| me.act.is_none() && acts.any_just_pressed([Action::Strike, Action::Throw])) {
                    self.order(Order::Use(hand, i));
                }
            }
        }
        self.strike = me.repeat && me.grip == Grip::Hit && acts.pressed(Action::Strike);
        if acts.just_pressed(Action::Light) {
            self.light = !self.light;
        }
        if let Some(k) = SLOTS.iter().position(|a| acts.just_pressed(*a)) {
            self.pick(k as u8);
        }
    }
    /// Взяться за ячейку ряда.
    pub fn pick(&mut self, c: u8) {
        (self.slot, self.wish) = (Some(c), Some((c, WISH)));
    }
    /// Колесо: соседняя ячейка ряда. Быстрые щелчки отсчитываются от выбранной, а не от той, что ещё в руках.
    pub fn roll(&mut self, up: bool, me: &Me) {
        self.pick(next(self.wish.map_or(me.hand, |w| w.0), up));
    }
    /// Рычаг на экране: вбок и вперёд, длиной до 1.
    pub fn lean(&mut self, go: [f32; 2]) {
        self.go = go;
    }
    /// Просьбы о вещах исполняются по очереди.
    pub fn order(&mut self, o: Order) {
        self.orders.push_back(o);
    }
    pub fn orders(&mut self, o: impl IntoIterator<Item = Order>) {
        self.orders.extend(o);
    }

    /// Ввод за кадр длиной `dt` секунд. Разовые нажатия после этого погашены.
    pub fn take(&mut self, dt: f32) -> Input {
        use std::mem::take;
        self.gap -= dt;
        self.wish = self.wish.map(|w| (w.0, w.1 - dt)).filter(|w| w.1 > 0.0);
        let order = if self.gap <= 0.0 { self.orders.pop_front() } else { None };
        let mut i = Input::default();
        if let Some(o) = order {
            self.gap = GAP;
            let (Order::Use(c, _) | Order::Lay(c, ..) | Order::Scrap(c, ..) | Order::Move(c, ..)) = o;
            i.from = Some(c as u8);
            match o {
                Order::Use(_, it) => i.item = Some(it),
                Order::Lay(_, it, n) => i.drop = Some((it, n)),
                Order::Scrap(_, it, n) => i.scrap = Some((it, n)),
                Order::Move(c, to, n) => (i.shift, i.from) = (Some((c as u8, to as u8, n)), None),
            }
        }
        Input {
            go: self.go,
            yaw: self.yaw,
            pitch: self.pitch,
            run: self.run,
            crouch: self.crouch,
            crawl: self.crawl,
            jump: self.jump | take(&mut self.hop),
            hold: self.hold,
            press: take(&mut self.press),
            attack: take(&mut self.attack) | self.strike,
            throw: take(&mut self.throw),
            board: take(&mut self.board),
            switch: take(&mut self.switch),
            sleep: take(&mut self.sleep),
            reload: take(&mut self.reload),
            trigger: take(&mut self.trigger),
            light: self.light,
            slot: take(&mut self.slot),
            ..i
        }
    }

    /// Отпустить клавиши: открыт экран или окно потеряло фокус. Взгляд, фонарик и поза остаются.
    pub fn release(&mut self) {
        let orders = std::mem::take(&mut self.orders);
        *self = Controls { yaw: self.yaw, pitch: self.pitch, light: self.light, crouch: self.crouch, crawl: self.crawl, orders, gap: self.gap, slot: self.slot, wish: self.wish, ..default() };
    }
}

/// Захвачен ли курсор: пока нет, мышь и клавиши к игре не относятся.
#[derive(Resource, Default)]
pub struct Captured(pub bool);

/// За сколько секунд человек набирает шаг и за сколько останавливается. Мгновенный старт ощущается как рывок камеры.
const START: f32 = 0.12;
const STOP: f32 = 0.08;

/// Ход клавишами: от прежнего к нужному не сразу. Рычаг под пальцем плавный сам.
fn ease(was: [f32; 2], to: [f32; 2], dt: f32) -> [f32; 2] {
    let to = Vec2::from(to).clamp_length_max(1.0);
    let secs = if to == Vec2::ZERO { STOP } else { START };
    Vec2::from(was).clamp_length_max(1.0).move_towards(to, dt / secs).into()
}

pub fn gather(mut c: ResMut<Controls>, time: Res<Time<Real>>, on: Res<Captured>, (set, f): (Res<Settings>, Res<Fonts>), s: Option<Res<Session>>, acts: Res<ButtonInput<Action>>, motion: Res<AccumulatedMouseMotion>, wheel: Res<AccumulatedMouseScroll>) {
    // Щелчок, который захватил курсор, ударом не считается.
    match s {
        Some(s) if on.0 && !on.is_changed() => {
            let me = &s.now().me;
            let was = c.go;
            c.feed(&acts, motion.delta * set.look(f.touch), me);
            if !f.touch {
                c.go = ease(was, c.go, time.delta_secs());
            }
            if wheel.delta.y != 0.0 {
                c.roll(wheel.delta.y > 0.0, me);
            }
        }
        _ => c.release(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belt::{DRINK, EAT, Quick};

    /// Консервы и вода на своих клавишах.
    fn person() -> Me {
        let mut me = Me::default();
        (me.quick[EAT], me.quick[DRINK]) = (Some(Quick::one(Item::Can)), Some(Quick::one(Item::Water)));
        me
    }
    fn arm(i: Item) -> Option<Quick> {
        Some(Quick { arm: true, ..Quick::one(i) })
    }

    struct Desk {
        c: Controls,
        me: Me,
        acts: ButtonInput<Action>,
    }
    impl Desk {
        fn new() -> Self {
            Desk { c: Controls::default(), me: person(), acts: default() }
        }
        /// Кадр: нажатия этого кадра видны как just_pressed и в следующем кадре гаснут.
        fn frame(&mut self) {
            self.c.feed(&self.acts, Vec2::ZERO, &self.me);
            self.acts.clear();
        }
    }

    /// Шаг набирается за десятую долю секунды и так же гаснет, а наискосок идут не быстрее, чем прямо.
    #[test]
    fn walk_starts_and_stops_softly() {
        let mut go = [0.0; 2];
        let mut speed = vec![];
        for k in 0..24 {
            go = ease(go, if k < 12 { [1.0, 1.0] } else { [0.0; 2] }, 1.0 / 60.0);
            speed.push(Vec2::from(go).length());
        }
        assert!(speed[0] > 0.1 && speed[0] < 0.2 && (speed[8] - 1.0).abs() < 1e-5, "{speed:?}");
        assert!(speed[12] > 0.5 && speed[17] == 0.0, "{speed:?}");
    }

    /// Нажал и отпустил за один кадр, шаг был позже: нажатие не пропало и сработало один раз.
    #[test]
    fn tap_survives_until_step() {
        let mut d = Desk::new();
        d.acts.press(Action::Use);
        d.acts.press(Action::Sleep);
        d.acts.press(Action::Strike);
        d.frame();
        d.acts.release(Action::Use);
        d.acts.release(Action::Strike);
        d.frame();
        d.frame();
        let i = d.c.take(1.0);
        assert!(i.press && i.attack && i.sleep && !i.hold);
        let i = d.c.take(1.0);
        assert!(!i.press && !i.attack && !i.sleep);
    }

    /// G выбрасывает то, что в руках, один раз за нажатие; с пустыми руками — ничего.
    #[test]
    fn drop_key_empties_the_hand() {
        let mut d = Desk::new();
        d.acts.press(Action::Drop);
        d.frame();
        assert_eq!(d.c.take(1.0).drop, None);
        d.acts.release(Action::Drop);
        d.me.weapon = Some(Item::Axe);
        d.acts.press(Action::Drop);
        d.frame();
        d.frame();
        assert_eq!(d.c.take(1.0).drop, Some((Item::Axe, 1)));
        assert_eq!(d.c.take(1.0).drop, None);
    }

    /// Два шага за один кадр: разовое нажатие достаётся первому, удержание — обоим.
    #[test]
    fn tap_is_not_doubled() {
        let mut d = Desk::new();
        d.acts.press(Action::Use);
        d.acts.press(Action::Board);
        d.acts.press(Action::Crawl);
        d.acts.press(Action::Throw);
        d.frame();
        let (a, b) = (d.c.take(1.0), d.c.take(1.0));
        assert!(a.press && a.hold && a.board && a.throw && a.crawl);
        assert!(!b.press && b.hold && !b.board && !b.throw && b.crawl);
    }

    /// Две вещи между шагами уходят в два шага по порядку. Пустая клавиша ничего не делает.
    #[test]
    fn items_queue() {
        let mut d = Desk::new();
        for k in [Action::Eat, Action::Heal, Action::Drink] {
            d.acts.press(k);
            d.frame();
        }
        assert_eq!(d.c.take(1.0).item, Some(Item::Can));
        assert_eq!(d.c.take(1.0).item, Some(Item::Water));
        assert_eq!(d.c.take(1.0).item, None);
    }

    /// Очередь не идёт быстрее шагов партии, иначе вторая вещь затёрла бы первую.
    #[test]
    fn queue_waits_for_steps() {
        let mut c = Controls::default();
        c.apply(Item::Can);
        c.apply(Item::Water);
        let got: Vec<_> = (0..30).filter_map(|k| c.take(1.0 / 144.0).item.map(|i| (k, i))).collect();
        assert_eq!((got.len(), got[0], got[1].1), (2, (0, Item::Can), Item::Water));
        assert!(got[1].0 as f32 / 144.0 > 2.0 / 30.0);
    }

    /// Лук и автомат видят удержание и отпускание, пистолет стреляет раз на щелчок.
    #[test]
    fn held_fire_depends_on_weapon() {
        for repeat in [false, true] {
            let mut d = Desk::new();
            d.me.repeat = repeat;
            d.acts.press(Action::Strike);
            d.frame();
            assert!(d.c.take(1.0).attack);
            assert_eq!(d.c.take(1.0).attack, repeat);
            d.acts.release(Action::Strike);
            d.frame();
            assert!(!d.c.take(1.0).attack);
        }
    }

    /// Бутылки кончились: бросок сам выбирает камень.
    #[test]
    fn throw_selects_what_is_left() {
        let mut d = Desk::new();
        d.me.toss = Some(Item::Stone);
        d.acts.press(Action::Throw);
        d.frame();
        let i = d.c.take(1.0);
        assert_eq!((i.throw, i.item), (true, Some(Item::Stone)));
    }

    /// Колесо идёт по всему оружию ряда в обе стороны и не трогает еду.
    #[test]
    fn wheel_changes_weapon() {
        let mut me = person();
        let mut c = Controls::default();
        c.roll(true, &me);
        assert_eq!(c.take(1.0).item, None);
        (me.quick[0], me.quick[1], me.quick[3]) = (arm(Item::Knife), arm(Item::Pistol), arm(Item::Rifle));
        for (held, up, want) in [(None, false, Item::Knife), (Some(Item::Knife), false, Item::Pistol), (Some(Item::Pistol), false, Item::Rifle), (Some(Item::Rifle), false, Item::Knife), (Some(Item::Knife), true, Item::Rifle)] {
            me.weapon = held;
            c.roll(up, &me);
            assert_eq!(c.take(1.0).item, Some(want));
        }
    }

    /// Три щелчка подряд, пока партия ещё не ответила, — это третье оружие, и в руки берут сразу его.
    #[test]
    fn wheel_counts_every_click() {
        let mut me = Me { weapon: Some(Item::Knife), ..person() };
        for (k, i) in [Item::Knife, Item::Pistol, Item::Shotgun, Item::Rifle].into_iter().enumerate() {
            me.quick[k] = arm(i);
        }
        let mut c = Controls::default();
        (0..3).for_each(|_| c.roll(false, &me));
        assert_eq!(c.take(0.1).item, Some(Item::Rifle));
        assert_eq!(c.take(0.1).item, None);
        c.roll(true, &me);
        assert_eq!(c.take(0.1).item, Some(Item::Shotgun));
    }

    /// Нажатое в сумке доходит до партии, хотя клавиши в это время отпущены.
    #[test]
    fn bag_orders_survive_release() {
        let mut c = Controls::default();
        c.apply(Item::Bandage);
        c.put_down(Item::Boards, 2);
        c.release();
        let i = c.take(1.0);
        assert_eq!((i.item, i.drop), (Some(Item::Bandage), Some((Item::Boards, 2))));
        assert_eq!(c.take(1.0).drop, None);
    }

    #[test]
    fn walk_look_and_light() {
        let mut d = Desk::new();
        d.acts.press(Action::Ahead);
        d.acts.press(Action::Right);
        d.acts.press(Action::Light);
        d.frame();
        d.frame();
        d.c.feed(&d.acts, Vec2::new(100.0, -1e6), &d.me);
        let i = d.c.take(1.0);
        assert_eq!(i.go, [1.0, 1.0]);
        assert!(i.light && i.pitch < FRAC_PI_2 && i.pitch > 1.5 && i.yaw > 6.0);
        // Пауза отпускает клавиши, но не гасит фонарик.
        d.c.release();
        let i = d.c.take(1.0);
        assert!(i.go == [0.0, 0.0] && i.light);
    }
}
