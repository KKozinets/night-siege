//! Как выглядят ящики на снимках и в подсчёте граней. SEARCHED=game — как в начале партии: пустые вынесены;
//! bare, empty, kept — все ящики вынесены, обысканы или обысканы не до конца. Без этого все закрыты.
use crate::{home::Mark, mesher::{Marks, home_of}};

pub fn marks(c: &citygen::City, seed: u64) -> Marks {
    let kind = std::env::var("SEARCHED").unwrap_or_default();
    let all = match kind.as_str() { "bare" => Mark::Bare, "empty" => Mark::Empty, "kept" => Mark::Kept, "game" => Mark::Bare, _ => return Marks::default() };
    let game = (kind == "game").then(|| {
        let r = sim::Rules::standard();
        sim::Game::start(sim::Setup::new(seed, &r), r).expect("партия")
    });
    let mut m = Marks::default();
    for b in c.boxes.iter().filter(|b| game.as_ref().is_none_or(|g| g.bare(b.0))) { m.entry(home_of(b.0)).or_default().push((b.0, all)) }
    if game.is_some() { eprintln!("вынесено {} из {}", m.values().map(Vec::len).sum::<usize>(), c.boxes.len()) }
    m
}
