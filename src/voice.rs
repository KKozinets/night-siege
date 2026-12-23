//! Голос улья: русская фраза превращается в звуки речи и произносится кодом, без записей и чужих голосов.
//! Фразы придумывает и модель, поэтому читается любой текст. Что именно сказано, игрок видит и строкой на экране.
use crate::echo::RATE;
use std::f32::consts::TAU;
use world::Rng;

/// Слова с отмеченным ударением: всё, что говорит встроенный разум, и частые слова модели.
/// У остальных слов ударение угадывает `guess`.
const STRESS: &str = "
    автомобИль автомобИля бегИ бегИте бежИ бежИшь бежИт безопАсно блИзко боИшься бутЫлка бутЫлки бутЫлку бЫстро вИдели вИдим вИдит внизУ внутрИ внУтрь
    водА водЫ возвращАйся вОзле вокрУг впередИ всегдА вставАй вставАть встаЁм вторОй вторОм вЫбил вЫйди вЫйдет вЫйдешь вЫход вЫхода вЫходы выходИ глазА
    глядИм говорИ голОдные голОдный гОлос голосА головА гОрод гОрода гОроде далекО двЕри дверЕй двОе дЕржим дОма домАх домОв дорОга дорОги дорОгу другОй другОм
    дЫшим дЫшит дЫшишь дыхАние едА ждАли забрАлся забрАлись закрЫл закрЫта закрывАем зАпах здЕсь знАем идЁм идИ идУт Ищем кАждый капОт когдА кОмната
    кОмнате кОмнату котОрый кричАт кричИ крОви крОвью крЫша крЫше крЫшу лежИт лежИшь лЕстница лЕстнице лЕстницу лЕстницы машИна машИне машИну машИны менЯ
    мЕста мЕсте мЕсто мнОго мнОю мОжем мОжешь молчИ молчИшь навсегдА наверхУ найдЁм нАша нАши нашлИ никогдА никогО никтО ничегО нОги ногА нОчи нОчью обхОдим
    однА одИн Окна Окнами окнО Около онА онИ онО опЯть остАлись остАлось остАлся остановИсь остАнься отвЕть отдохнИ открОй открЫта патрОнов патрОны пЕрвый
    пЕрвом плАчешь повсЮду подвАл подвАла подвАле подождЁм подождИ поднимАемся покА помогИ пОмним почемУ почтИ придЁм придЁшь приходИ пришлИ провЕрим
    проверЯем прЯчешься пУсто рАнен рукА рУки рЯдом светАет сегОдня сейчАс сЕрдце сидИт сидИшь скОро слЕдом слЫшали слЫшим слЫшит слЫшишь смОтрим собОй
    совсЕм сосЕдней сосЕдних спИшь спинОй спускАемся стенОй стоИм стоИт стоИшь стрАшно стрелЯешь стрелЯй стучИм тебЯ телА темнЕет темнО тепЕрь
    терпЕние тЁплый тИхо тОже тОлько трЕтьем убежАть убежИшь увИдим ужЕ узнАли умрЁшь упАл устАл устАла устАнешь утрА Утро Утром уходИ ухОдим ушЁл ушлИ
    фонАрик фонАрь хвАтит холОдный хОлодно хОдим хорошО чАсто человЕк человЕка чердАк чердакА чердакЕ чУвствуем шагИ шумИт этажА этажЕ Эта Этой Это Этот Эту
    егО емУ немУ вхОдим потерЯли собирАемся посчитАем своИх хОдит Улицей проходИл трИжды когО комУ чегО тогО бОльше дАльше тудА сюдА твоЮ сторОн высокО попрОбуй Улица Улице Улицу Улицы";

/// Безударные слова: примыкают к соседнему.
const WEAK: [&str; 26] = ["не", "ни", "на", "за", "по", "до", "от", "из", "но", "а", "и", "под", "над", "бы", "же", "ли", "то", "как", "у", "о", "об", "при", "про", "для", "где-то", "со"];

const VOWELS: &str = "аоуэыияюеё";
fn vowel(c: char) -> bool {
    VOWELS.contains(c)
}

