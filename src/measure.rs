//! Замер для `--frames`: сколько чего рисуется и сколько это стоит процессору и видеокарте. В обычной игре включается только
//! подробным счётчиком FPS, см. `meter`.
use crate::look::BlockMaterial;
use bevy::{
    camera::visibility::{CascadesVisibleEntities, VisibleMeshEntities},
    diagnostic::DiagnosticsStore,
    ecs::system::SystemParam,
    platform::collections::HashSet,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        diagnostic::{MeshAllocatorDiagnosticPlugin, RenderDiagnosticsPlugin},
        renderer::RenderDevice,
    },
};
use std::{
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::Instant,
};

/// Микросекунд работы за последний кадр: партия и сцена, всё рисование и та его часть, где готовят сетки и материалы.
/// Последняя не ждёт видеокарту, поэтому годится и там, где видеокарты нет.
static WORK: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Что стройка города сделала с прошлого замеренного кадра: по нему видно, отчего кадр вышел долгим.
#[derive(Clone, Copy)]
pub enum Did {
    /// Сеток и граней ушло в видеопамять.
    Meshes,
    Quads,
    /// Столбов и плиток встало на место.
    Placed,
    /// Заказано сборок.
    Asked,
}
static DID: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
pub fn tell(what: Did, n: usize) {
    DID[what as usize].fetch_add(n as u64, Relaxed);
}
/// Микросекунд, которые в этом кадре заняла партия боя `--fight`: в игре она идёт в своём потоке.
static PARTY: AtomicU64 = AtomicU64::new(0);
pub fn party(ms: f32) {
    PARTY.store((ms * 1000.0) as u64, Relaxed);
}
/// Сколько самых долгих кадров показать.
const WORST: usize = 8;
#[derive(Resource)]
struct Began(Instant);
#[derive(Resource)]
struct Half(u64);

/// Миллисекунд работы процессора за последний кадр: сцена и рисование. Они идут в разных потоках одновременно.
pub fn work() -> [f32; 2] {
    [0, 1].map(|k| WORK[k].load(Relaxed) as f32 / 1000.0)
}
/// Проходы видеокарты и их обычное время, мс, от долгих к коротким. Вложенные в другие проходы не входят.
pub fn passes(all: &DiagnosticsStore) -> Vec<(String, f32)> {
    let mut out: Vec<_> = all
        .iter()
        .filter_map(|d| {
            let pass = d.path().as_str().strip_prefix("render/")?.strip_suffix("/elapsed_gpu")?;
            let mut v: Vec<f64> = d.values().copied().collect();
            v.sort_by(f64::total_cmp);
            (!pass.contains('/')).then_some((pass.to_string(), *v.get(v.len() / 2)? as f32))
        })
        .collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out
}

