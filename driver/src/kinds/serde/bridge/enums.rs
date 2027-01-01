// ---- enums

fn make_enum<'de, D: Deserializer<'de>>(d: D, out: &mut Out, e: &'static Enum) -> Result<(), D::Error> {
    match e.tagging {
        Tagging::External => d.deserialize_enum(e.name, e.names, ToEnum { out, e }),
        Tagging::Internal(tag) => d.deserialize_any(ToTagged { out, e, tag }),
        Tagging::Adjacent(names) => d.deserialize_struct(e.name, names, ToAdjacent { out, e, names }),
        Tagging::Untagged => {
            let content = Keep { depth: out.depth }.deserialize(d)?;
            let mark = out.mark();
            for i in 0..e.variants.len() {
                if (ToBody { out, e, i, named: true }).deserialize(Kept::<D::Error>::new(&content)).is_ok() {
                    return Ok(());
                }
                out.back_to(&mark);
            }
            let message = rt::format_args!("data did not match any variant of untagged enum {}", e.name);
            Err(de::Error::custom(message))
        }
    }
}

/// The number of a variant.
#[derive(Clone, Copy)]
struct ToVariant(&'static Enum);

impl<'de> DeserializeSeed<'de> for ToVariant {
    type Value = usize;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<usize, D::Error> {
        d.deserialize_identifier(self)
    }
}

impl<'de> Visitor<'de> for ToVariant {
    type Value = usize;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("variant identifier")
    }

    fn visit_u64<E: de::Error>(self, i: u64) -> Result<usize, E> {
        let count = self.0.variants.len();
        match usize::try_from(i) {
            Ok(i) if i < count => Ok(i),
            _ => Err(E::invalid_value(
                Unexpected::Unsigned(i),
                &rt::format!("variant index 0 <= i < {count}").as_str(),
            )),
        }
    }

    fn visit_str<E: de::Error>(self, name: &str) -> Result<usize, E> {
        self.visit_bytes(name.as_bytes())
    }

    fn visit_bytes<E: de::Error>(self, name: &[u8]) -> Result<usize, E> {
        match self.0.names.iter().position(|known| known.as_bytes() == name) {
            Some(i) => Ok(i),
            None => Err(E::unknown_variant(&String::from_utf8_lossy(name), self.0.names)),
        }
    }
}

/// The same for an adjacent tag, which is a variant without fields for the format.
struct ToAlone(&'static Enum);

impl<'de> DeserializeSeed<'de> for ToAlone {
    type Value = usize;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<usize, D::Error> {
        d.deserialize_enum(self.0.name, self.0.names, self)
    }
}

impl<'de> Visitor<'de> for ToAlone {
    type Value = usize;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        rt::write!(f, "variant of enum {}", self.0.name)
    }

    fn visit_enum<A: EnumAccess<'de>>(self, access: A) -> Result<usize, A::Error> {
        let (i, access) = access.variant_seed(ToVariant(self.0))?;
        access.unit_variant()?;
        Ok(i)
    }
}

struct ToEnum<'o> {
    out: &'o mut Out,
    e: &'static Enum,
}

impl<'de> Visitor<'de> for ToEnum<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        rt::write!(f, "enum {}", self.e.name)
    }

    fn visit_enum<A: EnumAccess<'de>>(self, access: A) -> Result<(), A::Error> {
        let ToEnum { out, e } = self;
        let (i, access) = access.variant_seed(ToVariant(e))?;
        let record = &e.variants[i];
        out.words.push(i as u64);
        match record.form {
            Form::Unit => return access.unit_variant(),
            Form::Newtype => {
                out.enter()?;
                access.newtype_variant_seed(Make { out, node: record.fields[0].of })?;
                out.depth -= 1;
                Ok(())
            }
            Form::Tuple => access.tuple_variant(record.fields.len(), ToRecord { out, record, named: false }),
            Form::Record if record.flat => {
                access.newtype_variant_seed(ToBody { out, e, i, named: true }.without_number())
            }
            Form::Record => access.struct_variant(record.names, ToRecord { out, record, named: false }),
        }
    }
}

/// The variant `i`, of which only the content is still to come. Writes its number as well.
struct ToBody<'o> {
    out: &'o mut Out,
    e: &'static Enum,
    i: usize,
    /// As in [`ToRecord`].
    named: bool,
}