/// Который по счёту гласный под ударением, если слова нет в списке. Буква ё ударная всегда.
/// Слова на согласную чаще ударны в конце, на гласную — в предпоследнем слоге.
fn guess(w: &[char]) -> usize {
    let n = w.iter().filter(|c| vowel(**c)).count();
    match w.last() {
        Some(c) if vowel(*c) || *c == 'й' => n.saturating_sub(2),
        _ => n.saturating_sub(1),
    }
}
/// Ударный гласный слова, `None` у безударных.
fn stressed(w: &[char]) -> Option<usize> {
    let word: String = w.iter().collect();
    if WEAK.contains(&word.as_str()) || !w.iter().any(|c| vowel(*c)) {
        return None;
    }
    let order = |hit: &dyn Fn(char) -> bool, w: &[char]| w.iter().filter(|c| vowel(c.to_lowercase().next().unwrap_or(**c))).position(|c| hit(*c));
    if let Some(k) = order(&|c| c == 'ё', w) {
        return Some(k);
    }
    let known = STRESS.split_whitespace().find(|s| s.to_lowercase() == word).and_then(|s| order(&|c| c.is_uppercase(), &s.chars().collect::<Vec<_>>()));
    Some(known.unwrap_or_else(|| guess(w)))
}

/// Звук речи.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Phone {
    /// Гласный: буква, сила (2 — под ударением, 1 — перед ним, 0 — остальные), стоит ли после мягкого.
    Vowel(char, u8, bool),
    /// Согласный и мягкость.
    Cons(char, bool),
    /// Молчание, секунд.
    Rest(f32),
}

const LOUD: &str = "бвгджз";
const MUTE: &str = "пфктшс";
fn swap(c: char, from: &str, to: &str) -> char {
    from.chars().position(|f| f == c).and_then(|i| to.chars().nth(i)).unwrap_or(c)
}

/// Написание → произношение для целых сочетаний.
fn respell(w: &str) -> String {
    let mut w = w.to_string();
    for (a, b) in [("что", "што"), ("чтоб", "штоб"), ("конечно", "конешно"), ("тся", "ца"), ("ться", "ца"), ("сч", "щ"), ("зч", "щ"), ("стн", "сн"), ("здн", "зн"), ("лнц", "нц"), ("рдц", "рц"), ("вств", "ств"), ("сш", "ш"), ("зж", "ж")] {
        w = w.replace(a, b);
    }
    if ["ого", "его"].iter().any(|e| w.ends_with(e)) && !["много", "строго", "дорого", "немного"].contains(&w.as_str()) {
        w.truncate(w.len() - "го".len());
        w.push_str("во");
    }
    w
}

/// Слово вместе с приставшим к нему предлогом без гласных («в подвале»).
fn word(before: &str, w: &str, out: &mut Vec<Phone>) {
    // Ударение ищем в обычном написании: замены не меняют числа гласных до него.
    let stress = stressed(&w.chars().collect::<Vec<_>>());
    let s: Vec<char> = before.chars().chain(respell(w).chars()).collect();
    let edge = before.chars().count();
    let first = out.len();
    let (mut nth, mut soft) = (0, false);
    for (i, &c) in s.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| s[j]);
        if vowel(c) {
            let open = i <= edge || prev.is_none_or(|p| vowel(p) || "ьъ".contains(p));
            let (mut base, iot) = match c {
                'я' => ('а', true),
                'ю' => ('у', true),
                'ё' => ('о', true),
                'е' => ('э', true),
                c => (c, false),
            };
            if iot && open {
                out.push(Phone::Cons('й', true));
                soft = true;
            }
            let hard = prev.is_some_and(|p| "жшц".contains(p)) || i == edge && edge > 0;
            if hard {
                base = if base == 'и' { 'ы' } else { base };
                soft = false;
            }
            let near = match stress {
                Some(k) if k == nth => 2,
                Some(k) if k == nth + 1 || i == 0 => 1,
                _ => 0,
            };
            out.push(Phone::Vowel(base, near, soft));
            nth += 1;
            soft = false;
        } else if c.is_alphabetic() && !"ьъ".contains(c) {
            let next = s.get(i + 1).copied();
            soft = match c {
                'ж' | 'ш' | 'ц' => false,
                'ч' | 'щ' | 'й' => true,
                _ => next.is_some_and(|n| "яюёеиь".contains(n)) && i + 1 != edge,
            };
            // Удвоенная буква звучит один раз.
            if prev != Some(c) {
                out.push(Phone::Cons(c, soft));
            }
        }
    }
    // Звонкость перетекает справа налево; на конце слова согласный глухой.
    let mut after: Option<char> = Some('т');
    for p in out[first..].iter_mut().rev() {
        after = match p {
            Phone::Cons(c, _) => {
                match after {
                    Some(a) if (MUTE.contains(a) || "хцчщ".contains(a)) => *c = swap(*c, LOUD, MUTE),
                    Some(a) if LOUD.contains(a) && a != 'в' => *c = swap(*c, MUTE, LOUD),
                    _ => {}
                }
                Some(*c)
            }
            _ => None,
        };
    }
}

