//! Q-10: одинаковых записок в городе нет, каждая дописана до конца и помещается на листок.
use citygen::{City, SCENES};
use std::collections::HashSet;
use world::Cell;

#[test]
fn notes_do_not_repeat_and_are_finished() {
    for seed in [2, 8, 12] {
        let c = citygen::City::new(seed);
        let mut seen = HashSet::new();
        for text in c.notes.values().map(|n| lang::read_base(&n.0)) {
            assert!(seen.insert(text.clone()), "сид {seed}: дважды записка «{text}»");
            assert!((60..=300).contains(&text.chars().count()), "сид {seed}: {} знаков: {text}", text.chars().count());
            assert!(!text.contains(['{', '}']), "сид {seed}: не подставлено число: {text}");
        }
        assert!(seen.len() > 250, "сид {seed}: записок всего {}", seen.len());
    }
}

/// Сюжет: в каждом городе о самолёте, лётчике и прапорщике знают несколько разных людей.
#[test]
fn people_talk_about_the_plane() {
    for seed in [2, 15, 43] {
        let c = citygen::City::new(seed);
        let n = c.notes.values().filter(|(text, _)| ["Лунин", "Лизун", "борт 41", "кукурузник", "самолёт"].iter().any(|w| lang::read_base(text).contains(w))).count();
        assert!(n >= 4, "сид {seed}: о самолёте говорят всего {n}");
    }
}

/// Сценки: каждая не больше одного раза на город, и вокруг записки стоит то, о чём в ней сказано.
#[test]
fn scenes_match_their_notes() {
    let mut seen = vec![0; SCENES.len()];
    for seed in 1..=8 {
        let c = City::new(seed);
        for (n, s) in SCENES.iter().enumerate() {
            let at: Vec<Cell> = c.notes.iter().filter(|(_, (text, _))| s.text.wrote(text)).map(|(c, _)| *c).collect();
            assert!(at.len() < 2, "«{}» в городе {seed} дважды", s.name);
            for p in at {
                seen[n] += 1;
                assert!(c.w.get(p).loot(), "{}: в {p:?} записку не взять", s.name);
                for &(b, k) in s.props {
                    let near = (-9..=9).flat_map(|x| (-1..=2).flat_map(move |y| (-9..=9).map(move |z| [p[0] + x, p[1] + y, p[2] + z]))).filter(|q| c.w.get(*q) == b).count();
                    assert!(near >= k, "{}, город {seed}: у {p:?} {b:?} — {near}, а в записке {k}", s.name);
                }
            }
        }
    }
    let list: Vec<String> = SCENES.iter().zip(&seen).map(|(s, n)| format!("{} {n}", s.name)).collect();
    assert!(seen.iter().all(|n| *n >= 3), "в восьми городах: {}", list.join(", "));
}
