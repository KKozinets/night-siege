//! Погода: дождь, гроза и туман. Одна на всех, её ведёт партия своим генератором случайных чисел.
//! Прячет шаги и людей, мочит и холодит, наполняет бутылки. Числа в data/weather.ron.
use crate::*;

/// Что сейчас надвигается или идёт.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub enum Sky {
    #[default]
    Clear,
    Rain,
    Storm,
    Fog,
}

/// Сила непогоды прямо сейчас, каждая от 0 до 1. Меняется плавно, это же видит клиент.
#[derive(Clone, Copy, PartialEq, Default, Debug, Serialize, Deserialize)]
pub struct Air {
    pub cloud: f32,
    pub rain: f32,
    pub fog: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Weather {
    pub air: Air,
    pub sky: Sky,
    /// До какой силы разойдётся то, что идёт.
    pub power: f32,
    /// Секунд до смены погоды.
    pub left: f32,
    /// Последняя молния: где и сколько секунд назад.
    pub bolt: Option<(V3, f32)>,
    /// Секунд до следующей молнии.
    pub next: f32,
    /// Клетки, где под дождём стоят пустые бутылки, и сколько часов ливня в них уже набралось.
    pub vessels: Vec<(Cell, f32)>,
    pub rng: Rng,
}

/// Блок держит дождь. Решётки и столбы не держат.
pub fn sheds(b: B) -> bool {
    !b.clear() || matches!(b, B::Glass | B::Grate | B::CarGlass)
}
/// Над клеткой ничего нет до самого неба: туда попадает дождь.
pub fn open_sky(w: &World, c: Cell) -> bool {
    (c[1] + 1..NY).all(|y| !sheds(w.get([c[0], y, c[2]])))
}

fn toward(v: &mut f32, to: f32, by: f32) {
    *v += (to - *v).clamp(-by, by);
}
fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

impl Weather {
    pub(crate) fn new(seed: u64, r: &Rules) -> Self {
        let mut rng = Rng::new(seed ^ 0x5C1E5);
        let left = between(&mut rng, r.weather.first) * r.hour;
        Weather { air: Air::default(), sky: Sky::Clear, power: 0.0, left, bolt: None, next: 0.0, vessels: vec![], rng }
    }

    /// Ход погоды за шаг. Ответ — куда ударила молния, если ударила.
    fn step(&mut self, dt: f32, clock: f32, near: V3, land: &World, r: &Rules) -> Option<V3> {
        let w = &r.weather;
        let rng = &mut self.rng;
        self.left -= dt;
        if self.left <= 0.0 {
            let ripe: Vec<&rules::Front> = w.fronts.iter().filter(|f| self.sky == Sky::Clear && f.from.0 <= clock && clock < f.from.1).collect();
            let mut k = rng.f() * ripe.iter().map(|f| f.weight).sum::<f32>();
            let next = ripe.iter().find(|f| {
                k -= f.weight;
                k < 0.0
            });
            (self.sky, self.power, self.left) = match next {
                Some(f) => (f.sky, between(rng, f.power), between(rng, f.hours) * r.hour),
                None => (Sky::Clear, 0.0, between(rng, w.gap) * r.hour),
            };
        }
        let wet = matches!(self.sky, Sky::Rain | Sky::Storm);
        let by = |hours: f32| dt / (hours * r.hour);
        let a = &mut self.air;
        // Тучи расходятся последними, а дождь ждёт, пока они соберутся.
        toward(&mut a.cloud, if wet || a.rain > 0.0 { 1.0 } else { 0.0 }, by(w.pace.cloud));
        toward(&mut a.rain, if wet && a.cloud >= 1.0 { self.power } else { 0.0 }, by(w.pace.rain));
        toward(&mut a.fog, if self.sky == Sky::Fog { self.power } else { 0.0 }, by(w.pace.fog));
        if let Some(b) = &mut self.bolt {
            b.1 += dt;
        }
        let mut hit = None;
        if self.sky == Sky::Storm && a.rain > 0.3 {
            self.next -= dt;
            if self.next <= 0.0 {
                self.next = between(rng, w.thunder.every);
                let (s, c) = math::sin_cos(rng.f() * std::f32::consts::TAU);
                let d = between(rng, w.thunder.far);
                let (x, z) = ((near[0] + s * d).clamp(1.0, NX as f32 - 1.0), (near[2] + c * d).clamp(1.0, NZ as f32 - 1.0));
                let at = [x, land.level(x as i32, z as i32) as f32 + 1.0, z];
                self.bolt = Some((at, 0.0));
                hit = Some(at);
            }
        }
        hit
    }

