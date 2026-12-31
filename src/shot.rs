//! Проверочный запуск из командной строки: снять кадры с заданных мест и выйти.
//!
//! `--seed 1` — номер города. Каждый `--shot путь.png` начинает новый кадр, следующие за ним ключи относятся к нему:
//! `--at x,y,z,yaw,pitch` (место ног, углы в радианах), `--hour 23.5`, `--weather rain|storm|fog`, `--light`, `--crouch`, `--body 3` (тела в стольких блоках
//! впереди), `--kit` (вещи, раны, записки), `--drops` (все вещи на земле), `--traps` (ловушки и огонь),
//! `--planks` (заколотить окна вокруг), `--ajar` (распахнуть их), `--hold Rifle` (что в руках), `--empty` (ничего, кулаки), `--attack` (держать кнопку удара все `--steps`), `--crawl`, `--sleep`, `--end`,
//! `--pause`, `--help`, `--settings`, `--journal`, `--bag`, `--map`, `--letter`, `--list` (письмо и список побега), `--report` (отчёт об ошибке, ему нужно ещё `--wait 30`), `--story 1` (сколько уже сделано: 0 начало, 1 поиски, 2 аэродром, 3 мотор греется, 4 последняя минута), `--pick Fuel` (строка списка), `--find Fuel` (показать на карте), `--look` (держать клавишу осмотра), `--mates` (ещё трое в партии), `--steps 90` (шагов партии перед снимком), `--bare` (без интерфейса),
//! `--point Bandage` (вещь под курсором в сумке), `--lift Pistol` (эту вещь держат над нижним рядом), `--state 36,80,15,90` (здоровье, еда, вода, силы), `--loot` (подобрать вещи), `--gore` (следы боя на земле),
//! `--frames 100` (замерить столько кадров), `--go 12` (лететь вперёд во время замера, м/с при 60 кадрах в секунду), `--turn 0.5` (и поворачиваться, радиан в секунду), `--front storm` (за это время погода портится с ясной до этой, потом бьют молнии), `--trail` (сохранить каждый кадр замера: `путь-000.png` и дальше, чтобы увидеть мерцание и подмены на ходу), `--fight 40` (бой: вокруг столько живых тел, человек палит без остановки; `--steps` шагов до первого кадра, потом все кадры `--wait` и `--frames`; оружие даёт `--hold`), `--guide door` (подсказка новичку, имена в `guide.rs`), `--swing 0:0.11` (который из ударов этим оружием и секунда от его начала; у стреляющего — от выстрела), `--busy reload:0.4` (перезаряжает или перелезает, `vault`, на этой доле; с именем предмета, `Water:0.4`, использует его), `--parade` (все фигуры и движения рядами), `--dead` (то же, впереди мёртвые), `--kinds 2` (виды зомби в ряд: 0 стоят, 1 идут, 2 гонятся, 3 лезут в окно, 4 на лестнице, 5 спят, 6 и 7 вплотную, по четыре), `--strobe fresh,chase,90,1.0,0.07` (раскадровка: одно тело в десять мгновений; кто — вид или man, что — walk, chase, start, stop, turn, back, side, climb (на глаза по земле, как она есть), поворот к глазам в градусах, первая секунда, промежуток). `--menu home|new|saves|help|settings|net|lobby` (страница главного меню, такие снимки идут первыми; `lobby` открывает настоящее лобби, `--door opening|open|lost|«текст ошибки»` — вход через интернет в нём и на паузе).
//! `--clip 30:2.5 --do 0.2:reload` — раскадровка движений рук по сценарию, см. `clip`.
//! `--strip 5.5` (на полосе убрано пять вещей, шестая сдвинута наполовину), `--plane 0..3` (самолёт под чехлом, собран, холодный мотор, прогрет и горят прожекторы), `--siege 100` (осада самолёта идёт столько секунд, стаи ведёт настоящий разум), `--wait 60` (кадров на движение перед снимком).
//! `--town 0..2` — размер города, `--touch` — кнопки для пальцев, как на телефоне, `--notch 90` — вырез камеры слева, точек, `--size 1920x1080` — размер окна, `--tab hands` — вкладка настроек (`sound`, `hands`, `graphic`, `more` — графика с раскрытым «Дополнительно»), `--quality 0..3` — набор настроек графики,
//! `--phone` — как на телефоне: его набор настроек, кнопки и возможности видеокарты, для замеров на компьютере.
//! `--film 31.5` — кадр финальной сцены на этой секунде. Без снимков `--finale` играет всю сцену, `--finale 31.5` — с этой секунды.
//! Вместе с `--frames` ключ `--go 1` ведёт сцену дальше с обычной скоростью, `--go 6` — вшестеро быстрее.
//! `--set shadows=0` — одна строка настроек графики, имя как в `graphics.txt`.
use crate::{
    Phase, Quit,
    bodies::{KINDS, Parade, Strobe},
    chunks::Chunks,
    clip::{Clip, Hold},
    guide::{Guide, Lesson},
    hud::Hud,
    input::Controls,
    list::{Pick, Picked},
    marks::Focus,
    measure::Meter,
    menu::{Menu, Page},
    hands::Moves,
    player::Eye,
    quality::{Opt, Quality},
    quest::What,
    screens::Point,
    session::{Session, Stage},
    settings::Tab,
    ui::Screen,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};
