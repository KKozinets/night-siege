//! Журнал игры и память о падении. Окна с журналом у игры нет, поэтому всё пишется в файлы рядом с сохранениями.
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
        // Первая ошибка — причина, следующие в других потоках — её последствия. Поэтому они дописываются, а не заменяют её.
        static ALL: Mutex<String> = Mutex::new(String::new());
        {
            let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
            *all += &format!("{p}\n\n");
            _ = fs::create_dir_all(save::home()).and_then(|()| fs::write(at("crash.txt"), all.as_str()));
        }
        usual(p);
        #[cfg(windows)]
        explain(&p.to_string());
    }));
}

/// Что сказать о падении: игра, упавшая до меню, иначе просто не открывается, и непонятно почему.
#[cfg(any(windows, test))]
fn sorry(s: &str) -> String {
    let near = format!("Запись: {}", at("crash.txt").display());
    if s.contains("Unable to find a GPU") {
        return format!("Игре нужна видеокарта с DirectX 12 или Vulkan, а Windows её не показывает. Обновите драйвер видеокарты и запустите игру снова.\r\n\r\n{near}");
    }
    format!("Игра закрылась из-за ошибки: {}\r\n\r\nПришлите запись автору. {near}", brief(s))
}
/// Открывает объяснение в Блокноте: движок к этому времени уже ничего не нарисует. Один раз, хотя падать могут несколько потоков.
#[cfg(windows)]
fn explain(s: &str) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Ordering::Relaxed) && fs::write(at("closed.txt"), sorry(s)).is_ok() {
        _ = std::process::Command::new("notepad.exe").arg(at("closed.txt")).spawn();
    }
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
    let near = if cfg!(target_os = "android") { String::new() } else { format!(". Запись: {}", at("crash-old.txt").display()) };
    let was = menu.warning.take().map(|w| w + "\n").unwrap_or_default();
    menu.warning = Some(format!("{was}В прошлый раз игра упала: {}{near}", brief(&s)));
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
        assert!(sorry("Unable to find a GPU! Make sure").starts_with("Игре нужна видеокарта"));
        assert!(sorry("panicked at src/hud.rs:10:5:\nindex out of bounds").contains("src/hud.rs:10:5: index out of bounds\r\n"));
        assert_eq!(brief(&"а".repeat(500)).chars().count(), SHORT + 1);
    }
}
