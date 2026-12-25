//! Экран во время партии. В спокойную минуту на нём точка прицела, нижний ряд и мир: остальное появляется, когда нужно
//! для решения, и гаснет само. Ряд виден всегда, и в сумке тоже: в него кладут вещи (просьба автора 25.12.2026).
use crate::{
    Phase,
    belt::{DRINK, EAT, HEAL, QUICK},
    drag::Drag,
    input::Controls,
    icons::{Glyph, Icons, LIDS, RING, frame},
    keys::{Action, SLOTS},
    session::{Me, Session, View, melee},
    settings::Settings,
    shot::Shots,
    ui::*,
};
use bevy::{
    picking::Pickable,
    prelude::*,
    ui::{
        FocusPolicy,
        gradients::{BackgroundGradient, ColorStop, RadialGradient, RadialGradientShape},
    },
};
use sim::Item;

/// Секунд виден знак, сообщение, подобранная вещь.
const KEEP: f32 = 3.5;
/// Последние доли секунды гаснет.
const FADE: f32 = 0.4;
const SIGNS: usize = 3;
const PICKS: usize = 4;
const LINES: usize = 2;
const TIPS: usize = 2;
const GAUGES: [(Glyph, f32); 4] = [(Glyph::Heart, 66.0), (Glyph::Food, 52.0), (Glyph::Water, 52.0), (Glyph::Stamina, 52.0)];

/// Одна из четырёх шкал тела: виден её знак или уже погас.
#[derive(Clone, Copy, Default)]
struct Gauge {
    /// Куда шкала пришла спокойно; скачок — отрыв от этого места.
    mark: f32,
    left: f32,
}
impl Gauge {
    fn step(&mut self, v: f32, dt: f32, jump: f32) {
        self.left -= dt;
        if (v - self.mark).abs() > jump {
            (self.mark, self.left) = (v, KEEP);
        }
        self.mark += (v - self.mark).clamp(-dt * 2.0, dt * 2.0);
    }
    fn alpha(&self, v: f32, time: f32) -> f32 {
        if v < DANGER {
            0.6 + 0.4 * beat(time)
        } else if v < LOW {
            1.0
        } else {
            fade(self.left)
        }
    }
}
fn fade(left: f32) -> f32 {
    (left / FADE).clamp(0.0, 1.0)
}
/// Удар сердца: резкий и второй послабее.
fn beat(time: f32) -> f32 {
    let t = (time * 1.15).fract();
    (-t * 7.0).exp().max((-(t - 0.28).abs() * 14.0).exp() * 0.7)
}

/// Подобранное: вещь или записка.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Pick {
    item: Option<Item>,
    n: u32,
    left: f32,
}

/// Что сейчас показывать и сколько ещё. Всё считается по разнице снимков партии.
#[derive(Resource, Default)]
pub struct Hud {
    gauges: [Gauge; 4],
    signs: Vec<(Glyph, bool, f32)>,
    picks: Vec<Pick>,
    bag: Vec<u32>,
    notes: usize,
    /// Выстрел был только что: виден разброс.
    fired: f32,
    act: Option<f32>,
    /// Клавишу отпустили раньше времени: подсказка скажет держать.
    early: f32,
    /// Не влезло или стало тяжело: подсказка скажет, как избавиться от лишнего.
    full: f32,
    /// Что используют сейчас и сколько этого в сумке. Прервали — подсказка скажет, что вещь цела.
    doing: Option<(Item, u32)>,
    ended: Option<(Item, u32, f32)>,
    broken: f32,
    /// Время последнего сообщения, которое уже видели.
    said: f32,
}
impl Hud {
    /// Начать с этого места: то, что уже есть, новостью не считается.
    pub fn reset(&mut self, me: &Me) {
        let gauges = [me.hp, me.food, me.water, me.stamina].map(|v| Gauge { mark: v, left: 0.0 });
        *self = Hud { gauges, signs: me.signs.iter().map(|s| (s.mark, s.bad, 0.0)).collect(), bag: me.bag.clone(), notes: me.journal.len(), said: me.log.last().map_or(0.0, |l| l.0), ..default() };
    }
    fn step(&mut self, me: &Me, swing: f32, dt: f32) {
        // Силы на бегу тратятся всегда, поэтому их скачок не новость.
        for (g, (v, jump)) in self.gauges.iter_mut().zip([(me.hp, 4.0), (me.food, 5.0), (me.water, 5.0), (me.stamina, f32::MAX)]) {
            g.step(v, dt, jump);
        }
        self.signs = me
            .signs
            .iter()
            .map(|s| match self.signs.iter().find(|o| o.0 == s.mark) {
                Some(o) if o.1 >= s.bad => (s.mark, s.bad, o.2 - dt),
                _ => (s.mark, s.bad, KEEP),
            })
            .collect();
        self.full -= dt;
        let news = me.log.iter().filter(|l| l.0 > self.said);
        if news.clone().any(|l| l.1.starts_with("Не влез")) || self.signs.iter().any(|s| s.0 == Glyph::Load && s.2 == KEEP) {
            self.full = KEEP * 2.0;
        }
        self.said = news.fold(self.said, |a, l| a.max(l.0));
        self.picks.iter_mut().for_each(|p| p.left -= dt);
        self.picks.retain(|p| p.left > 0.0);
        for (item, n) in gained(&self.bag, &me.bag) {
            self.pick(Some(item), n);
        }
        if me.journal.len() > self.notes {
            self.pick(None, (me.journal.len() - self.notes) as u32);
        }
        (self.bag, self.notes) = (me.bag.clone(), me.journal.len());
        self.broken -= dt;
        let have = |i: Item| me.bag.get(i as usize).copied().unwrap_or(0);
        let doing = me.doing.as_ref().map(|d| (d.item, have(d.item)));
        // Конец дела клиент видит раньше, чем сумку от сервера: сначала ждём её. Горелка и таблетки не тратятся целиком,
        // по ним не понять.
        if let Some((i, n)) = self.doing.filter(|d| doing.is_none() && !matches!(d.0, Item::Burner | Item::Tablets)) {
            self.ended = Some((i, n, 0.6));
        }
        if let Some((i, n, left)) = self.ended.take().filter(|_| doing.is_none()) {
            if left > 0.0 {
                self.ended = Some((i, n, left - dt));
            } else if have(i) >= n {
                self.broken = KEEP;
            }
        }
        self.doing = doing;
        self.fired = if swing > 0.0 && me.ammo.is_some() { 0.8 } else { self.fired - dt };
        self.early -= dt;
        let act = me.act.as_ref().map(|a| a.1);
        if self.act.is_some_and(|a| a < 0.9) && act.is_none() {
            self.early = KEEP;
        }
        self.act = act;
    }
    /// Подсказки у прицела вместе с тем, что только что сорвалось.
    fn advice(&self, me: &Me, touch: bool) -> Vec<Tip> {
        let mut v = advice(me, self.early > 0.0, self.full > 0.0, touch);
        if self.broken > 0.0 && me.act.is_none() && !me.down {
            v.insert(0, Tip { key: None, text: "Прервано".into(), note: "Вещь осталась в сумке".into() });
            v.truncate(TIPS);
        }
        v
    }
    fn pick(&mut self, item: Option<Item>, n: u32) {
        match self.picks.iter_mut().find(|p| p.item == item) {
            Some(p) => (p.n, p.left) = (p.n + n, KEEP),
            None => self.picks.push(Pick { item, n, left: KEEP }),
        }
        let more = self.picks.len().saturating_sub(PICKS);
        self.picks.drain(..more);
    }
}

