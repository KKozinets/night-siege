//! Финальная сцена на экране: самолёт, толпа, пыль, свет, полосы кинокадра и имена. Что в каком кадре, считает `film`.
//! Секунды сцены ведёт сервер, поэтому у всех на экране одно и то же, а игра с сохранения продолжается с той же секунды.
use crate::{
    Phase,
    afar::{self, Afar},
    airfield::{Directed as Taken, Parked},
    roar::{self, Desk, Mix},
    film::{self, Frame, Place, Shot, dice, land},
    player::{Eye, camera},
    quality::Quality,
    session::{Person, Session, Walker},
    shot::Shots,
    ui::*,
    weather::Painted,
    plane::{self, Plane, Pose},
};
use bevy::{light::NotShadowCaster, prelude::*, render::view::ColorGrading};
use sim::{Breed, Item, Seat, Takeoff, span};
use std::f32::consts::{PI, TAU};
use world::World;

/// С этого номера идут зомби сцены: с настоящими они не путаются.
const EXTRA: u32 = 1 << 21;
/// Дымов над городом и клубов в каждом.
const FIRES: usize = 6;
const PUFFS: usize = 11;

/// То, что сцена просит у остальных: неба, чанков, фигур, музыки. Вне сцены всё пусто.
#[derive(Resource, Default)]
pub struct Film {
    pub on: bool,
    /// Секунда сцены и какой идёт план.
    pub t: f32,
    pub shot: Option<(Shot, f32)>,
    pub clock: Option<f32>,
    /// Чистое небо сцены вместо погоды партии.
    pub own_sky: bool,
    pub reach: Option<f32>,
    /// Сколько пыли светится в лучах: против солнца над полями её должно быть мало, иначе кадр белый и имён не прочесть.
    pub haze: f32,
    /// Вокруг каких мест строить город.
    pub foci: Vec<Vec3>,
    /// Где он подробный, когда даль стоит плитками, и на сколько метров вокруг. Готовятся эти места с начала сцены, а показаны
    /// только в тех планах, где камера рядом: в остальных там плитка, и кадр легче.
    pub stay: Vec<film::Spot>,
    pub cast: Option<Cast>,
}
/// Кого рисовать вместо людей и тел партии.
#[derive(Clone, Default)]
pub struct Cast {
    pub people: Vec<Person>,
    pub bodies: Vec<Walker>,
    /// На что смотрят те, кто тянет руки.
    pub face: Vec3,
}

/// Зомби сцены. Идёт к своей цели сам, шагами по 1/30 секунды от начала плана, поэтому повтор всегда одинаков.
#[derive(Clone, Copy)]
struct Extra {
    p: Vec3,
    yaw: f32,
    pace: f32,
    speed: f32,
    walk: f32,
    breed: Breed,
    /// Куда метит относительно цели.
    aim: Vec3,
    wait: f32,
    reach: bool,
    down: bool,
    /// Сбит: летит в сторону.
    push: Vec3,
}

struct Scene {
    place: Place,
    flight: Takeoff,
    /// Тот же самолёт, что стоял на стоянке.
    plane: Entity,
    motes: Vec<Entity>,
    looks: [Handle<StandardMaterial>; 3],
    sheet: Entity,
    crowd: Vec<Extra>,
    /// Для какого плана собрана толпа и до какой его секунды дошла.
    at: Option<(Shot, f32)>,
    /// Сколько зомби и клубов можно.
    many: usize,
    fires: Vec<Vec3>,
    /// Угол обзора до сцены.
    fov: f32,
    /// Глаза игрока в последний миг осады: первый план выходит из них.
    from: Transform,
    /// Глаза игрока далеко от самолёта: сцена начинается со склейки.
    cut: bool,
    /// Живые тела в этот миг: они и есть толпа первого плана.
    siege: Vec<Walker>,
    /// Полный набор графики: зарю в нём снимают с большей выдержкой, а пыль тусклее.
    rich: bool,
}
#[derive(Resource, Default)]
struct Stage(Option<Scene>);

/// Кадр сцены поставлен: камера, толпа и свет уже на местах.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Directed;

#[derive(Component)]
struct Mote;
/// Корень всего, что сцена пишет поверх кадра.
#[derive(Component)]
struct Sheet;
#[derive(Component, Clone, Copy, PartialEq)]
enum Part {
    Top,
    Bottom,
    Black,
    /// Подпись над домом.
    Home,
    Skip,
    /// Строка с именами: какая по счёту.
    Line(usize),
}

#[derive(Resource)]
struct Kit {
    puff: Handle<Mesh>,
    soft: Handle<Image>,
}
fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(Kit { puff: meshes.add(Rectangle::new(1.0, 1.0)), soft: images.add(crate::effects::puff()) });
}

/// Имена всех по номерам. Кто играет один, тот «Вы».
fn names(s: &Session) -> Vec<String> {
    let v = s.now();
    (0..v.people.len()).map(|k| if v.names.iter().all(|n| n.is_empty()) && v.people.len() == 1 { "Вы".into() } else { v.name(k) }).collect()
}