    /// Гремит ли гром в этом месте.
    pub fn thunders(&self, at: V3, r: &Rules) -> bool {
        let t = &r.weather.thunder;
        self.bolt.is_some_and(|(p, age)| (0.0..t.lasts).contains(&(age - dist(p, at) / t.speed)))
    }
    /// Какая доля дальности зрения остаётся.
    pub fn haze(&self, r: &Rules) -> f32 {
        let s = &r.weather.sight;
        lerp(1.0, s.rain, self.air.rain) * lerp(1.0, s.fog, self.air.fog)
    }
}
fn between(rng: &mut Rng, v: (f32, f32)) -> f32 {
    lerp(v.0, v.1, rng.f())
}

impl Game {
    pub(crate) fn weather_step(&mut self, dt: f32) {
        let was = self.weather.air.rain;
        let near = self.players.iter().find(|p| p.up()).or(self.players.first()).map_or(mid(self.c.start), |p| p.p);
        if let Some(at) = self.weather.step(dt, self.clock, near, &self.c.w, &self.rules) {
            self.fx.push((Fx::Thunder, at));
        }
        // В погоне тела видят дальше обычного, но не сквозь дождь и туман.
        self.rules.horde.eyes.chase = self.rules.chase * self.weather.haze(&self.rules);
        let rain = self.weather.air.rain;
        if was < 0.1 && rain >= 0.1 {
            let storm = self.weather.sky == Sky::Storm;
            for k in 0..self.players.len() {
                if storm {
                    self.say(k, "Гроза. Под раскат грома выстрел слышно не так далеко");
                }
                if self.players[k].has(Item::Bottle) > 0 {
                    self.say(k, "Пошёл дождь. Выложите пустые бутылки под открытое небо, они наполнятся");
                }
            }
        }
        // Раз в секунду: небо над бутылками проверяется до самого верха.
        if self.time as i32 != (self.time - dt) as i32 {
            self.fill_vessels(rain / self.rules.hour);
        }
    }

    /// Бутылки под дождём набирают воду; hours — сколько часов ливня прошло. Выпитое и забранное начинается заново.
    fn fill_vessels(&mut self, hours: f32) {
        if hours <= 0.0 && self.weather.vessels.is_empty() {
            return;
        }
        let mut old = std::mem::take(&mut self.weather.vessels);
        old.retain(|v| self.drops.iter().any(|d| d.item == Item::Bottle && cell(d.p) == v.0));
        for n in 0..self.drops.len() {
            let c = cell(self.drops[n].p);
            if hours > 0.0 && self.drops[n].item == Item::Bottle && old.iter().all(|v| v.0 != c) && open_sky(&self.c.w, c) {
                old.push((c, 0.0));
            }
        }
        let full = self.rules.weather.fill;
        for v in &mut old {
            if !open_sky(&self.c.w, v.0) {
                continue;
            }
            v.1 += hours;
            if v.1 >= full {
                self.drops.iter_mut().filter(|d| d.item == Item::Bottle && cell(d.p) == v.0).for_each(|d| d.item = Item::RawWater);
            }
        }
        old.retain(|v| v.1 < full);
        self.weather.vessels = old;
    }

    /// Какая доля радиуса остаётся звуку в этом месте: его глушат дождь и гром.
    pub fn hush(&self, at: V3, quiet: bool) -> f32 {
        let w = &self.rules.weather;
        let rain = self.weather.air.rain;
        if rain <= 0.0 {
            return 1.0;
        }
        let c = cell([at[0], at[1] + 0.1, at[2]]);
        let rain = rain * if open_sky(&self.c.w, c) { 1.0 } else { w.hush.roof };
        let k = lerp(1.0, if quiet { w.hush.quiet } else { w.hush.loud }, rain);
        if self.weather.thunders(at, &self.rules) { k.min(w.thunder.hush) } else { k }
    }

    /// Льёт ли на человека, от 0 до 1.
    pub fn rained_on(&self, k: usize) -> f32 {
        let rain = self.weather.air.rain;
        if rain > 0.0 && open_sky(&self.c.w, cell(self.players[k].p)) { rain } else { 0.0 }
    }

    /// Дальность зрения с поправкой на погоду: вблизи она не прячет.
    pub(crate) fn through_air(&self, far: f32) -> f32 {
        (far * self.weather.haze(&self.rules)).max(far.min(self.rules.weather.sight.near))
    }
}
