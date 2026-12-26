//! Частный дом: из нескольких частей разной высоты под общей крышей, с крыльцом, верандой, гаражом, на цоколе или без.
//!
//! Части (`Vol`) — прямоугольники с общими стенами. Внутри главной прихожая с лестницей и комнаты, остальные части
//! становятся комнатами той же семьи или гаражом со своими воротами.
use crate::chambers::ROOMY;
use crate::city::*;
use crate::houses::*;
use crate::roofs::*;
use crate::rooms::*;
use world::*;

/// Каким бывает частный дом.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Villa {
    /// Деревянный, обычно в один этаж.
    Log,
    /// Кирпичный или оштукатуренный.
    Brick,
    /// Большой, в два этажа, с гаражом.
    Manor,
    /// Лёгкий, с верандой и жильём под крышей.
    Dacha,
}

/// Часть дома.
#[derive(Clone, Copy)]
struct Vol {
    r: Rect,
    floors: i32,
    top: Top,
    /// Гараж: с домом не соединён.
    car: bool,
}

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

fn within(r: Rect) -> Rect {
    Rect::new(r.x0 + 1, r.z0 + 1, r.x1 - 1, r.z1 - 1)
}

impl City {
    /// Дом во весь прямоугольник r вместе с верандой; крыльцо выступает перед ним ещё на две-три клетки. Возвращает этажи, входную дверь и ворота гаража.
    pub(crate) fn villa(&mut self, r: Rect, face: u8, style: Villa) -> (i32, (i32, i32), Option<(i32, i32)>) {
        let rich = self.rich.min(2);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let mut p = Pen::new(r, face);
        if self.r.chance(0.5) {
            p = p.mirror(w);
        }
        let mut look = Look::of(&mut self.r, Era::Manor, rich);
        let wood = matches!(style, Villa::Log | Villa::Dacha);
        if wood {
            // В бедном квартале доска без наличников, фундамент из бетона.
            (look.wall, look.base, look.trim) = self.r.pick(if rich == 0 {
                &[(B::WoodD, B::Concrete, B::WoodD), (B::Wood, B::Concrete, B::Wood), (B::WoodD, B::Brick, B::Wood), (B::Wood, B::Concrete, B::WoodD), (B::StuccoG, B::Concrete, B::WoodD)][..]
            } else {
                &[(B::Wood, B::Brick, B::WoodD), (B::WoodD, B::Brick, B::Wood), (B::Wood, B::Concrete, B::Siding), (B::Siding, B::Brick, B::WoodD), (B::WoodD, B::Concrete, B::Siding), (B::StuccoG, B::Brick, B::WoodD)]
            });
            look.panes = self.r.pick(if rich == 0 { &[Panes::Small, Panes::Small, Panes::Pair] } else { &[Panes::Small, Panes::Pair, Panes::Mixed] });
            look.skin = self.r.pick(&[Skin::Plain, Skin::Belts, Skin::Plain]);
        }
        look.top = self.r.pick(match style {
            Villa::Log => &[Top::Gable, Top::Gable, Top::Hip][..],
            Villa::Dacha => &[Top::Mansard, Top::Gable, Top::Mansard],
            Villa::Brick => &[Top::Gable, Top::Hip, Top::Gable, Top::Mansard],
            Villa::Manor => &[Top::Gable, Top::Hip, Top::Mansard, Top::Hip],
        });
        look.tiles = self.r.pick(match rich {
            0 => &[B::Roof, B::Metal, B::WoodD, B::Roof][..],
            2 => &[B::RoofR, B::Roof, B::RoofR],
            _ if wood => &[B::RoofR, B::Metal, B::WoodD, B::Roof],
            _ => &[B::RoofR, B::Roof, B::Metal, B::RoofR],
        });
        let floors = match style {
            Villa::Manor => 2,
            Villa::Brick => self.r.pick([&[1, 1, 1], &[1, 1, 2], &[2, 2, 1]][rich as usize]),
            Villa::Log => self.r.pick(if rich == 0 { &[1, 1, 1, 1] } else { &[1, 1, 1, 2] }),
            Villa::Dacha => 1,
        };

        // Из чего сложен дом. Фасад главной части стоит на строке z0, перед ней крыло или веранда.
        let k = self.r.range(4, 6);
        let (mut vols, mut veranda) = (vec![], None);
        let vol = |r: Rect, floors: i32, top: Top| Vol { r, floors, top, car: false };
        let main_top = look.top;
        let shapes: &[i32] = match rich {
            0 => if style == Villa::Dacha { &[5, 8, 8, 5] } else { &[8, 8, 8, 0, 1, 3] },
            2 if w >= 16 && floors == 2 => &[0, 1, 3, 3, 4, 4, 6, 7, 7],
            _ if w >= 16 && floors == 2 => &[0, 1, 3, 4, 4, 2, 6, 7],
            _ if style == Villa::Dacha => &[0, 5, 5, 2],
            _ => &[0, 0, 1, 2, 3, 3, 5, 6, 6],
        };
        let shape = match self.r.pick(shapes) {
            // Рядом с гаражом главной части нужно не меньше десяти клеток: прихожая и комната.
            3 if w < 15 => 1,
            // Крылья в обе стороны и пристройки с двух боков требуют места.
            6 if d < 16 => 0,
            7 if w < 20 => if w < 15 { 1 } else { 3 },
            s => s,
        };
        match shape {
            // Крыло к улице, во входящем углу веранда.
            0 => {
                let aw = self.r.range(6, (w / 2).max(6) + 1);
                vols.push(vol(Rect::new(0, k, w - 1, d - 1), floors, main_top));
                vols.push(vol(Rect::new(w - aw, 0, w - 1, k), if self.r.chance(0.7) { floors } else { 1 }, Top::Across));
                veranda = self.r.chance(0.6).then(|| Rect::new(0, 0, w - aw - 1, k - 1));
            }
            // Крыло во двор.
            1 => {
                let aw = self.r.range(6, (w / 2).max(6) + 2);
                let md = (d - 4).clamp(9, 11);
                vols.push(vol(Rect::new(0, 0, w - 1, md - 1), floors, main_top));
                if d - md >= 4 {
                    vols.push(vol(Rect::new(w - aw, md - 1, w - 1, d - 1), self.r.range(1, floors + 1), Top::Across));
                }
            }
            // Выступ посередине.
            2 => {
                let aw = self.r.range(6, 9);
                let a = self.r.range(5, (w - aw - 1).max(6)).min(w - aw);
                vols.push(vol(Rect::new(0, 4, w - 1, d - 1), floors, main_top));
                vols.push(vol(Rect::new(a, 0, a + aw - 1, 4), floors, Top::Across));
            }
            // Низкая пристройка сбоку: гараж или кухня.
            3 => {
                let aw = self.r.range(5, 7);
                let z = self.r.range(0, 3);
                let car = style != Villa::Log && self.r.chance([0.4, 0.75, 0.95][rich as usize]);
                vols.push(vol(Rect::new(0, 0, w - aw, d - 1), floors, main_top));
                vols.push(Vol { car, ..vol(Rect::new(w - aw, z, w - 1, (z + self.r.range(7, 10)).min(d - 1)), 1, if car { Top::Across } else { Top::Gable }) });
            }
            // Два крыла по бокам парадного входа.
            4 => {
                let aw = self.r.range(6, 8);
                vols.push(vol(Rect::new(0, k, w - 1, d - 1), 2, main_top));
                let n = self.r.range(1, 3);
                vols.push(vol(Rect::new(0, 0, aw - 1, k), n, Top::Across));
                vols.push(vol(Rect::new(w - aw, 0, w - 1, k), n, Top::Across));
                veranda = self.r.chance(0.7).then(|| Rect::new(aw, 1, w - aw - 1, k - 1));
            }
            // Уступами: крыло к улице с одного края, крыло во двор с другого.
            6 => {
                let (aw, bw) = (self.r.range(6, (w / 2).max(6) + 1), self.r.range(6, (w / 2).max(6) + 1));
                let md = d - k - 4;
                vols.push(vol(Rect::new(0, k, w - 1, k + md - 1), floors, main_top));
                vols.push(vol(Rect::new(w - aw, 0, w - 1, k), self.r.range(1, floors + 1), Top::Across));
                vols.push(vol(Rect::new(0, k + md - 1, bw - 1, d - 1), self.r.range(1, floors + 1), Top::Across));
                veranda = self.r.chance(0.5).then(|| Rect::new(0, 0, w - aw - 1, k - 1));
            }
            // Низкие пристройки с двух сторон: гараж и кухня.
            7 => {
                let (aw, z, n) = (self.r.range(5, 7), self.r.range(1, 3), self.r.range(7, 10));
                vols.push(vol(Rect::new(4, 0, w - aw, d - 1), floors, main_top));
                vols.push(Vol { car: true, ..vol(Rect::new(w - aw, z, w - 1, (z + n).min(d - 1)), 1, Top::Across) });
                vols.push(vol(Rect::new(0, z + 1, 4, (z + n).min(d - 1)), 1, Top::Gable));
            }
            // Простая коробка под одной крышей.
            8 => vols.push(vol(Rect::new(0, 0, w - 1, d - 1), floors, main_top)),
            // Веранда во весь фасад.
            _ => {
                vols.push(vol(Rect::new(0, 3, w - 1, d - 1), floors, main_top));
                veranda = Some(Rect::new(0, 0, w - 1, 2));
            }
        }
        // Крыло, в котором не встанет комната, не строят.
        let main = vols[0].r;
        let mut first = true;
        vols.retain(|v| {
            let q = within(v.r);
            std::mem::take(&mut first) || v.car || q.w().min(q.d()) >= 3 && q.w() * q.d() >= ROOMY
        });
        if main.d() >= 13 {
            look.soft = true;
        }
        // Цоколь поднимает дом на блок. Эркеры и башенки бывают только у домов на земле.
        let lift = i32::from(self.r.chance(if wood { 0.75 } else { 0.55 }));
        let y0 = G + 1 + lift;

        // Прихожая с лестницей: с краю или, если крыльев два, посередине. В одноэтажном доме её может не быть.
        let hw = if main.w() >= 13 { 4 } else { 3 };
        let stairs = floors > 1 || matches!(main_top, Top::Gable | Top::Mansard) && main.d() >= 9 && main.w() >= 11 && self.r.chance(0.7);
        let hu = match shape {
            4 => (w - hw) / 2,
            // Кухня пристроена слева, поэтому комнаты с той стороны, а прихожая у гаража.
            7 => main.x1 - hw,
            _ => main.x0 + 1,
        };
        let hall = stairs.then(|| Rect::new(hu, main.z0 + 1, hu + hw - 1, main.z1 - 1));
        let rooms: Vec<Rect> = match hall {
            None => vec![within(main)],
            Some(h) => [Rect::new(h.x1 + 2, main.z0 + 1, main.x1 - 1, main.z1 - 1), Rect::new(main.x0 + 1, main.z0 + 1, h.x0 - 2, main.z1 - 1)].into_iter().filter(|r| r.w() >= 3).collect(),
        };
        // Дверь на улицу: из прихожей или из комнаты там, где фасад не закрыт крылом.
        let door = match hall {
            Some(h) => {
                // Если перед дверью стоит боковая стена крыла, дверь сдвигают туда, где перед ней свободно.
                let shut = |u: i32| vols[1..].iter().any(|v| v.r.has(u, main.z0 - 1));
                let u = h.x1 - i32::from(hw == 4 && self.r.chance(0.5));
                if shut(u) { (h.x0..=h.x1).rev().find(|&u| !shut(u)).unwrap_or(u) } else { u }
            }
            None => {
                let can: Vec<i32> = (main.x0 + 2..main.x1 - 1).filter(|&u| !vols[1..].iter().any(|v| v.r.z0 < main.z0 && u >= v.r.x0 - 1 && u <= v.r.x1 + 1)).collect();
                if can.is_empty() { main.x0 + 2 } else { self.r.pick(&can) }
            }
        };

        let tall = !wood && self.r.chance(0.75);
        for v in &vols {
            self.build(p.rect((v.r.x0, v.r.z0), (v.r.x1, v.r.z1)));
        }
        // Кто здесь жил: в частном доме это видно по достатку.
        self.theme = match (rich, self.r.range(0, 10)) {
            (0, 0..=2) => Theme::Drunk,
            (2, 0..=5) => Theme::Rich,
            _ => Theme::Plain,
        };
        let foot = |f: i32, u: i32, v: i32| vols.iter().any(|q| q.floors > f && q.r.has(u, v));
        for f in 0..floors {
            let y = y0 + f * FLOOR;
            let edge = |u: i32, v: i32| (-1..=1).any(|a| (-1..=1).any(|b| !foot(f, u + a, v + b)));
            for u in 0..w {
                for v in 0..d {
                    if !foot(f, u, v) {
                        continue;
                    }
                    let rim = edge(u, v);
                    if f == 0 {
                        (G..y - 1).for_each(|y| self.put(p, u, y, v, B::Dirt));
                    }
                    let (x, z) = (!foot(f, u - 1, v) || !foot(f, u + 1, v), !foot(f, u, v - 1) || !foot(f, u, v + 1));
                    let (k, len) = if z { (u, w) } else { (v, d) };
                    let bay = if x != z && look.panes.at(k, len) { Bay::Pane } else { Bay::Pier };
                    let slab = if !rim { B::Floor } else if f == 0 { look.base } else { look.skin(k, len, f, -1, 2, bay) };
                    self.put(p, u, y - 1, v, slab);
                    for h in 0..3 {
                        let post = wood && x && z && look.wall != B::StuccoG;
                        // Наличник вокруг окна.
                        let frame = wood && h == 1 && x != z && (look.panes.at(k - 1, len) || look.panes.at(k + 1, len));
                        let b = if !rim { B::Wallpaper } else if bay == Bay::Pane && (h == 1 || h == 2 && tall) { B::Glass } else if post { B::Log } else if frame { look.trim } else { look.skin(k, len, f, h, 1, bay) };
                        self.put(p, u, y + h, v, b);
                    }
                }
            }
            let mut areas = rooms.clone();
            areas.extend(vols[1..].iter().filter(|q| q.floors > f).map(|q| within(q.r)));
            for q in areas.iter().chain(&hall) {
                for u in q.x0..=q.x1 {
                    for v in q.z0..=q.z1 {
                        if !edge(u, v) {
                            (0..3).for_each(|h| self.put(p, u, y + h, v, B::Air));
                        }
                    }
                }
            }
            // Окно, в которое упёрлась стена, закладывают.
            for u in 0..w {
                for v in 0..d {
                    if self.look(p, u, y + 1, v) == B::Glass && foot(f, u, v) && !SIDES.iter().any(|s| foot(f, u + s.0, v + s.1) && self.look(p, u + s.0, y + 1, v + s.1) == B::Air) {
                        (1..3).for_each(|h| self.put(p, u, y + h, v, look.wall));
                    }
                }
            }
            let near = |a: Rect, b: Rect| a.x0 - 2 <= b.x1 && b.x0 - 2 <= a.x1 && a.z0 - 2 <= b.z1 && b.z0 - 2 <= a.z1;
            let pier = |along: bool, k: i32| !look.panes.at(k, if along { w } else { d });
            for (i, area) in rooms.iter().enumerate() {
                let more: Vec<Rect> = vols[1..].iter().filter(|q| q.floors > f && !q.car).map(|q| within(q.r)).filter(|q| near(*q, *area) && q.w() >= 2 && q.d() >= 1).collect();
                let e = match hall {
                    Some(h) => {
                        let (wall, dir) = if area.x0 > h.x1 { (h.x1 + 1, 1) } else { (h.x0 - 1, -1) };
                        // Рядом с маршем двери нет.
                        let free: Vec<i32> = (h.z0..=h.z1).filter(|v| dir > 0 || !(self.rise_at(main)..self.rise_at(main) + 4).contains(v)).collect();
                        let v = self.r.pick(&free);
                        let arch = f == 0 && self.r.chance(0.4);
                        (0..2).for_each(|h| self.put(p, wall, y + h, v, if arch { B::Air } else { B::Door }));
                        Entry { at: (wall + dir, v), dir: (dir, 0), pier: &pier, shared: false, inner: true, more: &more }
                    }
                    None => Entry { at: (door, main.z0 + 1), dir: (0, 1), pier: &pier, shared: false, inner: false, more: &more },
                };
                if floors == 1 && !stairs {
                    self.dwell(p, y, *area, e, Kind::Village);
                } else {
                    self.level(p, y, *area, e, f > 0 || i > 0);
                }
            }
        }
        self.theme = Theme::Plain;
        // Перекрытие под крышей: у каждой части своё, над верхним этажом. Без него между стеной и скатом видно небо.
        for u in 0..w {
            for v in 0..d {
                let Some(f) = (0..floors).rev().find(|&f| foot(f, u, v)) else { continue };
                let rim = (-1..=1).any(|a| (-1..=1).any(|b| !foot(f, u + a, v + b)));
                self.put(p, u, y0 + f * FLOOR + 3, v, if rim { look.wall } else { B::Floor });
            }
        }
        // На чердак поднимаются только там, где под коньком можно выпрямиться.
        let attic = hall.is_some() && matches!(main_top, Top::Gable | Top::Mansard) && main.d() >= 9 && !look.soft;
        if let Some(h) = hall {
            let v = self.rise_at(main);
            for f in 0..if attic { floors } else { floors - 1 } {
                (h.x0..=h.x1 - 2).for_each(|u| self.flight(p, y0 + f * FLOOR, (u, v), (0, 1)));
            }
        }
        let mut gates = None;
        for g in vols[1..].iter().filter(|v| v.car) {
            self.garage(p, g.r, y0, &look);
            gates = Some(p.at((g.r.x0 + g.r.x1) / 2, g.r.z0));
        }
        self.entry(p, door, y0, main.z0, 0.3);

        // Крыши: сначала низкие части, их скаты упираются в стены высоких.
        for n in 1..=floors {
            // Крыло той же высоты тянется до конька главной части: чердак у них общий.
            let mid = (main.z0 + main.z1) / 2;
            let reach = |v: &Vol| if v.top != Top::Across || v.car || n < floors { v.r } else if v.r.z0 < main.z0 { Rect::new(v.r.x0, v.r.z0, v.r.x1, mid) } else if v.r.z1 > main.z1 { Rect::new(v.r.x0, mid, v.r.x1, v.r.z1) } else { v.r };
            let mut parts: Vec<Part> = vols.iter().filter(|v| v.floors == n).map(|v| Part::new(reach(v), v.top, look.soft)).collect();
            if n == floors && main_top != Top::Hip && main.d() >= 10 {
                for k in 0..self.r.range(0, 1 + main.w() / 6) {
                    let u = main.x0 + 3 + k * 5 + self.r.range(0, 2);
                    if u + 3 < main.x1 && !vols[1..].iter().any(|q| q.floors == n && u + 2 >= q.r.x0 && u - 2 <= q.r.x1) {
                        parts.push(Part::dormer(u, main.z0 + 1, (main.z0 + main.z1) / 2, look.soft));
                    }
                }
            }
            self.cap(p, &parts, y0 + n * FLOOR, (look.tiles, look.wall), n < floors, &|u, v| foot(n, u, v));
        }
        let top = y0 + floors * FLOOR;
        if attic {
            for _ in 0..2 {
                self.loft(p, main, top, Rect::new(hu - 1, main.z0, hu + hw, main.z1), Kind::Village);
            }
        }
        self.attics(p, (w, d), top, look.wall, &|u, v| foot(floors - 1, u, v));
        // Труба над серединой дома.
        if self.r.chance(0.7) {
            let (u, v) = (self.r.range(main.x1 - 5, main.x1 - 2), (main.z0 + main.z1) / 2 + 1);
            if let Some(h) = (top..top + 10).rev().find(|&h| self.look(p, u, h, v) != B::Air) {
                (h + 1..h + 3).for_each(|h| self.put(p, u, h, v, B::Brick));
            }
        }
        if let Some(q) = veranda {
            self.veranda(p, q, y0, door, &look, &|u, v| foot(0, u, v));
        } else {
            self.steps(p, (door, main.z0 - 1), y0, &look, true);
        }
        if lift == 0 && !wood && rich > 0 && shape != 4 && self.r.chance(0.5) {
            // Эркер или башенка на углу у комнат.
            if veranda.is_none() && self.r.chance(0.5) {
                self.turret(p, (main.x1, main.z0), (0, floors), &look, &|u, v| foot(0, u, v));
            }
        }
        // Навесы под карнизом: стоя на них, до карниза не выпрямиться и до комнат не дойти, поэтому карниза там нет.
        for f in 1..floors {
            let y = G + 1 + f * FLOOR;
            for u in 0..w {
                for v in 0..d {
                    let (x, z) = p.at(u, v);
                    if !foot(f, u, v) && self.w.stand([x, y, z]) {
                        (y + 1..y + 8).for_each(|h| if self.look(p, u, h, v) == look.tiles { self.put(p, u, h, v, B::Air) });
                    }
                }
            }
        }
        (floors, p.at(door, main.z0), gates)
    }