fn open(mut commands: Commands, s: Res<Session>, kit: Res<Kit>, parked: Query<Entity, With<Parked>>, f: Res<Fonts>, quality: Res<Quality>, mut mats: ResMut<Assets<StandardMaterial>>, mut stage: ResMut<Stage>, mut film: ResMut<Film>, mut afar: ResMut<Afar>, eye: Single<(&Transform, &Projection), With<Eye>>) {
    let Some(flight) = s.now().flight else { return };
    if stage.0.is_some() {
        return;
    }
    let rich = quality.rich();
    let place = Place::new(s.city(), s.now().clock);
    // Самолёт берём у партии: он трогается с места, где простоял осаду.
    let plane = parked.iter().next().unwrap_or_else(|| commands.spawn(Plane(pose(&place.fly(Shot::Wheel, 0.0), Shot::Wheel, 0.0))).id());
    commands.entity(plane).insert(Taken);
    // Пыль, копоть и дым над городом. Цвет им каждый кадр даёт заря.
    let looks = [0.16, 0.20, 0.34].map(|alpha| {
        mats.add(StandardMaterial { base_color: Color::linear_rgba(0.0, 0.0, 0.0, alpha), base_color_texture: Some(kit.soft.clone()), alpha_mode: AlphaMode::Blend, unlit: true, cull_mode: None, ..default() })
    });
    let many = if rich { 130 } else { 50 };
    let motes = (0..many * 2 + FIRES * PUFFS).map(|_| commands.spawn((Mote, Mesh3d(kit.puff.clone()), MeshMaterial3d(looks[0].clone()), Transform::default(), Visibility::Hidden, NotShadowCaster)).id()).collect();
    // Горит там, где дома: места одни и те же у всех.
    let city = s.city();
    let n = city.places.len() as i32;
    let fires = (0..200).map(|k| &city.places[(dice(k, 41) * n as f32) as usize % n as usize]).filter(|p| p.floors >= 2).map(|p| Vec3::new((p.r.x0 + p.r.x1) as f32 / 2.0, 0.0, (p.r.z0 + p.r.z1) as f32 / 2.0)).filter(|p| p.xz().distance(place.home.xz()) > 90.0).take(FIRES).map(|p| p.with_y(film::top(s.world(), p.x, p.z) - 1.0)).collect();
    let sheet = sheet(&mut commands, &f, &s, &place, &flight);
    let fov = if let Projection::Perspective(p) = eye.1 { p.fov } else { 1.2 };
    let from = place.fly(Shot::Wheel, 0.0).at;
    (afar.on, afar.coarse) = (quality.reach() < crate::chunks::VAST_FROM, !rich);
    film.on = true;
    film.t = flight.t;
    stage.0 = Some(Scene { place, flight, plane, motes, looks, sheet, crowd: vec![], at: None, many, fires, fov, rich, cut: eye.0.translation.distance(from) > 30.0, from: *eye.0, siege: s.now().bodies.iter().filter(|b| !b.dead).copied().collect() });
}

/// Полосы кинокадра, подписи и имена.
fn sheet(commands: &mut Commands, f: &Fonts, s: &Session, place: &Place, flight: &Takeoff) -> Entity {
    let v = s.now();
    let black = BackgroundColor(Color::BLACK);
    let bar = |part: Part| {
        let mut n = Node { position_type: PositionType::Absolute, left: px(0), width: percent(100), height: percent(0), ..default() };
        if part == Part::Top { n.top = px(0) } else { n.bottom = px(0) }
        (part, n, black)
    };
    commands
        .spawn((Sheet, Inset, full(), GlobalZIndex(6), BorderColor::all(Color::NONE), Pickable::IGNORE))
        .with_children(|p| {
            p.spawn((bar(Part::Top), Pickable::IGNORE));
            p.spawn((bar(Part::Bottom), Pickable::IGNORE));
            let low = |right: bool| Node { position_type: PositionType::Absolute, bottom: percent(17), left: if right { auto() } else { px(f.left()) }, right: if right { px(f.left()) } else { auto() }, ..column(4.0) };
            p.spawn((Part::Home, low(false))).with_children(|p| {
                if !place.name.is_empty() {
                    p.spawn((stencil(f, crate::session::capital(&place.name), f.pick(38.0, 34.0), 500, BONE.with_alpha(0.0)), shade()));
                }
                p.spawn((text(f, film::since(v.day), TEXT, BONE.with_alpha(0.0)), shade()));
            });
            p.spawn((Node { position_type: PositionType::Absolute, left: px(f.left()), top: percent(20), ..column(f.pick(10.0, 6.0)) }, Pickable::IGNORE)).with_children(|p| {
                let [away, left, dead] = film::roll(flight, &names(s));
                let mut k = 0;
                let mut line = |p: &mut ChildSpawnerCommands, big: bool, t: String| {
                    let e = if big { p.spawn((stencil(f, t, f.pick(46.0, 40.0), 500, BONE.with_alpha(0.0)), shade())).id() } else { p.spawn((text(f, t, TEXT, BONE.with_alpha(0.0)), shade(), Node { margin: UiRect::top(px(if k == 0 { 0.0 } else { 18.0 })), ..default() })).id() };
                    p.commands().entity(e).insert(Part::Line(k));
                    k += 1;
                };
                for (what, who) in [("Улетели", away), ("Остались в городе", left), ("Погибли", dead)] {
                    if who.is_empty() {
                        continue;
                    }
                    let what = if what == "Улетели" && who.len() == 1 { if who[0] == "Вы" { "Улетели одни" } else { "Улетел один человек" } } else if who.len() == 1 { if what == "Погибли" { "Погиб один человек" } else { "Остался в городе" } } else { what };
                    if what != "Улетели одни" {
                        line(p, false, what.into());
                        who.into_iter().for_each(|n| line(p, true, n));
                    } else {
                        line(p, true, "Вы улетели".into());
                    }
                }
                let lived = v.summary.as_ref().map_or(v.lived, |s| s.lived);
                line(p, false, format!("День {}. В городе вы продержались {}", v.day, span(lived)));
            });
            p.spawn((Part::Black, full(), BackgroundColor(Color::BLACK), Pickable::IGNORE));
            p.spawn((Part::Skip, Node { position_type: PositionType::Absolute, right: px(f.left()), bottom: percent(3.4), ..default() }, text(f, "", TEXT, DIM.with_alpha(0.0)), shade()));
        })
        .id()
}

fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Кто где стоит в начале плана.
fn gather(c: &Scene, w: &World, shot: Shot) -> Vec<Extra> {
    let p = &c.place;
    let many = c.many as i32;
    let salt = shot as u32 * 31 + p.seed as u32 % 1000;
    let r = |k: i32, n: u32| dice(k, n + salt);
    let on = |v: Vec3| v.with_y(land(w, v.x, v.z));
    let make = |k: i32, at: Vec3, aim: Vec3, pace: f32, wait: f32, reach: bool| {
        // Больше всего своих, из части, и свежих: они бегут быстрее всех.
        let breed = match (r(k, 1) * 100.0) as i32 {
            0..34 => Breed::Soldier,
            34..52 => Breed::Fresh,
            52..60 => Breed::Heavy,
            60..68 => Breed::Hurt,
            68..73 => Breed::Police,
            _ => Breed::Plain,
        };
        let pace = pace * match breed { Breed::Heavy => 0.72, Breed::Hurt => 0.55, Breed::Fresh => 1.25, _ => 0.85 + 0.3 * r(k, 2) };
        Extra { p: on(at), yaw: r(k, 3) * TAU, pace, speed: 0.0, walk: r(k, 4) * TAU, breed, aim, wait, reach, down: false, push: Vec3::ZERO }
    };
    let free = |e: &Extra| {
        let c = world::cell(e.p.into());
        (e.p.y - p.strip.from.y).abs() < 3.0 && !w.get([c[0], c[1], c[2]]).solid()
    };
    let start = p.fly(shot, 0.0);
    let body = start.place();
    match shot {
        Shot::Wheel => {
            // Те, кто был рядом, и немного тех, кто как раз подбегает: у клиента по сети дальних тел нет.
            let near = |v: Vec3| (v - start.at).with_y(0.0).length();
            let mut real: Vec<(f32, Extra)> = c
                .siege
                .iter()
                .filter(|b| near(b.p.into()) < 60.0)
                .map(|b| {
                    let k = b.id as i32;
                    let aim = Vec3::new((r(k, 7) * 2.0 - 1.0) * 3.6, 0.0, 1.5 + r(k, 8) * 5.5);
                    (near(b.p.into()), Extra { p: b.p.into(), yaw: b.yaw, speed: b.speed, walk: b.walk, breed: b.breed, ..make(k, b.p.into(), aim, 4.4, 0.0, true) })
                })
                .collect();
            real.sort_by(|a, b| a.0.total_cmp(&b.0));
            let have = real.len().min(c.many * 2);
            let more = (0..(many * 2 / 3 - have as i32).max(0)).map(|k| {
                let a = PI * 0.5 + (r(k, 5) - 0.5) * 2.6;
                let at = body.transform_point(Vec3::new(a.cos() * 1.3, 0.0, a.sin()) * (17.0 + r(k, 6) * 20.0));
                make(k + 4096, at, Vec3::new((r(k, 7) * 2.0 - 1.0) * 3.6, 0.0, 1.5 + r(k, 8) * 5.5), 4.4, r(k, 9) * 0.8, true)
            });
            real.into_iter().take(c.many * 2).map(|e| e.1).chain(more.filter(free)).collect()
        }
        Shot::Nose | Shot::Side | Shot::Wing => (0..many)
            .map(|k| {
                // Бегут за хвостом широкой рекой, в кадре «сбоку» ещё и вдоль всей полосы.
                let (near, deep) = match shot { Shot::Nose => (-34.0, 62.0), Shot::Side => (-105.0, 115.0), _ => (3.0, 32.0) };
                let back = near + r(k, 5) * deep;
                let wide = if shot == Shot::Side { 13.0 } else { p.strip.wide * 0.5 + 3.0 + 0.1 * back.abs() };
                let mut side = (r(k, 6) * 2.0 - 1.0) * wide;
                // Впереди самолёта свободно, но на пути стоят несколько самых быстрых.
                if back < 6.0 && side.abs() < 7.5 && !(k % 9 == 0 && back < -14.0) {
                    side = side.signum() * (7.5 + side.abs() * 0.6);
                }
                let at = body.transform_point(Vec3::new(side, 0.0, back));
                let aim = Vec3::new((r(k, 7) * 2.0 - 1.0) * 3.6, 0.0, 1.5 + r(k, 8) * 5.5);
                make(k, at, aim, if shot == Shot::Nose { 7.0 } else { 6.4 }, 0.0, true)
            })
            // Камера сбоку едет сквозь тех, кто бежит рядом с ней: таких в кадре не ставим.
            .filter(|e| shot != Shot::Side || (e.p - start.at).dot(p.strip.dir.cross(Vec3::Y)) * p.lens().signum() < p.lens().abs() - 5.0)
            .filter(free)
            .collect(),
        Shot::Fence => (0..many)
            .map(|k| {
                let (along, side) = if k % 3 == 0 { (p.strip.long - 5.0 + r(k, 5) * 9.0, (r(k, 6) * 2.0 - 1.0) * 9.0) } else { (p.strip.long - 22.0 - r(k, 5) * 60.0, (r(k, 6) * 2.0 - 1.0) * 13.0) };
                let side = if side.abs() < 2.6 && k % 3 != 0 { side + 4.0 * side.signum() } else { side };
                make(k, p.on(along, side, 0.0), p.on(p.strip.long + 6.0, side * 0.4, 0.0), if k % 3 == 0 { 0.9 } else { 4.6 }, 0.0, true)
            })
            .filter(free)
            .collect(),
        Shot::Left => (0..many)
            .map(|k| {
                let a = r(k, 5) * TAU;
                let far = 13.0 + r(k, 6) * 26.0;
                let k0 = p.strip.long / 150.0;
                let at = p.on(56.0 * k0 + 6.0 + a.cos() * far, a.sin() * far * 0.8, 0.0);
                make(k, at, p.on(56.0 * k0, 0.0, 0.0), 1.15, 0.6 + r(k, 7) * 1.4, false)
            })
            // За спиной камеры никого, чтобы никто не прошёл сквозь неё.
            .filter(|e| free(e) && (e.p - p.on(50.0 * p.strip.long / 150.0, 0.0, 0.0)).dot(p.strip.dir) > 0.0)
            .collect(),
        Shot::Yard => {
            let f = p.frame(shot, 0.0).eye;
            let look = f.forward().with_y(0.0).normalize_or(Vec3::X);
            let side = f.right().with_y(0.0).normalize_or(Vec3::Z);
            (0..9)
                .map(|k| make(k, f.translation + look * (4.5 + r(k, 5) * 9.0) + side * (r(k, 6) * 2.0 - 1.0) * 6.5, f.translation + look * 60.0 + side * 40.0, 1.0, 2.0 + r(k, 7) * 1.6, false))
                .filter(|e| free(e) && film::top(w, e.p.x, e.p.z) <= e.p.y + 0.1)
                .collect()
        }
        Shot::Names => (0..many)
            .map(|k| {
                let at = p.wall + Vec3::new(-p.out * (1.6 + r(k, 5).powi(2) * 15.0), 0.0, (r(k, 6) * 2.0 - 1.0) * 26.0);
                make(k, at, at.with_x(p.wall.x - p.out * 1.5), 0.7, 0.0, true)
            })
            .filter(|e| film::top(w, e.p.x, e.p.z) <= e.p.y + 0.1)
            .collect(),
        Shot::Door | Shot::Home | Shot::Wall => vec![],
    }
}