impl<'o> ToBody<'o> {
    fn without_number(self) -> ToContent<'o> {
        ToContent { out: self.out, record: &self.e.variants[self.i], name: self.e.name, named: self.named }
    }
}

impl<'de> DeserializeSeed<'de> for ToBody<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        self.out.words.push(self.i as u64);
        self.without_number().deserialize(d)
    }
}

struct ToContent<'o> {
    out: &'o mut Out,
    record: &'static Record,
    name: &'static str,
    named: bool,
}

impl<'de> DeserializeSeed<'de> for ToContent<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        let ToContent { out, record, name, named } = self;
        match record.form {
            Form::Unit => <()>::deserialize(d),
            Form::Newtype => {
                out.enter()?;
                Make { out, node: record.fields[0].of }.deserialize(d)?;
                out.depth -= 1;
                Ok(())
            }
            Form::Tuple => d.deserialize_tuple(record.fields.len(), ToRecord { out, record, named: false }),
            Form::Record => make_record(d, out, record, name, named),
        }
    }
}

/// An enum whose tag is one of the fields.
struct ToTagged<'o> {
    out: &'o mut Out,
    e: &'static Enum,
    tag: &'static str,
}

impl ToTagged<'_> {
    /// The struct whose fields stand beside the tag, if it is one. Then nothing has to be kept.
    fn beside(&self, record: &'static Record) -> Option<&'static Record> {
        match (record.form, record.fields.first()) {
            (Form::Newtype, Some(field)) => match &self.out.nodes[field.of] {
                Node::Struct(inner) => Some(inner),
                _ => None,
            },
            _ => Some(record),
        }
    }
}

impl<'de> Visitor<'de> for ToTagged<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        rt::write!(f, "internally tagged enum {}", self.e.name)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let depth = self.out.depth;
        let mut before = Vec::new();
        loop {
            match map.next_key_seed(ToTag { tag: self.tag, depth })? {
                None => return Err(de::Error::missing_field(self.tag)),
                Some(None) => break,
                Some(Some(key)) => before.push((key, map.next_value_seed(Keep { depth })?)),
            }
        }
        let i = map.next_value_seed(ToVariant(self.e))?;
        self.out.words.push(i as u64);
        let record = &self.e.variants[i];
        if record.form == Form::Unit {
            // Whatever else is there says nothing, also if its key is no name.
            while let Some(key) = map.next_key_seed(ToTag { tag: self.tag, depth })? {
                if key.is_none() {
                    return Err(de::Error::duplicate_field(self.tag));
                }
                map.next_value::<IgnoredAny>()?;
            }
            return Ok(());
        }
        if let Some(beside) = self.beside(record) {
            let map = Rejoined { before: &before, value: None, rest: map };
            return record_from_map(self.out, beside, Some(self.tag), map);
        }
        while let Some(key) = map.next_key_seed(ToTag { tag: self.tag, depth })? {
            let Some(key) = key else { return Err(de::Error::duplicate_field(self.tag)) };
            before.push((key, map.next_value_seed(Keep { depth })?));
        }
        self.out.enter()?;
        // The tag was all there is to write of a `()`.
        let nothing = before.is_empty() && rt::matches!(self.out.nodes[record.fields[0].of], Node::Unit);
        let left = if nothing { Content::Unit } else { Content::Map(before) };
        Make { out: &mut *self.out, node: record.fields[0].of }.deserialize(Kept::new(&left))?;
        self.out.depth -= 1;
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let Some(i) = seq.next_element_seed(ToVariant(self.e))? else {
            return Err(de::Error::missing_field(self.tag));
        };
        self.out.words.push(i as u64);
        let record = &self.e.variants[i];
        if let Some(beside) = self.beside(record) {
            return record_from_seq(self.out, beside, seq);
        }
        let mut rest = Vec::new();
        while let Some(one) = seq.next_element_seed(Keep { depth: self.out.depth })? {
            rest.push(one);
        }
        self.out.enter()?;
        Make { out: &mut *self.out, node: record.fields[0].of }
            .deserialize(Kept::new(&Content::Seq(rest)))?;
        self.out.depth -= 1;
        Ok(())
    }
}

/// `None` for the tag, or another key.
struct ToTag {
    tag: &'static str,
    depth: usize,
}

