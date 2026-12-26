//! Отчёт об ошибке: клавиша «~» или пункт на паузе. Игрок пишет, что случилось, снимок того, что он видел, приложится сам.
//!
//! Отчёт ложится в папку у того, кто ведёт партию, см. `save::report` и docs/reports.md. Гость сначала пишет копию у
//! себя: если связь пропадёт, отчёт не потеряется. Дошёл — копия убирается.
use crate::{
    Phase,
    keeper::lock,
    keys::Action,
    lobby::Lobby,
    menu::low,
    quality::{Opt, Quality},
    session::Session,
    shot::Shots,
    ui::*,
};
use bevy::{
    asset::RenderAssetUsages,
    input_focus::{FocusCause, InputFocus, tab_navigation::TabIndex},
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        renderer::RenderAdapterInfo,
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
    text::{EditableText, TextCursorStyle, TextEdit},
    ui_widgets::{Activate, TextInput},
};
use net::Posting;
use save::report::{Picture, Reject, Report, TEXT as MOST, picture, store};
use std::path::{Path, PathBuf};

/// Сколько секунд ждать снимка, прежде чем открыть отчёт без него.
const PATIENCE: f32 = 4.0;
/// Сколько секунд видно слово об отчёте вверху экрана.
const SHORT: f32 = 4.0;
const LONG: f32 = 10.0;
/// Создатель берёт отчёты с одного места не чаще, см. `net`; с запасом на дорогу.
const BREAK: f32 = 25.0;
/// Место под снимок в отчёте: под мышь и под пальцы.
const FRAME: [Vec2; 2] = [Vec2::new(780.0, 440.0), Vec2::new(500.0, 282.0)];

#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Step {
    #[default]
    Closed,
    /// Через столько кадров снимать: сначала с экрана уходит лишнее.
    Soon(u8),
    /// Снимок заказан, прошло секунд.
    Wait(f32),
    Open,
}
/// Отчёт, который пишут, и тот, который ещё в пути.
#[derive(Resource, Default)]
pub struct Desk {
    step: Step,
    /// Что откроется, когда отчёт закроют.
    back: Screen,
    draft: Report,
    /// Снимок, который ещё сжимают.
    shot: Option<Task<Option<Picture>>>,
    /// Клавиатура уже отдана полю.
    aimed: bool,
    /// Что не так с отчётом, который хотят отправить.
    wrong: String,
    /// Пишется на диск: где лёг и сами байты для создателя.
    post: Option<Task<(Result<PathBuf, Reject>, Option<Vec<u8>>)>>,
    /// Ушёл создателю; внутри — своя копия, если она записалась.
    sent: Option<Option<PathBuf>>,
    /// Сколько секунд создатель ещё не возьмёт следующий.
    pause: f32,
    /// Слово вверху экрана и сколько ему осталось.
    word: (String, f32),
}
impl Desk {
    /// Экран готовят к снимку.
    pub fn shooting(&self) -> bool {
        matches!(self.step, Step::Soon(_) | Step::Wait(_))
    }
    fn say(&mut self, s: impl Into<String>, secs: f32) {
        self.word = (s.into(), secs);
    }
}

#[derive(Component)]
struct Sheet;
#[derive(Component)]
struct Words;
#[derive(Component)]
struct Preview;
#[derive(Component, Clone, Copy)]
enum Line {
    /// Куда отчёт пойдёт.
    Where,
    Wrong,
}
/// Слово вверху экрана: подложка и надпись.
#[derive(Component)]
struct Plate;
/// Показать папку: есть только у того, у кого она на компьютере.
#[derive(Component)]
struct Near;

