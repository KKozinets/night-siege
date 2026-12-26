//! Плавная земля: склон вместо ступенек поверх тех же блоков.
//!
//! Правила игры стоят на блоках, рисуется поверхность по углам клеток. Высота угла зависит только от блоков вокруг него,
//! поэтому у соседних клеток и чанков она одна. Ту же поверхность берут ноги, вещи на земле и выстрелы: всё, что стоит
//! на склоне, сдвинуто на `lift`, и целиться можно туда, где тело нарисовано.
use crate::*;

/// Как клетка ведёт себя на склоне.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Soil {
    /// Грунт: ступень становится скатом.
    Soft,
    /// Дорога и тротуар: между собой тоже скат, а грунт рядом подходит к их кромке.
    Road,
    /// Плита, брусчатка, гранит: края остаются прямыми.
    Slab,
}
pub fn soil(b: B) -> Option<Soil> {
    Some(match b {
        B::Grass | B::Chalk | B::Dirt | B::Sand | B::Moss | B::Snow | B::Gravel => Soil::Soft,
        B::Asphalt | B::Mark | B::Walk => Soil::Road,
        B::Paver | B::Granite | B::Concrete => Soil::Slab,
        _ => return None,
    })
}

/// Стоит ли это на склоне само по себе: дерево, куст, забор, столб. Они сдвигаются вместе с землёй.
/// Под стеной, дверью и машиной земля остаётся ровной.
fn light(b: B) -> bool {
    use B::*;
    matches!(b, Air | Water | Leaves | Pine | Crop | Flowers | Fence | Iron | Picket | Profile | Post | Lamp | Bin | Cross | Bench)
}

/// Верх земли: над клеткой ничего, что держит её ровной.
pub fn top(get: &impl Fn(Cell) -> B, c: Cell) -> bool {
    if soil(get(c)).is_none() {
        return false;
    }
    let above = [c[0], c[1] + 1, c[2]];
    let b = get(above);
    light(b) || b == B::Log && [[1, 0], [-1, 0], [0, 1], [0, -1]].iter().all(|d| get([above[0] + d[0], above[1], above[2] + d[1]]) != B::Log)
}

/// На сколько выше земля в столбце, считая от высоты y. None — её там нет, она далеко или занята.
fn level(get: &impl Fn(Cell) -> B, x: i32, z: i32, y: i32, reach: i32) -> Option<i32> {
    [0i32, 1, -1, 2, -2].into_iter().filter(|s| s.abs() <= reach).find(|s| top(get, [x, y + s, z]))
}

/// Угол клетки: на сколько поверхность выше её верха и куда она наклонена (рост высоты вдоль X и Z).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Corner {
    pub h: f32,
    pub lean: [f32; 2],
}

/// Вокруг клетки нет ступеней: считать углы незачем. Почти весь город ровный, поэтому проверка дешёвая.
pub fn level_around(get: &impl Fn(Cell) -> B, c: Cell) -> bool {
    (0..25).all(|k| {
        let n = [c[0] + k % 5 - 2, c[1], c[2] + k / 5 - 2];
        !matches!(get(n), B::Air | B::Water) && soil(get([n[0], n[1] + 1, n[2]])).is_none()
    })
}

/// Углы клетки земли в порядке (0,0), (1,0), (1,1), (0,1) по X и Z. Клетка должна быть верхом земли.
pub fn corners(get: &impl Fn(Cell) -> B, c: Cell) -> [Corner; 4] {
    [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[sx, sz]| corner(get, c, sx, sz))
}

