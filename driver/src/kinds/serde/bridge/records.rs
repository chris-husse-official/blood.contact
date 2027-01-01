// ---- structs

fn make_record<'de, D: Deserializer<'de>>(
    d: D,
    out: &mut Out,
    record: &'static Record,
    name: &'static str,
    named: bool,
) -> Result<(), D::Error> {
    let visitor = ToRecord { out, record, named: named || record.flat };
    if record.flat { d.deserialize_map(visitor) } else { d.deserialize_struct(name, record.names, visitor) }
}

struct ToRecord<'o> {
    out: &'o mut Out,
    record: &'static Record,
    /// Only a map will do. A list has no names, and they may be all that tells one variant from another.
    named: bool,
}

impl<'de> Visitor<'de> for ToRecord<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.record.what)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<(), A::Error> {
        record_from_map(self.out, self.record, None, map)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<(), A::Error> {
        if self.named {
            return Err(de::Error::invalid_type(Unexpected::Seq, &self));
        }
        record_from_seq(self.out, self.record, seq)
    }
}

/// Which fields a struct has so far.
enum Seen {
    Few(u64),
    Many(Vec<bool>),
}

impl Seen {
    fn new(count: usize) -> Seen {
        if count <= 64 { Seen::Few(0) } else { Seen::Many(rt::vec![false; count]) }
    }

    fn has(&self, i: usize) -> bool {
        match self {
            Seen::Few(bits) => bits >> i & 1 != 0,
            Seen::Many(all) => all[i],
        }
    }

    fn add(&mut self, i: usize) {
        match self {
            Seen::Few(bits) => *bits |= 1 << i,
            Seen::Many(all) => all[i] = true,
        }
    }
}

/// `tag` is a key that has been taken out of the map already.
#[inline]
fn record_from_map<'de, A: MapAccess<'de>>(
    out: &mut Out,
    record: &'static Record,
    tag: Option<&'static str>,
    map: A,
) -> Result<(), A::Error> {
    if record.flat {
        read_fields::<true, A>(out, record, tag, map)
    } else {
        read_fields::<false, A>(out, record, tag, map)
    }
}

/// `FLAT` is what the record says. The code for all other structs, the most frequent there is, has nothing of that.
fn read_fields<'de, const FLAT: bool, A: MapAccess<'de>>(
    out: &mut Out,
    record: &'static Record,
    tag: Option<&'static str>,
    mut map: A,
) -> Result<(), A::Error> {
    out.enter()?;
    let start = out.words.len();
    let first = start + record.bit_words;
    out.words.resize(first, 0);
    let marks = out.marks.len();
    let mut seen = Seen::new(record.fields.len());
    let (mut guess, mut ordered) = (0, true);
    let mut others = Vec::new();
    loop {
        let known = others.len();
        let others_of = if FLAT { Some(&mut others) } else { None };
        let Some(key) = map.next_key_seed(ToField::<FLAT> { record, guess, tag, others: others_of })? else {
            // As in `Out::next`: it may have been one of these.
            others.truncate(known);
            break;
        };
        let i = match key {
            Key::Field(i) => i,
            Key::Tag(tag) => return Err(de::Error::duplicate_field(tag)),
            Key::Unknown => {
                match others.last_mut() {
                    Some((_, value)) if FLAT => {
                        *value = map.next_value_seed(Keep { depth: out.depth })?;
                    }
                    _ => {
                        map.next_value::<IgnoredAny>()?;
                    }
                }
                continue;
            }
        };
        let field = &record.fields[i];
        if seen.has(i) {
            return Err(de::Error::duplicate_field(field.name));
        }
        seen.add(i);
        ordered &= i >= guess;
        guess = i + 1;
        out.marks.push((i, out.words.len()));
        map.next_value_seed(Make { out, node: field.of })?;
        if let Some(bit) = field.bit {
            out.words[start + bit / 64] |= 1 << (bit % 64);
        }
    }
    for (i, field) in record.fields.iter().enumerate() {
        if field.bit.is_none() && !seen.has(i) && record.rest != Some(i) {
            return Err(de::Error::missing_field(field.name));
        }
    }
    if let (true, Some(i)) = (FLAT, record.rest) {
        let Node::Map(key, value) = out.nodes[record.fields[i].of] else {
            rt::panic!("Blood collects fields in what is no map")
        };
        ordered &= i >= guess;
        out.marks.push((i, out.words.len()));
        ToMap(out, key, value).visit_map(KeptMap { left: &others, value: None, error: PhantomData })?;
    }
    if !ordered {
        in_order(&mut out.words, first, &out.marks[marks..]);
    }
    out.marks.truncate(marks);
    out.depth -= 1;
    Ok(())
}

