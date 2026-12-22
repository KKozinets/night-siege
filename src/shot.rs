//! Проверочный запуск из командной строки: снять кадры с заданных мест и выйти.
//!
//! `--seed 1` — номер города. Каждый `--shot путь.png` начинает новый кадр, следующие за ним ключи относятся к нему:
//! `--at x,y,z,yaw,pitch` (место ног, углы в радианах), `--hour 23.5`, `--light`, `--crouch`, `--body 3` (тела в стольких блоках
//! впереди), `--kit` (вещи, раны, записки), `--drops` (все вещи на земле), `--traps` (ловушки и огонь),
//! `--planks` (заколотить окна вокруг), `--hold Rifle` (что в руках), `--attack` (держать кнопку удара все `--steps`), `--crawl`, `--sleep`, `--end`,
//! `--pause`, `--journal`, `--bag`, `--steps 90` (шагов партии перед снимком), `--bare` (без интерфейса).
use crate::{
    Phase, Quit,
    chunks::Chunks,
    input::Controls,
    player::Eye,
    session::{Session, Stage},
    ui::Screen,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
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
}

/// Очередь снимков. Пока она есть, партия стоит, а мышь не захватывается.
#[derive(Resource)]
pub struct Shots {
    list: Vec<Shot>,
    /// Кадров с начала текущего снимка, None — ещё не расставлен.
    wait: Option<u32>,
    asked: bool,
}

pub struct Args {
    pub seed: Option<u64>,
    pub shots: Vec<Shot>,
}

/// Разбор командной строки. Ошибка — текст для человека.
pub fn parse(args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut a = args.peekable();
    let (mut seed, mut shots) = (None, Vec::<Shot>::new());
    while let Some(k) = a.next() {
        let mut value = || a.next().ok_or(format!("{k}: нужно значение"));
        let num = |v: String| v.parse::<f32>().map_err(|_| format!("{k}: не число: {v}"));
        match k.as_str() {
            "--seed" => {
                let v = value()?;
                seed = Some(v.parse().map_err(|_| format!("--seed: не число: {v}"))?);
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
            "--body" => s.stage.body = Some(num(value()?)?),
            "--steps" => s.steps = num(value()?)? as u32,
            "--kit" => s.stage.kit = true,
            "--light" => s.light = true,
            "--crouch" => s.crouch = true,
            "--attack" => s.attack = true,
            "--pause" => s.screen = Screen::Pause,
            "--journal" => s.screen = Screen::Journal,
            "--bag" => s.screen = Screen::Bag,
            "--drops" => s.stage.drops = true,
            "--traps" => s.stage.traps = true,
            "--planks" => s.stage.planks = true,
            "--hold" => {
                let v = value()?;
                s.stage.hold = Some(sim::ALL_ITEMS.into_iter().find(|i| format!("{i:?}") == v).ok_or(format!("--hold: нет предмета {v}"))?);
            }
            "--sleep" => s.stage.sleep = true,
            "--end" => s.stage.end = true,
            "--crawl" => s.crawl = true,
            "--bare" => s.bare = true,
            _ => return Err(format!("неизвестный ключ {k}")),
        }
    }
    Ok(Args { seed, shots })
}

fn run(
    mut commands: Commands,
    mut q: ResMut<Shots>,
    mut s: ResMut<Session>,
    mut c: ResMut<Controls>,
    mut screen: ResMut<Screen>,
    mut ui: Query<&mut Node, Without<ChildOf>>,
    chunks: Res<Chunks>,
    mut eye: Single<&mut Camera, With<Eye>>,
    busy: Query<(), With<Screenshot>>,
    mut quit: MessageWriter<Quit>,
) {
    let Some(shot) = q.list.first().cloned() else {
        info!("город: {}", chunks.report());
        quit.write(Quit::Success);
        return;
    };
    let Some(n) = q.wait else {
        s.stage(&shot.stage);
        let me = s.now().people[s.me()];
        info!("снимок {} с места {:?}, yaw {:.2}, pitch {:.2}", shot.path.display(), me.p, me.yaw, me.pitch);
        (c.yaw, c.pitch, c.light) = (me.yaw, me.pitch, shot.light);
        *screen = shot.screen;
        for mut n in &mut ui {
            n.display = if shot.bare { Display::None } else { Display::Flex };
        }
        // Фонарик и сообщения появляются после шага партии.
        for _ in 0..shot.steps.max(1) {
            let mut i = c.take();
            i.yaw = me.yaw;
            i.pitch = me.pitch;
            (i.crouch, i.crawl, i.attack) = (shot.crouch, shot.crawl, shot.attack);
            s.step(1.0 / 30.0, i);
        }
        q.wait = Some(0);
        return;
    };
    // Чанки вокруг нового места ставятся в очередь на следующий кадр. Пока их нет, рисовать незачем.
    let ready = q.asked || chunks.settled();
    eye.is_active = ready;
    if !ready {
        q.wait = Some(0);
        return;
    }
    q.wait = Some(n + 1);
    if n == 8 {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(shot.path));
        q.asked = true;
    } else if n > 10 && busy.is_empty() {
        q.list.remove(0);
        q.wait = None;
        q.asked = false;
    }
}

pub fn plugin(shots: Vec<Shot>) -> impl Fn(&mut App) {
    move |app| {
        if !shots.is_empty() {
            app.insert_resource(Shots { list: shots.clone(), wait: None, asked: false }).add_systems(PostUpdate, run.run_if(in_state(Phase::Play)));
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
        let a = args("--seed 3 --shot a.png --at 1,2,3,-1.5,0.2 --light --shot b.png --hour 23.5 --body 3").unwrap();
        assert_eq!((a.seed, a.shots.len()), (Some(3), 2));
        assert_eq!(a.shots[0].stage.at, Some([1.0, 2.0, 3.0, -1.5, 0.2]));
        assert!(a.shots[0].light && !a.shots[1].light);
        assert_eq!(a.shots[1].stage.hour, Some(23.5));
    }

    #[test]
    fn bad_keys_are_named() {
        assert!(args("--hour 5").is_err_and(|e| e.contains("--shot")));
        assert!(args("--shot a.png --at 1,2").is_err());
        assert!(args("--seed").is_err_and(|e| e.contains("--seed")));
    }
}
