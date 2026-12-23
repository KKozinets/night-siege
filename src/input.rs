//! Мышь и клавиатура: собирает нажатия и каждый кадр отдаёт готовый `sim::Input`.
//! Разовое нажатие отдаётся ровно один раз, дальше до шага партии его хранит `net::Client`.
use crate::{session::{Me, QUICK, Session}, settings::Settings, ui::Fonts};
use bevy::{input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll}, prelude::*};
use sim::{Input, Item};
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Поворот на точку движения мыши при обычной скорости.
const TURN: f32 = 0.0022;

/// За один шаг партия принимает одну вещь. Два шага между ними хватает, чтобы вторая не затёрла первую.
const GAP: f32 = 0.07;

/// Быстрые клавиши по порядку `Me::quick`.
pub const DIGITS: [KeyCode; QUICK] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7];

/// Управление для экрана помощи. Подсказки партии называют те же клавиши.
pub const HELP: [(&[&str], &str); 22] = [
    (&["W", "A", "S", "D"], "Идти"),
    (&["Shift"], "Бежать: быстро устаёте, вас слышно"),
    (&["Ctrl"], "Пригнуться: хуже видно, шагов не слышно"),
    (&["C"], "Ползти: видно хуже всего"),
    (&["Пробел"], "Прыгнуть, перелезть, вверх по лестнице"),
    (&["E"], "Открыть, взять. Держать: обыскать, взломать"),
    (&["B"], "Прибить доску к двери или окну"),
    (&["F"], "Фонарик: видно вам, видно и вас"),
    (&["Z"], "Лечь спать"),
    (&["Q"], "Осмотреть себя: держать"),
    (&["ЛКМ"], "Ударить, выстрелить. Лук: держать и отпустить"),
    (&["ПКМ"], "Бросить то, что на клавише 7"),
    (&["R"], "Перезарядить, убрать осечку"),
    (&["T"], "Взорвать свои заряды"),
    (&["1", "2", "3"], "Холодное, лук, огнестрел. Ещё раз: следующее"),
    (&["Колесо"], "Сменить оружие"),
    (&["4", "5", "6"], "Поесть, попить, лечиться"),
    (&["Tab"], "Сумка: время идёт, пока она открыта"),
    (&["G"], "Выбросить то, что в руках или выбрано в сумке"),
    (&["J"], "Записки"),
    (&["M"], "Карта города: где вы и остальные"),
    (&["Esc"], "Пауза"),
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
    sleep: bool,
    reload: bool,
    trigger: bool,
    // Их ставит в очередь и экран сумки, поэтому `release` их не трогает.
    items: VecDeque<Item>,
    drops: VecDeque<(Item, u32)>,
    scraps: VecDeque<(Item, u32)>,
    /// Сколько ещё ждать следующей вещи из очереди.
    gap: f32,
}