/// Чего прибавилось. Пустая бутылка от выпитой воды — не находка.
fn gained(was: &[u32], now: &[u32]) -> Vec<(Item, u32)> {
    if was.len() != now.len() {
        return vec![];
    }
    let less = |i: Item| now[i as usize] < was[i as usize];
    let drunk = less(Item::Water) || less(Item::RawWater);
    sim::ALL_ITEMS.into_iter().filter_map(|i| Some((i, now[i as usize].checked_sub(was[i as usize]).filter(|n| *n > 0)?))).filter(|(i, _)| *i != Item::Bottle || !drunk).collect()
}

/// Подсказка у прицела: клавиша, действие и его последствие.
#[derive(Clone, PartialEq, Debug, Default)]
struct Tip {
    key: Option<Action>,
    text: String,
    note: String,
}

/// Разобрать подсказку партии. «Квартира 12 заперта. Держите E: взломать ломом, будет шумно» — это клавиша E,
/// действие «Взломать ломом» и пояснение про дверь и шум.
fn tips(s: &str) -> Vec<Tip> {
    s.split(".  ")
        .map(|s| {
            for (mark, key) in [("Держите E: ", Action::Use), ("E: ", Action::Use), ("B: ", Action::Board), ("X: ", Action::Way), ("Удар: ", Action::Strike)] {
                let Some((head, rest)) = s.split_once(mark) else { continue };
                // «взять патроны, 12» — это количество, а не пояснение.
                let (what, more) = match rest.rsplit_once(", ") {
                    Some((a, n)) if n.parse::<u32>().is_ok() => (format!("{a} ×{n}"), ""),
                    _ => match rest.split_once(": ") {
                        Some((a, b)) => (a.to_string(), b),
                        None => rest.split_once([',', '.']).map_or((rest.to_string(), ""), |(a, b)| (a.to_string(), b)),
                    },
                };
                let note: Vec<&str> = [head, more].into_iter().map(|v| v.trim_matches([' ', '.'])).filter(|v| !v.is_empty()).collect();
                return Tip { key: Some(key), text: crate::session::capital(&what), note: crate::session::capital(&note.join(", ")) };
            }
            Tip { text: s.to_string(), ..default() }
        })
        .collect()
}

/// Нужны ли для этого доски: той же клавишей подпирают дверь шкафом и спускают верёвку.
fn nails(deed: &str) -> bool {
    deed.starts_with("Заколотить") || deed.starts_with("Прибить")
}
/// Есть ли у клавиши доски дело прямо сейчас.
pub fn boarding(me: &Me) -> bool {
    me.hint.as_deref().is_some_and(|h| tips(h).iter().any(|t| t.key == Some(Action::Board) && (me.boards || !nails(&t.text))))
}

/// Что подсказать сейчас. Заклинившее и пустое оружие важнее двери.
fn advice(me: &Me, early: bool, full: bool, touch: bool) -> Vec<Tip> {
    if me.down {
        return vec![];
    }
    if let Some(d) = &me.doing {
        return vec![Tip { key: None, text: d.text.clone(), note: if d.still { "Стойте на месте, иначе прервётся" } else { "" }.into() }];
    }
    if me.act.is_some() {
        return vec![];
    }
    let reload = |text: &str| vec![Tip { key: Some(Action::Reload), text: text.into(), note: String::new() }];
    if me.jammed {
        return reload("Убрать осечку");
    }
    let mut v = me.hint.as_deref().map(tips).unwrap_or_default();
    v.retain(|t| t.key != Some(Action::Board) || me.boards || !nails(&t.text));
    if let Some(t) = v.first_mut().filter(|t| t.key == Some(Action::Use) && early) {
        t.note = if touch { "Не отпускайте кнопку" } else { "Не отпускайте клавишу" }.into();
    }
    if v.is_empty() && matches!(me.ammo, Some((Some(0), n)) if n > 0) {
        return reload("Перезарядить");
    }
    v.truncate(TIPS - usize::from(full));
    if full {
        v.push(Tip { key: Some(Action::Bag), text: "Открыть сумку".into(), note: "Лишнее можно выбросить".into() });
    }
    v
}

/// Сообщения партии, которые знаком не показать: не больше двух, одинаковые слиты.
fn lines(v: &View) -> Vec<(&str, f32)> {
    // Про своё падение говорит крупная строка со счётом секунд.
    let shown = ["Нашли: ", "Взяли: ", "Готово: ", "Хочется ", "Воды нет", "Еды нет", "Вы упали"];
    let mut out: Vec<(&str, f32)> = vec![];
    // Слова зомби только слышно, на экране их нет.
    for (at, t) in v.me.log.iter().rev().filter(|l| crate::keeper::words(&l.1).is_none()) {
        let alpha = fade(at + KEEP + 0.5 - v.time);
        // Про клавишу записок говорит первая записка, дальше хватает знака.
        let known = shown.iter().any(|s| t.starts_with(s)) || t.starts_with("Нашли записку") && v.me.journal.len() > 1;
        if alpha > 0.0 && !known && out.iter().all(|o| o.0 != t) && out.len() < LINES {
            out.push((t, alpha));
        }
    }
    out.reverse();
    out
}