fn setup(mut commands: Commands, f: Res<Fonts>) {
    // Выше итога партии: ошибка бывает и в нём.
    commands.spawn((Sheet, Inset, full(), BackgroundColor(VEIL), BorderColor::all(VEIL), GlobalZIndex(6), Visibility::Hidden)).with_children(|p| {
        p.spawn(title(&f, "СООБЩИТЬ ОБ ОШИБКЕ"));
        let wide = f.pick(820.0, 800.0);
        p.spawn(Node { width: px(wide), flex_direction: FlexDirection::Column, row_gap: px(f.pick(16.0, 10.0)), ..at(f.left(), f.body() - f.pick(0.0, 8.0)) }).with_children(|p| {
            p.spawn(text(&f, "Что пошло не так и что вы делали перед этим", TEXT, BONE));
            p.spawn((
                Words,
                TextInput,
                // Без номера в обходе поле не получает клавиатуру и по щелчку.
                TabIndex(0),
                EditableText { max_characters: Some(MOST), allow_newlines: true, visible_lines: None, ..default() },
                TextFont { font: f.text.clone().into(), font_size: FontSize::Px(f.pick(28.0, 30.0)), ..default() },
                TextColor(BONE),
                TextCursorStyle { color: RUST, selection_color: RUST.with_alpha(0.45), unfocused_selection_color: Color::NONE, ..default() },
                Node { width: percent(100), height: px(f.pick(360.0, 170.0)), padding: UiRect::axes(px(16), px(12)), border: UiRect::all(px(2)), ..default() },
                BorderColor::all(DIM),
            ));
            p.spawn((Line::Wrong, text(&f, "", TEXT, ALARM)));
            p.spawn((Line::Where, text(&f, "", TEXT, BONE)));
            p.spawn(text(&f, "К тексту добавятся снимок, номер города, ваше место и время в партии, версия игры, система и видеокарта", TEXT, DIM));
        });
        let shot = |p: &mut ChildSpawnerCommands| {
            p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(12), ..at(f.pick(1020.0, 892.0), f.pick(BODY, 232.0)) }).with_children(|p| {
                p.spawn((Preview, ImageNode::default(), Node { border: UiRect::all(px(2)), display: Display::None, ..default() }, BorderColor::all(DIM)));
                p.spawn(text(&f, "Этот снимок уйдёт вместе с текстом", TEXT, DIM));
            });
        };
        shot(p);
        if f.touch {
            // Нижнюю половину экрана закрывает клавиатура, поэтому кнопка вверху.
            p.spawn(at(892.0, f.body())).with_children(|p| _ = primary(p, &f, "Отправить", Press::Post));
            return;
        }
        p.spawn(low(&f)).with_children(|p| {
            p.spawn(row(20.0)).with_children(|p| {
                primary(p, &f, "Отправить", Press::Post);
                p.spawn(row(8.0)).with_children(|p| {
                    p.spawn(key(&f, "Ctrl", DIM));
                    p.spawn(key(&f, "Enter", DIM));
                });
            });
            p.spawn((Near, Node::default())).with_child(item(&f, "Открыть папку с отчётами", 32.0, Press::Folder));
            escape(p, &f, "Закрыть, текст останется");
        });
    });
    let top = f.pick(36.0, 112.0);
    commands.spawn((Node { position_type: PositionType::Absolute, width: percent(100), top: px(top), justify_content: JustifyContent::Center, ..default() }, GlobalZIndex(20), Pickable::IGNORE)).with_children(|p| {
        p.spawn((Plate, Pickable::IGNORE, Node { max_width: px(f.pick(1200.0, 760.0)), padding: UiRect::axes(px(14), px(6)), display: Display::None, ..default() }, BackgroundColor(INK.with_alpha(PLATE)))).with_child((Pickable::IGNORE, text(&f, "", 26.0, BONE), TextLayout::justify(Justify::Center)));
    });
}

/// Как назвать в отчёте то, что было открыто.
fn named(s: Screen) -> &'static str {
    match s {
        Screen::Game | Screen::Snap | Screen::Report => "игра",
        Screen::Pause => "пауза",
        Screen::Help => "управление",
        Screen::Settings => "настройки",
        Screen::Bag => "сумка",
        Screen::Journal => "записки",
        Screen::Map => "карта",
        Screen::Letter => "письмо",
        Screen::List => "список побега",
    }
}
/// Версия и сборка: по ним видно, исправлено ли это уже.
fn version() -> String {
    let build = option_env!("GITHUB_SHA").and_then(|s| s.get(..7)).map_or("своя".into(), String::from);
    format!("{}, сборка {build}, сеть {}, город {}", env!("CARGO_PKG_VERSION"), net::PROTO, net::GEN)
}
/// Система, видеокарта, окно и графика. На телефоне ещё модель: её кладёт сюда `Game.java`.
fn machine(card: Option<&RenderAdapterInfo>, window: &Window, q: &Quality) -> String {
    let model = std::env::var("USERNAME").ok().filter(|_| cfg!(target_os = "android")).map(|m| format!("{m}, ")).unwrap_or_default();
    let card = card.map_or("неизвестна".into(), |c| format!("{} ({:?}, {})", c.name, c.backend, c.driver_info));
    let size = window.physical_size();
    format!("{model}{} {}, видеокарта {card}, окно {}×{}, графика «{}»", std::env::consts::OS, std::env::consts::ARCH, size.x, size.y, Opt::Preset.values()[q.get(Opt::Preset)])
}