impl Controls {
    /// Учесть один кадр ввода. Скорость и инверсия в `motion` уже учтены. По `me` видно, что сейчас на быстрых клавишах и в руках.
    pub fn feed(&mut self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, motion: Vec2, me: &Me) {
        self.yaw = (self.yaw - motion.x * TURN).rem_euclid(TAU);
        self.pitch = (self.pitch - motion.y * TURN).clamp(-FRAC_PI_2 + 0.02, FRAC_PI_2 - 0.02);
        let axis = |a: KeyCode, b: KeyCode| f32::from(u8::from(keys.pressed(b))) - f32::from(u8::from(keys.pressed(a)));
        self.go = [axis(KeyCode::KeyA, KeyCode::KeyD), axis(KeyCode::KeyS, KeyCode::KeyW)];
        self.run = keys.pressed(KeyCode::ShiftLeft);
        self.crouch = keys.pressed(KeyCode::ControlLeft);
        self.crawl = keys.pressed(KeyCode::KeyC);
        self.jump = keys.pressed(KeyCode::Space);
        self.hold = keys.pressed(KeyCode::KeyE);
        self.hop |= keys.just_pressed(KeyCode::Space);
        self.press |= keys.just_pressed(KeyCode::KeyE);
        self.board |= keys.just_pressed(KeyCode::KeyB);
        self.sleep |= keys.just_pressed(KeyCode::KeyZ);
        self.reload |= keys.just_pressed(KeyCode::KeyR);
        self.trigger |= keys.just_pressed(KeyCode::KeyT);
        if keys.just_pressed(KeyCode::KeyG) {
            self.drops.extend(me.weapon.map(|w| (w, 1)));
        }
        self.attack |= mouse.just_pressed(MouseButton::Left);
        self.strike = me.repeat && mouse.pressed(MouseButton::Left);
        if mouse.just_pressed(MouseButton::Right) {
            self.throw = true;
            self.items.extend(me.toss);
        }
        if keys.just_pressed(KeyCode::KeyF) {
            self.light = !self.light;
        }
        let pressed = DIGITS.iter().zip(&me.quick).filter(|(k, _)| keys.just_pressed(**k));
        self.items.extend(pressed.filter_map(|(_, q)| q.map(|q| q.press)));
    }
    /// Колесо: оружие другого рода по кругу — холодное, лук, огнестрел. Если род один, следующее из него.
    pub fn roll(&mut self, up: bool, me: &Me) {
        let kinds: Vec<_> = me.quick[..3].iter().flatten().collect();
        let n = kinds.len();
        let at = me.weapon.and_then(|w| kinds.iter().position(|q| q.show == w));
        let next = match at {
            None => 0,
            Some(k) => (k + if up { n - 1 } else { 1 }) % n,
        };
        self.items.extend(kinds.get(next).map(|q| q.press));
    }
    /// Рычаг на экране: вбок и вперёд, длиной до 1.
    pub fn lean(&mut self, go: [f32; 2]) {
        self.go = go;
    }
    /// Использовать вещь из сумки.
    pub fn apply(&mut self, i: Item) {
        self.items.push_back(i);
    }
    /// Положить на землю.
    pub fn put_down(&mut self, i: Item, n: u32) {
        self.drops.push_back((i, n));
    }
    /// Уничтожить насовсем.
    pub fn scrap(&mut self, i: Item, n: u32) {
        self.scraps.push_back((i, n));
    }

    /// Ввод за кадр длиной `dt` секунд. Разовые нажатия после этого погашены.
    pub fn take(&mut self, dt: f32) -> Input {
        use std::mem::take;
        self.gap -= dt;
        let next = self.gap <= 0.0;
        if next && (!self.items.is_empty() || !self.drops.is_empty() || !self.scraps.is_empty()) {
            self.gap = GAP;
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
            sleep: take(&mut self.sleep),
            reload: take(&mut self.reload),
            trigger: take(&mut self.trigger),
            light: self.light,
            item: if next { self.items.pop_front() } else { None },
            drop: if next { self.drops.pop_front() } else { None },
            scrap: if next { self.scraps.pop_front() } else { None },
        }
    }

    /// Отпустить клавиши: открыт экран или окно потеряло фокус. Взгляд, фонарик и поза остаются.
    pub fn release(&mut self) {
        let (items, drops, scraps) = (std::mem::take(&mut self.items), std::mem::take(&mut self.drops), std::mem::take(&mut self.scraps));
        *self = Controls { yaw: self.yaw, pitch: self.pitch, light: self.light, crouch: self.crouch, crawl: self.crawl, items, drops, scraps, gap: self.gap, ..default() };
    }
}

/// Захвачен ли курсор: пока нет, мышь и клавиши к игре не относятся.
#[derive(Resource, Default)]
pub struct Captured(pub bool);

