//! Настройки графики: список для экрана настроек, готовые наборы, файл и применение к камере и окну.
//!
//! Игрок видит набор и то, что от набора не зависит (`Opt::MORE`). Из чего набор состоит, на экране нет: эти строки меняют
//! в `graphics.txt` или ключом `--set`, и тогда набор показывается как «Своё».
//! Изменение видно со следующего кадра, в файл оно попадает само.
use crate::{beams::Beams, player::Eye, rig::Fitted, shot::Shots};
use bevy::{
    anti_alias::{contrast_adaptive_sharpening::ContrastAdaptiveSharpening, fxaa::Fxaa, smaa::Smaa, taa::TemporalAntiAliasing},
    camera::Hdr,
    core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass},
    light::{ShadowFilteringMethod, cluster::{ClusterConfig, ClusterZConfig}},
    pbr::{ScreenSpaceTransmission, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel as Ssao},
    post_process::bloom::Bloom,
    prelude::*,
    render::{camera::{MipBias, TemporalJitter}, view::ColorGrading},
    window::{MonitorSelection, PresentMode, WindowMode},
};
use std::path::PathBuf;

/// Строка настроек графики.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Opt {
    /// Готовый набор.
    Preset,
    /// Размер картинки мира относительно экрана.
    Scale,
    View,
    Shadows,
    Corners,
    Rays,
    /// Трассировка лучей по сетке блоков.
    Trace,
    /// Небо, облака, туман и гроза.
    Sky,
    Grass,
    Textures,
    Models,
    Edges,
    // Дальше то, что от набора не зависит.
    Fov,
    Bright,
    Window,
    Sync,
    Rate,
    /// Число кадров в секунду на экране.
    Meter,
}
const N: usize = Opt::Meter as usize + 1;
/// Строк в наборе, вместе с самим набором.
const SET: usize = Opt::Edges as usize + 1;
/// Номер варианта «Свой» у набора.
const OWN: usize = 4;

impl Opt {
    /// Все строки в том порядке, в каком их показывать.
    pub const ALL: [Opt; N] = {
        use Opt::*;
        [Preset, Scale, View, Shadows, Corners, Rays, Trace, Sky, Grass, Textures, Models, Edges, Fov, Bright, Window, Sync, Rate, Meter]
    };
    /// Что открывает «Дополнительно» под набором.
    pub const MORE: [Opt; 6] = [Opt::Window, Opt::Rate, Opt::Sync, Opt::Fov, Opt::Bright, Opt::Meter];
    /// Название строки.
    pub fn name(self) -> &'static str {
        match self {
            Opt::Preset => "Качество",
            Opt::Scale => "Чёткость картинки",
            Opt::View => "Дальность видимости",
            Opt::Shadows => "Тени",
            Opt::Corners => "Затенение углов",
            Opt::Rays => "Лучи света",
            Opt::Trace => "Трассировка лучей",
            Opt::Sky => "Небо и погода",
            Opt::Grass => "Трава",
            Opt::Textures => "Текстуры",
            Opt::Models => "Модели",
            Opt::Edges => "Сглаживание",
            Opt::Fov => "Угол обзора",
            Opt::Bright => "Яркость",
            Opt::Window => "Окно",
            Opt::Sync => "Вертикальная синхронизация",
            Opt::Rate => "Предел кадров в секунду",
            Opt::Meter => "Счётчик FPS",
        }
    }
    /// Варианты по порядку.
    pub fn values(self) -> &'static [&'static str] {
        match self {
            Opt::Preset => &["Низкое", "Среднее", "Высокое", "Ультра", "Своё"],
            Opt::Scale => &["Авто", "50%", "70%", "85%", "100%"],
            Opt::View => &["128 м", "160 м", "224 м", "288 м", "352 м", "512 м", "1024 м"],
            Opt::Shadows => &["Нет", "Грубые", "Чёткие", "Подробные"],
            Opt::Corners => &["Нет", "Среднее", "Сильное"],
            Opt::Rays => &["Нет", "Есть"],
            Opt::Trace => &["Нет", "Отражения", "Отражения и свет"],
            Opt::Sky => &["Простые", "Объёмные"],
            Opt::Grass => &["Нет", "Рядом", "Далеко", "Очень далеко"],
            Opt::Textures => &["Простые", "Обычные", "Подробные", "Ультра"],
            Opt::Models => &["Обычные", "Подробные"],
            Opt::Edges => &["Нет", "Быстрое", "Плавное", "Простое"],
            Opt::Fov => &["60°", "65°", "70°", "75°", "80°", "85°"],
            Opt::Bright => &["Темнее", "Чуть темнее", "Обычная", "Чуть светлее", "Светлее"],
            Opt::Window => &["Обычное", "Весь экран"],
            Opt::Sync => &["Нет", "Есть"],
            Opt::Rate => &["30", "60", "120", "Нет"],
            Opt::Meter => &["Нет", "Есть", "Подробный"],
        }
    }
    /// Что стоит знать при выборе. Пусто — название говорит само.
    pub fn about(self) -> &'static str {
        match self {
            Opt::Preset => "Текстуры сменятся в следующей партии.",
            Opt::Sync => "Без неё кадров больше, но картинка рвётся при повороте.",
            Opt::Meter => "Подробный показывает ещё время процессора и видеокарты и пишет замеры в game.log. Видеокарту измеряет после перезапуска игры.",
            _ => "",
        }
    }
    /// Имя в файле.
    pub fn key(self) -> &'static str {
        ["preset", "scale", "distance", "shadows", "corners", "rays", "trace", "sky", "grass", "surface", "models", "edges", "fov", "bright", "window", "sync", "rate", "meter"][self as usize]
    }
}