/// Фраза по звукам. Чего не прочесть (латиница, знаки), пропускается.
fn read(text: &str) -> Vec<Phone> {
    const DIGIT: [&str; 10] = ["ноль", "один", "два", "три", "четыре", "пять", "шесть", "семь", "восемь", "девять"];
    let mut out = vec![];
    let mut held = String::new();
    let mut now = String::new();
    let flush = |now: &mut String, held: &mut String, out: &mut Vec<Phone>| {
        let w = std::mem::take(now);
        if w.chars().any(vowel) {
            word(&std::mem::take(held), &w, out);
        } else {
            held.push_str(&w);
        }
    };
    for c in text.to_lowercase().chars() {
        match c {
            'а'..='я' | 'ё' => now.push(c),
            _ => {
                flush(&mut now, &mut held, &mut out);
                let rest = match c {
                    ',' | ':' | ';' | '—' | '–' => 0.2,
                    '.' | '!' | '?' | '…' | '\n' => 0.42,
                    _ => 0.0,
                };
                if let Some(d) = c.to_digit(10) {
                    word("", DIGIT[d as usize], &mut out);
                }
                match out.last_mut() {
                    Some(Phone::Rest(r)) => *r = r.max(rest),
                    Some(_) if rest > 0.0 => out.push(Phone::Rest(rest)),
                    _ => {}
                }
            }
        }
    }
    flush(&mut now, &mut held, &mut out);
    out
}

/// Отрезок звучания: к чему стремятся связки, рот и шум.
#[derive(Clone, Copy, Debug)]
struct Seg {
    secs: f32,
    /// Связки и придыхание.
    voice: f32,
    air: f32,
    /// Полости рта.
    mouth: [f32; 3],
    /// Шум щели у зубов или губ: сила, частота, ширина.
    hiss: [f32; 3],
    /// Язык дрожит: р.
    roll: bool,
    /// Выше тон: ударный слог.
    lift: f32,
}

fn shape(c: char, near: u8, soft: bool) -> [f32; 3] {
    match (c, near, soft) {
        ('а', 2, false) => [710.0, 1220.0, 2500.0],
        ('а', 2, true) => [680.0, 1480.0, 2500.0],
        ('о', 2, false) => [490.0, 820.0, 2450.0],
        ('о', 2, true) => [470.0, 1080.0, 2400.0],
        ('э', 2, false) => [540.0, 1720.0, 2500.0],
        ('э', 2, true) => [450.0, 2020.0, 2650.0],
        ('у', _, false) => [320.0, 700.0, 2350.0],
        ('у', _, true) => [310.0, 1150.0, 2300.0],
        ('ы', ..) => [320.0, 1780.0, 2450.0],
        ('и', ..) => [290.0, 2240.0, 2950.0],
        // Безударные: о звучит как а, после мягкого всё похоже на и.
        (_, _, true) => [370.0, 1980.0, 2650.0],
        ('э', ..) => [430.0, 1650.0, 2450.0],
        (_, 1, _) => [610.0, 1230.0, 2450.0],
        _ => [510.0, 1370.0, 2450.0],
    }
}