pub fn gather(mut c: ResMut<Controls>, on: Res<Captured>, (set, f): (Res<Settings>, Res<Fonts>), s: Option<Res<Session>>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, motion: Res<AccumulatedMouseMotion>, wheel: Res<AccumulatedMouseScroll>) {
    // Щелчок, который захватил курсор, ударом не считается.
    match s {
        Some(s) if on.0 && !on.is_changed() => {
            let me = &s.now().me;
            c.feed(&keys, &mouse, motion.delta * set.look(f.touch), me);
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

    /// На клавише 4 консервы, на 5 вода.
    fn person() -> Me {
        let q = |i: Item| Some(crate::session::Quick { press: i, show: i, n: 1 });
        Me { quick: [None, None, None, q(Item::Can), q(Item::Water), None, None], ..default() }
    }

    struct Desk {
        c: Controls,
        me: Me,
        keys: ButtonInput<KeyCode>,
        mouse: ButtonInput<MouseButton>,
    }
    impl Desk {
        fn new() -> Self {
            Desk { c: Controls::default(), me: person(), keys: default(), mouse: default() }
        }
        /// Кадр: нажатия этого кадра видны как just_pressed и в следующем кадре гаснут.
        fn frame(&mut self) {
            self.c.feed(&self.keys, &self.mouse, Vec2::ZERO, &self.me);
            self.keys.clear();
            self.mouse.clear();
        }
    }

    /// Нажал и отпустил за один кадр, шаг был позже: нажатие не пропало и сработало один раз.
    #[test]
    fn tap_survives_until_step() {
        let mut d = Desk::new();
        d.keys.press(KeyCode::KeyE);
        d.keys.press(KeyCode::KeyZ);
        d.mouse.press(MouseButton::Left);
        d.frame();
        d.keys.release(KeyCode::KeyE);
        d.mouse.release(MouseButton::Left);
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
        d.keys.press(KeyCode::KeyG);
        d.frame();
        assert_eq!(d.c.take(1.0).drop, None);
        d.keys.release(KeyCode::KeyG);
        d.me.weapon = Some(Item::Axe);
        d.keys.press(KeyCode::KeyG);
        d.frame();
        d.frame();
        assert_eq!(d.c.take(1.0).drop, Some((Item::Axe, 1)));
        assert_eq!(d.c.take(1.0).drop, None);
    }

    /// Два шага за один кадр: разовое нажатие достаётся первому, удержание — обоим.
    #[test]
    fn tap_is_not_doubled() {
        let mut d = Desk::new();
        d.keys.press(KeyCode::KeyE);
        d.keys.press(KeyCode::KeyB);
        d.keys.press(KeyCode::KeyC);
        d.mouse.press(MouseButton::Right);
        d.frame();
        let (a, b) = (d.c.take(1.0), d.c.take(1.0));
        assert!(a.press && a.hold && a.board && a.throw && a.crawl);
        assert!(!b.press && b.hold && !b.board && !b.throw && b.crawl);
    }

    /// Две вещи между шагами уходят в два шага по порядку. Пустая клавиша ничего не делает.
    #[test]
    fn items_queue() {
        let mut d = Desk::new();
        for k in [KeyCode::Digit4, KeyCode::Digit6, KeyCode::Digit5] {
            d.keys.press(k);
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
            d.mouse.press(MouseButton::Left);
            d.frame();
            assert!(d.c.take(1.0).attack);
            assert_eq!(d.c.take(1.0).attack, repeat);
            d.mouse.release(MouseButton::Left);
            d.frame();
            assert!(!d.c.take(1.0).attack);
        }
    }

    /// Бутылки кончились: бросок сам выбирает камень.
    #[test]
    fn throw_selects_what_is_left() {
        let mut d = Desk::new();
        d.me.toss = Some(Item::Stone);
        d.mouse.press(MouseButton::Right);
        d.frame();
        let i = d.c.take(1.0);
        assert_eq!((i.throw, i.item), (true, Some(Item::Stone)));
    }

    /// Колесо идёт по родам оружия в обе стороны и не трогает еду.
    #[test]
    fn wheel_changes_weapon() {
        let q = |i: Item| Some(crate::session::Quick { press: i, show: i, n: 1 });
        let mut me = Me { quick: [q(Item::Knife), None, q(Item::Rifle), q(Item::Can), None, None, None], ..default() };
        let mut c = Controls::default();
        c.roll(true, &Me::default());
        assert_eq!(c.take(1.0).item, None);
        for (held, up, want) in [(None, false, Item::Knife), (Some(Item::Knife), false, Item::Rifle), (Some(Item::Rifle), false, Item::Knife), (Some(Item::Knife), true, Item::Rifle)] {
            me.weapon = held;
            c.roll(up, &me);
            assert_eq!(c.take(1.0).item, Some(want));
        }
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
        d.keys.press(KeyCode::KeyW);
        d.keys.press(KeyCode::KeyD);
        d.keys.press(KeyCode::KeyF);
        d.frame();
        d.frame();
        d.c.feed(&d.keys, &d.mouse, Vec2::new(100.0, -1e6), &d.me);
        let i = d.c.take(1.0);
        assert_eq!(i.go, [1.0, 1.0]);
        assert!(i.light && i.pitch < FRAC_PI_2 && i.pitch > 1.5 && i.yaw > 6.0);
        // Пауза отпускает клавиши, но не гасит фонарик.
        d.c.release();
        let i = d.c.take(1.0);
        assert!(i.go == [0.0, 0.0] && i.light);
    }
}