use net::far::Door;
use sim::{Input, Item};
use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct Shot {
    path: PathBuf,
    stage: Stage,
    light: bool,
    crouch: bool,
    crawl: bool,
    attack: bool,
    screen: Screen,
    bare: bool,
    steps: u32,
    /// Все наряды и движения рядами.
    parade: u8,
    /// Одно тело в десять мгновений движения.
    strobe: Option<Strobe>,
    /// Который удар и сколько секунд от его начала или от выстрела, см. `hands::Moves::still`.
    swing: Option<(usize, f32)>,
    /// Дело, которым заняты руки, и какая его доля сделана.
    busy: Option<(sim::Job, f32)>,
    /// Сколько кадров дать моделям на движение перед снимком.
    settle: u32,
    /// Сколько кадров замерить после снимка.
    frames: u32,
    /// С какой скоростью лететь вперёд во время замера, м/с.
    go: f32,
    /// И поворачиваться, рад/с.
    turn: f32,
    /// За время замера погода портится с ясной до этой, в грозу во второй половине бьют молнии.
    front: Option<sim::Sky>,
    /// Сохранить каждый кадр замера.
    trail: bool,
    /// Сколько живых тел держать вокруг, пока идёт бой, см. `Session::brawl`.
    fight: usize,
    /// Подсказка новичку на экране.
    guide: Option<Lesson>,
    /// Вещь под курсором в сумке.
    point: Option<Item>,
    /// Вещь, которую держат над нижним рядом.
    lift: Option<Item>,
    /// Строка списка и вещь, места которой показывает карта.
    pick: Option<What>,
    find: Option<What>,
    /// Держать клавишу осмотра.
    look: bool,
    /// Кровь и гильзы на земле перед игроком.
    gore: bool,
    /// Снять страницу главного меню, а не партию.
    page: Option<Page>,
    /// Вход через интернет, каким его показать в лобби.
    door: Option<Door>,
    /// Раскадровка по сценарию.
    clip: Option<Clip>,
}
impl Shot {
    /// Нужны ли замеры.
    pub fn timed(&self) -> bool {
        self.frames > 0
    }
    pub fn menu(&self) -> bool {
        self.page.is_some()
    }
}

/// Очередь снимков. Пока она есть, партия стоит, а мышь не захватывается.
#[derive(Resource)]
pub struct Shots {
    list: Vec<Shot>,
    /// Кадров с начала текущего снимка, None — ещё не расставлен.
    wait: Option<u32>,
    asked: bool,
}
impl Shots {
    /// Погода в этом снимке меняется на ходу, как в игре.
    pub fn moving(&self) -> bool {
        self.list.first().is_some_and(|s| s.front.is_some())
    }
}

pub struct Args {
    pub seed: Option<u64>,
    /// Окно, точек.
    pub town: sim::Size,
    pub size: (u32, u32),
    pub quality: Quality,
    /// Кнопки для пальцев.
    pub touch: bool,
    /// Рисовать как на телефоне.
    pub phone: bool,
    /// Вырез камеры слева, точек.
    pub notch: f32,
    /// Вкладка настроек под пальцами, для снимков.
    pub tab: Tab,
    pub more: bool,
    pub shots: Vec<Shot>,
    /// Показать финальную сцену с этой секунды.
    pub reel: Option<f32>,
}

