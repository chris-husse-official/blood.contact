// ---- input that has to wait until its type is known

/// Any value of a format that says what its values are.
enum Content {
    Unit,
    None,
    Bool(bool),
    Unsigned(u64),
    Signed(i64),
    Float(f64),
    Char(char),
    Text(String),
    Bytes(Vec<u8>),
    Some(Box<Content>),
    Newtype(Box<Content>),
    Seq(Vec<Content>),
    Map(Vec<(Content, Content)>),
}

/// Reads any value. `depth` is how deep it is.
#[derive(Clone, Copy)]
struct Keep {
    depth: usize,
}

impl Keep {
    fn deeper<E: de::Error>(self) -> Result<Keep, E> {
        if self.depth >= MAX_DEPTH {
            Err(E::custom("recursion limit exceeded"))
        } else {
            Ok(Keep { depth: self.depth + 1 })
        }
    }
}

impl<'de> DeserializeSeed<'de> for Keep {
    type Value = Content;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Content, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Keep {
    type Value = Content;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any value")
    }

    fn visit_bool<E>(self, v: bool) -> Result<Content, E> {
        Ok(Content::Bool(v))
    }

    fn visit_u64<E>(self, v: u64) -> Result<Content, E> {
        Ok(Content::Unsigned(v))
    }

    fn visit_i64<E>(self, v: i64) -> Result<Content, E> {
        Ok(Content::Signed(v))
    }

    fn visit_f64<E>(self, v: f64) -> Result<Content, E> {
        Ok(Content::Float(v))
    }

    fn visit_char<E>(self, v: char) -> Result<Content, E> {
        Ok(Content::Char(v))
    }

    fn visit_str<E>(self, v: &str) -> Result<Content, E> {
        Ok(Content::Text(String::from(v)))
    }

    fn visit_string<E>(self, v: String) -> Result<Content, E> {
        Ok(Content::Text(v))
    }

    fn visit_bytes<E>(self, v: &[u8]) -> Result<Content, E> {
        Ok(Content::Bytes(v.to_vec()))
    }

    fn visit_byte_buf<E>(self, v: Vec<u8>) -> Result<Content, E> {
        Ok(Content::Bytes(v))
    }

    fn visit_unit<E>(self) -> Result<Content, E> {
        Ok(Content::Unit)
    }

    fn visit_none<E>(self) -> Result<Content, E> {
        Ok(Content::None)
    }

    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<Content, D::Error> {
        self.deeper()?.deserialize(d).map(|v| Content::Some(Box::new(v)))
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, d: D) -> Result<Content, D::Error> {
        self.deeper()?.deserialize(d).map(|v| Content::Newtype(Box::new(v)))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Content, A::Error> {
        let within = self.deeper()?;
        let mut all = Vec::new();
        while let Some(one) = seq.next_element_seed(within)? {
            all.push(one);
        }
        Ok(Content::Seq(all))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Content, A::Error> {
        let within = self.deeper()?;
        let mut all = Vec::new();
        while let Some(key) = map.next_key_seed(within)? {
            all.push((key, map.next_value_seed(within)?));
        }
        Ok(Content::Map(all))
    }
}

/// Reads from a [`Content`], as serde's own derive does in these places.
struct Kept<'c, E> {
    content: &'c Content,
    error: PhantomData<E>,
}

impl<'c, E: de::Error> Kept<'c, E> {
    fn new(content: &'c Content) -> Self {
        Kept { content, error: PhantomData }
    }

    fn unexpected(&self) -> Unexpected<'c> {
        match self.content {
            Content::Unit => Unexpected::Unit,
            Content::None | Content::Some(_) => Unexpected::Option,
            Content::Bool(v) => Unexpected::Bool(*v),
            Content::Unsigned(v) => Unexpected::Unsigned(*v),
            Content::Signed(v) => Unexpected::Signed(*v),
            Content::Float(v) => Unexpected::Float(*v),
            Content::Char(v) => Unexpected::Char(*v),
            Content::Text(v) => Unexpected::Str(v),
            Content::Bytes(v) => Unexpected::Bytes(v),
            Content::Newtype(_) => Unexpected::NewtypeStruct,
            Content::Seq(_) => Unexpected::Seq,
            Content::Map(_) => Unexpected::Map,
        }
    }
}

/// Fails if a visitor has left something.
fn all_read<T, E: de::Error>(value: T, left: usize, total: usize, what: &str) -> Result<T, E> {
    if left == 0 {
        Ok(value)
    } else {
        Err(E::invalid_length(total, &rt::format!("fewer elements in {what}").as_str()))
    }
}