/// Беда с кем-то из людей: свой упал или товарищ.
fn fallen(s: &Session) -> String {
    let v = s.now();
    let own = &v.people[s.me()];
    if s.phase() == net::Phase::Returning {
        format!("Связь с создателем пропала. Ждём ещё {:.0} с, место в партии останется за вами", s.patience().ceil())
    } else if v.summary.is_some() {
        String::new()
    } else if v.me.down {
        "Вы погибли, остальные ещё держатся".into()
    } else if let Some(t) = own.fallen {
        let has = |i: Item| v.me.bag.get(i as usize).is_some_and(|n| *n > 0);
        let how = if has(Item::Bandage) { "Товарищ поднимет вас вашим бинтом" } else if has(Item::Medkit) { "Товарищ поднимет вас вашей аптечкой" } else { "Товарищ с бинтом или аптечкой поднимет вас" };
        format!("Вы упали. {how}, если успеет за {:.0} с", t.ceil())
    } else {
        // Кому времени осталось меньше, к тому и бежать.
        let mates = v.people.iter().enumerate().filter_map(|(k, p)| Some((p.fallen?, k, p.p)));
        mates.min_by(|a, b| a.0.total_cmp(&b.0)).map_or(String::new(), |(t, k, p)| format!("{} без сил, осталось {:.0} с: {}", v.name(k), t.ceil(), s.place(world::cell(p))))
    }
}

/// Часть, которая исчезает и не занимает места.
#[derive(Component, Clone, Copy, PartialEq)]
enum Part {
    All,
    Dot,
    Ring,
    Eye,
    Tip(usize),
    Gauge(usize),
    Level(usize),
    Split,
    Sign(usize),
    Ammo,
    Pick(usize),
    Row,
    Fallen,
}
#[derive(Component, Clone, Copy, PartialEq)]
enum Label {
    Key(usize),
    Tip(usize),
    Note(usize),
    /// Что значит знак: слова рядом с ним, пока человек осматривается.
    Sign(usize),
    Load,
    Spare,
    Pick(usize),
    Line(usize),
    Digit(usize),
    Count(usize),
    Fallen,
}
#[derive(Component, Clone, Copy, PartialEq)]
enum Pic {
    Base(usize),
    Fill(usize),
    SignBase(usize),
    SignFill(usize),
    Pick(usize),
    Cell(usize),
    /// Под пальцы: знак кнопки в подсказке и знак перезарядки у патронов. Если true, это заливка, иначе подложка.
    Key(usize, bool),
    Reload(bool),
    Ring,
    Eye,
    Frost,
}
/// Насколько использована вещь: ячейка в сумке и в ряду заливается снизу.
#[derive(Component, Clone, Copy)]
pub enum Rise {
    Thing(Item),
    Cell(usize),
}
pub fn rise(r: Rise) -> impl Bundle {
    (r, Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), width: percent(100), height: percent(0), ..default() }, BackgroundColor(RUST.with_alpha(0.5)))
}
/// Ячейка ряда: подложка и полоса под выбранным.
#[derive(Component)]
pub struct Cell(pub usize);
/// Чёрточка прицела: расходится вместе с разбросом оружия.
#[derive(Component)]
struct Tick(Vec2);
/// Покраснение краёв.
#[derive(Component)]
struct Edge;
/// Веки: верхнее и нижнее.
#[derive(Component)]
struct Lid(bool);
/// Слой поверх мира под знаками.
#[derive(Component)]
struct Over;