/// Толпа за один шаг.
fn march(c: &mut Scene, w: &World, shot: Shot, s: f32, dt: f32) {
    let fly = c.place.fly(shot, s);
    let body = fly.place();
    let back = body.compute_affine().inverse();
    let chase = matches!(shot, Shot::Wheel | Shot::Nose | Shot::Side | Shot::Wing);
    let spots: Vec<Vec3> = c.crowd.iter().map(|e| e.p).collect();
    for (k, e) in c.crowd.iter_mut().enumerate() {
        if e.down {
            e.p += e.push * dt;
            e.push *= (-4.0 * dt).exp();
            e.speed = 0.0;
            continue;
        }
        if s < e.wait {
            continue;
        }
        let to = if chase { body.transform_point(e.aim) } else { e.aim };
        let mut way = (to - e.p).with_y(0.0);
        let left = way.length();
        way = way.normalize_or_zero();
        // Не наступают друг на друга.
        for (j, q) in spots.iter().enumerate() {
            let d = (e.p - *q).with_y(0.0);
            let far = d.length();
            if j != k && far < 0.85 && far > 1e-3 {
                way += d / far * (0.85 - far) * 1.9;
            }
        }
        let want = if left < 0.7 { 0.0 } else { e.pace * (left / 1.6).min(1.0) };
        e.speed += (want - e.speed) * (1.0 - (-3.5 * dt).exp());
        if e.speed > 0.05 && way.length_squared() > 1e-4 {
            let d = way.normalize();
            e.yaw = film::turn(e.yaw, (-d.x).atan2(-d.z), 5.0 * dt);
            let next = e.p + d * e.speed * dt;
            let c = world::cell([next.x, e.p.y + 0.4, next.z]);
            if !world::inside(c) || w.get(c).pass() {
                e.p.x = next.x;
                e.p.z = next.z;
            } else {
                e.speed *= 0.5;
            }
            let y = land(w, e.p.x, e.p.z);
            if (y - e.p.y).abs() < 1.6 {
                e.p.y += (y - e.p.y) * (1.0 - (-12.0 * dt).exp());
            }
            e.walk += e.speed * dt * 3.2;
        } else if e.reach {
            let d = fly.at - e.p;
            e.yaw = film::turn(e.yaw, (-d.x).atan2(-d.z), 3.0 * dt);
        }
        if chase {
            let q = back.transform_point3(e.p);
            // Винт, колёса и нижнее крыло сбивают тех, кто впереди.
            let hit = fly.speed > 5.0 && q.x.abs() < 2.2 && (-4.2..0.6).contains(&q.z) || fly.speed > 9.0 && q.x.abs() < 7.0 && (0.4..2.6).contains(&q.z);
            if hit {
                e.down = true;
                e.push = body.rotation * Vec3::new(q.x.signum() * 3.5, 0.0, -fly.speed * 0.35);
            } else if q.x.abs() < 1.5 && (-plane::AHEAD..plane::BEHIND).contains(&q.z) {
                // В борт упираются.
                let out = body.rotation * Vec3::X * q.x.signum() * (1.5 - q.x.abs());
                e.p += out;
            }
        }
    }
}