/// Речь отрезками.
fn segments(p: &[Phone]) -> Vec<Seg> {
    const QUIET: [f32; 3] = [0.0, 3000.0, 2000.0];
    let mut out: Vec<Seg> = vec![];
    for (i, &ph) in p.iter().enumerate() {
        // Перед паузой слог тянется.
        let slow = if p[i..].iter().skip(1).take(3).any(|p| matches!(p, Phone::Rest(_))) || i + 3 >= p.len() { 1.35 } else { 1.0 };
        let next = p.get(i + 1).copied();
        // Губы и язык уже готовятся к следующему гласному.
        let to = match next {
            Some(Phone::Vowel(c, n, s)) => shape(c, n, s),
            _ => [450.0, 1450.0, 2500.0],
        };
        let base = Seg { secs: 0.07, voice: 0.0, air: 0.0, mouth: to, hiss: QUIET, roll: false, lift: 0.0 };
        match ph {
            Phone::Rest(secs) => out.push(Seg { secs, ..base }),
            Phone::Vowel(c, near, soft) => {
                let secs = [0.075, 0.095, 0.165][near as usize] * slow;
                out.push(Seg { secs, voice: [0.72, 0.85, 1.0][near as usize], air: 0.05, mouth: shape(c, near, soft), lift: if near == 2 { 1.0 } else { 0.0 }, ..base });
            }
            Phone::Cons(c, soft) => {
                // Место смычки: куда уходит вторая полость. У мягких она высокая.
                let tongue = |hard: f32| if soft { 2150.0 } else { hard * 0.6 + to[1] * 0.4 };
                let hold = |f1: f32, hard: f32| [f1, tongue(hard), 2600.0];
                let hiss = |g: f32, f: f32, w: f32| [g, f, w];
                match c {
                    'п' | 'б' | 'т' | 'д' | 'к' | 'г' => {
                        let voiced = "бдг".contains(c);
                        let (mouth, burst) = match swap(c, LOUD, MUTE) {
                            'п' => (hold(260.0, 800.0), hiss(0.35, 900.0, 1400.0)),
                            'т' => (hold(260.0, 1700.0), if soft { hiss(0.75, 4300.0, 2200.0) } else { hiss(0.6, 4000.0, 2600.0) }),
                            _ => (hold(260.0, 1500.0), hiss(0.8, if soft { 2900.0 } else { (to[1] * 1.15).clamp(1000.0, 2200.0) }, 700.0)),
                        };
                        out.push(Seg { secs: if voiced { 0.06 } else { 0.085 }, voice: if voiced { 0.16 } else { 0.0 }, mouth, ..base });
                        let crisp = if soft && swap(c, LOUD, MUTE) == 'т' { 0.045 } else { 0.018 };
                        out.push(Seg { secs: crisp, voice: if voiced { 0.35 } else { 0.0 }, air: if voiced { 0.1 } else { 0.35 }, mouth, hiss: burst, ..base });
                    }
                    'с' | 'з' | 'ш' | 'ж' | 'щ' | 'ф' | 'в' | 'х' => {
                        let voiced = "зжв".contains(c);
                        let (mouth, h, secs) = match swap(c, LOUD, MUTE) {
                            'с' => (hold(280.0, 1700.0), hiss(0.62, if soft { 6300.0 } else { 5900.0 }, 2600.0), 0.115),
                            'ш' => (hold(300.0, 1550.0), hiss(0.75, 2700.0, 1500.0), 0.12),
                            'щ' => (hold(290.0, 2100.0), hiss(0.8, 3600.0, 1500.0), 0.17),
                            'ф' => (hold(290.0, 950.0), hiss(0.2, 4500.0, 6000.0), 0.1),
                            _ => (hold(380.0, 1300.0), hiss(0.55, if soft { 2900.0 } else { (to[1] * 1.1).max(1100.0) }, 900.0), 0.105),
                        };
                        let h = if voiced { [h[0] * 0.42, h[1], h[2]] } else { h };
                        out.push(Seg { secs: if voiced { secs * 0.72 } else { secs }, voice: if voiced { 0.45 } else { 0.0 }, mouth, hiss: h, ..base });
                    }
                    'ц' | 'ч' => {
                        let (mouth, h) = if c == 'ц' { (hold(270.0, 1700.0), hiss(0.65, 5900.0, 2600.0)) } else { (hold(270.0, 2100.0), hiss(0.8, 3500.0, 1700.0)) };
                        out.push(Seg { secs: 0.07, mouth, ..base });
                        out.push(Seg { secs: 0.085, mouth, hiss: h, ..base });
                    }
                    'м' => out.push(Seg { secs: 0.085, voice: 0.42, mouth: [260.0, tongue(950.0), 2250.0], ..base }),
                    'н' => out.push(Seg { secs: 0.08, voice: 0.42, mouth: [260.0, tongue(1550.0), 2600.0], ..base }),
                    'л' => out.push(Seg { secs: 0.08, voice: 0.6, mouth: if soft { [330.0, 1900.0, 2750.0] } else { [400.0, 900.0, 2600.0] }, ..base }),
                    'р' => out.push(Seg { secs: 0.09, voice: 0.62, air: 0.08, mouth: if soft { [370.0, 1800.0, 2400.0] } else { [470.0, 1320.0, 2250.0] }, roll: true, ..base }),
                    _ => out.push(Seg { secs: 0.075, voice: 0.6, mouth: [280.0, 2250.0, 3000.0], ..base }),
                }
            }
        }
    }
    out
}