fn setup(mut commands: Commands, f: Res<Fonts>, icons: Res<Icons>) {
    let image = |h: &Handle<Image>| ImageNode::new(h.clone());
    // Картинки состояния поверх мира, но под знаками.
    commands.spawn((Over, full(), FocusPolicy::Pass, GlobalZIndex(1))).with_children(|p| {
        p.spawn((Pic::Frost, full(), ImageNode { image_mode: NodeImageMode::Stretch, ..image(&icons.frost) }));
        p.spawn((Edge, full(), BackgroundGradient::default()));
        for low in [false, true] {
            p.spawn((Lid(low), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(60), ..default() }, ImageNode { flip_y: low, image_mode: NodeImageMode::Stretch, ..image(&icons.lid) }));
        }
    });
    commands.spawn((Part::All, full(), FocusPolicy::Pass, GlobalZIndex(2))).with_children(|root| {
        let middle = || Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..full() };
        root.spawn((Part::Dot, middle())).with_children(|p| {
            p.spawn((Node { width: px(6), height: px(6), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(BONE), Outline::new(px(1.5), px(0), Color::srgba(0.0, 0.0, 0.0, 0.45))));
            for way in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                let size = Vec2::splat(2.0) + way.abs() * 9.0;
                p.spawn((Tick(way), Node { position_type: PositionType::Absolute, width: px(size.x), height: px(size.y), ..default() }, UiTransform::default(), BackgroundColor(BONE), Outline::new(px(1), px(0), Color::srgba(0.0, 0.0, 0.0, 0.45)), Visibility::Hidden));
            }
        });
        root.spawn(middle()).with_child((Part::Ring, Pic::Ring, picture(84.0), image(&icons.ring)));
        // Справа от прицела на телефоне кнопки, поэтому подсказка под ним.
        let tips = Node { position_type: PositionType::Absolute, top: percent(50), ..column(f.pick(4.0, 6.0)) };
        let tips = if f.touch { Node { width: percent(100), align_items: AlignItems::Center, margin: UiRect::top(px(42)), ..tips } } else { Node { left: percent(50), align_items: AlignItems::FlexStart, margin: UiRect { left: px(36), top: px(-23), ..default() }, ..tips } };
        root.spawn(tips).with_children(|p| {
            for k in 0..TIPS {
                p.spawn((Part::Tip(k), Node { align_items: AlignItems::FlexStart, padding: UiRect::axes(px(12), px(6)), ..row(12.0) }, BackgroundColor(INK.with_alpha(PLATE)))).with_children(|p| {
                    if f.touch {
                        // Тот же знак, что на самой кнопке.
                        let (node, all) = glyph(38.0);
                        p.spawn((Pic::Key(k, false), node, ImageNode::default())).with_child((Pic::Key(k, true), Node { position_type: PositionType::Absolute, ..picture(all) }, ImageNode::default()));
                    } else {
                        p.spawn(Node { min_width: px(34), height: px(34), padding: UiRect::horizontal(px(7)), border: UiRect::all(px(2)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() })
                        .insert((Label::Key(k), BorderColor::all(BONE)))
                        .with_child((stencil(&f, "", 21.0, 500, BONE), shade()));
                    }
                    p.spawn(Node { max_width: px(520), ..column(0.0) }).with_children(|p| {
                        p.spawn((Label::Tip(k), text(&f, "", 27.0, BONE), shade()));
                        p.spawn((Label::Note(k), text(&f, "", 22.0, Color::srgb(0.847, 0.812, 0.729)), shade()));
                    });
                });
            }
        });
        // Прицел стоит посередине экрана, а знаки у краёв не заходят под вырез камеры.
        root.spawn((Inset, full(), FocusPolicy::Pass)).with_children(|root| {
            // Слева внизу на телефоне рычаг: шкалы над ним, у верхнего края.
            // На компьютере посередине внизу ряд быстрых клавиш, поэтому знаки не продолжают шкалы, а стоят над ними.
            let signs = |p: &mut ChildSpawnerCommands| {
                for k in 0..SIGNS {
                    let (node, all) = glyph(46.0);
                    p.spawn((Part::Sign(k), row(14.0))).with_children(|p| {
                        p.spawn((Pic::SignBase(k), node, ImageNode::default())).with_child((Pic::SignFill(k), Node { position_type: PositionType::Absolute, ..picture(all) }, ImageNode::default()));
                        if !f.touch {
                            p.spawn((Label::Sign(k), text(&f, "", TEXT, BONE), Node { padding: UiRect::axes(px(10), px(3)), ..default() }, BackgroundColor(INK.with_alpha(PLATE)), shade()));
                        }
                    });
                }
            };
            if !f.touch {
                root.spawn(Node { position_type: PositionType::Absolute, left: px(64), bottom: px(142), ..column(12.0) }).with_children(signs);
            }
            let gauges = if f.touch { Node { left: px(36), top: px(20), ..row(18.0) } } else { Node { left: px(64), bottom: px(50), ..row(22.0) } };
            root.spawn(Node { position_type: PositionType::Absolute, align_items: AlignItems::FlexEnd, ..gauges }).with_children(|p| {
                for (k, (g, size)) in GAUGES.into_iter().enumerate() {
                    let (node, all) = glyph(size);
                    p.spawn((Part::Gauge(k), Pic::Base(k), node, image(&icons.base(g)))).with_children(|p| {
                        p.spawn((Part::Level(k), window(all, 0.0))).with_child((Pic::Fill(k), Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), ..picture(all) }, image(&icons.fill(g))));
                    });
                }
                if f.touch {
                    p.spawn((Part::Split, Node { width: px(1), height: px(44), margin: UiRect::horizontal(px(4)), ..default() }, BackgroundColor(BONE.with_alpha(0.25))));
                    signs(p);
                }
                // Глаз виден, пока человек пригнулся или лежит: чем шире открыт, тем он заметнее.
                p.spawn((Part::Eye, Pic::Eye, picture(44.0), image(&icons.eye)));
            });
            root.spawn((Part::Ammo, Node { position_type: PositionType::Absolute, right: px(f.pick(64.0, 44.0)), bottom: px(f.pick(48.0, 20.0)), align_items: AlignItems::Baseline, ..row(14.0) })).with_children(|p| {
                if f.touch {
                    let (node, all) = glyph(38.0);
                    p.spawn((Pic::Reload(false), Node { align_self: AlignSelf::Center, ..node }, image(&icons.base(Glyph::Reload)))).with_child((Pic::Reload(true), Node { position_type: PositionType::Absolute, ..picture(all) }, image(&icons.fill(Glyph::Reload))));
                }
                p.spawn((Label::Load, stencil(&f, "", f.pick(84.0, 64.0), 500, BONE), shade()));
                p.spawn((Label::Spare, stencil(&f, "", 34.0, 400, Color::srgb(0.847, 0.812, 0.729)), shade()));
            });
            // Под прицелом на телефоне подсказка в две строки, поэтому сообщения слева, под шкалами и строкой цели.
            let lines = if f.touch { Node { left: px(36), top: px(212), align_items: AlignItems::FlexStart, ..column(10.0) } } else { Node { width: percent(100), bottom: px(176), align_items: AlignItems::Center, ..column(10.0) } };
            root.spawn(Node { position_type: PositionType::Absolute, ..lines }).with_children(|p| {
                for k in 0..LINES {
                    p.spawn((Label::Line(k), text(&f, "", 27.0, BONE), TextLayout::justify(f.pick(Justify::Center, Justify::Left)), Node { max_width: px(f.pick(1100.0, 380.0)), padding: UiRect::axes(px(14), px(4)), ..default() }, BackgroundColor::default(), shade()));
                }
                p.spawn(Node { margin: UiRect::top(px(8)), ..row(34.0) }).with_children(|p| {
                    for k in 0..PICKS {
                        p.spawn((Part::Pick(k), row(8.0))).with_children(|p| {
                            p.spawn((Pic::Pick(k), picture(62.0), ImageNode::default()));
                            p.spawn((Label::Pick(k), stencil(&f, "", 28.0, 500, BONE), shade()));
                        });
                    }
                });
            });
            // На телефоне слева цель и сообщения, поэтому беда правее них, на месте подсказок новичку.
            root.spawn((Part::Fallen, Node { position_type: PositionType::Absolute, width: percent(100), top: f.pick(percent(26), px(112)), padding: UiRect::left(px(f.pick(0.0, 440.0))), justify_content: JustifyContent::Center, ..default() }, children![(Label::Fallen, head(&f, "", 34.0, 500, BONE), TextLayout::justify(Justify::Center), Node { max_width: px(f.pick(1300.0, 780.0)), padding: UiRect::axes(px(18), px(6)), ..default() }, BackgroundColor(INK.with_alpha(PLATE)), shade())]));
        });
    });
    // Ряд отдельно: он стоит и поверх открытой сумки.
    commands.spawn((Inset, full(), FocusPolicy::Pass, Pickable::IGNORE, GlobalZIndex(4))).with_children(|root| {
        root.spawn((Part::Row, Pickable::IGNORE, Node { position_type: PositionType::Absolute, width: percent(100), bottom: px(20), justify_content: JustifyContent::Center, ..row(6.0) })).with_children(|p| {
            for k in 0..QUICK {
                p.spawn((Cell(k), Pickable::IGNORE, Node { border: UiRect::bottom(px(5)), ..picture(TAP) }, BackgroundColor(Color::NONE), BorderColor::all(Color::NONE))).with_children(|p| {
                    p.spawn((Pic::Cell(k), Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(10), top: px(8), ..picture(TAP - 20.0) }, ImageNode::default()));
                    p.spawn(rise(Rise::Cell(k)));
                    p.spawn((at(7.0, 1.0), Pickable::IGNORE, children![(Label::Digit(k), Pickable::IGNORE, stencil(&f, (k + 1).to_string(), 19.0, 400, DIM), shade())]));
                    p.spawn((Node { position_type: PositionType::Absolute, right: px(7), bottom: px(-2), ..default() }, Pickable::IGNORE, children![(Label::Count(k), Pickable::IGNORE, stencil(&f, "", 21.0, 400, BONE), shade())]));
                });
            }
        });
    });
}

/// Клавиша осмотра: показать всё, что погасло. На телефоне её нет, всё состояние видно в сумке.
fn looking(acts: &ButtonInput<Action>) -> bool {
    acts.pressed(Action::Look)
}