fn corner(get: &impl Fn(Cell) -> B, c: Cell, sx: i32, sz: i32) -> Corner {
    let flat = Corner::default();
    let own = get(c);
    let Some(kind) = soil(own).filter(|k| *k != Soil::Slab) else { return flat };
    // Четыре столбца вокруг угла: номера 1 и 2 по каждой оси из четырёх, крайние нужны для плавности.
    let (x0, z0) = (c[0] + sx - 2, c[2] + sz - 2);
    let mut v = [[0; 4]; 4];
    let mut hard: Vec<(i32, Soil)> = vec![];
    for j in 1..3 {
        for i in 1..3 {
            let (x, z) = (x0 + i, z0 + j);
            let own = (x == c[0]) as i32 + (z == c[2]) as i32;
            let Some(s) = (if own == 2 { Some(0) } else { level(get, x, z, c[1], 2 - own) }) else { return flat };
            v[j as usize][i as usize] = s;
            let k = soil(get([x, c[1] + s, z])).unwrap_or(Soil::Slab);
            if k != Soil::Soft {
                hard.push((s, k));
            }
        }
    }
    let lean = |v: [[i32; 4]; 4]| [v[1][2] + v[2][2] - v[1][1] - v[2][1], v[2][1] + v[2][2] - v[1][1] - v[1][2]].map(|d| d as f32 / 2.0);
    if kind == Soil::Road {
        // Дорога равняется только на дорогу: кромка тротуара над берегом остаётся на месте.
        let list: Vec<i32> = hard.iter().filter(|h| h.1 == Soil::Road).map(|h| h.0).collect();
        let h = list.iter().sum::<i32>() as f32 / list.len() as f32;
        return if list.iter().all(|s| *s == 0) { flat } else { Corner { h, lean: lean(v) } };
    }
    if !hard.is_empty() {
        // К плите выше себя поднимается только песок у воды: у крыльца и цоколя земля лежит ровно.
        if own != B::Sand && hard.iter().any(|h| h.1 == Soil::Slab && h.0 > 0) {
            return flat;
        }
        let h = hard.iter().map(|h| h.0).sum::<i32>() as f32 / hard.len() as f32;
        return Corner { h, lean: lean(v) };
    }
    for j in 0..4usize {
        for i in 0..4usize {
            if (1..3).contains(&i) && (1..3).contains(&j) {
                continue;
            }
            let (ni, nj) = (i.clamp(1, 2), j.clamp(1, 2));
            let near = v[nj][ni];
            let (x, z) = (x0 + i as i32, z0 + j as i32);
            let s = level(get, x, z, c[1] + near, if ni != i && nj != j { 2 } else { 1 });
            // За стеной и обрывом земля считается такой же, как здесь: перед ними склон выравнивается.
            v[j][i] = near + s.filter(|s| soil(get([x, c[1] + near + s, z])) != Some(Soil::Slab)).unwrap_or(0);
        }
    }
    const W: [f32; 4] = [0.125, 0.375, 0.375, 0.125];
    const D: [f32; 4] = [-0.25, -0.25, 0.25, 0.25];
    let sum = |a: &[f32; 4], b: &[f32; 4]| (0..16).map(|k| v[k / 4][k % 4] as f32 * a[k % 4] * b[k / 4]).sum::<f32>();
    let h = sum(&W, &W);
    Corner { h, lean: [sum(&D, &W), sum(&W, &D)] }
}

/// Куда поднимается лестница: туда, где следующая ступень выше или пол этажа. Номер стороны в `TURNS`.
pub fn climb(get: &impl Fn(Cell) -> B, c: Cell) -> usize {
    let at = |d: [i32; 3], y: i32, s: i32| get([c[0] + d[0] * s, c[1] + y, c[2] + d[2] * s]);
    let climbs = |k: usize| {
        let d = TURNS[k];
        let full = |b: B| b.solid() && b != B::Stair;
        // Рядом бывает встречный марш, и его крайняя ступень похожа на соседнюю. Свой марш узнают по второй ступени подряд.
        let run = |s: i32| if at(d, s, s) != B::Stair { 0 } else if at(d, 2 * s, 2 * s) == B::Stair { 6 } else { 4 };
        run(1) + run(-1) + i32::from(full(at(d, 0, 1)) && at(d, 1, 1) == B::Air) + i32::from(at(d, 0, -1) == B::Air)
    };
    (0..4).max_by_key(|&k| (climbs(k), 4 - k)).unwrap_or(0)
}

/// На сколько ступени под точкой ниже верха клетки лестницы: у нижнего края почти на блок, у верхнего вровень.
fn tread(get: &impl Fn(Cell) -> B, c: Cell, p: V3) -> f32 {
    let d = TURNS[climb(get, c)];
    let (x, z) = (p[0] - c[0] as f32 - 0.5, p[2] - c[2] as f32 - 0.5);
    let t = (x * d[0] as f32 + z * d[2] as f32 + 0.5).clamp(0.0, 1.0);
    let more = |s: i32| get([c[0] + d[0] * s, c[1] + s, c[2] + d[2] * s]) == B::Stair;
    // Нога стоит на доске, а не на прямой через края ступеней: в среднем это на полступеньки выше.
    let up = 0.125 * if more(-1) { 1.0 } else { (t * 8.0).min(1.0) } * if more(1) { 1.0 } else { ((1.0 - t) * 8.0).min(1.0) };
    t + up - 1.0
}