/// Наборы: чёткость, дальность, тени, углы, лучи, трассировка, небо, трава, текстуры, модели, сглаживание.
const PRESETS: [[usize; SET - 1]; OWN] = [
    // Целиком всё то, без чего город выглядит недостроенным: даль, тени рядом, карнизы, мебель. Дешёвый здесь шейдер.
    [0, 4, 1, 0, 0, 0, 0, 0, 0, 0, 3],
    [4, 5, 2, 1, 0, 0, 0, 1, 1, 0, 1],
    [4, 6, 2, 2, 1, 0, 0, 2, 2, 0, 2],
    // Для мощной видеокарты: всё, что умеет игра.
    [4, 6, 3, 2, 1, 2, 1, 3, 3, 1, 2],
];
/// Сколько резкости вернуть после сглаживания по нескольким кадрам.
const CRISP: f32 = 0.5;

/// Выбранные варианты, по номеру строки.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Quality([usize; N]);

impl Default for Quality {
    fn default() -> Self {
        // Телефон начинает с самого лёгкого набора.
        Quality::fresh(cfg!(target_os = "android"))
    }
}

impl Quality {
    /// С чего начинает новый игрок.
    pub fn fresh(phone: bool) -> Self {
        let mut q = Quality::preset(if phone { 0 } else { 2 });
        if phone {
            // 30 кадров: телефон меньше греется и дольше держит скорость.
            q.set(Opt::Rate, 0);
        }
        q
    }
    /// Набор по номеру, остальное по умолчанию.
    pub fn preset(k: usize) -> Self {
        let mut q = Quality([2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 2, 0, 1, if cfg!(target_os = "android") { 1 } else { 3 }, 0]);
        q.set(Opt::Preset, k);
        q
    }
    /// Самое лёгкое, что есть: после вылета.
    pub fn careful() -> Self {
        let mut q = Quality::preset(0);
        for (o, k) in [(Opt::Scale, 1), (Opt::View, 0), (Opt::Shadows, 0), (Opt::Edges, 0), (Opt::Rate, 0)] {
            q.set(o, k);
        }
        q
    }
    pub fn lightest(&self) -> bool {
        *self == Quality::careful()
    }
    /// Строки набора те же, что бы ни стояло в остальных.
    pub fn same_set(&self, q: &Quality) -> bool {
        self.0[..SET] == q.0[..SET]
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
            // Чёткость подбирается под экран и набор своим не делает.
            self.0[0] = PRESETS.iter().position(|p| self.0[2..SET] == p[1..]).unwrap_or(OWN);
        }
    }
    /// На вариант дальше или ближе, у края остаётся на месте. «Своё» набором не выбирают.
    pub fn shift(&mut self, o: Opt, by: i32) {
        let last = if o == Opt::Preset { OWN } else { o.values().len() } as i32 - 1;
        self.set(o, (self.get(o) as i32 + by).clamp(0, last) as usize);
    }

    /// Дальность прорисовки в чанках.
    pub fn reach(&self) -> i32 {
        [4, 5, 7, 9, 11, 16, 32][self.get(Opt::View)]
    }
    /// Докуда вообще что-то видно, м: на самой большой дальности за городом ещё поля и холмы.
    pub fn sight(&self) -> f32 {
        if self.reach() >= 32 { 4500.0 } else { (self.reach() * crate::mesher::S) as f32 }
    }
    /// Квадрат расстояния в чанках, до которого строить со всей мебелью и плавным светом. Дальше сетки проще.
    /// При самой малой дальности это чанк игрока и восемь вокруг.
    pub fn fine(&self) -> i32 {
        [2, 4, 9, 9, 16, 16, 16][self.get(Opt::View)].min(if self.models() { 16 } else { 9 })
    }
    /// Ближе этого, м, город стоит подробными столбами, а дальше плитками, если дальность до них доходит. Тени кончаются
    /// раньше, поэтому смены не видно.
    pub fn near(&self) -> f32 {
        match self.reach() {
            _ if self.models() => 208.0,
            32.. => 160.0,
            _ => 128.0,
        }
    }
    /// Дома с отделкой, бордюрами и мебелью. Без них только осторожная графика после вылета и свои настройки с простыми
    /// текстурами и малой дальностью. Это несколько процентов граней: остальное — земля и даль.
    pub fn whole(&self) -> bool {
        self.rich() || self.reach() >= crate::chunks::VAST_FROM
    }
    /// Плитки дали попроще, см. `Region::coarse`.
    pub fn coarse(&self) -> bool {
        !self.models()
    }
    /// Доля стороны экрана, None — подбирается сама.
    pub fn part(&self) -> Option<f32> {
        [None, Some(0.5), Some(0.7), Some(0.85), Some(1.0)][self.get(Opt::Scale)]
    }
    /// Больше кадров в секунду не рисуем. None — сколько выйдет.
    pub fn rate(&self) -> Option<f32> {
        [Some(30.0), Some(60.0), Some(120.0), None][self.get(Opt::Rate)]
    }
    /// Карта теней солнца, точек, до какого расстояния тени есть и сколько у карты ступеней. None — теней нет.
    /// У простого шейдера ступень одна: каждая рисует всё вокруг ещё раз.
    pub fn shadows(&self) -> Option<(usize, f32, usize)> {
        [None, Some(if self.rich() { (1024, 50.0, 2) } else { (1024, 45.0, 1) }), Some((2048, 120.0, 4)), Some((4096, 200.0, 4))][self.get(Opt::Shadows)]
    }
    /// Тени от фонарика. Он светит от глаз, поэтому тень почти вся за тем, что её отбросило: простому набору она не нужна.
    pub fn torch(&self) -> bool {
        self.get(Opt::Shadows) > if self.rich() { 0 } else { 1 }
    }
    /// Глубина кадра уже посчитана для затенения углов: вода отражает и преломляет то, что на экране.
    pub fn mirror(&self) -> bool {
        self.get(Opt::Corners) > 0
    }
    pub fn rays(&self) -> bool {
        self.get(Opt::Rays) == 1
    }
    /// Лучи по сетке блоков: 0 — нет, 1 — отражения в воде, лужах и стекле, 2 — ещё отражённый свет и тени.
    /// На телефоне и без подробных текстур их нет: простой шейдер их не умеет.
    pub fn trace(&self) -> usize {
        if crate::canvas::phone() || !self.rich() { 0 } else { self.get(Opt::Trace) }
    }
    /// Объёмные облака, стелющийся туман, разряды молний, густой ливень.
    pub fn grand(&self) -> bool {
        !crate::canvas::phone() && self.rich() && self.get(Opt::Sky) == 1
    }
    /// Подробные модели людей, зомби, машин и мебели.
    pub fn models(&self) -> bool {
        !crate::canvas::phone() && self.get(Opt::Models) == 1
    }
    /// На сколько чанков вокруг растёт трава. None — нигде или по-своему, см. `meadow`.
    pub fn grass(&self) -> Option<i32> {
        [None, Some(1), Some(3), None][self.get(Opt::Grass)]
    }
    /// Трава до 180 м, рядом гуще, вдаль плавно редеет.
    pub fn meadow(&self) -> bool {
        self.get(Opt::Grass) == 3
    }
    /// Сторона слоя текстуры, точек.
    pub fn texels(&self) -> usize {
        [256, 256, 512, 1024][self.get(Opt::Textures)]
    }
    /// Пятна, потёки и зерно поверх текстур: они дороже самих текстур.
    pub fn rich(&self) -> bool {
        self.get(Opt::Textures) > 0
    }
    /// Угол обзора по высоте, радианы.
    pub fn fov(&self) -> f32 {
        (60.0 + 5.0 * self.get(Opt::Fov) as f32).to_radians()
    }
    /// Поправка яркости в ступенях экспозиции.
    pub fn exposure(&self) -> f32 {
        (self.get(Opt::Bright) as f32 - 2.0) * 0.45
    }

    /// Экспозиция камеры, пока глаз ни к чему не привыкает.
    pub fn lift(&self) -> f32 {
        self.exposure() + if self.grand() { 0.2 } else { 0.12 }
    }

    pub fn text(&self) -> String {
        Opt::ALL.iter().map(|o| format!("{} {}\n", o.key(), self.get(*o))).chain([format!("{SETS}\n")]).collect()
    }
    /// Чужие и испорченные строки пропускаем: останется значение по умолчанию.
    fn parse(s: &str) -> Self {
        let mut q = Quality::default();
        for (k, v) in s.lines().filter_map(|l| l.trim().split_once(' ')) {
            if let (Some(o), Ok(v)) = (Opt::ALL.iter().find(|o| o.key() == k), v.trim().parse()) {
                q.set(*o, v);
            }
        }
        // Файл прошлой версии: наборы с тех пор другие, но выбрал игрок именно набор. Свои строки остаются своими.
        if !current(s)
            && let Some(k) = s.lines().find_map(|l| l.strip_prefix("preset ")?.trim().parse().ok()).filter(|k| *k < OWN)
        {
            // Так выглядела осторожная графика после вылета.
            let hurt = k == 0 && (q.get(Opt::Scale), q.get(Opt::Rate)) == (1, 0);
            let from = if hurt { Quality::careful() } else { Quality::preset(k) };
            q.0[2..SET].copy_from_slice(&from.0[2..SET]);
            q.0[0] = from.0[0];
        }
        q
    }
}