fn follow(s: Res<Session>, mut hud: ResMut<Hud>, time: Res<Time>, auto: Option<Res<Shots>>) {
    let dt = if auto.is_some() { 0.0 } else { time.delta_secs() };
    let v = s.now();
    hud.step(&v.me, v.people[s.me()].swing, dt);
}

fn parts(s: Res<Session>, screen: Res<Screen>, hud: Res<Hud>, drag: Res<Drag>, acts: Res<ButtonInput<Action>>, f: Res<Fonts>, mut parts: Query<(&Part, &mut Node), Without<Over>>, mut over: Single<&mut Node, With<Over>>) {
    let v = s.now();
    let me = &v.me;
    let look = looking(&acts);
    let game = v.summary.is_none() && !me.asleep && *screen == Screen::Game;
    show(&mut over, game);
    // Под пальцы сумка занимает весь экран: ряд появляется, пока вещь в руке, левее мест «На землю» и «В мусор».
    let bag = *screen == Screen::Bag && v.summary.is_none() && !me.asleep;
    let row = (game && v.flight.is_none() || bag && (!f.touch || drag.held().is_some())) && !me.down && v.people[s.me()].fallen.is_none();
    let levels = [me.hp, me.food, me.water, me.stamina];
    let gauge = |k: usize| look || hud.gauges[k].alpha(levels[k], v.time) > 0.0;
    let sign = |k: usize| hud.signs.get(k).is_some_and(|s| look || s.1 || s.2 > 0.0);
    let tips = hud.advice(me, f.touch).len();
    for (p, mut n) in &mut parts {
        let on = match *p {
            Part::All => game,
            Part::Dot => !me.down && v.people[s.me()].fallen.is_none(),
            Part::Ring => me.act.is_some() || me.draw > 0.0,
            Part::Eye => !me.down && (look || v.people[s.me()].crouch || v.people[s.me()].prone),
            Part::Tip(k) => k < tips,
            Part::Gauge(k) => gauge(k),
            Part::Level(k) => {
                let h = level(glyph(GAUGES[k].1).1, levels[k]);
                if n.height != h {
                    n.height = h;
                }
                true
            }
            Part::Split => (0..4).any(gauge) && (0..SIGNS).any(sign),
            Part::Sign(k) => sign(k),
            Part::Ammo => me.ammo.is_some() && !me.down,
            Part::Pick(k) => k < hud.picks.len(),
            Part::Row => {
                let side = px(if bag && f.touch { 360.0 } else { 0.0 });
                if n.padding.right != side {
                    n.padding.right = side;
                }
                row
            }
            Part::Fallen => true,
        };
        show(&mut n, on);
    }
}

/// Чтобы не перерисовывать из-за невидимой разницы.
fn round(a: f32) -> f32 {
    (a.clamp(0.0, 1.0) * 32.0).round() / 32.0
}

#[allow(clippy::too_many_arguments)]
fn pictures(s: Res<Session>, hud: Res<Hud>, (icons, f): (Res<Icons>, Res<Fonts>), acts: Res<ButtonInput<Action>>, mut pics: Query<(&Pic, &mut ImageNode)>, mut open: Local<f32>, time: Res<Time>) {
    let v = s.now();
    let me = &v.me;
    let levels = [me.hp, me.food, me.water, me.stamina];
    let look = looking(&acts);
    let clear = |k: usize| if look { 1.0 } else { hud.gauges[k].alpha(levels[k], v.time) };
    let lid = eyelid(me.visible);
    *open += (lid - *open) * (1.0 - (-9.0 * time.delta_secs()).exp());
    let tips = if f.touch { hud.advice(me, true) } else { vec![] };
    for (p, mut n) in &mut pics {
        let (color, image, rect) = match *p {
            Pic::Base(k) => (Color::WHITE.with_alpha(clear(k)), None, None),
            Pic::Fill(k) => (tone(levels[k]).with_alpha(clear(k)), None, None),
            Pic::SignBase(k) | Pic::SignFill(k) => {
                let Some(&(g, bad, left)) = hud.signs.get(k) else { continue };
                let a = if look || bad { 1.0 } else { fade(left) };
                if matches!(p, Pic::SignBase(_)) { (Color::WHITE.with_alpha(a), Some(icons.base(g)), None) } else { (if bad { RED } else { BONE }.with_alpha(a), Some(icons.fill(g)), None) }
            }
            Pic::Pick(k) => {
                let Some(p) = hud.picks.get(k) else { continue };
                (Color::WHITE.with_alpha(fade(p.left)), Some(p.item.map_or(icons.fill(Glyph::Note), |i| icons.item(i))), None)
            }
            Pic::Cell(k) => match me.quick[k] {
                Some(q) => (Color::WHITE.with_alpha(if !q.ready { 0.35 } else if me.weapon == Some(q.show) { 1.0 } else { 0.85 }), Some(icons.item(q.show)), None),
                // Пустая ячейка для еды, воды и лекарств говорит, чего в ней ждут.
                None => match k {
                    _ if f.touch => (Color::NONE, None, None),
                    EAT => (BONE.with_alpha(0.16), Some(icons.fill(Glyph::Food)), None),
                    DRINK => (BONE.with_alpha(0.16), Some(icons.fill(Glyph::Water)), None),
                    HEAL => (BONE.with_alpha(0.16), Some(icons.fill(Glyph::Heart)), None),
                    _ => (Color::NONE, None, None),
                },
            },
            Pic::Key(k, solid) => match tips.get(k).and_then(|t| t.key).and_then(|a| crate::touch::mark(crate::touch::name(a))) {
                Some(g) => (if solid { BONE } else { Color::WHITE }, Some(if solid { icons.fill(g) } else { icons.base(g) }), None),
                None => (Color::NONE, None, None),
            },
            // У лука перезаряжать нечего.
            Pic::Reload(solid) => match me.ammo {
                Some((Some(n), _)) => (if !solid { Color::WHITE } else if n == 0 || me.jammed { RUST } else { BONE }, None, None),
                _ => (Color::NONE, None, None),
            },
            Pic::Ring => {
                let part = me.act.as_ref().map_or(me.draw, |a| a.1);
                (BONE, None, Some(frame((part * (RING - 1) as f32).round() as usize)))
            }
            Pic::Eye => (BONE, None, Some(frame((*open * (LIDS - 1) as f32).round() as usize))),
            Pic::Frost => (Color::WHITE.with_alpha(round(me.cold)), None, None),
        };
        if n.color != color {
            n.color = color;
        }
        if let Some(i) = image
            && n.image != i
        {
            n.image = i;
        }
        if n.rect != rect {
            n.rect = rect;
        }
    }
}

