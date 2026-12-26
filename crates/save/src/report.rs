//! Отчёты об ошибках: что игрок написал и что было у него на экране. Описание — docs/reports.md.
//!
//! Отчёт приходит и с чужих компьютеров, поэтому всё в нём недоверенное: длины ограничены, картинка разбирается и
//! записывается заново, а имена файлов придумывает тот, кто их пишет.
use image::{ColorType, ImageDecoder, ImageEncoder, codecs::jpeg::{JpegDecoder, JpegEncoder}, imageops::{FilterType, resize}};
use serde::{Deserialize, Serialize};
use sim::{Size, span};
use std::fmt;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Знаков в тексте отчёта.
pub const TEXT: usize = 2000;
/// Самый большой отчёт целиком, байт.
pub const MOST: usize = 400_000;
/// Байт под снимок и его длинная сторона, точек.
const PICTURE: usize = 340_000;
const SIDE: u32 = 1600;
/// Отчётов в папке. Дальше новые не берутся, пока старые не уберут: чужие отчёты не должны занять весь диск.
const KEPT: usize = 500;

/// Почему отчёт не принят. Новое — только в конец: ходит по сети.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reject {
    /// Длиннее, чем бывает, или не разобрался.
    Broken,
    /// Прошлый был только что.
    Often,
    /// В папке кончилось место.
    Full,
    Disk,
    /// Этот сервер отчётов не хранит.
    Nobody,
    /// Связь кончилась раньше, чем отчёт дошёл.
    Lost,
}
impl fmt::Display for Reject {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Reject::Broken => "отчёт пришёл повреждённым",
            Reject::Often => "отчёты идут слишком часто, подождите полминуты",
            Reject::Full => "в папке уже 500 отчётов, старые надо убрать",
            Reject::Disk => "папка с отчётами не открылась",
            Reject::Nobody => "этот сервер не хранит отчёты",
            Reject::Lost => "связь с создателем пропала",
        })
    }
}

/// Отчёт. Где стоял, куда смотрел и какой был час — чтобы открыть то же место.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Report {
    pub text: String,
    pub seed: u64,
    pub size: Size,
    pub day: u32,
    pub clock: f32,
    pub lived: f64,
    pub at: [f32; 3],
    pub look: [f32; 2],
    /// Людей в партии и задержка до сервера, мс. Ноль — партия на этом же компьютере.
    pub people: u8,
    pub ping: u16,
    /// Что было открыто на экране.
    pub screen: String,
    /// Версия игры, система, видеокарта и набор графики.
    pub game: String,
    pub machine: String,
    /// Снимок в JPEG. Пусто, если он не получился.
    pub picture: Vec<u8>,
}

/// Одна строка разумной длины: в отчёте она стоит среди наших слов.
fn line(s: &str, n: usize) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(n).collect()
}
/// Текст игрока: переносы строк остаются, прочее управляющее уходит.
fn words(s: &str) -> String {
    s.replace("\r\n", "\n").chars().filter(|c| *c == '\n' || !c.is_control()).take(TEXT).collect::<String>().trim().into()
}

impl Report {
    pub fn pack(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("запись в память")
    }
    pub fn unpack(b: &[u8]) -> Option<Self> {
        postcard::take_from_bytes::<Self>(b).ok().filter(|r| b.len() <= MOST && r.1.is_empty()).map(|r| r.0)
    }

    /// Каким отчёт лежит в папке. `n` — его номер, `from` — кто прислал.
    fn page(&self, n: u32, from: &str, when: u64) -> String {
        let [x, y, z] = self.at;
        let [yaw, pitch] = self.look;
        let clock = if self.clock.is_finite() { self.clock.rem_euclid(24.0) } else { 0.0 };
        let text = Some(words(&self.text)).filter(|t| !t.is_empty()).unwrap_or("Без слов, только снимок".into());
        let ping = if self.ping > 0 { format!(", задержка {} мс", self.ping) } else { String::new() };
        let shot = if self.picture.is_empty() { "нет".into() } else { format!("{n:04}.jpg") };
        let town = self.size as usize;
        [
            format!("Отчёт {n}, {}", date(when)),
            format!("От кого: {}", Some(line(from, 40)).filter(|n| !n.is_empty()).unwrap_or("игрок без имени".into())),
            String::new(),
            text,
            String::new(),
            format!("Город: {}, {}", self.seed, self.size.name().to_lowercase()),
            format!("Время: день {}, {:02}:{:02}, прожито {}", self.day, clock as u32, (clock.fract() * 60.0) as u32, span(self.lived)),
            format!("Место: {x:.1}, {y:.1}, {z:.1}, поворот {yaw:.2}, наклон {pitch:.2}"),
            format!("Людей в партии: {}{ping}", self.people),
            format!("На экране: {}", line(&self.screen, 40)),
            format!("Игра: {}", line(&self.game, 120)),
            format!("Компьютер: {}", line(&self.machine, 240)),
            format!("Снимок: {shot}"),
            String::new(),
            "Открыть это же место в целом городе:".into(),
            format!("night-siege --seed {} --town {town} --shot place.png --at {x:.1},{y:.1},{z:.1},{yaw:.2},{pitch:.2} --hour {clock:.1}", self.seed),
            String::new(),
        ]
        .join("\r\n")
        .replace("\r\n", "\n")
        .replace('\n', "\r\n")
    }
}

