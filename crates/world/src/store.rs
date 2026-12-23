//! Хранение блоков страницами 16×8×16. Одинаковые страницы (воздух, земля, ровная дорога) лежат в памяти один раз,
//! а построенный город делят все его копии: у сервера и у клиента одной партии отличается только изменённое.
use crate::{B, Cell, NX, NY, NZ};
use std::{collections::HashMap, sync::Arc};

/// Высота страницы: столбец режется на такие куски.
const RUN: usize = 8;
const SIZE: usize = 16 * 16 * RUN;
const TALL: usize = NY as usize / RUN;
const WIDE: usize = NX as usize / 16;
const _: () = assert!((NY as usize).is_multiple_of(RUN) && NX % 16 == 0 && NZ % 16 == 0);
type Page = [B; SIZE];
/// Отметка в таблице: страница своя, её можно менять.
const OWN: u32 = 1 << 31;

#[derive(Clone)]
pub(crate) struct Store {
    /// Где лежит каждая страница: номер в общих или, с отметкой, в своих.
    table: Vec<u32>,
    base: Arc<Vec<Page>>,
    /// Каждая отдельно: пока город строится, список растёт, и переносить с места на место сами страницы дорого.
    #[allow(clippy::vec_box)]
    own: Vec<Box<Page>>,
}

/// Номер страницы и место в ней. Клетка внутри мира.
fn split(c: Cell) -> (usize, usize) {
    let [x, y, z] = c.map(|v| v as usize);
    (((z >> 4) * WIDE + (x >> 4)) * TALL + (y >> 3), (z & 15) << 7 | (x & 15) << 3 | y & 7)
}

impl Store {
    pub fn empty() -> Self {
        Store { table: vec![0; WIDE * (NZ as usize / 16) * TALL], base: Arc::new(vec![[B::Air; SIZE]]), own: vec![] }
    }
    fn page(&self, e: u32) -> &Page {
        if e & OWN == 0 { &self.base[e as usize] } else { &self.own[(e ^ OWN) as usize] }
    }
    pub fn get(&self, c: Cell) -> B {
        let (p, i) = split(c);
        self.page(self.table[p])[i]
    }
    pub fn set(&mut self, c: Cell, b: B) {
        let (p, i) = split(c);
        let e = self.table[p];
        if e & OWN != 0 {
            self.own[(e ^ OWN) as usize][i] = b;
        } else if self.base[e as usize][i] != b {
            let mut page = Box::new(self.base[e as usize]);
            page[i] = b;
            self.table[p] = OWN | self.own.len() as u32;
            self.own.push(page);
        }
    }
    /// Столбец снизу вверх.
    pub fn column(&self, x: i32, z: i32) -> [B; NY as usize] {
        let (p, i) = split([x, 0, z]);
        let mut out = [B::Air; NY as usize];
        for (k, to) in out.chunks_exact_mut(RUN).enumerate() {
            to.copy_from_slice(&self.page(self.table[p + k])[i..i + RUN]);
        }
        out
    }
    /// Сложить одинаковые страницы и отдать их в общее пользование. Дальше меняются только копии.
    pub fn pack(&mut self) {
        if self.own.is_empty() {
            return;
        }
        let mut base: Vec<Page> = vec![];
        let mut known: HashMap<Vec<u8>, u32> = HashMap::new();
        let mut table = Vec::with_capacity(self.table.len());
        for &e in &self.table {
            let page = self.page(e);
            let n = *known.entry(page.iter().map(|b| *b as u8).collect()).or_insert_with(|| {
                base.push(*page);
                base.len() as u32 - 1
            });
            table.push(n);
        }
        base.shrink_to_fit();
        *self = Store { table, base: Arc::new(base), own: vec![] };
    }
    /// Одинаковы ли миры. Общие страницы одного города сравнивать незачем.
    pub fn same(&self, o: &Store) -> bool {
        let one = Arc::ptr_eq(&self.base, &o.base);
        self.table.iter().zip(&o.table).all(|(&a, &b)| one && a == b && a & OWN == 0 || self.page(a) == o.page(b))
    }
    /// Сколько байт занимают блоки: общие и свои.
    pub fn bytes(&self) -> (usize, usize) {
        (self.base.len() * SIZE, self.own.len() * SIZE + self.table.len() * 4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Digest, World};

    fn print(w: &World) -> u64 {
        let mut d = Digest::default();
        w.digest(&mut d);
        d.value()
    }

    /// Складывание страниц не меняет ни блоков, ни сверки, а копии мира друг друга не портят.
    #[test]
    fn pages_keep_the_world() {
        let mut w = World::empty();
        let mut r = crate::Rng::new(7);
        for x in 0..NX {
            for z in 0..NZ {
                w.put(x, 0, z, B::Dirt);
            }
        }
        let some: Vec<(Cell, B)> = (0..5000).map(|k| ([r.range(0, NX), r.range(1, NY), r.range(0, NZ)], if k % 2 == 0 { B::Brick } else { B::Glass })).collect();
        for ([x, y, z], b) in &some {
            w.put(*x, *y, *z, *b);
        }
        // Сверка как у прежнего сплошного хранения: клетки по порядку номеров.
        let mut flat = vec![B::Air; (NX * NY * NZ) as usize];
        (0..NX).for_each(|x| (0..NZ).for_each(|z| flat[crate::idx([x, 0, z])] = B::Dirt));
        some.iter().for_each(|(c, b)| flat[crate::idx(*c)] = *b);
        let mut d = Digest::default();
        flat.iter().enumerate().filter(|(_, b)| **b != B::Air).for_each(|(i, b)| d.put((i as u64) << 8 | *b as u64));
        assert_eq!(print(&w), d.value());
        w.settle();
        assert_eq!(print(&w), d.value());
        assert!(some.iter().all(|(c, _)| w.get(*c) == flat[crate::idx(*c)]));

        let mut other = w.clone();
        assert!(other.same(&w));
        other.set([5, 0, 5], B::Stucco);
        assert_eq!((w.get([5, 0, 5]), other.get([5, 0, 5]), other.column(5, 5)[0]), (B::Dirt, B::Stucco, B::Stucco));
        assert!(!other.same(&w) && print(&w) == d.value());
        other.set([5, 0, 5], B::Dirt);
        assert!(other.same(&w));
        assert!(w.bytes() < 16_000_000, "{} байт", w.bytes());
    }
}