fn front(key: &str, v: &str) -> Result<sim::Sky, String> {
    match v {
        "rain" => Ok(sim::Sky::Rain),
        "storm" => Ok(sim::Sky::Storm),
        "fog" => Ok(sim::Sky::Fog),
        _ => Err(format!("{key}: rain, storm или fog, а не {v}")),
    }
}

/// Разбор командной строки. Ошибка — текст для человека.
pub fn parse(args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut a = args.peekable();
    let (mut seed, mut town, mut size, mut quality, mut extra, mut shots) = (None, sim::Size::default(), (1280, 720), Quality::default(), Vec::<(Opt, usize)>::new(), Vec::<Shot>::new());
    let (mut touch, mut phone, mut notch, mut tab, mut more) = (cfg!(target_os = "android"), false, 0.0, Tab::Sound, false);
    let mut reel = None;
    let thing = |k: &str, v: String| sim::ALL_ITEMS.into_iter().find(|i| format!("{i:?}") == v).ok_or(format!("{k}: нет предмета {v}"));
    while let Some(k) = a.next() {
        let mut value = || a.next().ok_or(format!("{k}: нужно значение"));
        let num = |v: String| v.parse::<f32>().map_err(|_| format!("{k}: не число: {v}"));
        match k.as_str() {
            "--seed" => {
                let v = value()?;
                seed = Some(v.parse().map_err(|_| format!("--seed: не число: {v}"))?);
                continue;
            }
            "--town" => {
                let v = value()?;
                town = v.parse().ok().and_then(|n: usize| sim::SIZES.get(n).copied()).ok_or(format!("--town: нужно от 0 до 2, а не {v}"))?;
                continue;
            }
            "--touch" => {
                touch = true;
                continue;
            }
            "--finale" => {
                reel = Some(a.next_if(|v| v.parse::<f32>().is_ok()).and_then(|v| v.parse().ok()).unwrap_or(0.0));
                continue;
            }
            "--phone" => {
                (touch, phone, quality) = (true, true, Quality::fresh(true));
                continue;
            }
            "--tab" => {
                tab = match value()?.as_str() {
                    "sound" => Tab::Sound,
                    "hands" => Tab::Hands,
                    "graphic" => Tab::Graphic,
                    "more" => {
                        more = true;
                        Tab::Graphic
                    }
                    v => return Err(format!("--tab: sound, hands, graphic или more, а не {v}")),
                };
                continue;
            }
            "--notch" => {
                notch = num(value()?)?;
                continue;
            }
            "--size" => {
                let v = value()?;
                size = v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).ok_or(format!("--size: нужно 1920x1080, а не {v}"))?;
                continue;
            }
            "--set" => {
                let v = value()?;
                let row = v.split_once('=').and_then(|(k, n)| Some((Opt::ALL.into_iter().find(|o| o.key() == k)?, n.parse().ok()?)));
                extra.push(row.ok_or(format!("--set: нужно shadows=0, а не {v}"))?);
                continue;
            }
            "--quality" => {
                let v = value()?;
                quality = v.parse().ok().filter(|k| *k < 4).map(Quality::preset).ok_or(format!("--quality: число от 0 до 3, а не {v}"))?;
                continue;
            }
            "--shot" => {
                shots.push(Shot { path: value()?.into(), ..default() });
                continue;
            }
            _ => {}
        }
        let Some(s) = shots.last_mut() else { return Err(format!("неизвестный ключ {k}, снимок начинается с --shot путь.png")) };
        match k.as_str() {
            "--at" => {
                let v = value()?.split(',').map(|v| num(v.trim().into())).collect::<Result<Vec<_>, _>>()?;
                s.stage.at = Some(v.try_into().map_err(|_| "--at: нужны x,y,z,yaw,pitch".to_string())?);
            }
            "--hour" => s.stage.hour = Some(num(value()?)?),
            "--weather" => {
                s.stage.sky = Some(front(&k, &value()?)?);
            }
            "--front" => s.front = Some(front(&k, &value()?)?),
            "--body" => s.stage.body = Some(num(value()?)?),
            "--film" => s.stage.film = Some(num(value()?)?),
            "--steps" => s.steps = num(value()?)? as u32,
            "--kit" => s.stage.kit = true,
            "--light" => s.light = true,
            "--crouch" => s.crouch = true,
            "--attack" => s.attack = true,
            "--pause" => s.screen = Screen::Pause,
            "--journal" => s.screen = Screen::Journal,
            "--bag" => s.screen = Screen::Bag,
            "--map" => s.screen = Screen::Map,
            "--pick" | "--find" => {
                let v = value()?;
                let w = What::named(&v).ok_or(format!("{k}: нет строки {v}"))?;
                if k == "--pick" { s.pick = Some(w) } else { s.find = Some(w) }
            }
            "--siege" => s.stage.siege = Some(num(value()?)?),
            "--look" => s.look = true,
            "--letter" => s.screen = Screen::Letter,
            "--list" => s.screen = Screen::List,
            "--report" => s.screen = Screen::Report,
            "--story" => s.stage.story = Some(value()?.parse::<u8>().ok().filter(|n| *n < 5).ok_or("--story: нужно число от 0 до 4")?),
            "--mates" => s.stage.mates = true,
            "--drops" => s.stage.drops = true,
            "--traps" => s.stage.traps = true,
            "--planks" => s.stage.planks = true,
            "--ajar" => s.stage.ajar = true,
            "--empty" => s.stage.empty = true,
            "--hold" => s.stage.hold = Some(thing(&k, value()?)?),
            "--point" => s.point = Some(thing(&k, value()?)?),
            "--lift" => s.lift = Some(thing(&k, value()?)?),
            "--state" => {
                let v = value()?.split(',').map(|v| num(v.trim().into())).collect::<Result<Vec<_>, _>>()?;
                s.stage.body_at = Some(v.try_into().map_err(|_| "--state: нужны здоровье,еда,вода,силы".to_string())?);
            }
            "--parade" => s.parade = 1,
            "--dead" => s.parade = 2,
            "--kinds" => s.parade = KINDS + value()?.parse::<u8>().ok().filter(|n| *n < 11).ok_or("--kinds: нужно число от 0 до 10")?,
            "--strobe" => {
                let v = value()?;
                s.strobe = Some(Strobe::named(&v).ok_or(format!("--strobe: нужно вроде fresh,chase,90,1.0,0.07, а не {v}"))?);
                s.parade = 1;
            }
            "--frames" => s.frames = num(value()?)? as u32,
            "--go" => s.go = num(value()?)?,
            "--turn" => s.turn = num(value()?)?,
            "--trail" => s.trail = true,
            "--fight" => s.fight = num(value()?)? as usize,
            "--swing" => {
                let v = value()?;
                s.swing = Some(v.split_once(':').and_then(|(n, t)| Some((n.parse().ok()?, t.parse().ok()?))).ok_or(format!("--swing: нужно вроде 0:0.11, а не {v}"))?);
            }
            "--busy" => {
                let v = value()?;
                let job = |n: &str| match n {
                    "reload" => Some(sim::Job::Reload),
                    "vault" => Some(sim::Job::Vault),
                    n => thing(&k, n.into()).ok().map(sim::Job::Use),
                };
                s.busy = Some(v.split_once(':').and_then(|(n, t)| Some((job(n)?, t.parse().ok()?))).ok_or(format!("--busy: нужно вроде reload:0.4, а не {v}"))?);
            }
            "--clip" => {
                let v = value()?;
                s.clip = Some(Clip::named(&v).ok_or(format!("--clip: нужно вроде 30:2.5, а не {v}"))?);
            }
            "--do" => {
                let v = value()?;
                s.clip.as_mut().and_then(|c| c.add(&v)).ok_or(format!("--do: нужно вроде 0.2:reload после --clip, а не {v}"))?;
            }
            "--loot" => s.stage.loot = true,
            "--gore" => s.gore = true,
            "--strip" => s.stage.strip = Some(num(value()?)?),
            "--plane" => s.stage.plane = Some(num(value()?)? as u8),
            "--wait" => s.settle = num(value()?)? as u32,
            "--guide" => {
                let v = value()?;
                s.guide = Some(Lesson::named(&v).ok_or(format!("--guide: нет подсказки {v}"))?);
            }
            "--help" => s.screen = Screen::Help,
            "--settings" => s.screen = Screen::Settings,
            "--menu" => {
                s.page = Some(match value()?.as_str() {
                    "home" => Page::Home,
                    "new" => Page::New,
                    "saves" => Page::Saves,
                    "help" => Page::Help,
                    "settings" => Page::Settings,
                    "net" => Page::Net,
                    "lobby" => Page::Lobby,
                    v => return Err(format!("--menu: home, new, saves, help, settings, net или lobby, а не {v}")),
                });
            }
            "--door" => {
                let code = "bold-river-table-nine-k7m4qx".parse()?;
                s.door = Some(match value()?.as_str() {
                    "opening" => Door::Opening,
                    "open" => Door::Open(code),
                    "lost" => Door::Lost(code),
                    v => Door::Broken(v.into()),
                });
            }
            "--sleep" => s.stage.sleep = true,
            "--end" => s.stage.end = true,
            "--crawl" => s.crawl = true,
            "--bare" => s.bare = true,
            _ => return Err(format!("неизвестный ключ {k}")),
        }
    }
    extra.into_iter().for_each(|(o, k)| quality.set(o, k));
    Ok(Args { seed, town, size, quality, touch, phone, notch, tab, more, shots, reel })
}