    /// Строка первой ступени в прихожей: выход с марша приходится под конёк.
    fn rise_at(&self, main: Rect) -> i32 {
        (main.z0 + main.d() / 2 - 2).max(main.z0 + 2)
    }

    /// Гараж: ворота к улице, верстак, полки, ящики.
    fn garage(&mut self, p: Pen, r: Rect, y: i32, look: &Look) {
        let q = within(r);
        let mid = (r.x0 + r.x1) / 2;
        for u in q.x0..=q.x1 {
            (q.z0..=q.z1).for_each(|v| self.put(p, u, y - 1, v, B::Concrete));
            // Окон в воротах нет.
            (0..3).for_each(|h| self.put(p, u, y + h, r.z0, look.wall));
        }
        for u in mid - 1..=mid + 1 {
            if u > r.x0 && u < r.x1 {
                self.door(p, u, y, r.z0);
                if y > G + 1 {
                    // Пандус из ступеней перед воротами.
                    self.put(p, u, G + 1, r.z0 - 1, B::Stair);
                    self.over(p, u, r.z0 - 1);
                }
            }
        }
        let rm = Room::new(q, vec![(mid, q.z0), (mid - 1, q.z0), (mid + 1, q.z0)]);
        for (b, k) in [(B::Locker, 0.6), (B::Shelf, 1.0), (B::Crate, 0.8), (B::Table, 0.7), (B::Crate, 0.4)] {
            if self.r.chance(k) {
                self.wallside(p, y, &rm, b, Kind::Garage);
            }
        }
    }