/// Верх земли под точкой: клетка не ниже чем на `deep` блоков под ногами.
pub fn under(get: &impl Fn(Cell) -> B, p: V3, deep: i32) -> Option<Cell> {
    let c = cell([p[0], p[1] - 0.5, p[2]]);
    (0..=deep).map(|n| [c[0], c[1] - n, c[2]]).find(|c| get(*c) != B::Air && get(*c) != B::Water).filter(|c| get(*c) == B::Stair || top(get, *c))
}

/// Верх мебели, которая нарисована ниже своего блока.
fn seat(b: B) -> Option<f32> {
    Some(match b {
        B::Bed | B::Nightstand => 0.52,
        B::Sofa | B::Armchair | B::Chair | B::Bench | B::Toilet => 0.45,
        B::Table | B::Desk | B::PingPong => 0.76,
        B::Vanity | B::Bath => 0.64,
        _ => return None,
    })
}
/// На чём стоит тело, если под ногами только низкая мебель: высота её нарисованного верха.
pub fn perch(get: &impl Fn(Cell) -> B, p: V3) -> Option<f32> {
    let y = (p[1] - 0.5).floor() as i32;
    let mut top: Option<f32> = None;
    for (x, z) in [(-0.29, -0.29), (0.29, -0.29), (-0.29, 0.29), (0.29, 0.29)] {
        let b = get([(p[0] + x).floor() as i32, y, (p[2] + z).floor() as i32]);
        if b.solid() {
            top = Some(top.unwrap_or(0.0).max(seat(b)?));
        }
    }
    top.map(|h| y as f32 + h)
}