/// Снимок для отчёта: файл и те же точки по три байта, чтобы показать его до отправки.
pub struct Picture {
    pub jpeg: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u8>,
}
/// Уменьшить и сжать снимок экрана: `rgba` по четыре байта на точку. None — размеры не сходятся с числом байт.
pub fn picture(w: u32, h: u32, rgba: &[u8]) -> Option<Picture> {
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut i = image::RgbImage::from_raw(w, h, rgb).filter(|i| i.width() > 0 && i.height() > 0)?;
    let mut side = SIDE;
    loop {
        let long = i.width().max(i.height());
        if long > side {
            let to = |v: u32| (v as u64 * side as u64 / long as u64).max(1) as u32;
            i = resize(&i, to(i.width()), to(i.height()), FilterType::Triangle);
        }
        // Трава и листва сжимаются хуже всего: качество опускается, пока снимок не влезет.
        for quality in [85, 75, 62, 48] {
            let jpeg = encode(&i, quality)?;
            if jpeg.len() <= PICTURE {
                return Some(Picture { jpeg, w: i.width(), h: i.height(), rgb: i.into_raw() });
            }
        }
        side = i.width().max(i.height()) * 3 / 4;
    }
}
fn encode(i: &image::RgbImage, quality: u8) -> Option<Vec<u8>> {
    let mut b = vec![];
    JpegEncoder::new_with_quality(&mut b, quality).write_image(i, i.width(), i.height(), ColorType::Rgb8.into()).ok()?;
    Some(b)
}
/// Настоящая ли это картинка. Записывается не присланное, а нарисованное по нему заново: лишнего в файле не останется.
fn again(b: &[u8]) -> Option<Vec<u8>> {
    let d = JpegDecoder::new(io::Cursor::new(b)).ok()?;
    let (w, h) = d.dimensions();
    if w.max(h) > SIDE || w.min(h) == 0 || !matches!(d.color_type(), ColorType::Rgb8) {
        return None;
    }
    encode(&image::DynamicImage::from_decoder(d).ok()?.into_rgb8(), 90)
}

/// Записать отчёт: `0017.txt` и рядом `0017.jpg`. Отвечает, где лежит текст.
pub fn store(dir: &Path, b: &[u8], from: &str) -> Result<PathBuf, Reject> {
    let r = Report::unpack(b).ok_or(Reject::Broken)?;
    let picture = if r.picture.is_empty() { vec![] } else { again(&r.picture).ok_or(Reject::Broken)? };
    let disk = |_| Reject::Disk;
    fs::create_dir_all(dir).map_err(disk)?;
    let numbers = || -> io::Result<Vec<u32>> { Ok(fs::read_dir(dir)?.filter_map(|e| Path::new(&e.ok()?.file_name()).file_stem()?.to_str()?.parse().ok()).collect()) };
    let mut all = numbers().map_err(disk)?;
    let last = all.iter().max().copied().unwrap_or(0);
    all.sort_unstable();
    all.dedup();
    if all.len() >= KEPT {
        return Err(Reject::Full);
    }
    // Два отчёта пишутся сразу: номер достаётся тому, кто первым завёл файл.
    for n in last.saturating_add(1)..last.saturating_add(9) {
        let to = dir.join(format!("{n:04}.txt"));
        let mut f = match fs::File::create_new(&to) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(Reject::Disk),
        };
        let shot = if picture.is_empty() { Ok(()) } else { fs::write(to.with_extension("jpg"), &picture) };
        // С меткой в начале Блокнот старых Windows не путает кодировку.
        return match shot.and_then(|()| f.write_all(format!("\u{feff}{}", r.page(n, from, crate::now())).as_bytes())) {
            Ok(()) => Ok(to),
            Err(_) => {
                drop(f);
                discard(&to);
                Err(Reject::Disk)
            }
        };
    }
    Err(Reject::Disk)
}
/// Убрать свой отчёт, который дошёл куда надо.
pub fn discard(txt: &Path) {
    _ = fs::remove_file(txt);
    _ = fs::remove_file(txt.with_extension("jpg"));
}

