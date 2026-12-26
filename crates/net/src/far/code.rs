//! Код, по которому друг входит через интернет: адрес туннеля и тайна создателя.
//!
//! Адрес Cloudflare даёт сам: несколько случайных английских слов. Его видно со стороны (запросы имён, журналы
//! провайдера), поэтому к нему добавлена тайна из шести знаков: без неё туннель ничего не отвечает.
use std::fmt;
use std::str::FromStr;

/// Знаки тайны. Без i, l, o, 0 и 1: их путают, когда диктуют или перепечатывают.
const SIGNS: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyz";
/// Знаков в тайне: почти миллиард вариантов, а сервер проверяет не больше восьми в секунду.
const SECRET: usize = 6;
pub const DOMAIN: &str = "trycloudflare.com";

/// Показывается как `слова-адреса-тайна`, читается и как ссылка, и как те же слова через пробел.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    /// Первая часть адреса туннеля, без `trycloudflare.com`.
    pub place: String,
    pub secret: String,
}

impl Code {
    /// К адресу туннеля, который дал Cloudflare. None — адрес не того вида, что мы умеем показать.
    pub fn new(host: &str, secret: &str) -> Option<Self> {
        let host = host.trim_start_matches("https://").trim_end_matches('/').to_ascii_lowercase();
        let place = host.strip_suffix(DOMAIN)?.strip_suffix('.')?;
        good(place).then(|| Code { place: place.into(), secret: secret.into() })
    }
    pub fn host(&self) -> String {
        format!("{}.{DOMAIN}", self.place)
    }
    /// То же ссылкой: в браузере она говорит, что с ней делать.
    pub fn link(&self) -> String {
        format!("https://{}/{}", self.host(), self.secret)
    }
}

pub fn secret() -> String {
    let mut b = [0; SECRET];
    // 256 не делится на 31 нацело: первые знаки выпадают чаще на доли процента, подбору это не помогает.
    super::fill(&mut b);
    b.iter().map(|b| SIGNS[*b as usize % SIGNS.len()] as char).collect()
}

/// Годится как часть имени узла: длиннее Cloudflare не даёт, а чужое имя сюда вставить нельзя.
fn good(place: &str) -> bool {
    (1..=63).contains(&place.len()) && place.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !place.starts_with('-') && !place.ends_with('-')
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}-{}", self.place, self.secret)
    }
}

impl FromStr for Code {
    /// Готовый текст для экрана.
    type Err = String;
    /// Понимает ссылку, код через чёрточки или пробелы и сообщение, внутри которого они лежат.
    fn from_str(s: &str) -> Result<Self, String> {
        let low = s.trim().to_lowercase();
        let (place, secret) = if let Some(k) = low.find(DOMAIN) {
            let before = low[..k].trim_end_matches('.');
            let place = before.rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).next().unwrap_or("").to_string();
            let after = low[k + DOMAIN.len()..].trim_start_matches('/');
            (place, after.chars().take_while(char::is_ascii_alphanumeric).collect::<String>())
        } else {
            // Телефон любит заменять чёрточку на тире, а диктуют код пробелами.
            let words: Vec<&str> = low.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
            let Some((last, place)) = words.split_last() else { return Err("Введите код, который прислал создатель".into()) };
            (place.join("-"), last.to_string())
        };
        if !good(&place) {
            return Err("Код неполный. В нём несколько английских слов и шесть знаков в конце".into());
        }
        if secret.len() != SECRET || !secret.bytes().all(|b| SIGNS.contains(&b)) {
            return Err(format!("В конце кода должно быть {SECRET} букв и цифр, а здесь «{secret}»"));
        }
        Ok(Code { place, secret })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_read_in_any_form() {
        let c = Code::new("https://Bold-River-table-nine.trycloudflare.com", "k7m4qx").unwrap();
        assert_eq!(c.to_string(), "bold-river-table-nine-k7m4qx");
        assert_eq!(c.link(), "https://bold-river-table-nine.trycloudflare.com/k7m4qx");
        for s in [
            c.to_string(),
            c.link(),
            " Bold River Table Nine K7M4QX\r\n".into(),
            "bold—river—table—nine—k7m4qx".into(),
            "Заходи: https://bold-river-table-nine.trycloudflare.com/k7m4qx?x=1 жду".into(),
            "bold-river-table-nine.trycloudflare.com/k7m4qx".into(),
        ] {
            assert_eq!(s.parse(), Ok(c.clone()), "{s:?}");
        }
        for s in ["", "привет", "k7m4qx", "bold-river-table-nine", "bold-river-k7m4q0", "https://bold.trycloudflare.com/", ".trycloudflare.com/k7m4qx"] {
            assert!(s.parse::<Code>().is_err(), "{s:?}");
        }
        assert_eq!(Code::new("example.com", "k7m4qx"), None);
        assert_eq!(Code::new("a.b.trycloudflare.com", "k7m4qx"), None);
    }

    #[test]
    fn secrets_differ() {
        let a: std::collections::BTreeSet<String> = (0..200).map(|_| secret()).collect();
        assert_eq!(a.len(), 200);
        assert!(a.iter().all(|s| format!("a-{s}").parse::<Code>().is_ok()));
    }
}