    /// Крыльцо: площадка с навесом на столбах и ступени к ней. s — клетка перед дверью.
    fn steps(&mut self, p: Pen, s: (i32, i32), y: i32, look: &Look, roof: bool) {
        let clear = |c: &City, a: i32, b: i32, n: i32| (a..=b).all(|u| (0..n).all(|k| (1..6).all(|h| c.look(p, u, G + h, s.1 - k) == B::Air) && !c.look(p, u, G, s.1 - k).pass()));
        let (a, b) = (s.0 - i32::from(clear(self, s.0 - 1, s.0 - 1, 2)), s.0 + i32::from(clear(self, s.0 + 1, s.0 + 1, 2)));
        for u in a..=b {
            for k in 0..2 {
                let v = s.1 - k;
                if y > G + 1 {
                    self.put(p, u, G + 1, v, look.base);
                } else {
                    self.put(p, u, G, v, B::Granite);
                }
                self.over(p, u, v);
            }
            if y > G + 1 {
                self.put(p, u, G + 1, s.1 - 2, B::Stair);
                self.over(p, u, s.1 - 2);
            }
        }
        if roof && clear(self, a, b, 1) | (y > G + 1) {
            for u in [a, b] {
                (y..y + 3).for_each(|h| self.put(p, u, h, s.1 - 1, B::Post));
            }
            let own = |u: i32, v: i32| v > s.1 && u >= a - 1 && u <= b + 1;
            if (a - 1..=b + 1).all(|u| (0..3).all(|k| (3..6).all(|h| self.look(p, u, y + h, s.1 - k) == B::Air))) {
                self.cap(p, &[Part::new(Rect::new(a, s.1 - 1, b, s.1 + 1), Top::Across, false)], y + 3, (look.tiles, look.trim), true, &own);
            }
        }
    }