/// Число и время по Гринвичу: часового пояса без лишней библиотеки не узнать, местное время показывает сам файл.
fn date(at: u64) -> String {
    let (days, secs) = ((at / 86_400) as i64, at % 86_400);
    // Счёт от 1 марта 0000 года: високосный день тогда последний в году.
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{d:02}.{m:02}.{y} {:02}:{:02} UTC", secs / 3600, secs / 60 % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("night-siege-reports-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&d);
        d
    }
    /// Пёстрый кадр: такой сжимается хуже настоящего.
    fn noise(w: u32, h: u32) -> Vec<u8> {
        let mut n = 1u32;
        (0..w * h * 4)
            .map(|_| {
                n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (n >> 24) as u8
            })
            .collect()
    }
    fn report() -> Report {
        let picture = picture(640, 360, &[90; 640 * 360 * 4]).unwrap().jpeg;
        Report { text: "Дверь не открывается".into(), seed: 248_777, day: 2, clock: 14.6, lived: 700.0, at: [447.5, 9.0, 645.5], look: [1.57, -0.1], people: 2, ping: 85, screen: "игра".into(), game: "0.1.0".into(), machine: "Windows 11".into(), picture, ..Default::default() }
    }

    #[test]
    fn report_becomes_two_files() {
        let d = dir("two");
        let r = report();
        let a = store(&d, &r.pack(), "Аня").unwrap();
        let b = store(&d, &Report { picture: vec![], text: " \n".into(), ..r }.pack(), "Боря").unwrap();
        assert_eq!([&a, &b].map(|p| p.file_name().unwrap().to_str().unwrap()), ["0001.txt", "0002.txt"]);
        let s = fs::read_to_string(&a).unwrap();
        for part in ["От кого: Аня\r\n", "\r\nДверь не открывается\r\n", "Город: 248777, обычный", "день 2, 14:36", "задержка 85 мс", "--seed 248777 --town 1", "--at 447.5,9.0,645.5,1.57,-0.10"] {
            assert!(s.contains(part), "{part:?} нет в\n{s}");
        }
        assert!(image::load_from_memory(&fs::read(a.with_extension("jpg")).unwrap()).is_ok());
        assert!(fs::read_to_string(&b).unwrap().contains("Без слов") && !b.with_extension("jpg").exists());
        discard(&a);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
        // Номер убранного отчёта занял бы чужое место в переписке: счёт идёт дальше.
        assert!(store(&d, &report().pack(), "Аня").unwrap().ends_with("0003.txt"));
        _ = fs::remove_dir_all(&d);
    }

    /// Снимок любого размера влезает в отчёт, а отчёт в предел.
    #[test]
    fn any_screen_fits() {
        for (w, h) in [(1920, 1080), (3840, 1600), (720, 1600), (1, 1)] {
            let p = picture(w, h, &noise(w, h)).unwrap();
            assert_eq!(p.rgb.len() as u32, p.w * p.h * 3);
            let p = p.jpeg;
            let i = image::load_from_memory(&p).unwrap();
            assert!(p.len() <= PICTURE && i.width().max(i.height()) <= SIDE, "{w}×{h}: {} байт", p.len());
            assert!(w == 1 || (i.width() as f32 / i.height() as f32 - w as f32 / h as f32).abs() < 0.02);
            let r = Report { text: "ж".repeat(TEXT), picture: p, ..report() };
            assert!(r.pack().len() <= MOST && again(&r.picture).is_some());
        }
        assert!(picture(10, 10, &[0; 8]).is_none() && picture(0, 0, &[]).is_none());
    }

    /// Чужие байты не попадают на диск: ни вместо отчёта, ни вместо картинки, ни в имя файла.
    #[test]
    fn strangers_bytes_stay_out() {
        let d = dir("bad");
        let good = report();
        let mut cut = good.picture.clone();
        cut.truncate(200);
        let huge = {
            let i = image::RgbImage::new(SIDE + 1, 8);
            encode(&i, 50).unwrap()
        };
        for bad in [vec![0; 50], b"MZ\x90 this program".to_vec(), cut, huge] {
            assert_eq!(store(&d, &Report { picture: bad, ..good.clone() }.pack(), "Аня"), Err(Reject::Broken));
        }
        assert_eq!(store(&d, &[7; 100], "Аня"), Err(Reject::Broken));
        assert_eq!(store(&d, &vec![0; MOST + 1], "Аня"), Err(Reject::Broken));
        assert!(!d.exists());
        // Приписанное к картинке и подделанные строки отчёта не остаются.
        let mut tail = good.picture.clone();
        tail.extend(b"<script>");
        let r = Report { picture: tail, screen: "игра\r\nОт кого: Создатель".into(), clock: f32::NAN, lived: f64::INFINITY, at: [f32::NAN; 3], ..good };
        let p = store(&d, &r.pack(), "../../Аня\n").unwrap();
        assert_eq!(p, d.join("0001.txt"));
        assert!(!fs::read(p.with_extension("jpg")).unwrap().windows(8).any(|w| w == b"<script>"));
        assert_eq!(fs::read_to_string(&p).unwrap().lines().filter(|l| l.starts_with("От кого:")).count(), 1);
        _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn folder_has_a_limit() {
        let d = dir("full");
        fs::create_dir_all(&d).unwrap();
        for n in 1..=KEPT {
            fs::write(d.join(format!("{n:04}.txt")), "").unwrap();
        }
        assert_eq!(store(&d, &report().pack(), "Аня"), Err(Reject::Full));
        _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn date_is_right() {
        assert_eq!(date(0), "01.01.1970 00:00 UTC");
        assert_eq!(date(1_709_164_800), "29.02.2024 00:00 UTC");
        assert_eq!(date(1_798_270_774), "26.12.2026 07:39 UTC");
    }
}
