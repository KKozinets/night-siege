//! Охота без графики: выживший-программа против улья.
//! run <сид> <минут> <none|builtin|claude|local|files> <ускорение> <hold|plane|car> <файл записи>
//! none — улей без разума, только рефлексы; builtin — встроенный разум;
//! claude — Claude Haiku через API, ключ в переменной ANTHROPIC_API_KEY;
//! local — своя модель за адресом, совместимым с OpenAI (HIVE_MODEL_URL и HIVE_MODEL);
//! files — ходы делает сессия Claude Code (бинарник hive).
//! hold — продержаться как можно дольше (обычная партия), plane — самолёт, car — машина.
//! Запись повторяет `cargo run --release -p save --bin replay -- <файл>`.
use hive::play::Play;
use hive::*;
use save::Recorder;
use sim::span;
use std::fs::File;
use std::io::BufWriter;
use std::time::*;
use world::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let arg = |i: usize, d: &str| a.get(i).cloned().unwrap_or(d.into());
    let num = |i: usize, d: &str| arg(i, d).parse::<f32>().unwrap_or_else(|_| panic!("аргумент {i} должен быть числом"));
    let seed = arg(1, "1").parse().expect("сид должен быть целым числом");
    let (mins, who, fast) = (num(2, "20"), arg(3, "none"), num(4, "1"));
    let aim = match arg(5, "hold").as_str() {
        "hold" => sim::Aim::Hold,
        "plane" => sim::Aim::Plane,
        "car" => sim::Aim::Car,
        m => panic!("режим {m} неизвестен: hold, plane или car"),
    };
    let mut p = Play::new(seed, aim);
    p.rec = a.get(6).map(|f| Recorder::new(BufWriter::new(File::create(f).expect("файл записи создан")), &p.g).expect("запись началась"));
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../hive");
    // С моделью игра идёт в темпе часов: ответ приходит через настоящие секунды.
    let live = matches!(who.as_str(), "claude" | "local" | "files");
    p.mind = match who.as_str() {
        "none" => None,
        "builtin" => Some(Mind::new(&p.g)),
        "claude" => Some(Mind::claude(&p.g)),
        "local" => Some(Mind::with_model(&p.g, Box::new(Local::from_env()))),
        "files" => Some(Mind::with_model(&p.g, Box::new(Files::new(dir, Duration::from_secs(120))))),
        _ => panic!("разум «{who}» неизвестен: none, builtin, claude, local или files"),
    };
    let mut trouble = String::new();
    let (mut spent, mut worst) = (Duration::ZERO, Duration::ZERO);
    let mut hunted = false;
    let t0 = Instant::now();
    let mut shown = (0, 0);
    println!("цель: {}\nстарт {}", p.g.goal().base(), spot(&p.g.c, p.g.c.start));
    if aim == sim::Aim::Car {
        println!("машина {}, ключи в здании {} этаж {}", spot(&p.g.c, p.g.c.car), p.g.key_at.0 + 1, p.g.key_at.1);
    }
    while p.g.time < mins * 60.0 && p.g.end.is_none() {
        let t = Instant::now();
        p.step();
        let e = t.elapsed();
        spent += e;
        worst = worst.max(e);
        let g = &mut p.g;
        if let Some(m) = &mut p.mind {
            if m.error != trouble {
                trouble = m.error.clone();
                println!("[{:4.0} с] СВЯЗЬ: {}", g.time, if trouble.is_empty() { "модель снова отвечает" } else { &trouble });
            }
            if m.turns != shown && !m.orders.is_empty() {
                println!("[{:4.0} с] УЛЕЙ ({}): {}\n      приказы: {}", g.time, m.author, m.thought, m.orders.join("; "));
            }
            if let Some(v) = m.voice.take() {
                println!("[{:4.0} с] ГОЛОС: {}", g.time, lang::read(&v));
            }
            if let Some(l) = m.lesson.take() {
                println!("[{:4.0} с] ДЕНЬ {}. {}", g.time, g.day, lang::read(&l));
            }
            shown = m.turns;
        } else {
            for e in std::mem::take(&mut g.events) {
                println!("[{:4.0} с] {e:?}", g.time);
            }
        }
        let me = &g.players[0];
        if (g.horde.hunted() > 0) != hunted {
            hunted = !hunted;
            println!("[{:4.0} с] {} {}  hp {:.0}", g.time, if hunted { "ПОГОНЯ" } else { "оторвался" }, spot(&g.c, cell(me.p)), me.hp);
        }
        g.fx.clear();
        // Только сообщения этого шага. Сам журнал не трогаем: он часть состояния партии.
        for (t, s) in g.players[0].log.iter().filter(|l| l.0 == g.time) {
            println!("[{t:4.0} с] · {}", lang::read(s));
        }
        if live {
            let due = g.time / fast;
            let now = t0.elapsed().as_secs_f32();
            if due > now {
                std::thread::sleep(Duration::from_secs_f32(due - now));
            }
        }
    }
    if let Some(r) = p.rec.take() {
        r.finish(&mut p.g).expect("запись закончена");
    }
    let (g, me) = (&p.g, &p.g.players[0]);
    if let Some(m) = &p.mind {
        println!("РАЗУМ ходов модели {}, встроенного {}; {}", m.turns.0, m.turns.1, m.spend().text());
    }
    println!("ПРОДЕРЖАЛСЯ {}, день {}, обыскано ящиков {}", span(g.lived), g.day, g.opened.len());
    println!("СВЕРКА {:016x}", g.digest());
    println!("ИТОГ {} за {:.0} с, hp {:.0}, еда {:.0}, вода {:.0}, детали {:?}, погонь {}, убито {}, кадр в среднем {:?}, худший {:?}", me.health.cause.filter(|_| g.end.is_some()).map_or(p.outcome().name().into(), |c| format!("{} (причина: {})", p.outcome().name(), c.name().base())), g.time, me.hp, me.food, me.water, g.parts, p.chases.len(), g.kills(), spent / p.steps.max(1), worst);
}
