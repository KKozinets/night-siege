//! Планировки этажа буквами: plans <сид> <слово из названия> <какой по счёту> <этаж>; без двух последних — список таких домов. # стена, + дверь, o окно, строчная буква — вещь.
use citygen::*;
use world::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let c = City::new(a[1].parse().unwrap());
    let all: Vec<&Place> = c.places.iter().filter(|p| p.name.starts_with(&a[2])).collect();
    if a.len() == 3 {
        all.iter().for_each(|p| println!("{} {} {} {} {} {}", p.r.x0, p.r.z0, p.r.x1, p.r.z1, p.floors, p.name));
        return;
    }
    let p = all[a[3].parse::<usize>().unwrap() % all.len()];
    let y = G + 1 + a[4].parse::<i32>().unwrap() * FLOOR;
    println!("{} {:?}, этажей {}", p.name, p.r, p.floors);
    for z in p.r.z0 - 2..=p.r.z1 + 2 {
        let line: String = (p.r.x0 - 2..=p.r.x1 + 2)
            .map(|x| match c.w.get([x, y, z]) {
                B::Air => if c.w.get([x, y - 1, z]) == B::Air { '~' } else { ' ' },
                B::Stair => '/',
                B::Ladder => 'H',
                b if b.door() => '+',
                _ if matches!(c.w.get([x, y + 1, z]), B::Glass | B::Grate | B::Planks) => 'o',
                b if b.loot() => format!("{b:?}").chars().next().unwrap().to_ascii_uppercase(),
                b if b.thing() || matches!(b, B::Bed | B::Sofa | B::Table | B::Chair | B::Tv | B::Bath | B::Stove | B::Sink | B::Toilet) => format!("{b:?}").chars().next().unwrap().to_ascii_lowercase(),
                _ => '#',
            })
            .collect();
        println!("{line}");
    }
}
