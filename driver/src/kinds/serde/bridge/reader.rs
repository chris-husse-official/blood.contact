// ---- to Blood

struct Out {
    nodes: &'static [Node],
    words: Vec<u64>,
    text: String,
    depth: usize,
    /// Of the structs that are being read: the fields so far, and where each starts.
    marks: Vec<(usize, usize)>,
}

/// To forget what came after it.
struct Mark {
    words: usize,
    text: usize,
    depth: usize,
    marks: usize,
}

impl Out {
    fn new(shape: &'static Shape) -> Out {
        Out { nodes: &shape.nodes, words: Vec::new(), text: String::new(), depth: 0, marks: Vec::new() }
    }

    /// Goes into a list, a map, a struct or an enum. An error ends the whole value, so only success has to come out.
    fn enter<E: de::Error>(&mut self) -> Result<(), E> {
        if self.depth == MAX_DEPTH {
            return Err(E::custom("recursion limit exceeded"));
        }
        self.depth += 1;
        Ok(())
    }

    fn put_text(&mut self, text: &str) {
        self.words.push(self.text.len() as u64);
        self.words.push(text.len() as u64);
        self.text.push_str(text);
    }

    fn put_bytes(&mut self, bytes: &[u8]) {
        self.words.push(bytes.len() as u64);
        for part in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..part.len()].copy_from_slice(part);
            self.words.push(u64::from_le_bytes(word));
        }
    }

    fn mark(&self) -> Mark {
        Mark { words: self.words.len(), text: self.text.len(), depth: self.depth, marks: self.marks.len() }
    }

    fn back_to(&mut self, mark: &Mark) {
        self.words.truncate(mark.words);
        self.text.truncate(mark.text);
        self.marks.truncate(mark.marks);
        self.depth = mark.depth;
    }

    /// `part` is what a list or a map gave for its next part, which `read` was to put here. A format may say that there is
    /// none although it has begun with one: what could not be read, or was cut off, is the end for some. Then nothing of
    /// that stays.
    #[inline]
    fn next<T, E>(&mut self, read: impl FnOnce(&mut Out) -> Result<Option<T>, E>) -> Result<Option<T>, E> {
        let mark = self.mark();
        let part = read(self)?;
        if part.is_none() {
            self.back_to(&mark);
        }
        Ok(part)
    }
}

/// Reads one value of the type `node` and puts it at the end of `out`.
struct Make<'o> {
    out: &'o mut Out,
    node: usize,
}

impl<'de> DeserializeSeed<'de> for Make<'_> {
    type Value = ();

    #[inline]
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        let Make { out, node } = self;
        let nodes = out.nodes;
        let word = match &nodes[node] {
            Node::Unit => return <()>::deserialize(d),
            Node::Bool => u64::from(bool::deserialize(d)?),
            Node::U8 => u64::from(u8::deserialize(d)?),
            Node::U16 => u64::from(u16::deserialize(d)?),
            Node::U32 => u64::from(u32::deserialize(d)?),
            Node::U64 => u64::deserialize(d)?,
            Node::I8 => i64::from(i8::deserialize(d)?) as u64,
            Node::I16 => i64::from(i16::deserialize(d)?) as u64,
            Node::I32 => i64::from(i32::deserialize(d)?) as u64,
            Node::I64 => i64::deserialize(d)? as u64,
            Node::F32 => u64::from(f32::deserialize(d)?.to_bits()),
            Node::F64 => f64::deserialize(d)?.to_bits(),
            Node::Char => u64::from(u32::from(char::deserialize(d)?)),
            Node::Str => return d.deserialize_str(ToText(out)),
            Node::Bytes => return d.deserialize_byte_buf(ToBytes(out)),
            Node::Option(of) => return d.deserialize_option(ToOption(out, *of)),
            Node::List(of) => return d.deserialize_seq(ToList(out, *of)),
            Node::Map(key, value) => return d.deserialize_map(ToMap(out, *key, *value)),
            Node::Tuple(parts) => {
                return d.deserialize_tuple(
                    parts.len(),
                    ToTuple { out, count: parts.len(), of: |i| parts[i], array: false },
                );
            }
            Node::Array(count, of) => {
                return d.deserialize_tuple(*count, ToTuple { out, count: *count, of: |_| *of, array: true });
            }
            Node::Struct(record) => return make_record(d, out, record, record.name, false),
            Node::Enum(e) => return make_enum(d, out, e),
            Node::Any => return d.deserialize_any(ToAny(out, node)),
        };
        out.words.push(word);
        Ok(())
    }
}

struct ToText<'o>(&'o mut Out);

impl<'de> Visitor<'de> for ToText<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a string")
    }

    #[inline]
    fn visit_str<E: de::Error>(self, text: &str) -> Result<(), E> {
        self.0.put_text(text);
        Ok(())
    }

    fn visit_bytes<E: de::Error>(self, bytes: &[u8]) -> Result<(), E> {
        match rt::str::from_utf8(bytes) {
            Ok(text) => self.visit_str(text),
            Err(_) => Err(E::invalid_value(Unexpected::Bytes(bytes), &self)),
        }
    }
}

struct ToBytes<'o>(&'o mut Out);

