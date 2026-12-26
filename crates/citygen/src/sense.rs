//! Нелепости жилья: ванная у порога, проходной санузел, обеденный стол в коридоре. Смотрит на блоки готового города,
//! поэтому видит и то, что появилось уже после чертежа: чёрный ход, балкон, вещи из историй.
use crate::*;
use world::*;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Клетки комнаты от from до стен и дверей и сами двери. Больше limit клеток — это уже не комната.
fn room(w: &World, from: Cell, limit: usize) -> Option<(Vec<Cell>, Vec<Cell>)> {
    let wall = |b: B| b.partition() || b.bearing() || b.sealed() || matches!(b, B::Glass | B::Grate | B::Planks | B::Sash | B::Fence | B::Iron | B::Rail | B::Roof | B::RoofR);
    let (mut seen, mut doors, mut k) = (vec![from], vec![], 0);
    while k < seen.len() {
        let c = seen[k];
        k += 1;
        for (x, z) in SIDES {
            let n = [c[0] + x, c[1], c[2] + z];
            let b = w.get(n);
            if b.door() {
                if !doors.contains(&n) {
                    doors.push(n);
                }
            } else if !wall(b) && w.get([n[0], n[1] - 1, n[2]]).solid() && !seen.contains(&n) {
                seen.push(n);
            }
        }
        if seen.len() > limit {
            return None;
        }
    }
    Some((seen, doors))
}

/// Что в жилье устроено не как у людей, и где.
pub fn oddities(c: &City) -> Vec<(&'static str, Cell)> {
    let mut out = vec![];
    let w = &c.w;
    let wash = |v: &[Cell]| v.iter().any(|a| matches!(w.get(*a), B::Toilet | B::Bath));
    let home = |a: Cell| c.place_at(a).filter(|&i| matches!(c.places[i].kind, Kind::Flat | Kind::Village));
    // Куда ведут двери квартир и двери домов с улицы.
    let street = Outside::new(c);
    let mut doors: Vec<Cell> = c.flats.keys().copied().collect();
    for p in c.places.iter().filter(|p| matches!(p.kind, Kind::Flat | Kind::Village)) {
        for x in p.r.x0..=p.r.x1 {
            for z in p.r.z0..=p.r.z1 {
                for y in G + 1..=G + 2 {
                    let at = [x, y, z];
                    if w.get(at).door() && !w.get([x, y - 1, z]).door() && SIDES.iter().any(|d| (-1..=1).any(|h| street.has([x + d.0, y + h, z + d.1]))) {
                        doors.push(at);
                    }
                }
            }
        }
    }
    doors.sort_unstable();
    doors.dedup();
    for d in doors {
        for (x, z) in SIDES {
            let n = [d[0] + x, d[1], d[2] + z];
            if w.stand(n) && c.role_at(n) == Some(Role::Bath) {
                out.push(("вход через ванную", d));
            }
        }
        // Прихожая, студия или общая комната с кухней.
        if c.flats.contains_key(&d) {
            let role = SIDES.iter().find_map(|(x, z)| c.role_at([d[0] + x, d[1], d[2] + z]));
            if !matches!(role, None | Some(Role::Hall | Role::Studio | Role::Salon | Role::Single)) {
                out.push(("за порогом сразу спальня или кухня", d));
            }
        }
    }
    for r in &c.rooms {
        let cells: Vec<Cell> = (r.at[0]..=r.to.0).flat_map(|x| (r.at[2]..=r.to.1).map(move |z| [x, r.at[1], z])).filter(|a| c.role_at(*a) == Some(r.role)).collect();
        if home(r.at).is_none() {
            continue;
        }
        match r.role {
            Role::Bath => {
                let from = cells.iter().find(|a| w.get(**a) == B::Air && w.stand(**a));
                if let Some((v, d)) = from.and_then(|a| room(w, *a, 260))
                    && wash(&v) && d.len() > 1 {
                        out.push(("проходной санузел", r.at));
                    }
            }
            Role::Hall => {
                if let Some(a) = cells.iter().find(|a| matches!(w.get(**a), B::Table | B::Bed | B::Stove | B::Sofa | B::Tv | B::Bath | B::Toilet)) {
                    out.push(("стол, кровать или плита в прихожей", *a));
                }
            }
            Role::Kitchen => {
                if !cells.iter().any(|a| w.get(*a) == B::Table) {
                    out.push(("кухня без стола", r.at));
                }
            }
            _ => {}
        }
    }
    // Площадки и общие коридоры: сюда выходят двери нескольких квартир.
    for q in chambers(c).iter().filter(|q| q.stairs && home(q.at).is_some()) {
        let p = &c.places[q.place];
        let from = (p.r.x0..=p.r.x1).flat_map(|x| (p.r.z0..=p.r.z1).map(move |z| [x, q.at[1], z])).find(|a| a[0] >= q.at[0] && a[2] >= q.at[2] && w.stand(*a) && c.role_at(*a).is_none() && c.flats.keys().any(|d| d[1] == a[1] && (d[0] - a[0]).abs() + (d[2] - a[2]).abs() == 1));
        if let Some((v, d)) = from.and_then(|a| room(w, a, 400))
            && d.iter().filter(|d| c.flats.contains_key(*d)).count() > 1
            && let Some(a) = v.iter().find(|a| c.role_at(**a).is_none() && matches!(w.get(**a), B::Table | B::Bed | B::Stove | B::Sofa)) {
                out.push(("стол или кровать на лестнице", *a));
            }
    }
    out
}
