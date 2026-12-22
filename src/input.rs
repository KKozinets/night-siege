//! Мышь и клавиатура: копит нажатия между шагами партии и отдаёт готовый `sim::Input`.
//! Кадров бывает больше, чем шагов, и наоборот, поэтому разовое нажатие хранится до ближайшего шага
//! и достаётся ровно одному шагу.
use bevy::{input::mouse::AccumulatedMouseMotion, prelude::*};
use sim::{Input, Item};
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Поворот на точку движения мыши.
const TURN: f32 = 0.0022;

/// Клавиши быстрых вещей по порядку ячеек.
pub const SLOTS: [(KeyCode, Item); 7] = [
    (KeyCode::Digit1, Item::Knife),
    (KeyCode::Digit2, Item::Axe),
    (KeyCode::Digit3, Item::Pistol),
    (KeyCode::Digit4, Item::Can),
    (KeyCode::Digit5, Item::Water),
    (KeyCode::Digit6, Item::Bandage),
    (KeyCode::Digit7, Item::Medkit),
];

/// Управление для экрана паузы. Подсказки партии называют те же клавиши.
pub const HELP: [(&str, &str); 12] = [
    ("W A S D", "идти"),
    ("Shift", "бежать"),
    ("Ctrl", "красться"),
    ("Пробел", "прыгнуть, лезть вверх"),
    ("E", "открыть, взять; держать: обыскать, взломать"),
    ("Левая кнопка", "ударить, выстрелить, разбить окно"),
    ("Правая кнопка", "бросить бутылку"),
    ("B", "заколотить дверь"),
    ("F", "фонарик"),
    ("1–7", "взять оружие, съесть, выпить, лечиться"),
    ("J", "записки"),
    ("Esc", "пауза"),
];

#[derive(Resource, Default)]
pub struct Controls {
    pub yaw: f32,
    pub pitch: f32,
    pub light: bool,
    go: [f32; 2],
    run: bool,
    crouch: bool,
    jump: bool,
    hold: bool,
    // Разовые нажатия ждут шага.
    hop: bool,
    press: bool,
    attack: bool,
    throw: bool,
    board: bool,
    items: VecDeque<Item>,
}

impl Controls {
    /// Учесть один кадр ввода.
    pub fn feed(&mut self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, motion: Vec2) {
        self.yaw = (self.yaw - motion.x * TURN).rem_euclid(TAU);
        self.pitch = (self.pitch - motion.y * TURN).clamp(-FRAC_PI_2 + 0.02, FRAC_PI_2 - 0.02);
        let axis = |a: KeyCode, b: KeyCode| f32::from(u8::from(keys.pressed(b))) - f32::from(u8::from(keys.pressed(a)));
        self.go = [axis(KeyCode::KeyA, KeyCode::KeyD), axis(KeyCode::KeyS, KeyCode::KeyW)];
        self.run = keys.pressed(KeyCode::ShiftLeft);
        self.crouch = keys.any_pressed([KeyCode::ControlLeft, KeyCode::KeyC]);
        self.jump = keys.pressed(KeyCode::Space);
        self.hold = keys.pressed(KeyCode::KeyE);
        self.hop |= keys.just_pressed(KeyCode::Space);
        self.press |= keys.just_pressed(KeyCode::KeyE);
        self.board |= keys.just_pressed(KeyCode::KeyB);
        self.attack |= mouse.just_pressed(MouseButton::Left);
        self.throw |= mouse.just_pressed(MouseButton::Right);
        if keys.just_pressed(KeyCode::KeyF) {
            self.light = !self.light;
        }
        self.items.extend(SLOTS.iter().filter(|s| keys.just_pressed(s.0)).map(|s| s.1));
    }