/// Страницы главного меню. За ними, если есть ещё снимки, начинается партия.
fn pages(mut commands: Commands, mut q: ResMut<Shots>, mut l: ResMut<crate::lobby::Lobby>, mut menu: ResMut<Menu>, mut next: ResMut<NextState<Phase>>, busy: Query<(), With<Screenshot>>, mut quit: MessageWriter<Quit>) {
    let Some(shot) = q.list.first().cloned() else {
        quit.write(Quit::Success);
        return;
    };
    let Some(page) = shot.page else {
        l.posed = shot.door;
        if l.posed.is_some() {
            crate::keeper::lock(&l.report).save = crate::keeper::Saved::At(save::now());
        }
        next.set(Phase::Loading);
        return;
    };
    menu.page = page;
    let n = q.wait.unwrap_or(0);
    if page == Page::Lobby && l.client.is_none() {
        menu.error = l.host(menu.setup).err();
    }
    l.posed = shot.door;
    if n == 60 && !crate::canvas::drawn() {
        return;
    }
    q.wait = Some(n + 1);
    // Первые кадры пустые: видеокарта ещё готовит рисование.
    if n == 60 {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(shot.path));
    } else if n > 62 && busy.is_empty() {
        q.list.remove(0);
        q.wait = None;
        l.leave();
    }
}