/// Всё, из чего складывается отчёт.
#[derive(SystemParam)]
pub struct Meter<'w, 's> {
    all: Option<Res<'w, DiagnosticsStore>>,
    device: Option<Res<'w, RenderDevice>>,
    blocks: Query<'w, 's, (&'static Mesh3d, &'static ViewVisibility, &'static GlobalTransform, Has<MeshMaterial3d<BlockMaterial>>)>,
    meshes: Option<Res<'w, Assets<Mesh>>>,
    nodes: Query<'w, 's, &'static InheritedVisibility, With<Node>>,
    moved: Query<'w, 's, (), Changed<Transform>>,
    /// Кто попал в карты теней: солнца по ступеням и фонариков.
    sun: Query<'w, 's, &'static CascadesVisibleEntities>,
    spots: Query<'w, 's, &'static VisibleMeshEntities, With<SpotLight>>,
    kept: Local<'s, Vec<[f32; 3]>>,
    /// Когда замерен кадр и что в нём построено.
    long: Local<'s, Vec<(Instant, [u64; 4])>>,
}
impl Meter<'_, '_> {
    /// Запомнить кадр: сколько работал процессор.
    pub fn note(&mut self) {
        self.long.push((Instant::now(), std::array::from_fn(|k| DID[k].swap(0, Relaxed))));
        self.kept.push([0, 1, 2].map(|k| WORK[k].load(Relaxed) as f32 / 1000.0));
    }
    pub fn report(&mut self, eye: &Camera) -> String {
        let seen: Vec<_> = self.blocks.iter().filter(|b| b.1.get()).collect();
        // Одинаковые сетки рисуются одним вызовом, у чанков они все разные.
        let calls = seen.iter().map(|b| b.0.id()).collect::<HashSet<_>>().len();
        let columns = seen.iter().filter(|b| b.3).map(|b| (b.2.translation().x as i32, b.2.translation().z as i32)).collect::<HashSet<_>>().len();
        let half = |k: usize, v: &[[f32; 3]]| {
            let mut v: Vec<f32> = v.iter().map(|v| v[k]).collect();
            v.sort_by(f32::total_cmp);
            v.get(v.len() / 2).copied().unwrap_or(0.0)
        };
        let mut s = format!("замер: видно сеток {}, вызовов около {calls}, столбов {columns}; процессор: сцена {:.2} мс, рисование {:.2} мс, из него подготовка {:.2}", seen.len(), half(0, &self.kept), half(1, &self.kept), half(2, &self.kept));
        let mut slow: Vec<f32> = self.kept.iter().map(|k| k[2]).collect();
        slow.sort_by(|a, b| b.total_cmp(a));
        s += &format!("\nзамер: самая долгая подготовка, мс: {:.1?}", &slow[..slow.len().min(30)]);
        // Работа кадра видна по длине этого же и следующего: рисование идёт на кадр позже.
        let mut long: Vec<_> = self.long.windows(2).enumerate().map(|(k, w)| ((w[1].0 - w[0].0).as_secs_f32() * 1000.0, k, w[0].1, w[1].1, self.kept.get(k + 1).copied().unwrap_or_default())).collect();
        long.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (ms, k, was, did, cpu) in long.iter().take(WORST) {
            s += &format!("\nзамер: долгий кадр {k}: {ms:.1} мс, сцена {:.1}, рисование {:.1}; сеток, граней, поставлено, заказано {did:?}, кадром раньше {was:?}", cpu[0], cpu[1]);
        }
        let sum = self.long.iter().fold([0; 4], |a, v| std::array::from_fn(|k| a[k] + v.1[k]));
        s += &format!("\nзамер: за всё время сеток, граней, поставлено, заказано {sum:?}\nзамер");
        self.long.clear();
        self.kept.clear();
        s += &format!("; узлов интерфейса {}, из них на виду {}, сдвинуто за кадр {}", self.nodes.iter().len(), self.nodes.iter().filter(|v| v.get()).count(), self.moved.iter().count());
        // Треугольники всего, кроме города: сетки города живут только в видеопамяти.
        if let Some(meshes) = &self.meshes {
            let mut heavy: Vec<(usize, usize)> = vec![];
            let mut by = bevy::platform::collections::HashMap::<_, (usize, usize)>::new();
            for b in seen.iter().filter(|b| !b.3) {
                let n = meshes.get(b.0.id()).and_then(|m| m.try_indices().ok()).map_or(0, |i| i.len() / 3);
                let e = by.entry(b.0.id()).or_default();
                (e.0, e.1) = (e.0 + n, e.1 + 1);
            }
            heavy.extend(by.values());
            heavy.sort_unstable_by(|a, b| b.cmp(a));
            // Без города: его граней здесь тоже не видно.
            let faces = |all: &VisibleMeshEntities| all.entities.iter().filter_map(|e| self.blocks.get(*e).ok()).filter_map(|b| meshes.get(b.0.id())?.try_indices().ok().map(|i| i.len() / 3)).sum::<usize>() / 1000;
            let sun: Vec<usize> = self.sun.iter().flat_map(|c| c.entities.values()).flatten().map(faces).collect();
            let spots: Vec<usize> = self.spots.iter().map(faces).filter(|n| *n > 0).collect();
            s += &format!("; в тенях фигур и вещей, тыс. треугольников: солнце по ступеням {sun:?}, фонарики {spots:?}");
            s += &format!("; фигур и вещей {} тыс. треугольников, самые тяжёлые сетки (треугольников, сколько раз): {:?}", heavy.iter().map(|h| h.0).sum::<usize>() / 1000, &heavy[..heavy.len().min(6)]);
        }
        if let Some(size) = eye.physical_target_size() {
            s += &format!("; картинка {}×{}", size.x, size.y);
        }
        if let Some(r) = self.device.as_ref().and_then(|d| d.wgpu_device().generate_allocator_report()) {
            s += &format!("; видеопамять {} МБ, взято {} МБ", r.total_allocated_bytes >> 20, r.total_reserved_bytes >> 20);
        }
        let Some(all) = &self.all else { return s };
        let (mut tris, mut points, mut gpu) = (0.0, 0.0, 0.0);
        let mut rows = vec![];
        for d in all.iter() {
            let path = d.path().as_str();
            let mut v: Vec<f64> = d.values().copied().collect();
            v.sort_by(f64::total_cmp);
            let Some(v) = v.get(v.len() / 2).copied() else { continue };
            let Some((pass, what)) = path.strip_prefix("render/").and_then(|p| p.rsplit_once('/')) else {
                if path == "mesh_allocator_slabs_size" {
                    s += &format!("; сетки в видеопамяти {:.0} МБ", v / 1048576.0);
                }
                continue;
            };
            match what {
                "clipper_invocations" => {
                    tris += v;
                    rows.push((0.0, format!("{pass}: {:.0} тыс. треугольников", v / 1000.0)));
                }
                "fragment_shader_invocations" => points += v,
                "elapsed_gpu" => {
                    // Вложенные проходы уже посчитаны внешними.
                    if !pass.contains('/') {
                        gpu += v;
                    }
                    rows.push((v, format!("{pass} {v:.3} мс")));
                }
                _ => {}
            }
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        s += &format!("\nзамер: треугольников {:.0} тыс., точек закрашено {:.0} тыс., видеокарта {gpu:.2} мс", tris / 1000.0, points / 1000.0);
        for r in rows.iter().take(40) {
            s += &format!("\nзамер:   {}", r.1);
        }
        s
    }
}

pub fn plugin(app: &mut App) {
    if app.is_plugin_added::<RenderDiagnosticsPlugin>() {
        return;
    }
    app.add_plugins((RenderDiagnosticsPlugin, MeshAllocatorDiagnosticPlugin));
    app.insert_resource(Began(Instant::now()));
    app.add_systems(First, |mut b: ResMut<Began>| b.0 = Instant::now()).add_systems(Last, |b: Res<Began>| WORK[0].store((b.0.elapsed().as_micros() as u64).saturating_sub(PARTY.swap(0, Relaxed)), Relaxed));
    if let Some(r) = app.get_sub_app_mut(RenderApp) {
        use RenderSystems::{Cleanup, ExtractCommands, PostCleanup, PrepareAssets, PrepareMeshes, PrepareViews, Queue, Specialize};
        // Счёт прерывается на PrepareViews: там кадр ждёт, пока освободится экран.
        r.insert_resource(Began(Instant::now())).insert_resource(Half(0));
        r.add_systems(
            Render,
            (
                (|mut b: ResMut<Began>| b.0 = Instant::now()).after(ExtractCommands).before(PrepareAssets).before(PrepareMeshes),
                (|b: Res<Began>, mut h: ResMut<Half>| h.0 = b.0.elapsed().as_micros() as u64).after(Specialize).before(PrepareViews),
                (|mut b: ResMut<Began>| b.0 = Instant::now()).after(PrepareViews).before(Queue),
                (|b: Res<Began>, h: Res<Half>| {
                    WORK[1].store(h.0 + b.0.elapsed().as_micros() as u64, Relaxed);
                    WORK[2].store(h.0, Relaxed);
                }).after(Cleanup).before(PostCleanup),
            ),
        );
    }
}