/// Записать, где игрок и что вокруг: пока он пишет, партия идёт дальше.
fn note(s: &Session, screen: Screen, machine: String) -> Report {
    let v = s.now();
    let me = &v.people[s.me()];
    let (setup, _, ping) = s.facts();
    Report {
        seed: setup.seed,
        size: setup.size,
        day: v.day,
        clock: v.clock,
        lived: v.lived,
        at: me.p,
        look: [me.yaw, me.pitch],
        people: v.people.iter().filter(|p| p.here).count() as u8,
        ping,
        screen: if v.summary.is_some() { "итог партии" } else if v.flight.is_some() { "взлёт" } else { named(screen) }.into(),
        game: version(),
        machine,
        ..default()
    }
}

/// Клавиша, пункт на паузе и ключ `--report`. Снимок берётся до того, как отчёт закроет экран.
#[allow(clippy::too_many_arguments)]
fn call(mut commands: Commands, acts: Res<ButtonInput<Action>>, (mut desk, mut screen): (ResMut<Desk>, ResMut<Screen>), s: Res<Session>, time: Res<Time<Real>>, (card, window, q): (Option<Res<RenderAdapterInfo>>, Single<&Window>, Res<Quality>), curtain: Query<(), With<crate::canvas::Curtain>>, auto: Option<Res<Shots>>, mut words: Single<&mut EditableText, With<Words>>) {
    match desk.step {
        Step::Closed => {
            let key = acts.just_pressed(Action::Report) && curtain.is_empty();
            // Экран попросили открыть, а отчёта ещё нет: это пункт на паузе или проверочный снимок.
            let asked = *screen == Screen::Report;
            if !key && !asked {
                return;
            }
            let machine = machine(card.as_deref(), &window, &q);
            desk.draft = note(&s, if asked { Screen::Pause } else { *screen }, machine);
            (desk.aimed, desk.shot) = (false, None);
            desk.wrong.clear();
            if asked {
                (desk.back, *screen) = (if auto.is_some() { Screen::Game } else { Screen::Pause }, Screen::Snap);
                desk.draft.screen = "игра, открыта пауза".into();
                if auto.is_some() {
                    words.queue_edit(TextEdit::Insert("Дверь в подвал не открывается, хотя ключ подошёл.\nЗашёл с улицы, дом 12.".into()));
                }
            }
            // С паузы уходят меню, размытие и код для друга, на это нужны кадры.
            desk.step = Step::Soon(if matches!(*screen, Screen::Snap | Screen::Pause) { 3 } else { 0 });
        }
        Step::Soon(n) if n > 0 => {
            desk.step = Step::Soon(n - 1);
            return;
        }
        Step::Wait(t) if t < PATIENCE => {
            desk.step = Step::Wait(t + time.delta_secs());
            return;
        }
        // Снимка нет: отчёт важнее.
        Step::Wait(_) => return open(&mut desk, &mut screen),
        _ => {}
    }
    if desk.step == Step::Soon(0) {
        desk.step = Step::Wait(0.0);
        commands.spawn(Screenshot::primary_window()).observe(taken);
    }
}
fn open(desk: &mut Desk, screen: &mut Screen) {
    if *screen != Screen::Snap {
        desk.back = *screen;
    }
    (desk.step, *screen) = (Step::Open, Screen::Report);
}
fn taken(e: On<ScreenshotCaptured>, mut desk: ResMut<Desk>, mut screen: ResMut<Screen>) {
    // Опоздал или партия уже кончилась.
    if !matches!(desk.step, Step::Wait(_)) {
        return;
    }
    let image = e.image.clone();
    desk.shot = Some(AsyncComputeTaskPool::get().spawn(async move {
        let i = image.try_into_dynamic().ok()?.into_rgba8();
        picture(i.width(), i.height(), &i)
    }));
    open(&mut desk, &mut screen);
}