/// Клуб: место, размер, чем он нарисован.
struct Puff {
    at: Vec3,
    size: f32,
    look: usize,
}
/// Пыль и копоть на секунде s плана. Каждый клуб — функция времени, ничего не копится.
fn dust(c: &Scene, shot: Shot, s: f32) -> Vec<Puff> {
    let mut out = vec![];
    let p = &c.place;
    let room = c.many * 2;
    // Поток от винта поднимает пыль и гонит её назад.
    if !matches!(shot, Shot::Left | Shot::Door | Shot::Home | Shot::Yard | Shot::Wall | Shot::Names) {
        let life = 2.6;
        let rate = room as f32 / life;
        for k in ((s - life) * rate).ceil() as i32..=(s * rate) as i32 {
            let born = k as f32 / rate;
            let age = s - born;
            if !(0.0..life).contains(&age) {
                continue;
            }
            let fly = p.fly(shot, born);
            let lift = fly.at.y - p.strip.from.y;
            if lift > 7.0 {
                continue;
            }
            let r = |n: u32| dice(k, n + shot as u32 * 7);
            let from = fly.place().transform_point(Vec3::new((r(1) * 2.0 - 1.0) * 2.8, 0.0, -1.0 + r(2) * 6.0)).with_y(p.strip.from.y + 0.2 + r(3) * 0.4);
            let back = -p.strip.dir * (5.0 + 5.0 * r(4)) + p.strip.dir.cross(Vec3::Y) * (r(5) * 2.0 - 1.0) * 3.2;
            // Воздух тормозит клуб.
            let gone = (1.0 - (-1.6 * age).exp()) / 1.6;
            let part = age / life;
            let grow = 0.7 + 3.4 * part.sqrt();
            let fade = (part * 7.0).min(1.0) * ((1.0 - part) * 1.8).min(1.0);
            out.push(Puff { at: from + back * gone + Vec3::Y * (0.5 + 1.1 * r(6)) * age, size: grow * fade * (0.8 + 0.5 * r(7)), look: 0 });
        }
        // Копоть из выхлопа, гуще всего на запуске.
        for k in 0..14 {
            let life = 1.1;
            let phase = (s / life + k as f32 / 14.0).fract();
            let born = s - phase * life;
            let fly = p.fly(shot, born);
            let from = fly.place().transform_point(Vec3::new(0.80, 1.34, -0.75));
            let size = (0.25 + 1.5 * phase) * (1.0 - phase) * (phase * 9.0).min(1.0) * if shot == Shot::Wheel { 1.5 } else { 0.9 };
            out.push(Puff { at: from - p.strip.dir * 7.0 * phase * life + Vec3::Y * phase * 0.7, size, look: 1 });
        }
    }
    // Дым над городом виден с высоты и из-за домов.
    if !matches!(shot, Shot::Wheel | Shot::Nose | Shot::Side | Shot::Wing | Shot::Yard) {
        for (i, f) in c.fires.iter().enumerate() {
            for k in 0..PUFFS {
                let part = ((k as f32 + dice(i as i32, 61)) / PUFFS as f32 + c.flight.t * 0.012).fract();
                let up = part * (46.0 + 26.0 * dice(i as i32, 62));
                let lean = Vec3::new(0.8, 0.0, 0.35) * part * part * 40.0;
                let wob = Vec3::new((k as f32 * 2.1).sin(), 0.0, (k as f32 * 1.3).cos()) * part * 4.0;
                out.push(Puff { at: *f + Vec3::Y * up + lean + wob, size: (5.0 + 26.0 * part) * (part * 10.0).min(1.0) * ((1.0 - part) * 3.0).min(1.0), look: 2 });
            }
        }
    }
    out
}

/// Самолёт партии в этом кадре. Пылит и дымит сцена сама, поэтому один и тот же кадр всегда одинаков.
fn pose(fly: &film::Fly, shot: Shot, now: f32) -> Pose {
    let ground = matches!(shot, Shot::Wheel | Shot::Nose | Shot::Side | Shot::Wing);
    let power = if shot == Shot::Wheel { 0.44 + 0.56 * step(0.8, 2.6, now) } else { 1.0 };
    // Дверь закрывают, когда насмотрелись на город.
    let door = if matches!(shot, Shot::Home | Shot::Yard | Shot::Wall | Shot::Names) { 0.0 } else { 1.0 };
    Pose { pitch: fly.pitch, roll: -fly.roll, cover: false, magneto: true, battery: true, power, warm: 1.0, lights: true, door, speed: fly.speed, elevator: if ground { -0.25 } else { 0.12 }, fumes: false, ..Pose::parked(fly.at, fly.yaw) }
}