fn labels(s: Res<Session>, hud: Res<Hud>, f: Res<Fonts>, set: Res<Settings>, acts: Res<ButtonInput<Action>>, mut keys: Query<(&Label, &Children, &mut Node), Without<Text>>, mut all: Query<(Option<&Label>, &mut Text, &mut TextColor, &mut TextShadow, &mut Node, Option<&mut BackgroundColor>)>) {
    let v = s.now();
    let me = &v.me;
    let tips = hud.advice(me, f.touch);
    let lines = lines(v);
    let look = looking(&acts);
    for (l, kids, mut n) in &mut keys {
        let Label::Key(k) = *l else { continue };
        let key = tips.get(k).and_then(|t| t.key).map_or("", |a| if f.touch { crate::touch::name(a) } else { set.keys.name(a) });
        show(&mut n, !key.is_empty());
        if let Some((_, mut t, ..)) = kids.first().and_then(|c| all.get_mut(*c).ok())
            && t.0 != key
        {
            t.0 = key.into();
        }
    }
    for (l, mut t, mut c, mut dark, mut node, plate) in &mut all {
        let Some(l) = l else { continue };
        let (new, color) = match *l {
            Label::Key(_) => continue,
            Label::Tip(k) => (tips.get(k).map(|t| t.text.clone()).unwrap_or_default(), BONE),
            Label::Note(k) => (tips.get(k).map(|t| t.note.clone()).unwrap_or_default(), c.0),
            Label::Sign(k) => (hud.signs.get(k).filter(|_| look).and_then(|h| me.signs.iter().find(|s| s.mark == h.0)).map(|s| s.text.clone()).unwrap_or_default(), BONE),
            Label::Load => match me.ammo {
                Some((Some(n), _)) => (n.to_string(), if n == 0 || me.jammed { RUST } else { BONE }),
                // У лука заряда нет: крупно то, что в колчане.
                Some((None, n)) => (n.to_string(), if n == 0 { RUST } else { BONE }),
                None => (String::new(), BONE),
            },
            Label::Spare => (me.ammo.filter(|a| a.0.is_some()).map(|a| a.1.to_string()).unwrap_or_default(), c.0),
            Label::Pick(k) => hud.picks.get(k).map_or((String::new(), BONE), |p| {
                let worn = p.item.is_some_and(|i| s.worn(i) && me.bag.get(i as usize) == Some(&p.n));
                (if worn { "надето".into() } else { format!("×{}", p.n) }, BONE.with_alpha(fade(p.left)))
            }),
            Label::Line(k) => lines.get(k).map_or((String::new(), BONE), |l| (if f.touch { crate::touch::say(l.0) } else { set.keys.say(l.0) }, BONE.with_alpha(round(l.1)))),
            // Цифр на телефоне нет, ячейку просто нажимают.
            Label::Digit(_) if f.touch => (String::new(), DIM),
            Label::Digit(k) => (set.keys.name(SLOTS[k]).into(), if chosen(me, k) { RUST } else { DIM }),
            Label::Count(k) => (me.quick[k].filter(|q| q.n > 1).map(|q| q.n.to_string()).unwrap_or_default(), BONE),
            Label::Fallen => (fallen(&s), BONE),
        };
        // Пустая строка не должна раздвигать соседей.
        show(&mut node, !new.is_empty());
        // Строка меняется редко, а раскладка текста дорогая.
        if t.0 != new {
            t.0 = new;
        }
        if c.0 != color {
            c.0 = color;
            dark.color.set_alpha(color.alpha() * 0.75);
        }
        // Под сообщением тёмная полоса: иначе на освещённом асфальте его не прочесть.
        if let (Label::Line(_), Some(mut p)) = (l, plate) {
            p.set_if_neq(BackgroundColor(INK.with_alpha(color.alpha() * PLATE)));
        }
    }
}
fn chosen(me: &Me, k: usize) -> bool {
    me.weapon.is_some() && me.quick[k].is_some_and(|q| me.weapon == Some(q.show))
}
fn cells(s: Res<Session>, f: Res<Fonts>, drag: Res<Drag>, screen: Res<Screen>, mut cells: Query<(&Cell, &mut BackgroundColor, &mut BorderColor)>) {
    for (c, mut back, mut line) in &mut cells {
        let on = chosen(&s.now().me, c.0);
        // Вещь в руке: видно, куда её можно положить.
        if drag.held().is_some_and(|i| s.fits(i)) {
            let over = drag.over == Some(c.0);
            back.set_if_neq(BackgroundColor(if over { RUST.darker(0.15) } else { Color::srgb(0.2, 0.18, 0.15) }));
            line.set_if_neq(BorderColor::all(if over { RUST } else { BONE }));
            continue;
        }
        // Пустая ячейка под пальцы не кнопка: на экране остаётся мир.
        if f.touch && s.now().me.quick[c.0].is_none() {
            back.set_if_neq(BackgroundColor(Color::NONE));
            line.set_if_neq(BorderColor::all(Color::NONE));
            continue;
        }
        // В сумке фон тёмный: ячейки светлее него, как сама сетка, и пустые видно тоже.
        if *screen == Screen::Bag && !on {
            back.set_if_neq(BackgroundColor(BONE.with_alpha(0.035)));
            line.set_if_neq(BorderColor::all(DIM.with_alpha(0.3)));
            continue;
        }
        back.set_if_neq(BackgroundColor(Color::srgba(0.078, 0.067, 0.051, if on { 0.95 } else if s.now().me.quick[c.0].is_some() { 0.86 } else { 0.7 })));
        line.set_if_neq(BorderColor::all(if on { RUST } else { Color::NONE }));
    }
}

fn rises(s: Res<Session>, mut all: Query<(&Rise, &mut Node)>) {
    let me = &s.now().me;
    for (r, mut n) in &mut all {
        let item = match *r {
            Rise::Thing(i) => Some(i),
            Rise::Cell(k) => me.quick[k].map(|q| q.show),
        };
        let part = me.doing.as_ref().filter(|d| Some(d.item) == item).map_or(0.0, |d| d.part);
        let to = percent((part * 200.0).round() / 2.0);
        if n.height != to {
            n.height = to;
        }
    }
}