/// Puts the fields into the order that Blood reads them in. A text stays where it is.
#[cold]
fn in_order(words: &mut Vec<u64>, first: usize, fields: &[(usize, usize)]) {
    let came = words[first..].to_vec();
    let ends = fields[1..].iter().map(|(_, start)| *start).chain([words.len()]);
    let mut parts: Vec<_> =
        fields.iter().zip(ends).map(|(&(i, start), end)| (i, start - first..end - first)).collect();
    parts.sort_unstable_by_key(|(i, _)| *i);
    words.truncate(first);
    for (_, part) in parts {
        words.extend_from_slice(&came[part]);
    }
}

fn record_from_seq<'de, A: SeqAccess<'de>>(
    out: &mut Out,
    record: &'static Record,
    mut seq: A,
) -> Result<(), A::Error> {
    out.enter()?;
    let start = out.words.len();
    out.words.resize(start + record.bit_words, 0);
    for (i, field) in record.fields.iter().enumerate() {
        let there = out.next(|out| seq.next_element_seed(Make { out, node: field.of }))?.is_some();
        match field.bit {
            Some(bit) if there => out.words[start + bit / 64] |= 1 << (bit % 64),
            Some(_) if !field.by_name_only => {}
            _ if there => {}
            _ => return Err(short(i, &record.what, record.fields.len())),
        }
    }
    out.depth -= 1;
    Ok(())
}

#[cold]
fn short<E: de::Error>(i: usize, what: &str, count: usize) -> E {
    let s = if count == 1 { "" } else { "s" };
    E::invalid_length(i, &rt::format!("{what} with {count} element{s}").as_str())
}

enum Key {
    Field(usize),
    Tag(&'static str),
    Unknown,
}

struct ToField<'o, const FLAT: bool> {
    record: &'static Record,
    guess: usize,
    tag: Option<&'static str>,
    /// If the record has a map for them: the names that it does not know, each with a place for the value.
    others: Option<&'o mut Vec<(Content, Content)>>,
}

impl<const FLAT: bool> ToField<'_, FLAT> {
    /// For a key that is the name of no field. Of a struct that serde treats as a map, any key can be one.
    fn other<E: de::Error>(self, key: Content) -> Result<Key, E> {
        if !FLAT {
            return Err(E::invalid_type(Kept::<E>::new(&key).unexpected(), &self));
        }
        if let (Some(others), Some(_)) = (self.others, self.record.rest) {
            others.push((key, Content::Unit));
        }
        Ok(Key::Unknown)
    }
}

impl<'de, const FLAT: bool> DeserializeSeed<'de> for ToField<'_, FLAT> {
    type Value = Key;

    #[inline]
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Key, D::Error> {
        d.deserialize_identifier(self)
    }
}

impl<'de, const FLAT: bool> Visitor<'de> for ToField<'_, FLAT> {
    type Value = Key;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("field identifier")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Key, E> {
        self.other(Content::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Key, E> {
        self.other(Content::Signed(value))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Key, E> {
        self.other(Content::Float(value))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Key, E> {
        self.other(Content::Unit)
    }

    fn visit_u64<E: de::Error>(self, i: u64) -> Result<Key, E> {
        if FLAT {
            return self.other(Content::Unsigned(i));
        }
        let count = self.record.fields.len();
        match usize::try_from(i) {
            Ok(i) if i < count => Ok(Key::Field(i)),
            _ if self.record.deny => Err(E::invalid_value(
                Unexpected::Unsigned(i),
                &rt::format!("field index 0 <= i < {count}").as_str(),
            )),
            _ => Ok(Key::Unknown),
        }
    }

    #[inline]
    fn visit_str<E: de::Error>(self, name: &str) -> Result<Key, E> {
        self.visit_bytes(name.as_bytes())
    }

    #[inline]
    fn visit_bytes<E: de::Error>(self, name: &[u8]) -> Result<Key, E> {
        if let Some(i) = self.record.find::<FLAT>(self.guess, name) {
            return Ok(Key::Field(i));
        }
        match self.tag {
            Some(tag) if tag.as_bytes() == name => Ok(Key::Tag(tag)),
            _ if self.record.deny => Err(E::unknown_field(&String::from_utf8_lossy(name), self.record.names)),
            _ if !FLAT => Ok(Key::Unknown),
            _ => self.other(match rt::str::from_utf8(name) {
                Ok(name) => Content::Text(String::from(name)),
                Err(_) => Content::Bytes(name.to_vec()),
            }),
        }
    }
}