/// Кадр сцены.
fn drive(
    s: Res<Session>,
    time: Res<Time>,
    shots: Option<Res<Shots>>,
    mut stage: ResMut<Stage>,
    mut film: ResMut<Film>,
    mut eye: Single<(&mut Transform, &mut Projection, &mut ColorGrading), With<Eye>>,
    (quality, mut desk): (Res<Quality>, ResMut<Desk>),
    mut planes: Query<&mut Plane>,
    mut places: Query<&mut Transform, Without<Eye>>,
    mut motes: Query<(&mut Visibility, &mut MeshMaterial3d<StandardMaterial>), With<Mote>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let Some(c) = &mut stage.0 else { return };
    let Some(f) = s.now().flight else { return };
    let dt = time.delta_secs();
    // Свои секунды идут ровно и понемногу сходятся с секундами сервера.
    let off = f.t - film.t - dt;
    film.t = if shots.is_some() || off.abs() > 0.4 { f.t } else { film.t + dt + off * (dt * 2.0).min(1.0) }.min(f.length() - 0.01);
    c.flight = Takeoff { t: film.t, ..f };
    let t = film.t;
    let (shot, now) = film::cue(&c.flight, t);
    let w = s.world();
    let Frame { plane: fly, eye: mut at, mut fov, clock, reach } = c.place.frame(shot, now);
    // Первый план не начинается со склейки: камера выходит из глаз игрока. Час и погода в нём ещё те, что в партии.
    let first = shot == Shot::Wheel;
    // Кто далеко от самолёта, к тому камера через весь город не летит: у него сцена открывается из темноты.
    let leave = if !c.cut { step(0.0, 1.5, t) } else { 1.0 };
    if first && leave < 1.0 {
        at = Transform { translation: c.from.translation.lerp(at.translation, leave) + Vec3::Y * (leave * PI).sin() * 0.9, rotation: c.from.rotation.slerp(at.rotation, leave), scale: Vec3::ONE };
        fov = c.fov + (fov - c.fov) * leave;
    }
    let clock = if first { s.now().clock } else { clock };
    film.own_sky = !first;
    (*eye.0, film.shot) = (at, Some((shot, now)));
    if let Projection::Perspective(p) = &mut *eye.1 {
        p.fov = fov;
    }
    // Под именами смеркается, чтобы они читались на светлом небе.
    eye.2.global.exposure = quality.exposure() + 0.12 + if first { 0.3 * leave } else if c.rich { 0.75 } else { 0.0 } - if shot == Shot::Names { 0.55 * step(0.0, 2.4, now) } else { 0.0 };
    // За стеной поля и холмы: где дальность позволяет, их видно до горизонта.
    let reach = if matches!(shot, Shot::Door | Shot::Home | Shot::Wall | Shot::Names) { reach.map(|r| r.max(quality.sight())) } else { reach };
    film.haze = match shot {
        Shot::Names => 0.16,
        Shot::Nose | Shot::Wing => 0.7,
        Shot::Door => 0.4,
        Shot::Wall => 0.6,
        _ => 1.0,
    };
    (film.clock, film.reach, film.foci) = (Some(clock), reach, c.place.foci(&c.flight, t));
    film.stay = c.place.stay(shot);

    // Толпа: новый план — новая расстановка, дальше шагами.
    let from = match c.at {
        Some((was, s)) if was == shot && s <= now + 1e-3 => s,
        _ => {
            c.crowd = gather(c, w, shot);
            0.0
        }
    };
    const STEP: f32 = 1.0 / 30.0;
    let mut s0 = from;
    while s0 + STEP <= now {
        march(c, w, shot, s0, STEP);
        s0 += STEP;
    }
    c.at = Some((shot, s0));

    film.cast = Some(cast(c, &s, shot, now, &fly));
    desk.mix = Some(mix(c, shot, now, &at, t));

    if let Ok(mut p) = planes.get_mut(c.plane) {
        p.0 = pose(&fly, shot, now);
    }

    // Заря красит пыль, ночью её почти не видно.
    let light = step(5.0, 6.2, clock).min(1.0 - step(20.3, 21.5, clock));
    for (k, (day, night)) in [([0.46, 0.33, 0.24], [0.16, 0.11, 0.09]), ([0.05, 0.045, 0.045], [0.02, 0.018, 0.018]), ([0.15, 0.13, 0.13], [0.07, 0.06, 0.065])].into_iter().enumerate() {
        if let Some(mut m) = mats.get_mut(&c.looks[k]) {
            let v = Vec3::from(night).lerp(Vec3::from(day), light);
            let v = v * if c.rich { 0.42 } else { 1.0 };
            let a = m.base_color.alpha();
            m.base_color = Color::linear_rgba(v.x, v.y, v.z, a);
        }
    }
    let mut puffs = dust(c, shot, now);
    puffs.truncate(c.motes.len());
    for (k, e) in c.motes.iter().enumerate() {
        let Ok((mut seen, mut look)) = motes.get_mut(*e) else { continue };
        let Some(p) = puffs.get(k) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        seen.set_if_neq(Visibility::Visible);
        if look.0 != c.looks[p.look] {
            look.0 = c.looks[p.look].clone();
        }
        if let Ok(mut t) = places.get_mut(*e) {
            *t = Transform::from_translation(p.at).with_rotation(at.rotation * Quat::from_rotation_z(dice(k as i32, 71) * TAU)).with_scale(Vec3::splat(p.size.max(0.001)));
        }
    }
}

/// Что слышно из камеры.
fn mix(c: &Scene, shot: Shot, now: f32, eye: &Transform, t: f32) -> Mix {
    let at = |s: f32| c.place.fly(shot, s).at + Vec3::Y * 2.0;
    let way = at(now) - eye.translation;
    let far = way.length().max(1.0);
    // Мотор набирает обороты у колеса и дальше работает во всю силу, после взлёта его прибирают.
    let rev = match shot {
        // Мотор уже прогрет, перед рывком ему дают полный газ.
        Shot::Wheel => 22.0 + 13.0 * step(0.8, 2.6, now),
        Shot::Nose | Shot::Side | Shot::Wing | Shot::Fence => 36.0,
        _ => 30.0,
    };
    // Приближается — выше, уходит — ниже.
    let speed = if matches!(shot, Shot::Wing | Shot::Door | Shot::Home | Shot::Wall) { 0.0 } else { (at(now + 0.05).distance(eye.translation) - at(now - 0.05).distance(eye.translation)) / 0.1 };
    let rev = rev * 343.0 / (343.0 + speed.clamp(-60.0, 60.0));
    let (engine, bright) = match shot {
        // В салоне и рядом с крылом мотор глухой: слышно музыку.
        Shot::Door => (0.24, 420.0),
        Shot::Home => (0.26, 900.0),
        Shot::Wall => (0.40, 1500.0),
        _ => ((9.0 / far).powf(0.85).min(1.0), (26_000.0 / far).clamp(500.0, 5200.0)),
    };
    let end = 1.0 - step(c.flight.length() - 3.5, c.flight.length() - 0.5, t);
    let crowd = match shot {
        Shot::Wheel => 0.55,
        Shot::Nose | Shot::Side => 0.8,
        Shot::Wing => 0.7 - 0.12 * now,
        Shot::Fence => 0.9,
        Shot::Left => 0.35 + 0.05 * now,
        Shot::Yard => 0.16,
        Shot::Names => 0.30,
        _ => 0.0,
    };
    let wind = match shot { Shot::Wing => 0.55, Shot::Door => 0.60, Shot::Home => 0.38, Shot::Wall => 0.42, Shot::Names => 0.22, Shot::Left => 0.18, _ => 0.1 };
    let start = step(0.0, 0.5, t);
    Mix { rev, engine: engine * end * start * if shot == Shot::Wheel { 0.75 } else { 1.0 }, bright, crowd: crowd * end * start, wind: wind * end, pan: (way / far).dot(*eye.right()) }
}

