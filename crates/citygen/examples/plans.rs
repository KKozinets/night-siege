//! plans <сид> @x,y,z — план вокруг клетки, она отмечена *.
//! Планировки этажа буквами: plans <сид> <слово из названия> <какой по счёту> <этаж>; без двух последних — список таких домов. # стена, + дверь, o окно, строчная буква — вещь.
use citygen::*;
use world::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let c = City::new(a[1].parse().unwrap());
    if let Some(at) = a[2].strip_prefix('@') {
        let q: Vec<i32> = at.split(',').map(|v| v.parse().unwrap()).collect();
        return draw(&c, Rect::new(q[0] - 16, q[2] - 14, q[0] + 16, q[2] + 14), q[1], Some((q[0], q[2])));
    }
    let all: Vec<&Place> = c.places.iter().filter(|p| p.name.starts_with(&a[2])).collect();
    if a.len() == 3 {
        all.iter().for_each(|p| println!("{} {} {} {} {} {}", p.r.x0, p.r.z0, p.r.x1, p.r.z1, p.floors, p.name));
        return;
    }
    let p = all[a[3].parse::<usize>().unwrap() % all.len()];
    let y = G + 1 + a[4].parse::<i32>().unwrap() * FLOOR;
    println!("{} {:?}, этажей {}", p.name, p.r, p.floors);
    draw(&c, Rect::new(p.r.x0 - 2, p.r.z0 - 2, p.r.x1 + 2, p.r.z1 + 2), y, None);
}

fn draw(c: &City, r: Rect, y: i32, mark: Option<(i32, i32)>) {
    for z in r.z0..=r.z1 {
        let line: String = (r.x0..=r.x1)
            .map(|x| match c.w.get([x, y, z]) {
                _ if mark == Some((x, z)) => '*',
                B::Air => if c.w.get([x, y - 1, z]) == B::Air { '~' } else { ' ' },
                B::Stair => '/',
                B::Ladder => 'H',
                b if b.door() => '+',
                B::Bath => 'v',
                B::Toilet => 'u',
                B::Tv => 'y',
                B::Stove => 'f',
                B::Sink => 'i',
                _ if matches!(c.w.get([x, y + 1, z]), B::Glass | B::Grate | B::Planks) => 'o',
                b if b.loot() => format!("{b:?}").chars().next().unwrap().to_ascii_uppercase(),
                b if b.thing() || matches!(b, B::Bed | B::Sofa | B::Table | B::Chair | B::Tv | B::Bath | B::Stove | B::Sink | B::Toilet) => format!("{b:?}").chars().next().unwrap().to_ascii_lowercase(),
                _ => '#',
            })
            .collect();
        println!("{line}");
    }
}