impl<'de> Visitor<'de> for ToBytes<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("byte array")
    }

    fn visit_bytes<E: de::Error>(self, bytes: &[u8]) -> Result<(), E> {
        self.0.put_bytes(bytes);
        Ok(())
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<(), E> {
        self.visit_bytes(text.as_bytes())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let mut bytes = Vec::new();
        while let Some(byte) = seq.next_element::<u8>()? {
            bytes.push(byte);
        }
        self.visit_bytes(&bytes)
    }
}

/// The words of an `Any`, whose node is the second.
struct ToAny<'o>(&'o mut Out, usize);

impl ToAny<'_> {
    fn put<E>(self, kind: u64, word: u64) -> Result<(), E> {
        self.0.words.extend_from_slice(&[kind, word]);
        Ok(())
    }
}

impl<'de> Visitor<'de> for ToAny<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any valid JSON value")
    }

    fn visit_bool<E: de::Error>(self, x: bool) -> Result<(), E> {
        self.put(IS_BOOL, u64::from(x))
    }

    fn visit_u64<E: de::Error>(self, x: u64) -> Result<(), E> {
        self.put(IS_U64, x)
    }

    fn visit_i64<E: de::Error>(self, x: i64) -> Result<(), E> {
        self.put(if x < 0 { IS_I64 } else { IS_U64 }, x as u64)
    }

    fn visit_f64<E: de::Error>(self, x: f64) -> Result<(), E> {
        // JSON has no such numbers.
        if x.is_finite() { self.put(IS_F64, x.to_bits()) } else { self.visit_unit() }
    }

    fn visit_str<E: de::Error>(self, x: &str) -> Result<(), E> {
        self.0.words.push(IS_STR);
        self.0.put_text(x);
        Ok(())
    }

    fn visit_none<E: de::Error>(self) -> Result<(), E> {
        self.visit_unit()
    }

    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        // Each could be around the next without an end.
        self.0.enter()?;
        d.deserialize_any(ToAny(&mut *self.0, self.1))?;
        self.0.depth -= 1;
        Ok(())
    }

    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        self.0.words.push(IS_NULL);
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<(), A::Error> {
        self.0.words.push(IS_LIST);
        ToList(self.0, self.1).visit_seq(seq)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let ToAny(out, node) = self;
        out.enter()?;
        out.words.push(IS_MAP);
        let start = out.words.len();
        out.words.push(0);
        while out.next(|out| map.next_key_seed(AsText(out)))?.is_some() {
            map.next_value_seed(Make { out, node })?;
            out.words[start] += 1;
        }
        out.depth -= 1;
        Ok(())
    }
}

/// A key of an `Any`.
struct AsText<'o>(&'o mut Out);

impl<'de> DeserializeSeed<'de> for AsText<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_str(ToText(self.0))
    }
}

struct ToOption<'o>(&'o mut Out, usize);

impl<'de> Visitor<'de> for ToOption<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("option")
    }

    fn visit_none<E: de::Error>(self) -> Result<(), E> {
        self.0.words.push(0);
        Ok(())
    }

    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        self.visit_none()
    }

    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        let ToOption(out, of) = self;
        out.words.push(1);
        // A type that is an option of itself has no list, struct or map that would count.
        let nested = usize::from(rt::matches!(out.nodes[of], Node::Option(_)));
        if nested != 0 {
            out.enter()?;
        }
        Make { out, node: of }.deserialize(d)?;
        out.depth -= nested;
        Ok(())
    }
}

struct ToList<'o>(&'o mut Out, usize);

impl<'de> Visitor<'de> for ToList<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a sequence")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let ToList(out, of) = self;
        out.enter()?;
        let start = out.words.len();
        out.words.push(0);
        let mut count: u64 = 0;
        while out.next(|out| seq.next_element_seed(Make { out, node: of }))?.is_some() {
            count += 1;
            if count > MAX_EMPTY && out.words.len() == start + 1 {
                return Err(de::Error::custom("too many elements without content"));
            }
        }
        out.words[start] = count;
        out.depth -= 1;
        Ok(())
    }
}

struct ToMap<'o>(&'o mut Out, usize, usize);

impl<'de> Visitor<'de> for ToMap<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a map")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let ToMap(out, key, value) = self;
        out.enter()?;
        let start = out.words.len();
        out.words.push(0);
        let mut count: u64 = 0;
        while out.next(|out| map.next_key_seed(Make { out, node: key }))?.is_some() {
            map.next_value_seed(Make { out, node: value })?;
            count += 1;
            if count > MAX_EMPTY && out.words.len() == start + 1 {
                return Err(de::Error::custom("too many entries without content"));
            }
        }
        out.words[start] = count;
        out.depth -= 1;
        Ok(())
    }
}

struct ToTuple<'o, F> {
    out: &'o mut Out,
    count: usize,
    of: F,
    array: bool,
}

impl<'de, F: Fn(usize) -> usize> Visitor<'de> for ToTuple<'_, F> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = if self.array { "an array of length" } else { "a tuple of size" };
        rt::write!(f, "{what} {}", self.count)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        self.out.enter()?;
        for i in 0..self.count {
            if seq.next_element_seed(Make { out: &mut *self.out, node: (self.of)(i) })?.is_none() {
                return Err(de::Error::invalid_length(i, &self));
            }
        }
        self.out.depth -= 1;
        Ok(())
    }
}