/// Кто в кадре: зомби сцены, убитые в осаде и люди этой партии.
fn cast(c: &Scene, s: &Session, shot: Shot, now: f32, fly: &film::Fly) -> Cast {
    let v = s.now();
    let mut bodies: Vec<Walker> = v.bodies.iter().filter(|b| b.dead).copied().collect();
    bodies.extend(c.crowd.iter().enumerate().map(|(k, e)| Walker { id: EXTRA + k as u32 + shot as u32 * 512, p: e.p.into(), yaw: e.yaw, hit: false, walk: e.walk, speed: e.speed, windup: 0.0, stun: 0.0, hunting: e.reach && !e.down, searching: false, dead: e.down, breed: e.breed, lame: false, asleep: false, hush: false }));
    let body = fly.place();
    let mut people = v.people.clone();
    people.iter_mut().for_each(|p| p.here = false);
    let aboard: Vec<usize> = (0..people.len()).filter(|k| c.flight.who[*k] == Seat::Aboard).collect();
    let mut show = |k: usize, at: Vec3, yaw: f32, crouch: bool, speed: f32, pitch: f32| {
        let was = v.people[k];
        let slack = matches!(was.weapon, Some(Item::Knife));
        people[k] = Person { p: at.into(), yaw, pitch, crouch, prone: false, moving: speed > 0.1, running: speed > 2.0, light: false, down: false, here: true, fallen: None, weapon: was.weapon.filter(|_| !slack && !crouch), swing: 0.0, thing: None, act: None, aim: false, draw: 0.0 };
    };
    // В двери двое смотрят назад. Один человек ведёт самолёт, и в двери пусто.
    let door = |n: usize| body.transform_point(Vec3::new(-0.45, plane::SILL, plane::DOOR.z + 0.42 - 0.80 * n as f32));
    match shot {
        Shot::Wheel => {
            // Каждый бежит к двери оттуда, где дрался, и запрыгивает. Первым — тот, кто ближе: он и поведёт.
            let start = c.place.fly(shot, 0.0).place();
            let to = start.transform_point(Vec3::new(-1.6, 0.0, plane::DOOR.z));
            let from = |k: usize| Vec3::from(v.people[k].p);
            let mut order = aboard.clone();
            order.sort_by(|a, b| from(*a).distance(to).total_cmp(&from(*b).distance(to)));
            for (n, &k) in order.iter().enumerate() {
                let d = to - from(k);
                let secs = (d.with_y(0.0).length() / 5.5).clamp(0.5, 1.8) + 0.35 * n as f32;
                if now < secs {
                    let at = from(k).lerp(to, now / secs);
                    show(k, at.with_y(land(s.world(), at.x, at.z).min(at.y.max(to.y) + 0.6)), (-d.x).atan2(-d.z), false, 4.0, 0.0);
                } else if n > 0 && n < 3 {
                    show(k, door(n - 1), fly.yaw + PI * 0.66, true, 0.0, 0.0);
                }
            }
            // Кто не успел, остаётся там, где был.
            for k in (0..v.people.len()).filter(|k| c.flight.who[*k] == Seat::Stayed) {
                show(k, from(k), v.people[k].yaw, v.people[k].crouch, 0.0, 0.0);
            }
        }
        Shot::Side | Shot::Wing | Shot::Nose | Shot::Door if aboard.len() > 1 => {
            let away = if shot == Shot::Door { PI * 0.5 } else { PI * 0.66 };
            for (n, &k) in aboard.iter().skip(1).take(2).enumerate() {
                show(k, door(n), fly.yaw + away + 0.1 * n as f32, true, 0.0, 0.0);
            }
        }
        Shot::Left => {
            for (n, k) in (0..v.people.len()).filter(|k| c.flight.who[*k] == Seat::Stayed).enumerate() {
                let at = c.place.on(56.0 * c.place.strip.long / 150.0, n as f32 * 1.7, 0.0);
                let d = fly.at - at;
                show(k, at, (-d.x).atan2(-d.z), false, 0.0, 0.22);
            }
        }
        _ => {}
    }
    Cast { people, bodies, face: if shot == Shot::Left { c.place.on(56.0 * c.place.strip.long / 150.0, 0.0, 1.6) } else { fly.at + Vec3::Y * 2.0 } }
}