/// Строка файла: по ней видно, что наборы в нём уже эти. Поменялись `PRESETS` — прибавить единицу.
const SETS: &str = "sets 3";
/// Файл записан с нынешними наборами.
pub fn current(s: &str) -> bool {
    s.lines().any(|l| l.trim() == SETS)
}

pub fn path() -> PathBuf {
    save::home().join("graphics.txt")
}

/// Что выбрал игрок в прошлый раз.
pub fn saved() -> Option<Quality> {
    std::fs::read_to_string(path()).ok().map(|s| Quality::parse(&s))
}
fn load(mut q: ResMut<Quality>, mut chosen: ResMut<Fitted>) {
    if let Ok(s) = std::fs::read_to_string(path()) {
        *q = Quality::parse(&s);
        *chosen = Fitted::parse(&s, *q);
    }
}
fn store(q: Res<Quality>, mut chosen: ResMut<Fitted>, mut was: Local<Option<String>>) {
    if !q.is_changed() && !chosen.is_changed() {
        return;
    }
    chosen.bypass_change_detection().heed(&q);
    let p = path();
    let text = q.text() + &chosen.text();
    if *was.get_or_insert_with(|| std::fs::read_to_string(&p).unwrap_or_default()) == text {
        return;
    }
    let done = p.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&p, &text));
    if let Err(e) = done {
        warn!("настройки графики не сохранились: {e}");
    }
    *was = Some(text);
}

