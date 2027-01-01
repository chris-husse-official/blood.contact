//! A format that keeps what it could read: what is wrong ends the list or the map that it is in, as for text that is
//! still being written.

use serde::de::value::StrDeserializer;
use serde::de::{
    DeserializeOwned, DeserializeSeed, Deserializer, IntoDeserializer, MapAccess, SeqAccess, Visitor,
};
use serde::{Deserialize, Serialize};
use serde_json::{Error, Value};

struct Lenient<'a>(&'a Value);
struct Elements<'a>(std::slice::Iter<'a, Value>);
struct Entries<'a>(serde_json::map::Iter<'a>, Option<&'a Value>);

impl<'de> SeqAccess<'de> for Elements<'_> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, Error> {
        Ok(self.0.next().and_then(|value| seed.deserialize(Lenient(value)).ok()))
    }
}

impl<'de> MapAccess<'de> for Entries<'_> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, Error> {
        let Some((key, value)) = self.0.next() else { return Ok(None) };
        self.1 = Some(value);
        let key: StrDeserializer<'_, Error> = key.as_str().into_deserializer();
        Ok(seed.deserialize(key).ok())
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> {
        seed.deserialize(Lenient(self.1.take().expect("after its key")))
    }
}

impl<'de> Deserializer<'de> for Lenient<'_> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        match self.0 {
            Value::Array(all) => v.visit_seq(Elements(all.iter())),
            Value::Object(all) => v.visit_map(Entries(all.iter(), None)),
            other => other.clone().deserialize_any(v),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        if self.0.is_null() { v.visit_none() } else { v.visit_some(self) }
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit unit_struct
        newtype_struct seq tuple tuple_struct map struct enum identifier ignored_any
    }
}

#[cfg_attr(blood, blood::visible)]
// site: lenient
pub fn lenient<T: DeserializeOwned>(text: &str) -> Result<T, Error> { // site-part: bound "T: DeserializeOwned"
    T::deserialize(Lenient(&serde_json::from_str(text)?))
}
// site: end

/// What Rust's own derive makes of it.
#[cfg_attr(blood, blood::visible)]
pub fn lenient_in_rust(text: &str) -> Result<String, Error> {
    #[derive(Serialize, Deserialize)]
    struct Doc {
        parts: Vec<(u64, u64)>,
        rest: Vec<u64>,
    }
    serde_json::to_string(&lenient::<Doc>(text)?)
}