/// Снимок сжат: показать, что уйдёт.
fn develop(mut desk: ResMut<Desk>, f: Res<Fonts>, mut images: ResMut<Assets<Image>>, mut place: Single<(&mut ImageNode, &mut Node), With<Preview>>) {
    if desk.step == Step::Open && desk.draft.picture.is_empty() && desk.shot.is_none() {
        show(&mut place.1, false);
    }
    let Some(done) = desk.shot.as_mut().and_then(check_ready) else { return };
    desk.shot = None;
    let Some(p) = done else { return };
    let room = f.pick(FRAME[0], FRAME[1]);
    let size = Vec2::new(p.w as f32, p.h as f32);
    let size = (size * (room / size).min_element()).round();
    let rgba = p.rgb.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
    let image = Image::new(Extent3d { width: p.w, height: p.h, depth_or_array_layers: 1 }, TextureDimension::D2, rgba, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    let old = std::mem::replace(&mut place.0.image, images.add(image));
    images.remove(&old);
    (place.1.width, place.1.height) = (px(size.x), px(size.y));
    show(&mut place.1, true);
    desk.draft.picture = p.jpeg;
}

fn close(desk: &mut Desk, screen: &mut Screen, focus: &mut InputFocus) {
    (desk.step, *screen) = (Step::Closed, desk.back);
    focus.clear();
}

/// Клавиши открытого отчёта. Сама «~» его не закрывает: на русской раскладке это «ё».
fn typing(mut commands: Commands, mut keys: ResMut<ButtonInput<KeyCode>>, f: Res<Fonts>, (mut desk, mut screen, mut focus): (ResMut<Desk>, ResMut<Screen>, ResMut<InputFocus>), words: Single<(Entity, &mut BorderColor), With<Words>>) {
    if desk.step != Step::Open {
        return;
    }
    let (e, mut border) = words.into_inner();
    border.set_if_neq(BorderColor::all(if focus.get() == Some(e) { RUST } else { DIM }));
    // Клавиша, которая открыла отчёт, или шаг, с которым его открыли, не должны напечататься. На телефоне клавиатуру зовёт касание поля.
    if !desk.aimed && !f.touch && keys.get_pressed().len() == 0 {
        desk.aimed = true;
        focus.set(e, FocusCause::Navigated);
    }
    if keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) && keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        commands.trigger(Send);
    } else if keys.clear_just_pressed(KeyCode::Escape) {
        close(&mut desk, &mut screen, &mut focus);
    }
}

fn lines(desk: Res<Desk>, f: Res<Fonts>, s: Res<Session>, l: Res<Lobby>, screen: Res<Screen>, mut sheet: Single<&mut Visibility, With<Sheet>>, mut near: Query<&mut Node, With<Near>>, mut all: Query<(&Line, &mut Text)>) {
    let on = *screen == Screen::Report && desk.step == Step::Open;
    sheet.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if !on {
        return;
    }
    for mut n in &mut near {
        show(&mut n, s.hosts());
    }
    for (l_, mut t) in &mut all {
        t.set_if_neq(Text(match l_ {
            Line::Wrong => desk.wrong.clone(),
            Line::Where if !s.hosts() => format!("Отчёт получит {}, создатель партии", s.facts().1),
            Line::Where if f.touch => "Отчёт сохранится на этом телефоне".into(),
            Line::Where => format!("Отчёт сохранится на этом компьютере: {}", l.signed().1.display()),
        }));
    }
}

/// «Отправить» и Ctrl+Enter.
#[derive(Event)]
struct Send;
fn send(_: On<Send>, s: Option<Res<Session>>, l: Res<Lobby>, (mut desk, mut screen, mut focus): (ResMut<Desk>, ResMut<Screen>, ResMut<InputFocus>), mut words: Single<&mut EditableText, With<Words>>) {
    let Some(s) = s.filter(|_| desk.step == Step::Open) else { return };
    let text = words.value().to_string();
    let bare = desk.draft.picture.is_empty() && desk.shot.is_none();
    desk.wrong = if text.trim().is_empty() && bare {
        "Снимок не получился. Напишите, что случилось".into()
    } else if desk.post.is_some() || desk.sent.is_some() {
        "Прошлый отчёт ещё уходит. Отправьте этот, когда он дойдёт".into()
    } else if desk.pause > 0.0 && !s.hosts() {
        format!("Следующий отчёт можно отправить через {:.0} с", desk.pause.ceil())
    } else {
        String::new()
    };
    if !desk.wrong.is_empty() {
        return;
    }
    let mut r = Report { text, ..std::mem::take(&mut desk.draft) };
    let (shot, (name, dir), own) = (desk.shot.take(), l.signed(), s.hosts());
    desk.post = Some(AsyncComputeTaskPool::get().spawn(async move {
        if let Some(t) = shot {
            r.picture = t.await.map_or(vec![], |p| p.jpeg);
        }
        let data = r.pack();
        (store(&dir, &data, &name), (!own).then_some(data))
    }));
    words.clear();
    if !s.hosts() {
        desk.say("Отчёт уходит создателю партии", SHORT);
    }
    close(&mut desk, &mut screen, &mut focus);
}