/// На сколько нарисованная земля в точке выше блоков под ней. На ровном месте 0, на лестнице до блока ниже, на кровати до её матраса.
pub fn lift(get: &impl Fn(Cell) -> B, p: V3) -> f32 {
    if let Some(y) = perch(get, p) {
        return y - p[1];
    }
    under(get, p, 2).map_or(0.0, |c| rise(get, c, p))
}
/// Высота нарисованной земли под точкой, если ноги над ней невысоко.
pub fn surface(get: &impl Fn(Cell) -> B, p: V3) -> Option<f32> {
    under(get, p, 2).map(|c| (c[1] + 1) as f32 + rise(get, c, p))
}
fn rise(get: &impl Fn(Cell) -> B, c: Cell, p: V3) -> f32 {
    if get(c) == B::Stair {
        return tread(get, c, p);
    }
    if level_around(get, c) {
        return 0.0;
    }
    let h = corners(get, c).map(|c| c.h);
    let (x, z) = (p[0] - c[0] as f32, p[2] - c[2] as f32);
    let (a, b) = (h[0] + (h[1] - h[0]) * x, h[3] + (h[2] - h[3]) * x);
    a + (b - a) * z
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Склон в одну сторону: ступень через каждые `run` блоков.
    fn slope(run: i32) -> impl Fn(Cell) -> B {
        move |[x, y, _]| if y <= 20 + x.div_euclid(run) { B::Grass } else { B::Air }
    }

    /// Поверхность непрерывна через границы клеток и не уходит от блоков дальше чем на блок.
    #[test]
    fn slope_has_no_steps() {
        for run in 1..=5 {
            let get = slope(run);
            let at = |x: f32| {
                let c = [x.floor() as i32, 20 + (x.floor() as i32).div_euclid(run), 3];
                let up = lift(&get, [x, c[1] as f32 + 1.0, 3.4]);
                assert!(up.abs() <= 1.2);
                c[1] as f32 + 1.0 + up
            };
            let mut last = at(0.01);
            for k in 1..400 {
                let now = at(0.01 + k as f32 * 0.05);
                assert!(now >= last - 1e-4 && now - last < 0.05 * 2.0 / run as f32 + 1e-3, "ступень {run}: {last} -> {now}");
                last = now;
            }
        }
    }

    /// Марш в четыре ступени от пола до пола: ноги поднимаются ровно, без скачков ни внизу, ни вверху.
    #[test]
    fn stairs_have_no_jumps() {
        for d in TURNS {
            let along = |c: Cell| c[0] * d[0] + c[2] * d[2];
            let get = |c: Cell| match along(c) {
                n if n < 0 => if c[1] < 20 { B::Tile } else { B::Air },
                n if n < 4 => if c[1] == 20 + n { B::Stair } else { B::Air },
                _ => if c[1] == 23 { B::Tile } else { B::Air },
            };
            let mut last = 20.0;
            for k in 0..700 {
                let s = -1.5 + k as f32 * 0.01;
                // Место ног: верх блока под ними.
                let p = [0.5 + d[0] as f32 * s, 0.0, 0.5 + d[2] as f32 * s];
                let c = cell(p);
                let y = (19..25).rev().find(|y| get([c[0], *y, c[2]]) != B::Air).unwrap() + 1;
                let now = surface(&get, [p[0], y as f32, p[2]]).unwrap_or(y as f32);
                assert!(now >= last - 1e-3 && now - last < 0.035, "{d:?} {s}: {last} -> {now}");
                last = now;
            }
            assert_eq!(last, 24.0);
        }
    }

    /// Кровать и стол нарисованы ниже своего блока: стоящий на них опускается до матраса и столешницы.
    /// У стены и на краю, где под ногой ещё и полный блок, его держит этот блок. С пола рядом никто никуда не сдвигается.
    #[test]
    fn furniture_holds_at_its_drawn_top() {
        let get = |c: Cell| match c {
            [_, ..=9, _] => B::Parquet,
            [3 | 4, 10, 3] => B::Bed,
            [6, 10, 3] => B::Table,
            [7, 10, 3] => B::Wood,
            _ => B::Air,
        };
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        assert!(near(lift(&get, [4.0, 11.0, 3.5]), -0.48) && near(lift(&get, [4.9, 11.0, 3.5]), -0.48), "матрас один и тот же и на краю");
        assert!(near(lift(&get, [6.5, 11.0, 3.5]), -0.24));
        assert!(near(lift(&get, [6.9, 11.0, 3.5]), 0.0), "держит шкаф рядом");
        assert!(near(lift(&get, [5.4, 10.0, 3.5]), 0.0), "на полу у кровати");
    }

    /// Угол, у которого сошлись три высоты, все четыре клетки видят одинаково.
    #[test]
    fn corners_agree() {
        let mut rng = Rng::new(3);
        for _ in 0..300 {
            let bumps: Vec<i32> = (0..64).map(|_| rng.range(0, 2)).collect();
            // Высота растёт к углу, соседние столбцы отличаются не больше чем на ступень.
            let high = |x: i32, z: i32| 20 + (x + z).div_euclid(3) + bumps[(x.rem_euclid(8) + z.rem_euclid(8) * 8) as usize] * i32::from((x + z).rem_euclid(3) == 1) * i32::from(x % 2 == 0);
            let get = |[x, y, z]: Cell| if y <= high(x, z) { B::Grass } else { B::Air };
            let around = [[3, 3], [4, 3], [4, 4], [3, 4]];
            let at = around.map(|[x, z]| high(x, z));
            if (0..4).any(|k| (at[k] - at[(k + 1) % 4]).abs() > 1) {
                continue;
            }
            let h: [f32; 4] = std::array::from_fn(|k| at[k] as f32 + corners(&get, [around[k][0], at[k], around[k][1]])[(k + 2) % 4].h);
            assert!(h.iter().all(|v| (v - h[0]).abs() < 1e-4), "{at:?} {h:?}");
        }
    }

    /// Ровная земля, двор у стены и плиты остаются на месте до бита.
    #[test]
    fn flat_stays_flat() {
        let get = |[x, y, _]: Cell| match y {
            ..=8 => B::Grass,
            9..=14 if x >= 10 => B::Brick,
            _ => B::Air,
        };
        assert!((0..10).all(|x| corners(&get, [x, 8, 4]) == [Corner::default(); 4]));
        let steps = |[x, y, _]: Cell| if y <= 8 + x { B::Granite } else { B::Air };
        assert!((0..10).all(|x| corners(&steps, [x, 8 + x, 4]) == [Corner::default(); 4]));
    }

    /// Песок у воды поднимается к кромке набережной и уходит под воду, а сама кромка стоит.
    #[test]
    fn bank_meets_the_pavement() {
        let get = |[x, y, _]: Cell| match (x, y) {
            (..=9, ..=8) => B::Walk,
            (10, ..=7) => B::Sand,
            (11.., ..=6) => B::Sand,
            (11.., 7) => B::Water,
            _ => B::Air,
        };
        assert_eq!(corners(&get, [9, 8, 4]), [Corner::default(); 4]);
        let h = corners(&get, [10, 7, 4]).map(|c| c.h);
        assert!(h[0] == 1.0 && h[3] == 1.0 && h[1] < -0.3 && h[2] == h[1], "{h:?}");
    }
}