/// Сияние вокруг яркого на «Ультра».
pub const HALO: f32 = 0.07;
/// Камера получает эффекты по настройкам.
fn camera(mut commands: Commands, q: Res<Quality>, eye: Single<(Entity, Ref<Eye>, &mut Projection, &mut ColorGrading)>) {
    let (e, new, mut lens, mut grade) = eye.into_inner();
    if !q.is_changed() && !new.is_added() {
        return;
    }
    if let Projection::Perspective(p) = &mut *lens {
        p.fov = q.fov();
    }
    grade.global.exposure = q.lift();
    grade.global.post_saturation = 1.04;
    // Больше контраста — и ночью с фонариком тени становятся сплошь чёрными.
    (grade.midtones.contrast, grade.highlights.contrast) = (1.02, 1.03);
    if q.grand() {
        // Контраст по частям даёт в тумане ступеньку яркости, поэтому здесь одна кривая на все тона.
        grade.global.post_saturation = 1.12;
        (grade.midtones.contrast, grade.highlights.contrast) = (1.0, 1.0);
        (grade.shadows.gamma, grade.midtones.gamma, grade.highlights.gamma) = (0.94, 0.94, 0.94);
    } else {
        (grade.shadows.gamma, grade.midtones.gamma, grade.highlights.gamma) = (1.0, 1.0, 1.0);
    }
    let mut e = commands.entity(e);
    // Ламп в кадре единицы, поэтому клеток для них в десять раз меньше обычного: каждую процессор обходит и отправляет видеокарте.
    e.insert(ClusterConfig::FixedZ { total: 384, z_slices: 6, z_config: ClusterZConfig::default(), dynamic_resizing: true });
    e.insert(Msaa::Off).remove::<(Smaa, Fxaa, TemporalAntiAliasing, TemporalJitter, MipBias, ContrastAdaptiveSharpening, ScreenSpaceAmbientOcclusion, Beams, DepthPrepass, NormalPrepass, MotionVectorPrepass)>().remove::<ScreenSpaceTransmission>();
    // Широкий диапазон яркости и свечение — это вдвое больший кадр и десяток проходов. Простому набору яркость сжимает шейдер.
    if q.rich() {
        e.insert((Hdr, Bloom { intensity: if q.grand() { HALO } else { 0.09 }, ..Bloom::NATURAL }, ShadowFilteringMethod::Gaussian));
    } else {
        // Край тени по четырём соседним точкам карты вместо девяти выборок.
        e.insert(ShadowFilteringMethod::Hardware2x2);
        e.remove::<(Bloom, Hdr)>();
    }
    match q.get(Opt::Edges) {
        1 => drop(e.insert(Smaa::default())),
        2 => drop(e.insert((TemporalAntiAliasing::default(), ContrastAdaptiveSharpening { sharpening_strength: CRISP, ..default() }))),
        // На телефоне точек и так больше, чем видит глаз.
        3 if !crate::canvas::phone() => drop(e.insert(Fxaa::default())),
        _ => {}
    }
    if q.get(Opt::Corners) > 0 {
        let quality_level = if q.get(Opt::Corners) == 1 { Ssao::Medium } else { Ssao::High };
        e.insert(ScreenSpaceAmbientOcclusion { quality_level, ..default() });
        // Копия кадра для воды. Пока воды не видно, она не снимается.
        if q.rich() {
            e.insert(ScreenSpaceTransmission::default());
        }
    }
    // На «Ультра» лучи считает свой проход, см. `mist`.
    if q.rays() && !q.grand() {
        e.insert(Beams::default());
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
    fn careful_is_lighter_than_low() {
        let q = Quality::careful();
        assert!(q.lightest() && !Quality::preset(0).lightest());
        assert!(!q.whole() && q.shadows().is_none() && q.reach() < Quality::preset(0).reach());
    }

    /// Телефон начинает с лёгкого набора и 30 кадров, а после вылета получает набор ещё легче.
    #[test]
    fn phone_starts_light() {
        let q = Quality::fresh(true);
        assert_eq!((q.get(Opt::Preset), q.rate()), (0, Some(30.0)));
        assert!(!q.lightest() && Quality::careful().lightest());
        assert_eq!(Quality::fresh(false).get(Opt::Preset), 2);
    }

    #[test]
    fn rows_match_numbers() {
        assert!(Opt::ALL.iter().enumerate().all(|(k, o)| *o as usize == k && !o.name().is_empty() && o.values().len() > 1));
    }

    /// Набор меняет строки, правка строки делает набор своим, возврат её на место — снова готовым.
    #[test]
    fn preset_follows_rows() {
        let mut q = Quality::default();
        assert_eq!((q.get(Opt::Preset), q.reach()), (2, 32));
        q.shift(Opt::View, -1);
        assert_eq!(q.get(Opt::Preset), OWN);
        q.shift(Opt::View, 1);
        assert_eq!(q.get(Opt::Preset), 2);
        // Чёткость под экран набора не меняет.
        q.set(Opt::Scale, 3);
        assert_eq!((q.get(Opt::Preset), q.part()), (2, Some(0.85)));
        q.shift(Opt::Preset, 5);
        assert_eq!((q.get(Opt::Preset), q.reach()), (3, 32));
        q.shift(Opt::Fov, 1);
        assert_eq!(q.get(Opt::Preset), 3);
    }

    #[test]
    fn file_keeps_choice() {
        let mut q = Quality::preset(0);
        q.set(Opt::Shadows, 3);
        q.set(Opt::Bright, 4);
        assert_eq!(Quality::parse(&q.text()), q);
        // Наборы, у которых мелочь на ходу искрила, сглаживают по нескольким кадрам. Кто выбрал другое сглаживание, остаётся при нём.
        for k in 2..OWN {
            let mut own = Quality::preset(k);
            assert_eq!(own.get(Opt::Edges), 2);
            own.set(Opt::Edges, 1);
            assert_eq!((own.get(Opt::Preset), Quality::parse(&own.text())), (OWN, own));
        }
        assert_eq!(Quality::parse("shadows 99\nмусор\nview два"), { let mut q = Quality::default(); q.set(Opt::Shadows, 3); q });
    }

    /// Кто выбрал набор, получает его новым, а кто собрал свои настройки, остаётся при своих.
    #[test]
    fn old_file_follows_its_preset() {
        let file = |rows: [usize; 18]| Opt::ALL.iter().zip(rows).map(|(o, v)| format!("{} {v}\n", o.key())).collect::<String>();
        let low = Quality::parse(&file([0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 1, 1, 0, 2, 1]));
        assert!(low.same_set(&{ let mut q = Quality::preset(0); q.set(Opt::Scale, 3); q }));
        assert_eq!((low.get(Opt::Fov), low.get(Opt::Bright), low.get(Opt::Rate)), (5, 1, 2));
        let own = Quality::parse(&file([4, 4, 1, 1, 0, 0, 0, 0, 2, 0, 0, 1, 2, 2, 0, 1, 3, 0]));
        assert_eq!((own.get(Opt::Preset), own.reach(), own.get(Opt::Shadows), own.get(Opt::Grass)), (OWN, 5, 1, 2));
        // Телефон, на котором игра вылетала, остаётся с самой лёгкой графикой.
        assert!(Quality::parse(&file([0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 2, 0, 1, 0, 0])).lightest());
        assert_eq!(Quality::parse(&low.text()), low);
    }

    /// Каждый следующий набор видит не ближе и умеет не меньше предыдущего.
    #[test]
    fn presets_are_steps() {
        let all: [Quality; OWN] = std::array::from_fn(Quality::preset);
        for w in all.windows(2) {
            let grows = |f: fn(&Quality) -> f32| f(&w[0]) <= f(&w[1]);
            assert!(grows(|q| q.reach() as f32) && grows(Quality::near) && grows(|q| q.shadows().map_or(0.0, |s| s.1)) && grows(|q| q.texels() as f32) && grows(|q| q.fine() as f32), "{w:?}");
        }
        assert!(all.iter().all(|q| q.whole() && q.shadows().is_some()));
    }
}