/// Резонатор: полость, которая гудит на своей частоте.
#[derive(Clone, Copy, Default)]
struct Ring([f32; 2]);
impl Ring {
    fn step(&mut self, x: f32, f: f32, wide: f32) -> f32 {
        let r = (-TAU * 0.5 * wide / RATE as f32).exp();
        let (b, c) = (2.0 * r * (TAU * f / RATE as f32).cos(), -r * r);
        let y = (1.0 - b - c) * x + b * self.0[0] + c * self.0[1];
        self.0 = [y, self.0[0]];
        y
    }
    /// Только полоса вокруг частоты: низы и верха срезаны, сила от ширины не зависит.
    fn band(&mut self, x: f32, f: f32, wide: f32) -> f32 {
        let r = (-TAU * 0.5 * wide / RATE as f32).exp();
        let y = x + 2.0 * r * (TAU * f / RATE as f32).cos() * self.0[0] - r * r * self.0[1];
        let out = (y - self.0[1]) * (1.0 - r * r) * 0.5;
        self.0 = [y, self.0[0]];
        out
    }
}

/// Одно горло. `tone` — высота голоса, `size` — насколько мала голова, `whisper` — 1 шёпотом, 0 связками.
struct Throat {
    tone: f32,
    size: f32,
    rough: f32,
    whisper: f32,
    seed: u64,
}
impl Throat {
    fn say(&self, segs: &[Seg]) -> Vec<f32> {
        let rate = RATE as f32;
        let mut r = Rng::new(self.seed);
        let total: f32 = segs.iter().map(|s| s.secs).sum();
        let mut out = Vec::with_capacity((total * rate) as usize + 1);
        let mut rings = [Ring::default(); 5];
        let mut slit = [Ring::default(); 2];
        let mut last = 0.0;
        // Плавно меняющиеся: рот, связки, придыхание, щель, подъём тона.
        let mut m = segs.first().map_or([500.0, 1500.0, 2500.0], |s| s.mouth);
        let (mut voice, mut air, mut hiss, mut lift) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let (mut phase, mut odd, mut was, mut shake, mut t) = (0.0f32, false, 0.0f32, 0.0f32, 0.0f32);
        let glide = |secs: f32| 1.0 - (-1.0 / (secs * rate)).exp();
        let (slow, quick, pitch) = (glide(0.020), glide(0.006), glide(0.05));
        for s in segs {
            for i in 0..(s.secs * rate) as usize {
                for k in 0..3 {
                    m[k] += (s.mouth[k] - m[k]) * slow;
                }
                voice += (s.voice - voice) * quick;
                air += (s.air - air) * quick;
                hiss += (s.hiss[0] - hiss) * quick;
                lift += (s.lift - lift) * pitch;
                let white = r.f() * 2.0 - 1.0;
                shake += (white - shake) * 0.004;
                // К концу фразы голос садится.
                let f = self.tone * (1.0 + 0.13 * lift - 0.16 * t / total.max(0.1) + shake * 0.9);
                phase += f / rate;
                if phase >= 1.0 {
                    phase -= 1.0;
                    odd = !odd;
                }
                let flow = if phase < 0.42 { 0.5 - 0.5 * (phase / 0.42 * TAU * 0.5).cos() } else if phase < 0.56 { ((phase - 0.42) / 0.14 * TAU * 0.25).cos() } else { 0.0 } * if odd { 1.0 - self.rough * 0.7 } else { 1.0 };
                let buzz = (flow - was) * rate / f.max(20.0) * 0.32;
                was = flow;
                // Язык бьёт по нёбу два-три раза.
                let roll = if s.roll { 0.55 + 0.45 * (TAU * 27.0 * i as f32 / rate).cos() } else { 1.0 };
                let push = (buzz * voice * (1.0 - self.whisper) + white * (air * 0.5 + voice * (0.05 + self.whisper * 0.42))) * roll;
                let mut x = push;
                for ((ring, f), wide) in rings.iter_mut().zip([m[0], m[1], m[2], 3450.0, 4400.0]).zip([75.0, 95.0, 140.0, 240.0, 320.0]) {
                    x = ring.step(x, f * self.size, wide);
                }
                // Губы излучают верха сильнее: без этого слова бубнят.
                let bright = x + (x - last) * 4.0;
                last = x;
                let [a, b] = &mut slit;
                let near = a.band(white, s.hiss[1], s.hiss[2]);
                let hush = b.band(near, s.hiss[1], s.hiss[2]) * (RATE as f32 / s.hiss[2]).sqrt();
                out.push(bright * 0.5 + hush * hiss);
                t += 1.0 / rate;
            }
        }
        out
    }
}