    /// Открытая веранда под своим скатом: дощатый пол, столбы, перила, ступени напротив двери.
    fn veranda(&mut self, p: Pen, q: Rect, y: i32, door: i32, look: &Look, foot: &dyn Fn(i32, i32) -> bool) {
        let gate = door.clamp(q.x0 + 1, (q.x1 - 1).max(q.x0 + 1));
        for u in q.x0..=q.x1 {
            for v in q.z0..=q.z1 {
                (G..y - 1).for_each(|h| self.put(p, u, h, v, B::Dirt));
                let rim = u == q.x0 || u == q.x1 || v == q.z0;
                self.put(p, u, y - 1, v, if rim && y > G + 1 { look.base } else { B::WoodD });
                self.over(p, u, v);
                let side = (u == q.x0 && !foot(u - 1, v)) || (u == q.x1 && !foot(u + 1, v)) || v == q.z0;
                let post = v == q.z0 && u != gate && (u == q.x0 || u == q.x1 || (u - gate).rem_euclid(4) == 2);
                if post {
                    (0..3).for_each(|h| self.put(p, u, y + h, v, B::Log));
                } else if side && (u - gate).abs() > 1 {
                    self.put(p, u, y, v, B::Fence);
                }
            }
        }
        self.cap(p, &[Part::new(Rect::new(q.x0, q.z0, q.x1, q.z1), Top::Shed, true)], y + 3, (look.tiles, look.trim), true, foot);
        if self.r.chance(0.6) {
            let u = if gate - q.x0 > q.x1 - gate { q.x0 + 1 } else { q.x1 - 1 };
            if (u - gate).abs() > 1 && self.look(p, u, y, q.z1) == B::Air {
                let b = self.r.pick(&[B::Bench, B::Table, B::Bench]);
                self.put(p, u, y, q.z1, b);
            }
        }
        if y > G + 1 {
            for u in gate - 1..=gate + 1 {
                self.put(p, u, G + 1, q.z0 - 1, B::Stair);
                self.over(p, u, q.z0 - 1);
            }
        }
    }
}
