//! Раскладка сохранения: имена и типы всех полей, которые попадают в файл.
//!
//! postcard пишет значения подряд без имён, поэтому лишнее поле сдвинуло бы всё за ним. Раскладка собирается из самих
//! структур: `Deserialize` просит у читателя поля по именам, а этот читатель их записывает и отдаёт нули.
use crate::state::State;
use crate::{Blocks, Meta};
use serde::de::{self, DeserializeSeed, Deserializer, IntoDeserializer, Visitor};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;
use world::Rng;

/// Раскладка текстом: по строке на структуру, перечисления — с вариантами.
pub fn layout() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| {
        let mut t = Tracer { types: BTreeMap::new(), out: String::new(), rng: Rng::new(1) };
        // За один проход виден один вариант каждого перечисления, поэтому проходов столько, сколько нужно на все.
        for _ in 0..100_000 {
            t.out.clear();
            <(Meta, Blocks, State) as de::Deserialize>::deserialize(&mut t).expect("раскладка сохранения");
            if t.types.values().all(|k| k.iter().all(|v| v.1.is_some())) {
                break;
            }
        }
        let mut s = format!("файл: {}\n", t.out);
        for (name, kinds) in &t.types {
            if !kinds[0].0.is_empty() {
                s += &format!("{name} = {}\n", kinds.iter().map(|v| v.0).collect::<Vec<_>>().join(" | "));
            }
            for (v, body) in kinds {
                match body.as_deref().expect("вариант просмотрен") {
                    EMPTY => {}
                    body if v.is_empty() => s += &format!("{name}: {body}\n"),
                    body => s += &format!("{name}::{v}: {body}\n"),
                }
            }
        }
        s
    })
}

/// Вариант без данных.
const EMPTY: &str = "—";

struct Tracer {
    /// Тип → варианты по порядку (у структуры один, без имени) → что внутри.
    types: BTreeMap<&'static str, Vec<(&'static str, Option<String>)>>,
    out: String,
    rng: Rng,
}

#[derive(Debug)]
struct Fail(String);
impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Fail {}
impl de::Error for Fail {
    fn custom<T: fmt::Display>(m: T) -> Self {
        Fail(m.to_string())
    }
}

impl Tracer {
    /// Записать тип отдельной строкой, а на его месте оставить имя.
    fn define<T>(&mut self, name: &'static str, all: &[&'static str], k: usize, body: impl FnOnce(&mut Self) -> Result<T, Fail>) -> Result<T, Fail> {
        let outer = std::mem::take(&mut self.out);
        let r = body(self);
        let inner = std::mem::replace(&mut self.out, outer + name);
        let kinds = self.types.entry(name).or_insert_with(|| all.iter().map(|v| (*v, None)).collect());
        let slot = &mut kinds.get_mut(k).ok_or_else(|| Fail(format!("два типа с именем {name}")))?.1;
        match slot {
            Some(old) if *old != inner => return Err(Fail(format!("два разных типа с именем {name}: переименуйте один"))),
            _ => *slot = Some(inner),
        }
        r
    }
}

/// Поля или элементы подряд; names пусто у кортежей и списков.
struct Items<'a> {
    t: &'a mut Tracer,
    names: &'static [&'static str],
    n: usize,
    len: usize,
}
impl<'de> de::SeqAccess<'de> for Items<'_> {
    type Error = Fail;
    fn next_element_seed<S: DeserializeSeed<'de>>(&mut self, s: S) -> Result<Option<S::Value>, Fail> {
        if self.n == self.len {
            return Ok(None);
        }
        if self.n > 0 {
            self.t.out += ", ";
        }
        if let Some(name) = self.names.get(self.n) {
            self.t.out += &format!("{name} ");
        }
        self.n += 1;
        s.deserialize(&mut *self.t).map(Some)
    }
}
struct Pair<'a>(&'a mut Tracer, bool);
impl<'de> de::MapAccess<'de> for Pair<'_> {
    type Error = Fail;
    fn next_key_seed<S: DeserializeSeed<'de>>(&mut self, s: S) -> Result<Option<S::Value>, Fail> {
        if std::mem::replace(&mut self.1, true) {
            return Ok(None);
        }
        s.deserialize(&mut *self.0).map(Some)
    }
    fn next_value_seed<S: DeserializeSeed<'de>>(&mut self, s: S) -> Result<S::Value, Fail> {
        self.0.out += " → ";
        s.deserialize(&mut *self.0)
    }
}
struct Variant<'a>(&'a mut Tracer, u32);
impl<'de> de::EnumAccess<'de> for Variant<'_> {
    type Error = Fail;
    type Variant = Self;
    fn variant_seed<S: DeserializeSeed<'de>>(self, s: S) -> Result<(S::Value, Self), Fail> {
        let v = s.deserialize(IntoDeserializer::<Fail>::into_deserializer(self.1))?;
        Ok((v, self))
    }
}
impl<'de> de::VariantAccess<'de> for Variant<'_> {
    type Error = Fail;
    fn unit_variant(self) -> Result<(), Fail> {
        self.0.out += EMPTY;
        Ok(())
    }
    fn newtype_variant_seed<S: DeserializeSeed<'de>>(self, s: S) -> Result<S::Value, Fail> {
        s.deserialize(self.0)
    }
    fn tuple_variant<V: Visitor<'de>>(self, len: usize, v: V) -> Result<V::Value, Fail> {
        self.0.deserialize_tuple(len, v)
    }
    fn struct_variant<V: Visitor<'de>>(self, names: &'static [&'static str], v: V) -> Result<V::Value, Fail> {
        v.visit_seq(Items { len: names.len(), names, n: 0, t: self.0 })
    }
}