impl<'de, E: de::Error> Deserializer<'de> for Kept<'_, E> {
    type Error = E;

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, E> {
        match self.content {
            Content::Unit => v.visit_unit(),
            Content::None => v.visit_none(),
            Content::Bool(b) => v.visit_bool(*b),
            Content::Unsigned(n) => v.visit_u64(*n),
            Content::Signed(n) => v.visit_i64(*n),
            Content::Float(n) => v.visit_f64(*n),
            Content::Char(c) => v.visit_char(*c),
            Content::Text(text) => v.visit_str(text),
            Content::Bytes(bytes) => v.visit_bytes(bytes),
            Content::Some(some) => v.visit_some(Kept::new(some)),
            Content::Newtype(inner) => v.visit_newtype_struct(Kept::new(inner)),
            Content::Seq(all) => {
                let mut seq = KeptSeq { left: all, error: PhantomData };
                let value = v.visit_seq(&mut seq)?;
                all_read(value, seq.left.len(), all.len(), "sequence")
            }
            Content::Map(all) => {
                let mut map = KeptMap { left: all, value: None, error: PhantomData };
                let value = v.visit_map(&mut map)?;
                all_read(value, map.left.len(), all.len(), "map")
            }
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, E> {
        match self.content {
            Content::None => v.visit_none(),
            Content::Some(some) => v.visit_some(Kept::new(some)),
            Content::Unit => v.visit_unit(),
            _ => v.visit_some(self),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, E> {
        match self.content {
            Content::Newtype(inner) => v.visit_newtype_struct(Kept::new(inner)),
            _ => v.visit_newtype_struct(self),
        }
    }

    fn deserialize_unit<V: Visitor<'de>>(self, v: V) -> Result<V::Value, E> {
        match self.content {
            Content::Unit | Content::None => v.visit_unit(),
            _ => Err(E::invalid_type(self.unexpected(), &v)),
        }
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, E> {
        match self.content {
            Content::Text(_) => {
                v.visit_enum(KeptEnum { variant: self.content, value: None, error: PhantomData })
            }
            Content::Map(all) => match all.as_slice() {
                [(variant, value)] => {
                    v.visit_enum(KeptEnum { variant, value: Some(value), error: PhantomData })
                }
                _ => Err(E::invalid_value(Unexpected::Map, &"map with a single key")),
            },
            _ => Err(E::invalid_type(self.unexpected(), &"string or map")),
        }
    }

    super::serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit_struct seq tuple
        tuple_struct map struct identifier ignored_any
    }
}

struct KeptSeq<'c, E> {
    left: &'c [Content],
    error: PhantomData<E>,
}

impl<'de, E: de::Error> SeqAccess<'de> for KeptSeq<'_, E> {
    type Error = E;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, E> {
        let Some((one, left)) = self.left.split_first() else { return Ok(None) };
        self.left = left;
        seed.deserialize(Kept::new(one)).map(Some)
    }
}

struct KeptMap<'c, E> {
    left: &'c [(Content, Content)],
    value: Option<&'c Content>,
    error: PhantomData<E>,
}

impl<'de, E: de::Error> MapAccess<'de> for KeptMap<'_, E> {
    type Error = E;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, E> {
        let Some(((key, value), left)) = self.left.split_first() else { return Ok(None) };
        (self.left, self.value) = (left, Some(value));
        seed.deserialize(Kept::new(key)).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, E> {
        match self.value.take() {
            Some(value) => seed.deserialize(Kept::new(value)),
            None => Err(E::custom("a value is read before its key")),
        }
    }
}

struct KeptEnum<'c, E> {
    variant: &'c Content,
    value: Option<&'c Content>,
    error: PhantomData<E>,
}

impl<'de, E: de::Error> EnumAccess<'de> for KeptEnum<'_, E> {
    type Error = E;
    type Variant = Self;

    fn variant_seed<V: DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, Self), E> {
        Ok((seed.deserialize(Kept::new(self.variant))?, self))
    }
}

impl<'de, E: de::Error> VariantAccess<'de> for KeptEnum<'_, E> {
    type Error = E;

    fn unit_variant(self) -> Result<(), E> {
        self.value.map_or(Ok(()), |value| <()>::deserialize(Kept::new(value)))
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, E> {
        match self.value {
            Some(value) => seed.deserialize(Kept::new(value)),
            None => Err(E::invalid_type(Unexpected::UnitVariant, &"newtype variant")),
        }
    }

    fn tuple_variant<V: Visitor<'de>>(self, _: usize, v: V) -> Result<V::Value, E> {
        match self.value {
            Some(value @ Content::Seq(_)) => Kept::new(value).deserialize_any(v),
            Some(value) => Err(E::invalid_type(Kept::<E>::new(value).unexpected(), &"tuple variant")),
            None => Err(E::invalid_type(Unexpected::UnitVariant, &"tuple variant")),
        }
    }

    fn struct_variant<V: Visitor<'de>>(self, _: &'static [&'static str], v: V) -> Result<V::Value, E> {
        match self.value {
            Some(value @ (Content::Seq(_) | Content::Map(_))) => Kept::new(value).deserialize_any(v),
            Some(value) => Err(E::invalid_type(Kept::<E>::new(value).unexpected(), &"struct variant")),
            None => Err(E::invalid_type(Unexpected::UnitVariant, &"struct variant")),
        }
    }
}