fn run(
    mut commands: Commands,
    mut q: ResMut<Shots>,
    mut s: ResMut<Session>,
    mut c: ResMut<Controls>,
    mut screen: ResMut<Screen>,
    (mut hud, mut guide, mut point, mut picked, mut focus, mut drag, mut bare): (ResMut<Hud>, ResMut<Guide>, ResMut<Point>, ResMut<Picked>, ResMut<Focus>, ResMut<crate::drag::Drag>, Query<&mut UiTransform, (Without<ChildOf>, Without<crate::canvas::Picture>)>),
    (chunks, afar, horizon, rays): (Res<Chunks>, Res<crate::afar::Afar>, Res<crate::horizon::Horizon>, Res<crate::trace::Rays>),
    mut eye: Single<&mut Camera, With<Eye>>,
    (busy, mut parade, mut moves, mut keys): (Query<(), With<Screenshot>>, ResMut<Parade>, ResMut<Moves>, ResMut<ButtonInput<KeyCode>>),
    mut quit: MessageWriter<Quit>,
    mut began: Local<Vec<std::time::Instant>>,
    (mut meter, mut clock, mut hold): (Meter, ResMut<TimeUpdateStrategy>, Local<(Hold, String)>),
) {
    let Some(shot) = q.list.first().cloned() else {
        info!("город: {}", chunks.report());
        quit.write(Quit::Success);
        return;
    };
    let Some(n) = q.wait else {
        s.stage(&Stage { loot: false, sky: shot.stage.sky.or(Some(sim::Sky::Clear)), ..shot.stage.clone() });
        if shot.clip.is_some() {
            s.calm();
        }
        // То, что дано сразу, новостью не считается, подобранное — считается.
        hud.reset(&s.now().me);
        if shot.stage.loot {
            s.stage(&Stage { loot: true, ..default() });
        }
        guide.pose(shot.guide);
        point.cell = shot.point.and_then(|i| s.find(i));
        drag.pose(shot.lift.and_then(|i| Some((s.find(i)?, i))), 4);
        (picked.0, focus.0) = (shot.pick.map(Pick::Task), shot.find);
        (parade.0, parade.1, moves.still) = (shot.parade, shot.strobe, shot.swing);
        let me = s.now().people[s.me()];
        info!("снимок {} с места {:?}, yaw {:.2}, pitch {:.2}", shot.path.display(), me.p, me.yaw, me.pitch);
        (c.yaw, c.pitch, c.light) = (me.yaw, me.pitch, shot.light);
        *screen = shot.screen;
        for mut t in &mut bare {
            t.scale = Vec2::splat(if shot.bare { 0.0 } else { 1.0 });
        }
        // Фонарик и сообщения появляются после шага партии.
        for _ in 0..shot.steps.max(1) {
            if shot.fight > 0 {
                s.brawl(shot.fight, 1.0 / 30.0, shot.light);
                continue;
            }
            let mut i = c.take(1.0);
            i.yaw = me.yaw;
            i.pitch = me.pitch;
            (i.crouch, i.crawl, i.attack) = (shot.crouch, shot.crawl, shot.attack);
            s.step(1.0 / 30.0, i);
        }
        s.busy(shot.busy);
        q.wait = Some(0);
        return;
    };
    if shot.look { keys.press(KeyCode::KeyQ) } else { keys.release(KeyCode::KeyQ) }
    // Чанки вокруг нового места ставятся в очередь на следующий кадр. Пока их нет, рисовать незачем.
    let ready = q.asked || chunks.settled() && rays.ready() && (shot.stage.film.is_none() || afar.ready() && horizon.ready());
    eye.is_active = ready;
    if !ready {
        q.wait = Some(0);
        return;
    }
    if shot.fight > 0 {
        let (yaw, pitch, ms) = s.brawl(shot.fight, 1.0 / 60.0, shot.light);
        (c.yaw, c.pitch) = (yaw, pitch);
        crate::measure::party(ms);
    }
    // Пока ждём движения, кадры идут, а партия стоит.
    let taken = 8 + shot.settle;
    if n == taken && !(crate::canvas::drawn() && rays.settled()) {
        return;
    }
    q.wait = Some(n + 1);
    if let Some(clip) = &shot.clip {
        *clock = TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(1.0 / clip.fps));
        if n < taken {
            return;
        }
        let k = n - taken;
        if k < clip.frames() {
            // Сначала снимок того, что уже нарисовано, потом ввод следующего кадра.
            if k > 0 {
                let t = moves.tool;
                let (y, x, z) = t.rotation.to_euler(EulerRot::YXZ);
                hold.1 += &format!("{:.4},{:.5},{:.5},{:.5},{:.4},{:.4},{:.4}\n", k as f32 / clip.fps, t.translation.x, t.translation.y, t.translation.z, x, y, z);
                if clip.every > 0 && k % clip.every == 0 {
                    let stem = shot.path.file_stem().unwrap_or_default().to_string_lossy();
                    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(shot.path.with_file_name(format!("{stem}-{k:03}.png"))));
                }
            }
            let (by, input) = hold.0.frame(clip, k);
            (c.yaw, c.pitch) = (c.yaw + by[0], c.pitch + by[1]);
            if let Some(i) = input {
                s.step(1.0 / 30.0, Input { yaw: c.yaw, pitch: c.pitch, ..i });
            }
        } else if busy.is_empty() {
            if let Err(e) = std::fs::write(shot.path.with_extension("csv"), std::mem::take(&mut hold.1)) {
                error!("таблица движений не записалась: {e}");
            }
            *clock = TimeUpdateStrategy::Automatic;
            q.list.remove(0);
            q.wait = None;
        }
        return;
    }
    if (taken + 3..=taken + 3 + shot.frames).contains(&n) {
        began.push(std::time::Instant::now());
        meter.note();
        if let (Some([x, y, z, yaw, pitch]), true) = (shot.stage.at, shot.go > 0.0 || shot.turn != 0.0) {
            // Путь считаем по кадрам, а не по часам: медленная и быстрая сборка пролетают одни и те же места.
            let way = shot.go * (began.len() - 1) as f32 / 60.0;
            let now = yaw + shot.turn * (began.len() - 1) as f32 / 60.0;
            c.yaw = now;
            s.stage(&Stage { at: Some([x - yaw.sin() * way, y, z - yaw.cos() * way, now, pitch]), ..default() });
        }
        if let Some(sky) = shot.front {
            let (k, half) = (began.len() as u32 - 1, shot.frames / 2);
            // Молния раз в секунду: у каждой свой разряд от начала до конца.
            let bolt = (sky == sim::Sky::Storm && k > half && (k - half) % 60 == 30).then_some(120.0);
            s.stage(&Stage { front: Some((sky, (k as f32 / (shot.frames as f32 * 0.75)).min(1.0))), bolt, ..default() });
        }
        if let Some(t) = shot.stage.film.filter(|_| shot.go > 0.0) {
            s.stage(&Stage { film: Some(t + shot.go * (began.len() - 1) as f32 / 60.0), ..default() });
        }
        if shot.trail {
            let stem = shot.path.file_stem().unwrap_or_default().to_string_lossy();
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(shot.path.with_file_name(format!("{stem}-{:03}.png", began.len() - 1))));
        }
    }
    if n == taken {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(shot.path));
        q.asked = true;
    } else if n > taken + 3 + shot.frames && busy.is_empty() {
        let mut ms: Vec<f32> = began.windows(2).map(|w| (w[1] - w[0]).as_secs_f32() * 1000.0).collect();
        began.clear();
        if !ms.is_empty() {
            ms.sort_by(f32::total_cmp);
            info!("кадр: середина {:.2} мс, худшие 5% от {:.2} мс, худший 1% от {:.2} мс", ms[ms.len() / 2], ms[ms.len() * 95 / 100], ms[ms.len() * 99 / 100]);
            info!("{}", meter.report(&eye));
        }
        q.list.remove(0);
        q.wait = None;
        q.asked = false;
    }
}