fn press(e: On<Activate>, mut commands: Commands, all: Query<&Press>, mut screen: ResMut<Screen>, l: Res<Lobby>) {
    match all.get(e.entity) {
        Ok(Press::Report) => *screen = Screen::Report,
        Ok(Press::Post) => commands.trigger(Send),
        Ok(Press::Folder) => browse(&l.signed().1),
        _ => {}
    }
}
/// Показать папку в Проводнике. Её может ещё не быть.
fn browse(dir: &Path) {
    let program = if cfg!(windows) { "explorer.exe" } else { "xdg-open" };
    if let Err(e) = std::fs::create_dir_all(dir).and_then(|()| std::process::Command::new(program).arg(dir).spawn().map(drop)) {
        warn!("{}: {e}", dir.display());
    }
}

/// Где лежит, словами: на телефоне внутреннюю папку игры не открыть, её копию кладёт в «Загрузки» `Game.java`.
fn place(p: &Path) -> String {
    if crate::touch::share(p) { "в «Загрузках», папка Night Siege".into() } else { p.display().to_string() }
}

/// Чем кончилась отправка и не пришло ли чужое. Идёт и в меню: туда попадают, когда связь пропала.
fn watch(mut desk: ResMut<Desk>, time: Res<Time<Real>>, s: Option<ResMut<Session>>, mut l: ResMut<Lobby>) {
    desk.pause -= time.delta_secs();
    desk.word.1 -= time.delta_secs();
    let (mut s, l) = (s, l.bypass_change_detection());
    if let Some((r, data)) = desk.post.as_mut().and_then(check_ready) {
        desk.post = None;
        match (r, data) {
            (Ok(p), None) => desk.say(format!("Отчёт сохранён: {}", place(&p)), SHORT * 1.5),
            (Err(e), None) => desk.say(format!("Отчёт не сохранён: {e}"), LONG),
            (r, Some(data)) => {
                desk.sent = Some(r.ok());
                if let Some(s) = &mut s {
                    s.report(data);
                } else if let Some(c) = &mut l.client {
                    c.report(data);
                }
            }
        }
    }
    if let Some(own) = &desk.sent {
        let now = if let Some(s) = &mut s { s.posting() } else { l.client.as_mut().and_then(net::Client::posting) };
        // Связи нет, спросить не у кого: партия закрыта.
        let end = match now {
            Some(Posting::Going(_)) => None,
            Some(Posting::Done(r)) => Some(r),
            None => Some(Err(Reject::Lost)),
        };
        if let Some(r) = end {
            let own = own.clone();
            desk.sent = None;
            match (r, own) {
                (Ok(()), own) => {
                    if let Some(p) = own {
                        save::report::discard(&p);
                    }
                    desk.pause = BREAK;
                    desk.say("Отчёт у создателя партии", SHORT);
                }
                (Err(e), Some(p)) => desk.say(format!("Отчёт не дошёл: {e}. Он остался у вас: {}", place(&p)), LONG),
                (Err(e), None) => desk.say(format!("Отчёт не дошёл: {e}"), LONG),
            }
        }
    }
    let new = std::mem::take(&mut lock(&l.report).mail);
    if let Some((who, p)) = new.last() {
        let more = if new.len() > 1 { format!(" и ещё {}", new.len() - 1) } else { String::new() };
        desk.say(format!("Отчёт об ошибке от игрока {who}{more}: {}", place(p)), LONG);
    }
}
fn word(desk: Res<Desk>, mut plate: Single<(&mut Node, &Children), With<Plate>>, mut texts: Query<&mut Text>) {
    // На снимке для отчёта слов о прошлом отчёте быть не должно.
    show(&mut plate.0, desk.word.1 > 0.0 && !desk.shooting());
    if let Some(mut t) = plate.1.first().and_then(|k| texts.get_mut(*k).ok()) {
        t.set_if_neq(Text(desk.word.0.clone()));
    }
}

/// Партия ушла с экрана вместе с открытым отчётом. Набранное остаётся.
fn leave(mut desk: ResMut<Desk>, mut focus: ResMut<InputFocus>, mut sheet: Single<&mut Visibility, With<Sheet>>) {
    if desk.step != Step::Closed {
        (desk.step, desk.shot) = (Step::Closed, None);
        focus.clear();
    }
    **sheet = Visibility::Hidden;
}

pub fn plugin(app: &mut App) {
    let open = |s: Res<Screen>, f: Res<Fonts>| f.touch && *s == Screen::Report;
    app.init_resource::<Desk>()
        .add_systems(Startup, setup)
        .add_systems(Update, ((crate::lobby::call, crate::lobby::letters).chain().run_if(open), typing, call, develop, lines).chain().run_if(in_state(Phase::Play)))
        .add_systems(Update, (watch, word).chain().after(lines))
        .add_systems(OnExit(Phase::Play), leave)
        .add_observer(press)
        .add_observer(send);
}