/// Прицел показывает настоящий разброс: пуля ляжет между чёрточками.
/// Стрелковое: чёрточки разведены на разброс. Холодное и кулаки: чёрточки сходятся к точке, пока зомби подходит ближе,
/// а когда удар его достанет, смыкаются вокруг неё и толстеют. Мерит та же функция, что наносит удар.
fn aim(s: Res<Session>, c: Res<Controls>, hud: Res<Hud>, window: Single<&Window>, scale: Res<UiScale>, rig: Res<crate::player::Rig>, mut close: Local<f32>, time: Res<Time>, mut ticks: Query<(&Tick, &mut UiTransform, &mut Visibility)>) {
    let me = &s.now().me;
    let own = &s.now().people[s.me()];
    let gun = me.weapon.is_some_and(|w| !melee(w));
    let lack = if gun || own.fallen.is_some() || me.act.is_some() { None } else { short(&s, c.yaw, c.pitch) };
    // Меняется плавно, но не медленнее удара.
    let to = lack.map_or(0.0, |d| 1.0 - (d / NEAR).min(1.0));
    *close += (to - *close) * (1.0 - (-18.0 * time.delta_secs()).exp());
    if time.delta_secs() == 0.0 {
        *close = to;
    }
    let hits = lack == Some(0.0);
    let gap = if gun { 14.0 + me.spread.tan() / rig.half() * window.height() / 2.0 / scale.0 } else if hits { 10.0 } else { 16.0 + 26.0 * (1.0 - *close) };
    // Оружие у глаз: целятся по мушке. У лука её нет, ему чёрточки нужны.
    let sights = me.sight > 0.35 && me.ammo.is_some_and(|a| a.0.is_some());
    let on = if sights { false } else if gun { hud.fired > 0.0 || me.draw > 0.0 || me.sight > 0.0 } else { *close > 0.03 };
    for (t, mut at, mut seen) in &mut ticks {
        // Холодному хватает двух чёрточек по бокам: вверху и внизу они закрывали бы цель.
        let on = on && (gun || t.0.x != 0.0);
        let to = (t.0 * gap).round();
        let size = if gun || !hits { Vec2::ONE } else { Vec2::new(1.15, 2.5) };
        at.set_if_neq(UiTransform { translation: Val2::px(to.x, to.y), scale: size, ..UiTransform::IDENTITY });
        seen.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}
/// За сколько блоков до удара появляются чёрточки.
const NEAR: f32 = 1.6;
/// Сколько блоков не хватает, чтобы достать ближайшее тело перед глазами: 0 — удар достанет. None — рядом никого.
fn short(s: &Session, yaw: f32, pitch: f32) -> Option<f32> {
    if matches!(s.touch(yaw, pitch)?, sim::Touch::Body(..)) {
        return Some(0.0);
    }
    let v = s.now();
    let me = &v.people[s.me()];
    let reach = s.arm(me.weapon).reach;
    let ahead = Vec2::new(-yaw.sin(), -yaw.cos());
    // Сбоку и за спиной не считается, за стеной тоже.
    let far = |b: &crate::session::Walker| {
        let to = Vec2::new(b.p[0] - me.p[0], b.p[2] - me.p[2]);
        let d = to.length();
        let eye = [me.p[0], me.p[1] + 1.4, me.p[2]];
        ((b.p[1] - me.p[1]).abs() < 1.6 && to.dot(ahead) > 0.0 && ahead.perp_dot(to).abs() < 0.85 && d < reach + NEAR && s.world().sees(eye, [b.p[0], b.p[1] + 1.3, b.p[2]])).then_some((d - reach).max(0.02))
    };
    v.bodies.iter().filter(|b| !b.dead).filter_map(far).min_by(f32::total_cmp)
}

/// Насколько открыт глаз: от щёлки до полного.
fn eyelid(v: f32) -> f32 {
    (v / 1.35).clamp(0.0, 1.0).powf(0.7)
}

/// Свежая рана, кровотечение и низкое здоровье краснят края в такт сердцу, усталость опускает веки.
fn body(s: Res<Session>, mut edge: Single<&mut BackgroundGradient, With<Edge>>, mut lids: Query<(&Lid, &mut Node)>) {
    let v = s.now();
    let me = &v.me;
    let pulse = 0.55 + 0.45 * beat(v.time);
    let low = (1.0 - me.hp / 35.0).clamp(0.0, 1.0) * 0.5 * pulse;
    let k = round((me.hurt * 0.7).max(low).max(if me.bleeding { 0.4 * pulse } else { 0.0 }));
    let g: BackgroundGradient = RadialGradient::new(UiPosition::CENTER, RadialGradientShape::FarthestCorner, vec![ColorStop::new(Color::srgba(0.22, 0.0, 0.0, 0.0), percent(64)), ColorStop::new(Color::srgba(0.24, 0.0, 0.0, k * 0.25), percent(84)), ColorStop::new(Color::srgba(0.26, 0.004, 0.0, k), percent(100))]).into();
    if **edge != g {
        **edge = g;
    }
    // Сильно уставший раз в несколько секунд медленно моргает.
    let t = (v.time / 5.5).fract() * 5.5;
    let blink = if me.sleepy > 0.4 && t < 0.6 { (t / 0.6 * std::f32::consts::PI).sin() * me.sleepy } else { 0.0 };
    let close = me.sleepy * 24.0 + blink * 34.0;
    for (l, mut n) in &mut lids {
        let to = percent(((if l.0 { close * 0.45 } else { close }) - 60.0).round());
        let side = if l.0 { &mut n.bottom } else { &mut n.top };
        if *side != to {
            *side = to;
        }
    }
}

fn enter(s: Res<Session>, mut hud: ResMut<Hud>) {
    hud.reset(&s.now().me);
}
fn hide(mut all: Query<&mut Node, Or<(With<Over>, With<Part>)>>, parts: Query<Entity, Or<(With<Over>, With<Part>)>>, kinds: Query<&Part>) {
    for e in &parts {
        if kinds.get(e).is_ok_and(|p| *p != Part::All) {
            continue;
        }
        if let Ok(mut n) = all.get_mut(e) {
            show(&mut n, false);
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Hud>()
        .add_plugins(crate::guide::plugin)
        .add_systems(Startup, setup)
        .add_systems(PostStartup, hide)
        .add_systems(OnEnter(Phase::Play), enter)
        .add_systems(OnExit(Phase::Play), hide)
        .add_systems(Update, (follow, (parts, pictures, labels, cells, rises, aim, body)).chain().run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn me() -> Me {
        Me { hp: 100.0, food: 90.0, water: 90.0, stamina: 100.0, visible: 1.0, bag: vec![0; sim::ITEMS], ..default() }
    }
    fn hud(me: &Me) -> Hud {
        let mut h = Hud::default();
        h.reset(me);
        h
    }

    /// В спокойную минуту не видно ничего, даже когда шкалы понемногу убывают.
    #[test]
    fn calm_is_empty() {
        let mut m = me();
        let mut h = hud(&m);
        for _ in 0..600 {
            (m.food, m.water) = (m.food - 0.01, m.water - 0.02);
            h.step(&m, 0.0, 0.1);
        }
        assert!((0..4).all(|k| h.gauges[k].alpha(80.0, 0.0) == 0.0));
        assert!(h.picks.is_empty() && h.signs.is_empty());
    }

    /// Удар показывает здоровье на несколько секунд, а ниже порога знак остаётся.
    #[test]
    fn a_blow_shows_health() {
        let mut m = me();
        let mut h = hud(&m);
        m.hp = 85.0;
        h.step(&m, 0.0, 0.1);
        assert_eq!((h.gauges[0].alpha(m.hp, 0.0), h.gauges[1].alpha(m.food, 0.0)), (1.0, 0.0));
        (0..50).for_each(|_| h.step(&m, 0.0, 0.1));
        assert_eq!(h.gauges[0].alpha(m.hp, 0.0), 0.0);
        assert_eq!((h.gauges[0].alpha(35.0, 0.0), tone(35.0), tone(12.0)), (1.0, RUST, RED));
    }

    /// Две банки подряд — один значок с суммой; пустая бутылка после питья не находка.
    #[test]
    fn finds_add_up() {
        let mut m = me();
        let mut h = hud(&m);
        for _ in 0..2 {
            m.bag[Item::Can as usize] += 1;
            h.step(&m, 0.0, 0.1);
        }
        assert_eq!(h.picks, [Pick { item: Some(Item::Can), n: 2, left: KEEP }]);
        let (mut a, mut b) = (vec![0; sim::ITEMS], vec![0; sim::ITEMS]);
        a[Item::Water as usize] = 1;
        b[Item::Bottle as usize] = 1;
        assert_eq!(gained(&a, &b), []);
    }

    #[test]
    fn hints_are_taken_apart() {
        let tip = |key, text: &str, note: &str| Tip { key, text: text.into(), note: note.into() };
        assert_eq!(tips("E: открыть.  B: заколотить"), [tip(Some(Action::Use), "Открыть", ""), tip(Some(Action::Board), "Заколотить", "")]);
        assert_eq!(tips("Квартира 12 заперта. Держите E: взломать ломом, будет шумно"), [tip(Some(Action::Use), "Взломать ломом", "Квартира 12 заперта, будет шумно")]);
        assert_eq!(tips("E: взять патроны 9 мм, 12"), [tip(Some(Action::Use), "Взять патроны 9 мм ×12", "")]);
        assert_eq!(tips("Держите E: взять оставшееся: доска, лом"), [tip(Some(Action::Use), "Взять оставшееся", "Доска, лом")]);
        assert_eq!(tips("Держите E: поднять, уйдёт бинт. Осталось 40 с"), [tip(Some(Action::Use), "Поднять", "Уйдёт бинт. Осталось 40 с")]);
        assert_eq!(tips("Пусто"), [tip(None, "Пусто", "")]);
    }

    /// Заколотить предлагают только с доской в сумке; осечка важнее двери.
    #[test]
    fn advice_fits_the_moment() {
        let mut m = Me { hint: Some("E: открыть.  B: заколотить".into()), ..me() };
        assert_eq!(advice(&m, false, false, false).len(), 1);
        m.boards = true;
        assert_eq!(advice(&m, false, false, false).len(), 2);
        assert_eq!(advice(&m, true, false, false)[0].note, "Не отпускайте клавишу");
        m.jammed = true;
        assert_eq!(advice(&m, false, false, false)[0].key, Some(Action::Reload));
    }

    /// Под пальцы ни одна подсказка не говорит про клавиши.
    #[test]
    fn touch_hints_name_buttons() {
        let hints = ["E: открыть.  B: заколотить", "Держите E: взять камень", "Удар: разбить"];
        for h in hints {
            let m = Me { hint: Some(h.into()), boards: true, ..me() };
            for t in advice(&m, true, true, true) {
                let name = t.key.map_or("", crate::touch::name);
                assert!(!name.is_ascii() && !t.note.contains("клавиш") && !t.text.contains("клавиш"), "{t:?}");
            }
        }
    }

    /// Вещь не влезла — рядом с дверью подсказка про сумку, через несколько секунд её нет.
    #[test]
    fn full_bag_explains_itself() {
        let mut m = Me { hint: Some("E: открыть.  B: заколотить".into()), boards: true, ..me() };
        let mut h = hud(&m);
        m.log.push((5.0, "Не влезло: доска".into()));
        h.step(&m, 0.0, 0.1);
        assert_eq!(advice(&m, false, h.full > 0.0, false).iter().map(|t| t.key).collect::<Vec<_>>(), [Some(Action::Use), Some(Action::Bag)]);
        (0..100).for_each(|_| h.step(&m, 0.0, 0.1));
        assert!(h.full < 0.0);
    }

    /// Пьют — видно что. Прервали — говорим, что вещь цела; допили — молчим.
    #[test]
    fn using_is_told() {
        let r = sim::Rules::standard();
        let sip = |done: f32| crate::belt::doing(sim::Job::Use(Item::Water), done, 3.0, &r);
        for (left, told) in [(2, true), (1, false)] {
            let mut m = me();
            m.bag[Item::Water as usize] = 2;
            let mut h = hud(&m);
            (m.doing, m.act) = (sip(1.0), Some(("Вода".into(), 0.3)));
            h.step(&m, 0.0, 0.1);
            assert_eq!(advice(&m, false, false, false)[0].text, "Пьёте воду");
            (m.doing, m.act) = (None, None);
            h.step(&m, 0.0, 0.1);
            m.bag[Item::Water as usize] = left;
            assert!(h.broken <= 0.0);
            (0..8).for_each(|_| h.step(&m, 0.0, 0.1));
            assert_eq!(h.broken > 0.0, told);
        }
    }

    #[test]
    fn messages_merge() {
        let mut v = View { time: 10.0, me: me(), ..default() };
        let says = [(1.0, "Давно"), (8.0, "Нет досок"), (9.0, "Нашли: хлеб"), (9.5, "Нет досок"), (9.6, "Пусто")];
        v.me.log = says.map(|(t, s)| (t, s.to_string())).into();
        assert_eq!(lines(&v).iter().map(|l| l.0).collect::<Vec<_>>(), ["Нет досок", "Пусто"]);
    }

    /// Присел, стемнело — глаз уже.
    #[test]
    fn eye_follows_visibility() {
        let v = [0.05, 0.1, 0.22, 0.45, 1.0, 1.35].map(eyelid);
        assert!(v.windows(2).all(|w| w[1] - w[0] > 0.03) && v[5] == 1.0, "{v:?}");
    }
}
