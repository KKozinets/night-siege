//! Настройки графики: список для экрана настроек, готовые наборы, файл и применение к камере и окну.
//!
//! Экрану настроек хватает этого:
//! ```ignore
//! for o in Opt::ALL { o.name(); o.values(); quality.get(o); }   // строка, варианты, номер выбранного
//! quality.set(o, k);                                            // или quality.shift(o, 1): следующий вариант, без перехода через край
//! ```
//! Изменение видно со следующего кадра, в файл оно попадает само. Выбор набора меняет остальные строки до `Opt::ANTIALIAS`,
//! правка любой из них превращает набор в «Свой».
use crate::{player::Eye, shot::Shots};
use bevy::{
    anti_alias::{smaa::Smaa, taa::TemporalAntiAliasing},
    core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass},
    light::VolumetricFog,
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel as Ssao},
    prelude::*,
    render::view::ColorGrading,
    window::{MonitorSelection, PresentMode, WindowMode},
};
use std::path::PathBuf;

/// Строка настроек графики.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Opt {
    /// Готовый набор.
    Preset,
    View,
    Shadows,
    Corners,
    Rays,
    Grass,
    Textures,
    Edges,
    // Дальше то, что от набора не зависит.
    Fov,
    Bright,
    Window,
    Sync,
}
const N: usize = Opt::Sync as usize + 1;
/// Строк в наборе, вместе с самим набором.
const SET: usize = Opt::Edges as usize + 1;
/// Номер варианта «Свой» у набора.
const OWN: usize = 4;

impl Opt {
    /// Все строки в том порядке, в каком их показывать.
    pub const ALL: [Opt; N] = {
        use Opt::*;
        [Preset, View, Shadows, Corners, Rays, Grass, Textures, Edges, Fov, Bright, Window, Sync]
    };
    /// Название строки.
    pub fn name(self) -> &'static str {
        match self {
            Opt::Preset => "Качество",
            Opt::View => "Дальность видимости",
            Opt::Shadows => "Тени",
            Opt::Corners => "Затенение углов",
            Opt::Rays => "Лучи света",
            Opt::Grass => "Трава",
            Opt::Textures => "Текстуры",
            Opt::Edges => "Сглаживание",
            Opt::Fov => "Угол обзора",
            Opt::Bright => "Яркость",
            Opt::Window => "Окно",
            Opt::Sync => "Вертикальная синхронизация",
        }
    }
    /// Варианты по порядку.
    pub fn values(self) -> &'static [&'static str] {
        match self {
            Opt::Preset => &["Низкое", "Среднее", "Высокое", "Предельное", "Своё"],
            Opt::View => &["160 м", "224 м", "288 м", "352 м"],
            Opt::Shadows => &["Нет", "Грубые", "Чёткие", "Подробные"],
            Opt::Corners => &["Нет", "Среднее", "Сильное"],
            Opt::Rays => &["Нет", "Есть"],
            Opt::Grass => &["Нет", "Рядом", "Далеко"],
            Opt::Textures => &["Обычные", "Подробные"],
            Opt::Edges => &["Нет", "Быстрое", "Плавное"],
            Opt::Fov => &["60°", "65°", "70°", "75°", "80°", "85°"],
            Opt::Bright => &["Темнее", "Чуть темнее", "Обычная", "Чуть светлее", "Светлее"],
            Opt::Window => &["Обычное", "Весь экран"],
            Opt::Sync => &["Нет", "Есть"],
        }
    }
    /// Что стоит знать при выборе. Пусто — название говорит само.
    pub fn about(self) -> &'static str {
        match self {
            Opt::Textures => "Сменятся в следующей партии.",
            Opt::Sync => "Без неё кадров больше, но картинка рвётся при повороте.",
            _ => "",
        }
    }
    /// Имя в файле.
    fn key(self) -> &'static str {
        ["preset", "view", "shadows", "corners", "rays", "grass", "textures", "edges", "fov", "bright", "window", "sync"][self as usize]
    }
}