pub fn plugin(shots: Vec<Shot>) -> impl Fn(&mut App) {
    move |app| {
        if shots.iter().any(Shot::timed) {
            app.add_plugins(crate::measure::plugin);
        }
        if shots.iter().any(|s| s.fight > 0 || s.trail || s.front.is_some()) {
            // Кадр боя длится одну шестидесятую, как бы долго его ни рисовали: иначе сборки сравнивались бы на разных боях.
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_micros(16_667)));
        }
        if shots.iter().any(|s| s.gore) {
            app.insert_resource(crate::stains::Sample);
        }
        if !shots.is_empty() {
            app.insert_resource(Shots { list: shots.clone(), wait: None, asked: false }).add_systems(PostUpdate, ((crate::lobby::drive, pages).chain().run_if(in_state(Phase::Menu)), run.run_if(in_state(Phase::Play))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Result<Args, String> {
        parse(s.split_whitespace().map(String::from))
    }

    #[test]
    fn several_shots() {
        let a = args("--seed 3 --shot a.png --at 1,2,3,-1.5,0.2 --light --shot b.png --hour 23.5 --weather fog --body 3").unwrap();
        assert_eq!((a.seed, a.shots.len()), (Some(3), 2));
        assert_eq!(a.shots[0].stage.at, Some([1.0, 2.0, 3.0, -1.5, 0.2]));
        assert!(a.shots[0].light && !a.shots[1].light);
        assert_eq!((a.shots[1].stage.hour, a.shots[1].stage.sky), (Some(23.5), Some(sim::Sky::Fog)));
        let a = args("--size 1920x1080 --shot m.png --menu new --shot b.png --bag --point Bandage --state 36,80,15,90").unwrap();
        assert_eq!((a.size, a.shots[0].menu(), a.shots[1].menu()), ((1920, 1080), true, false));
        assert_eq!((a.shots[1].point, a.shots[1].stage.body_at), (Some(Item::Bandage), Some([36.0, 80.0, 15.0, 90.0])));
    }

    #[test]
    fn bad_keys_are_named() {
        assert!(args("--hour 5").is_err_and(|e| e.contains("--shot")));
        assert!(args("--shot a.png --at 1,2").is_err());
        assert!(args("--size 100").is_err() && args("--shot a.png --point Sword").is_err());
        assert!(args("--seed").is_err_and(|e| e.contains("--seed")));
    }
}