/// Полосы, затемнения, имена, просьба пропустить.
fn write(s: Res<Session>, stage: Res<Stage>, film: Res<Film>, f: Res<Fonts>, screen: Res<Screen>, mut parts: Query<(&Part, Option<&mut Node>, Option<&mut BackgroundColor>, Option<&mut Text>, Option<&Children>, Entity)>, mut roots: Query<(Entity, &mut UiTransform), (Without<ChildOf>, Without<crate::canvas::Picture>, Without<crate::canvas::Curtain>)>, mut colors: Query<(&mut TextColor, &mut TextShadow)>, mut hidden: Local<bool>) {
    let Some(c) = &stage.0 else { return };
    let v = s.now();
    let end = v.summary.is_some();
    // Поверх сцены только её собственные надписи. Пауза и итог видны как обычно.
    let hide = !end && screen.bare();
    if hide || *hidden {
        for (e, mut t) in &mut roots {
            let own = e == c.sheet;
            t.scale = Vec2::splat(if own == hide { 1.0 } else { f32::from(!own && !hide) });
        }
    }
    *hidden = hide;
    let t = film.t;
    let all = c.flight.length();
    let (shot, now) = film.shot.unwrap_or((Shot::Wheel, 0.0));
    let since = |a: Shot| t - film::start(&c.flight, a);
    let fade = step(all - 2.2, all - 0.5, t);
    let voted = (0..v.people.len()).filter(|k| c.flight.voted(*k)).count();
    let many = v.people.iter().filter(|p| p.here).count();
    // Надпись гаснет вместе со своей тенью.
    let mut ink = |e: Entity, a: f32| {
        if let Ok((mut c, mut s)) = colors.get_mut(e) {
            c.0.set_alpha(a);
            s.color.set_alpha(0.75 * a);
        }
    };
    for (p, node, back, text, kids, me) in &mut parts {
        match p {
            // Кадр 2,2 к 1 на экране 16 на 9.
            Part::Top | Part::Bottom => {
                if let Some(mut n) = node {
                    n.height = percent(9.5 * step(0.0, 1.4, t));
                }
            }
            Part::Black => {
                if let Some(mut b) = back {
                    let open = if c.cut { 1.0 - step(0.15, 1.1, t) } else { 0.0 };
                    let cut = film::start(&c.flight, Shot::Nose);
                    let dip = if c.place.gap { step(cut - 0.55, cut - 0.05, t) * (1.0 - step(cut + 0.1, cut + 0.75, t)) } else { 0.0 };
                    b.0 = Color::BLACK.with_alpha(fade.max(open).max(dip));
                }
            }
            Part::Home => {
                let a = if shot == Shot::Home { step(0.8, 1.8, now) * (1.0 - step(6.0, 7.2, now)) } else { 0.0 };
                kids.into_iter().flatten().for_each(|k| ink(*k, a));
            }
            Part::Line(k) => {
                let from = 1.2 + 0.45 * *k as f32;
                ink(me, step(from, from + 1.0, since(Shot::Names)));
            }
            Part::Skip => {
                let a = c.flight.skip.get(s.me()).copied().unwrap_or(0.0);
                let asked = c.flight.voted(s.me());
                let show = if asked || a > 0.0 || voted > 0 { 1.0 } else { step(1.5, 2.2, t) * (1.0 - step(6.0, 7.0, t)) };
                if let Some(mut tx) = text {
                    let how = if f.touch { "Держите палец, чтобы пропустить" } else { "Держите E, чтобы пропустить" };
                    let line = if asked && voted < many { format!("Ждём остальных: {voted} из {many}") } else if voted > 0 && !asked { format!("{how}. Уже просят: {voted} из {many}") } else { how.into() };
                    if tx.0 != line {
                        tx.0 = line;
                    }
                }
                ink(me, show * (1.0 - fade));
            }
        }
    }
}

/// Партия ушла с экрана: всё, что сцена поставила, убрать, обзор вернуть.
fn close(mut commands: Commands, mut stage: ResMut<Stage>, mut film: ResMut<Film>, mut afar: ResMut<Afar>, tiles: Query<Entity, With<afar::Tile>>, mut eye: Single<(&mut Projection, &mut ColorGrading), With<Eye>>, (quality, mut desk): (Res<Quality>, ResMut<Desk>), mut roots: Query<&mut UiTransform, (Without<ChildOf>, Without<crate::canvas::Picture>)>) {
    let Some(c) = stage.0.take() else { return };
    c.motes.into_iter().chain([c.sheet]).for_each(|e| commands.entity(e).despawn());
    afar::clear(&mut commands, &mut afar, &tiles);
    if let Projection::Perspective(p) = &mut *eye.0 {
        p.fov = c.fov;
    }
    eye.1.global.exposure = quality.exposure() + 0.12;
    roots.iter_mut().for_each(|mut t| t.scale = Vec2::ONE);
    *film = Film::default();
    desk.mix = None;
}

/// Показ сцены разработчику: партия без сервера, см. ключ `--finale`.
#[derive(Resource)]
pub struct Reel {
    /// С какой секунды.
    pub from: f32,
}
fn reel(r: Res<Reel>, mut s: ResMut<Session>, keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut began: Local<bool>) {
    if !*began {
        *began = true;
        s.stage(&crate::session::Stage { film: Some(r.from), ..default() });
        return;
    }
    s.step(time.delta_secs(), sim::Input { hold: keys.pressed(KeyCode::KeyE), ..default() });
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Film>()
        .init_resource::<Stage>()
        .add_plugins((afar::plugin, roar::plugin))
        .add_systems(Startup, setup)
        .add_systems(Update, reel.before(camera).run_if(in_state(Phase::Play).and_then(resource_exists::<Reel>)))
        .add_systems(Update, (open, drive, write).chain().in_set(Directed).after(camera).before(Painted).run_if(in_state(Phase::Play)))
        .add_systems(OnExit(Phase::Play), close);
}