/// Наборы: дальность, тени, углы, лучи, трава, текстуры, сглаживание.
const PRESETS: [[usize; SET - 1]; OWN] = [
    [0, 1, 0, 0, 0, 0, 0],
    [1, 2, 1, 0, 1, 0, 1],
    [2, 2, 2, 1, 2, 1, 1],
    [3, 3, 2, 1, 2, 1, 1],
];

/// Выбранные варианты, по номеру строки.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Quality([usize; N]);

impl Default for Quality {
    fn default() -> Self {
        // Телефон начинает с самого лёгкого набора.
        Quality::preset(if cfg!(target_os = "android") { 0 } else { 2 })
    }
}

impl Quality {
    /// Набор по номеру, остальное по умолчанию.
    pub fn preset(k: usize) -> Self {
        let mut q = Quality([2, 0, 0, 0, 0, 0, 0, 0, 2, 2, 0, 1]);
        q.set(Opt::Preset, k);
        q
    }
    pub fn get(&self, o: Opt) -> usize {
        self.0[o as usize]
    }
    pub fn set(&mut self, o: Opt, k: usize) {
        self.0[o as usize] = k.min(o.values().len() - 1);
        if o == Opt::Preset {
            if let Some(p) = PRESETS.get(k) {
                self.0[1..SET].copy_from_slice(p);
            }
        } else if (o as usize) < SET {
            self.0[0] = PRESETS.iter().position(|p| self.0[1..SET] == *p).unwrap_or(OWN);
        }
    }
    /// На вариант дальше или ближе, у края остаётся на месте. «Своё» набором не выбирают.
    pub fn shift(&mut self, o: Opt, by: i32) {
        let last = if o == Opt::Preset { OWN } else { o.values().len() } as i32 - 1;
        self.set(o, (self.get(o) as i32 + by).clamp(0, last) as usize);
    }

    /// Дальность прорисовки в чанках.
    pub fn reach(&self) -> i32 {
        [5, 7, 9, 11][self.get(Opt::View)]
    }
    /// Карта теней солнца, точек, и до какого расстояния тени есть. None — теней нет.
    pub fn shadows(&self) -> Option<(usize, f32)> {
        [None, Some((1024, 60.0)), Some((2048, 120.0)), Some((4096, 200.0))][self.get(Opt::Shadows)]
    }
    pub fn rays(&self) -> bool {
        self.get(Opt::Rays) == 1
    }
    /// На сколько чанков вокруг растёт трава. None — нигде.
    pub fn grass(&self) -> Option<i32> {
        [None, Some(1), Some(3)][self.get(Opt::Grass)]
    }
    /// Сторона слоя текстуры, точек.
    pub fn texels(&self) -> usize {
        [256, 512][self.get(Opt::Textures)]
    }
    /// Угол обзора по высоте, радианы.
    pub fn fov(&self) -> f32 {
        (60.0 + 5.0 * self.get(Opt::Fov) as f32).to_radians()
    }
    /// Поправка яркости в ступенях экспозиции.
    fn exposure(&self) -> f32 {
        (self.get(Opt::Bright) as f32 - 2.0) * 0.45
    }

    fn text(&self) -> String {
        Opt::ALL.iter().map(|o| format!("{} {}\n", o.key(), self.get(*o))).collect()
    }
    /// Чужие и испорченные строки пропускаем: останется значение по умолчанию.
    fn parse(s: &str) -> Self {
        let mut q = Quality::default();
        for (k, v) in s.lines().filter_map(|l| l.trim().split_once(' ')) {
            if let (Some(o), Ok(v)) = (Opt::ALL.iter().find(|o| o.key() == k), v.trim().parse()) {
                q.set(*o, v);
            }
        }
        q
    }
}

fn path() -> PathBuf {
    save::home().join("graphics.txt")
}

