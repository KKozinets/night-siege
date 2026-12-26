//! Взгляд на улей со стороны, для отладки: куда идут тела и что они сейчас передают. Ничего не меняет.
use crate::news::News;
use crate::*;

/// Шум, о котором тело передаёт улью и ещё не передало.
pub struct Whisper<'a> {
    /// Номер шума: о каждом передают несколько тел.
    pub id: u32,
    pub body: usize,
    pub what: &'a str,
    pub quiet: bool,
    /// Откуда, как показалось этому телу.
    pub at: Cell,
}

impl Horde {
    pub fn whispers(&self) -> impl Iterator<Item = Whisper<'_>> {
        self.notes.iter().filter_map(|n| match &n.news {
            News::Noise { id, what, quiet, at, .. } => Some(Whisper { id: *id, body: n.body, what, quiet: *quiet, at: *at }),
            _ => None,
        })
    }

    /// Сколько байт занимают поля шагов: маршруты стай и погоня.
    pub fn routes(&self) -> usize {
        let field = |f: &Vec<u16>| f.capacity() * 2;
        let packs: usize = self.groups.iter().map(|g| field(&g.flow) + g.wave.capacity() * 4).sum();
        packs + self.chase.iter().map(|c| field(&c.field) + field(&c.back.field) + c.sides.iter().map(|s| field(&s.field)).sum::<usize>()).sum::<usize>()
    }

    /// Дорога тела i по порядку: шаги, которые оно уже выбрало, и, если `whole`, всё, что осталось до цели.
    pub fn way(&self, nav: &Nav, i: usize, whole: bool) -> Vec<Cell> {
        let b = &self.bodies[i];
        if !b.alive() {
            return vec![];
        }
        let mut out: Vec<u32> = b.path.iter().rev().copied().collect();
        if whole {
            let field = match (b.mode, b.target) {
                (Mode::Chase, Some(k)) => self.chase.get(k).map(|c| &c.field),
                (Mode::Duty, _) if b.want.is_some() => self.groups.get(b.group).map(|g| &*g.flow),
                _ => None,
            };
            if let Some(field) = field {
                descend(&nav.near, field, out.last().copied().unwrap_or(b.node), &mut out);
            }
            out.extend(b.want.filter(|w| out.last() != Some(w)));
        }
        out.into_iter().map(|n| nav.cells[n as usize]).collect()
    }
}

/// Спуск по полю шагов до цели. Шагов всё меньше, поэтому он всегда кончается.
fn descend(near: &[[u32; WAYS]], field: &[u16], mut at: u32, out: &mut Vec<u32>) {
    let steps = |n: u32| field.get(n as usize).copied().unwrap_or(FAR);
    while let Some(n) = near[at as usize].into_iter().filter(|&n| n != NONE).min_by_key(|&n| steps(n)).filter(|&n| steps(n) < steps(at)) {
        out.push(n);
        at = n;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// По полю шагов приходят к цели и у неё останавливаются.
    #[test]
    fn descends_to_the_goal() {
        // Коридор из десяти клеток, цель в последней.
        let near: Vec<[u32; WAYS]> = (0..10u32).map(|i| [if i < 9 { i + 1 } else { NONE }, i.checked_sub(1).unwrap_or(NONE), NONE, NONE, NONE, NONE]).collect();
        let field: Vec<u16> = (0..10).rev().collect();
        let mut out = vec![];
        descend(&near, &field, 6, &mut out);
        assert_eq!(out, [7, 8, 9]);
        descend(&near, &field, 9, &mut out);
        assert_eq!(out.len(), 3);
        // Поля ещё нет: идти некуда.
        descend(&near, &[], 2, &mut out);
        assert_eq!(out.len(), 3);
    }
}