    /// Ввод для одного шага партии. Разовые нажатия после этого погашены.
    pub fn take(&mut self) -> Input {
        use std::mem::take;
        Input {
            go: self.go,
            yaw: self.yaw,
            pitch: self.pitch,
            run: self.run,
            crouch: self.crouch,
            jump: self.jump | take(&mut self.hop),
            hold: self.hold,
            press: take(&mut self.press),
            attack: take(&mut self.attack),
            throw: take(&mut self.throw),
            board: take(&mut self.board),
            light: self.light,
            item: self.items.pop_front(),
        }
    }

    /// Отпустить всё: открыта пауза или окно потеряло фокус. Взгляд и фонарик остаются.
    pub fn release(&mut self) {
        *self = Controls { yaw: self.yaw, pitch: self.pitch, light: self.light, ..default() };
    }
}

/// Захвачен ли курсор: пока нет, мышь и клавиши к игре не относятся.
#[derive(Resource, Default)]
pub struct Captured(pub bool);

pub fn gather(mut c: ResMut<Controls>, on: Res<Captured>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, motion: Res<AccumulatedMouseMotion>) {
    // Щелчок, который захватил курсор, ударом не считается.
    if !on.0 || on.is_changed() {
        c.release();
    } else {
        c.feed(&keys, &mouse, motion.delta);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Desk {
        c: Controls,
        keys: ButtonInput<KeyCode>,
        mouse: ButtonInput<MouseButton>,
    }
    impl Desk {
        fn new() -> Self {
            Desk { c: Controls::default(), keys: default(), mouse: default() }
        }
        /// Кадр: нажатия этого кадра видны как just_pressed и в следующем кадре гаснут.
        fn frame(&mut self) {
            self.c.feed(&self.keys, &self.mouse, Vec2::ZERO);
            self.keys.clear();
            self.mouse.clear();
        }
    }

    /// Нажал и отпустил за один кадр, шаг был позже: нажатие не пропало и сработало один раз.
    #[test]
    fn tap_survives_until_step() {
        let mut d = Desk::new();
        d.keys.press(KeyCode::KeyE);
        d.mouse.press(MouseButton::Left);
        d.frame();
        d.keys.release(KeyCode::KeyE);
        d.mouse.release(MouseButton::Left);
        d.frame();
        d.frame();
        let i = d.c.take();
        assert!(i.press && i.attack && !i.hold);
        let i = d.c.take();
        assert!(!i.press && !i.attack);
    }

    /// Два шага за один кадр: разовое нажатие достаётся первому, удержание — обоим.
    #[test]
    fn tap_is_not_doubled() {
        let mut d = Desk::new();
        d.keys.press(KeyCode::KeyE);
        d.keys.press(KeyCode::KeyB);
        d.mouse.press(MouseButton::Right);
        d.frame();
        let (a, b) = (d.c.take(), d.c.take());
        assert!(a.press && a.hold && a.board && a.throw);
        assert!(!b.press && b.hold && !b.board && !b.throw);
    }

    /// Две вещи между шагами уходят в два шага по порядку.
    #[test]
    fn items_queue() {
        let mut d = Desk::new();
        d.keys.press(KeyCode::Digit4);
        d.frame();
        d.keys.press(KeyCode::Digit5);
        d.frame();
        assert_eq!(d.c.take().item, Some(Item::Can));
        assert_eq!(d.c.take().item, Some(Item::Water));
        assert_eq!(d.c.take().item, None);
    }

    #[test]
    fn walk_look_and_light() {
        let mut d = Desk::new();
        d.keys.press(KeyCode::KeyW);
        d.keys.press(KeyCode::KeyD);
        d.keys.press(KeyCode::KeyF);
        d.frame();
        d.frame();
        d.c.feed(&d.keys, &d.mouse, Vec2::new(100.0, -1e6));
        let i = d.c.take();
        assert_eq!(i.go, [1.0, 1.0]);
        assert!(i.light && i.pitch < FRAC_PI_2 && i.pitch > 1.5 && i.yaw > 6.0);
        // Пауза отпускает клавиши, но не гасит фонарик.
        d.c.release();
        let i = d.c.take();
        assert!(i.go == [0.0, 0.0] && i.light);
    }
}
