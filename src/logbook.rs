//! Журнал игры и память о падении. Окна с журналом у игры нет, поэтому всё пишется в файлы рядом с сохранениями.
use lang::t;
use crate::menu::Menu;
use bevy::{
    log::{BoxedLayer, tracing_subscriber::fmt},
    prelude::*,
};
use std::{fs, path::PathBuf, sync::Mutex};

/// Длиннее на странице меню не поместится.
const SHORT: usize = 160;

fn at(name: &str) -> PathBuf {
    save::home().join(name)
}

/// Журнал этого запуска в файл. Прошлый остаётся рядом: упавшую игру обычно сразу запускают снова.
pub fn layer(_: &mut App) -> Option<BoxedLayer> {
    fs::create_dir_all(save::home()).ok()?;
    _ = fs::rename(at("game.log"), at("game-old.log"));
    let file = fs::File::create(at("game.log")).ok()?;
    Some(Box::new(fmt::layer().with_ansi(false).with_writer(Mutex::new(file))))
}

/// Падение записывается: что случилось и где в коде.
pub fn watch() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        _ = fs::create_dir_all(save::home()).and_then(|()| fs::write(at("crash.txt"), p.to_string()));
        usual(p);
    }));
}

/// Первая строка о падении: место и сразу за ним причина.
fn brief(s: &str) -> String {
    let line = s.lines().map(|l| l.trim().trim_start_matches("panicked at ")).filter(|l| !l.is_empty()).take(2).collect::<Vec<_>>().join(" ");
    if line.chars().count() > SHORT { line.chars().take(SHORT).chain(['…']).collect() } else { line }
}

/// Сказать о прошлом падении один раз. Запись остаётся в папке: её можно прислать.
fn tell(mut menu: ResMut<Menu>) {
    let Ok(s) = fs::read_to_string(at("crash.txt")) else { return };
    _ = fs::rename(at("crash.txt"), at("crash-old.txt"));
    let near = if cfg!(target_os = "android") { String::new() } else { ". ".to_string() + &t!("menu.crash_log", path = at("crash-old.txt").display()) };
    let was = menu.warning.take().map(|w| w + "\n").unwrap_or_default();
    menu.warning = Some(was + &t!("menu.fell", why = brief(&s)) + &near);
}

pub fn plugin(app: &mut App) {
    app.add_systems(PostStartup, tell.after(crate::canvas::recover));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_fits_the_menu() {
        assert_eq!(brief("panicked at src/hud.rs:10:5:\nindex out of bounds\nещё"), "src/hud.rs:10:5: index out of bounds");
        assert_eq!(brief(&"а".repeat(500)).chars().count(), SHORT + 1);
    }
}
