//! Q-10: одинаковых записок в городе нет, каждая дописана до конца и помещается на листок.
use std::collections::HashSet;

#[test]
fn notes_do_not_repeat_and_are_finished() {
    for seed in [2, 8, 12] {
        let c = citygen::City::new(seed);
        let mut seen = HashSet::new();
        for (text, _) in c.notes.values() {
            assert!(seen.insert(text), "сид {seed}: дважды записка «{text}»");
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
        let n = c.notes.values().filter(|(text, _)| ["Лунин", "Лизун", "борт 41", "кукурузник", "самолёт"].iter().any(|w| text.contains(w))).count();
        assert!(n >= 4, "сид {seed}: о самолёте говорят всего {n}");
    }
}