/// Фраза одним «мы»: сиплый голос, шёпот следом и ещё один, ниже, под ними. Пусто, если читать нечего.
pub fn speak(text: &str, seed: u64) -> Vec<f32> {
    let phones = read(text);
    if !phones.iter().any(|p| matches!(p, Phone::Vowel(..))) {
        return vec![];
    }
    let mut segs = segments(&phones);
    // Последнему звуку нужно место, чтобы стихнуть.
    segs.extend(segs.last().copied().map(|s| Seg { secs: 0.12, voice: 0.0, air: 0.0, hiss: [0.0, s.hiss[1], s.hiss[2]], roll: false, ..s }));
    let mut out: Vec<f32> = vec![];
    for (gain, late, throat) in [
        (1.0, 0.0, Throat { tone: 88.0, size: 1.0, rough: 0.4, whisper: 0.12, seed }),
        (0.6, 0.035, Throat { tone: 88.0, size: 1.07, rough: 0.0, whisper: 1.0, seed: seed + 1 }),
        (0.3, 0.018, Throat { tone: 59.0, size: 0.93, rough: 0.8, whisper: 0.2, seed: seed + 2 }),
    ] {
        let from = (late * RATE as f32) as usize;
        let one = throat.say(&segs);
        out.resize(out.len().max(one.len() + from), 0.0);
        one.iter().enumerate().for_each(|(i, v)| out[from + i] += v * gain);
    }
    // Последний звук уходит в тишину, а не рвётся.
    out.extend(std::iter::repeat_n(0.0, RATE as usize / 20));
    let (n, fade) = (out.len(), RATE as usize / 12);
    out.iter_mut().enumerate().for_each(|(i, v)| *v *= ((n - i) as f32 / fade as f32).min(1.0));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spell(text: &str) -> String {
        let mut s = String::new();
        for p in read(text) {
            match p {
                Phone::Vowel(c, near, _) => s.extend(if near == 2 { c.to_uppercase().next() } else { Some(c) }),
                Phone::Cons(c, soft) => {
                    s.push(c);
                    if soft && !"йчщ".contains(c) {
                        s.push('ь');
                    }
                }
                Phone::Rest(_) => s.push(' '),
            }
        }
        s
    }

    /// Читается так, как говорят, а не как пишут.
    #[test]
    fn russian_is_read_as_spoken() {
        for (text, want) in [
            ("его", "йэвО"),
            ("что", "штО"),
            ("прячешься", "прьАчэшсьа"),
            ("бояться", "бойАца"),
            ("в подвале", "фподвАльэ"),
            ("в доме", "вдОмьэ"),
            ("сдох", "здОх"),
            ("нож", "нОш"),
            ("ищем", "Ищэм"),
            ("подъезд", "подйЭст"),
        ] {
            assert_eq!(spell(text), want, "{text}");
        }
        // Чего не прочесть, то молчит, а не роняет игру.
        for text in ["", "...", "OK go!", "в", "«»"] {
            assert!(speak(text, 1).is_empty(), "{text}");
        }
    }

    /// Слова встроенного разума произносятся с верным ударением: каждое есть в списке, несёт ё или односложное.
    #[test]
    fn own_phrases_have_known_stress() {
        let code = include_str!("../crates/hive/src/builtin.rs");
        let body = code.split("fn speak(").nth(1).and_then(|s| s.split("fn give(").next()).expect("фразы улья");
        let known: Vec<String> = STRESS.split_whitespace().map(str::to_lowercase).collect();
        let (mut n, mut lost) = (0, vec![]);
        for phrase in body.split('"').skip(1).step_by(2) {
            for w in phrase.to_lowercase().split(|c: char| !c.is_alphabetic()).filter(|w| w.chars().filter(|c| vowel(*c)).count() > 1) {
                n += 1;
                if !(w.contains('ё') || known.iter().any(|k| k == w) || WEAK.contains(&w)) {
                    lost.push(w.to_string());
                }
            }
        }
        assert!(lost.is_empty(), "нет ударения: {lost:?}");
        assert!(n > 50, "фразы не нашлись: {n}");
        // В каждом слове списка ровно одно ударение или ё.
        for w in STRESS.split_whitespace() {
            assert!(w.chars().filter(|c| c.is_uppercase()).count() == 1 || w.contains('ё'), "{w}");
        }
    }

    /// Фраза длится как живая речь, не обрывается и не перегружена.
    #[test]
    fn speech_is_sane() {
        for text in ["Мы тебя видим. Впереди тоже мы.", "Он на втором этаже. Поднимаемся.", "Тише. Мы слышим, как ты дышишь под кроватью, человек 2."] {
            let s = speak(text, 7);
            let (secs, letters) = (s.len() as f32 / RATE as f32, text.chars().filter(|c| c.is_alphabetic()).count() as f32);
            assert!((0.06..0.16).contains(&(secs / letters)), "{text}: {secs} с");
            let peak = s.iter().fold(0.0f32, |a, v| a.max(v.abs()));
            assert!(s.iter().all(|v| v.is_finite()) && peak > 0.05, "{text}: {peak}");
            assert!(s.last().unwrap().abs() < peak * 0.02);
        }
    }

    /// Послушать: SOUNDS=папка cargo test --release -p night-siege voice_to_files. SAY задаёт свою фразу.
    #[test]
    fn voice_to_files() {
        let Ok(dir) = std::env::var("SOUNDS") else { return };
        let own = std::env::var("SAY").unwrap_or("Мы тебя видим. Впереди тоже мы.|Он на втором этаже. Поднимаемся.|Внизу кто-то дышит. Спускаемся.|Беги. На соседней улице нас больше.".into());
        for (i, text) in own.split('|').enumerate() {
            let mut s = speak(text, 7);
            let peak = s.iter().fold(1e-6f32, |a, v| a.max(v.abs()));
            s.iter_mut().for_each(|v| *v *= 0.9 / peak);
            std::fs::write(format!("{dir}/voice{i}.wav"), crate::echo::wav(&s, 1)).expect("папка для звуков");
        }
    }
}