macro_rules! plain {
    ($($f:ident $visit:ident $v:expr, $name:literal;)*) => {$(
        fn $f<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Fail> {
            self.out += $name;
            v.$visit($v)
        }
    )*};
}
impl<'de> Deserializer<'de> for &mut Tracer {
    type Error = Fail;
    plain! {
        deserialize_bool visit_bool false, "bool";
        deserialize_i8 visit_i8 0, "i8";
        deserialize_i16 visit_i16 0, "i16";
        deserialize_i32 visit_i32 0, "i32";
        deserialize_i64 visit_i64 0, "i64";
        deserialize_u8 visit_u8 0, "u8";
        deserialize_u16 visit_u16 0, "u16";
        deserialize_u32 visit_u32 0, "u32";
        deserialize_u64 visit_u64 0, "u64";
        deserialize_f32 visit_f32 0.0, "f32";
        deserialize_f64 visit_f64 0.0, "f64";
        deserialize_char visit_char ' ', "char";
        deserialize_str visit_str "", "str";
        deserialize_string visit_string String::new(), "str";
        deserialize_bytes visit_bytes &[], "bytes";
        deserialize_byte_buf visit_byte_buf vec![], "bytes";
    }
    fn deserialize_unit<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Fail> {
        self.out += "()";
        v.visit_unit()
    }
    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Fail> {
        self.out += "?";
        v.visit_some(self)
    }
    fn deserialize_unit_struct<V: Visitor<'de>>(self, name: &'static str, v: V) -> Result<V::Value, Fail> {
        self.out += name;
        v.visit_unit()
    }
    fn deserialize_newtype_struct<V: Visitor<'de>>(self, name: &'static str, v: V) -> Result<V::Value, Fail> {
        self.define(name, &[""], 0, |t| v.visit_newtype_struct(t))
    }
    fn deserialize_seq<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Fail> {
        self.out += "[";
        let r = v.visit_seq(Items { t: self, names: &[], n: 0, len: 1 });
        self.out += "]";
        r
    }
    fn deserialize_tuple<V: Visitor<'de>>(self, len: usize, v: V) -> Result<V::Value, Fail> {
        self.out += "(";
        let r = v.visit_seq(Items { t: self, names: &[], n: 0, len });
        self.out += ")";
        r
    }
    fn deserialize_tuple_struct<V: Visitor<'de>>(self, name: &'static str, len: usize, v: V) -> Result<V::Value, Fail> {
        self.define(name, &[""], 0, |t| t.deserialize_tuple(len, v))
    }
    fn deserialize_map<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Fail> {
        self.out += "{";
        let r = v.visit_map(Pair(self, false));
        self.out += "}";
        r
    }
    fn deserialize_struct<V: Visitor<'de>>(self, name: &'static str, names: &'static [&'static str], v: V) -> Result<V::Value, Fail> {
        self.define(name, &[""], 0, |t| v.visit_seq(Items { len: names.len(), names, n: 0, t }))
    }
    fn deserialize_enum<V: Visitor<'de>>(self, name: &'static str, all: &'static [&'static str], v: V) -> Result<V::Value, Fail> {
        // Сначала непросмотренный вариант, потом случайный: иначе вложенные перечисления могут не досмотреться.
        let new = self.types.get(name).map_or(Some(0), |k| k.iter().position(|v| v.1.is_none()));
        let k = new.unwrap_or_else(|| self.rng.range(0, all.len() as i32) as usize);
        self.define(name, all, k, |t| v.visit_enum(Variant(t, k as u32)))
    }
    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Fail> {
        Err(Fail("тип без явной раскладки сохранить нельзя".into()))
    }
    fn deserialize_identifier<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Fail> {
        self.deserialize_any(v)
    }
    fn deserialize_ignored_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Fail> {
        self.deserialize_any(v)
    }
}