fn load(mut q: ResMut<Quality>) {
    if let Ok(s) = std::fs::read_to_string(path()) {
        *q = Quality::parse(&s);
    }
}
fn store(q: Res<Quality>) {
    if q.is_changed() && !q.is_added() {
        let p = path();
        let done = p.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&p, q.text()));
        if let Err(e) = done {
            warn!("настройки графики не сохранились: {e}");
        }
    }
}

/// Камера получает эффекты по настройкам.
fn camera(mut commands: Commands, q: Res<Quality>, eye: Single<(Entity, Ref<Eye>, &mut Projection, &mut ColorGrading)>) {
    let (e, new, mut lens, mut grade) = eye.into_inner();
    if !q.is_changed() && !new.is_added() {
        return;
    }
    if let Projection::Perspective(p) = &mut *lens {
        p.fov = q.fov();
    }
    grade.global.exposure = q.exposure() + 0.12;
    grade.global.post_saturation = 1.04;
    // Больше контраста — и ночью с фонариком тени становятся сплошь чёрными.
    (grade.midtones.contrast, grade.highlights.contrast) = (1.02, 1.03);
    let mut e = commands.entity(e);
    e.insert(Msaa::Off).remove::<(Smaa, TemporalAntiAliasing, ScreenSpaceAmbientOcclusion, VolumetricFog, DepthPrepass, NormalPrepass, MotionVectorPrepass)>();
    match q.get(Opt::Edges) {
        1 => drop(e.insert(Smaa::default())),
        2 => drop(e.insert(TemporalAntiAliasing::default())),
        _ => {}
    }
    if q.get(Opt::Corners) > 0 {
        let quality_level = if q.get(Opt::Corners) == 1 { Ssao::Medium } else { Ssao::High };
        e.insert(ScreenSpaceAmbientOcclusion { quality_level, ..default() });
    }
    if q.rays() {
        e.insert(VolumetricFog { ambient_intensity: 0.0, step_count: 48, ..default() });
    }
}

fn window(q: Res<Quality>, mut w: Single<&mut Window>) {
    if !q.is_changed() {
        return;
    }
    let mode = if q.get(Opt::Window) == 1 { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
    let sync = if q.get(Opt::Sync) == 1 { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
    if w.mode != mode {
        w.mode = mode;
    }
    if w.present_mode != sync {
        w.present_mode = sync;
    }
}

pub fn plugin(app: &mut App) {
    // Снимки не зависят от настроек того, кто их снимает.
    fn play(shots: Option<Res<Shots>>) -> bool {
        shots.is_none()
    }
    app.init_resource::<Quality>().add_systems(PreStartup, load.run_if(play)).add_systems(Update, ((store, window).run_if(play), camera));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_match_numbers() {
        assert!(Opt::ALL.iter().enumerate().all(|(k, o)| *o as usize == k && !o.name().is_empty() && o.values().len() > 1));
    }

    /// Набор меняет строки, правка строки делает набор своим, возврат её на место — снова готовым.
    #[test]
    fn preset_follows_rows() {
        let mut q = Quality::default();
        assert_eq!((q.get(Opt::Preset), q.reach()), (2, 9));
        q.shift(Opt::View, -1);
        assert_eq!(q.get(Opt::Preset), OWN);
        q.shift(Opt::View, 1);
        assert_eq!(q.get(Opt::Preset), 2);
        q.shift(Opt::Preset, 5);
        assert_eq!((q.get(Opt::Preset), q.reach()), (3, 11));
        q.shift(Opt::Fov, 1);
        assert_eq!(q.get(Opt::Preset), 3);
    }

    #[test]
    fn file_keeps_choice() {
        let mut q = Quality::preset(0);
        q.set(Opt::Shadows, 3);
        q.set(Opt::Bright, 4);
        assert_eq!(Quality::parse(&q.text()), q);
        assert_eq!(Quality::parse("shadows 99\nмусор\nview два"), { let mut q = Quality::default(); q.set(Opt::Shadows, 3); q });
    }
}