impl<'de> DeserializeSeed<'de> for ToTag {
    type Value = Option<Content>;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Option<Content>, D::Error> {
        let key = Keep { depth: self.depth }.deserialize(d)?;
        let is_tag = match &key {
            Content::Text(text) => text == self.tag,
            Content::Bytes(bytes) => bytes == self.tag.as_bytes(),
            _ => false,
        };
        Ok(if is_tag { None } else { Some(key) })
    }
}

/// The map that the tag was in.
struct Rejoined<'c, A> {
    before: &'c [(Content, Content)],
    value: Option<&'c Content>,
    rest: A,
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Rejoined<'_, A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, A::Error> {
        let Some(((key, value), left)) = self.before.split_first() else {
            return self.rest.next_key_seed(seed);
        };
        (self.before, self.value) = (left, Some(value));
        seed.deserialize(Kept::new(key)).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, A::Error> {
        match self.value.take() {
            Some(value) => seed.deserialize(Kept::new(value)),
            None => self.rest.next_value_seed(seed),
        }
    }
}

/// An enum with two fields, the tag and the content.
struct ToAdjacent<'o> {
    out: &'o mut Out,
    e: &'static Enum,
    names: &'static [&'static str; 2],
}

/// 0 for the tag, 1 for the content, 2 for any other key.
struct ToHalf {
    names: &'static [&'static str; 2],
    deny: bool,
}

impl<'de> DeserializeSeed<'de> for ToHalf {
    type Value = usize;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<usize, D::Error> {
        d.deserialize_identifier(self)
    }
}

impl<'de> Visitor<'de> for ToHalf {
    type Value = usize;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        rt::write!(f, "{:?} or {:?}", self.names[0], self.names[1])
    }

    fn visit_u64<E: de::Error>(self, i: u64) -> Result<usize, E> {
        if i > 1 && self.deny {
            Err(E::invalid_value(Unexpected::Unsigned(i), &self))
        } else {
            Ok(i.min(2) as usize)
        }
    }

    fn visit_str<E: de::Error>(self, name: &str) -> Result<usize, E> {
        match self.names.iter().position(|known| *known == name) {
            Some(i) => Ok(i),
            None if self.deny => Err(E::unknown_field(name, self.names)),
            None => Ok(2),
        }
    }

    fn visit_bytes<E: de::Error>(self, name: &[u8]) -> Result<usize, E> {
        self.visit_str(&String::from_utf8_lossy(name))
    }
}

impl<'de> Visitor<'de> for ToAdjacent<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        rt::write!(f, "adjacently tagged enum {}", self.e.name)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let ToAdjacent { out, e, names } = self;
        let (mut variant, mut early, mut done) = (None, None, false);
        while let Some(half) = map.next_key_seed(ToHalf { names, deny: e.deny })? {
            match half {
                0 if variant.is_some() => return Err(de::Error::duplicate_field(names[0])),
                0 => {
                    let i = map.next_value_seed(ToAlone(e))?;
                    variant = Some(i);
                    if let Some(content) = &early {
                        ToBody { out, e, i, named: true }.deserialize(Kept::<A::Error>::new(content))?;
                        done = true;
                    }
                }
                1 if done || early.is_some() => return Err(de::Error::duplicate_field(names[1])),
                1 => match variant {
                    Some(i) => {
                        map.next_value_seed(ToBody { out, e, i, named: true })?;
                        done = true;
                    }
                    None => early = Some(map.next_value_seed(Keep { depth: out.depth })?),
                },
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        let Some(i) = variant else { return Err(de::Error::missing_field(names[0])) };
        if done {
            return Ok(());
        }
        let record = &e.variants[i];
        out.words.push(i as u64);
        match (record.form, record.fields.first()) {
            (Form::Unit, _) => Ok(()),
            (Form::Newtype, Some(field)) => match &out.nodes[field.of] {
                Node::Option(_) => {
                    out.words.push(0);
                    Ok(())
                }
                _ => Err(de::Error::missing_field(names[1])),
            },
            _ => Err(de::Error::missing_field(names[1])),
        }
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let Some(i) = seq.next_element_seed(ToAlone(self.e))? else {
            return Err(de::Error::invalid_length(0, &self));
        };
        if self.e.variants[i].form == Form::Unit {
            self.out.words.push(i as u64);
            return Ok(());
        }
        // A format that has no names for tag and content has none for the fields either, so a list will do.
        match seq.next_element_seed(ToBody { out: &mut *self.out, e: self.e, i, named: false })? {
            Some(()) => Ok(()),
            None => Err(de::Error::invalid_length(1, &self)),
        }
    }
}

