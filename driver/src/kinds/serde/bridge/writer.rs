impl Serialize for Part<'_> {
    #[inline]
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let Data { nodes, words, .. } = *self.data;
        match &nodes[self.node] {
            Node::Unit => {
                self.end.set(self.start);
                s.serialize_unit()
            }
            Node::Bool => s.serialize_bool(self.word() != 0),
            Node::U8 => s.serialize_u8(self.word() as u8),
            Node::U16 => s.serialize_u16(self.word() as u16),
            Node::U32 => s.serialize_u32(self.word() as u32),
            Node::U64 => s.serialize_u64(self.word()),
            Node::I8 => s.serialize_i8(self.word() as i8),
            Node::I16 => s.serialize_i16(self.word() as i16),
            Node::I32 => s.serialize_i32(self.word() as i32),
            Node::I64 => s.serialize_i64(self.word() as i64),
            Node::F32 => s.serialize_f32(f32::from_bits(self.word() as u32)),
            Node::F64 => s.serialize_f64(f64::from_bits(self.word())),
            Node::Char => {
                s.serialize_char(char::from_u32(self.word() as u32).expect("Blood's `Char` is one"))
            }
            Node::Str => {
                self.end.set(self.start + 2);
                s.serialize_str(self.data.text(self.start))
            }
            Node::Bytes => {
                let len = words[self.start] as usize;
                let held = &words[self.start + 1..][..len.div_ceil(8)];
                self.end.set(self.start + 1 + held.len());
                let mut bytes: Vec<u8> = held.iter().flat_map(|w| w.to_le_bytes()).collect();
                bytes.truncate(len);
                s.serialize_bytes(&bytes)
            }
            Node::Option(of) => {
                if self.word() == 0 {
                    return s.serialize_none();
                }
                let (mut at, done) = (self.start + 1, Cell::new(None));
                put!(self.data, *of, at, |x| s.serialize_some(x).map(|ok| done.set(Some(ok))));
                self.end.set(at);
                Ok(done.into_inner().expect("it went well"))
            }
            Node::List(of) => {
                let count = self.word();
                let mut s = s.serialize_seq(Some(count as usize))?;
                let mut at = self.start + 1;
                for _ in 0..count {
                    put!(self.data, *of, at, |x| s.serialize_element(x));
                }
                self.end.set(at);
                s.end()
            }
            Node::Map(key, value) => {
                let count = self.word();
                let mut s = s.serialize_map(Some(count as usize))?;
                let mut at = self.start + 1;
                for _ in 0..count {
                    let k = Part::new(self.data, *key, at);
                    // The value starts where the key ends, which is known before the key is written.
                    at = self.data.skip(*key, at);
                    put!(self.data, *value, at, |x| s.serialize_entry(&k, x));
                }
                self.end.set(at);
                s.end()
            }
            Node::Tuple(parts) => self.tuple(s, parts.len(), |i| parts[i]),
            Node::Array(count, of) => self.tuple(s, *count, |_| *of),
            Node::Struct(record) => {
                let (done, end) = self.record(s, record, record.name, self.start, None)?;
                self.end.set(end);
                Ok(done)
            }
            Node::Enum(e) => {
                let number = words[self.start];
                let (done, end) = self.variant(s, e, number as u32, &e.variants[number as usize])?;
                self.end.set(end);
                Ok(done)
            }
            Node::Any => self.any(s),
        }
    }
}

impl Part<'_> {
    fn any<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let words = self.data.words;
        let mut at = self.start + 2;
        let done = match words[self.start] {
            IS_NULL => {
                at = self.start + 1;
                s.serialize_unit()?
            }
            IS_BOOL => s.serialize_bool(words[at - 1] != 0)?,
            IS_U64 => s.serialize_u64(words[at - 1])?,
            IS_I64 => s.serialize_i64(words[at - 1] as i64)?,
            IS_F64 => s.serialize_f64(f64::from_bits(words[at - 1]))?,
            IS_STR => {
                at = self.start + 3;
                s.serialize_str(self.data.text(self.start + 1))?
            }
            IS_LIST => {
                let count = words[at - 1];
                let mut s = s.serialize_seq(Some(count as usize))?;
                for _ in 0..count {
                    put!(self.data, self.node, at, |x| s.serialize_element(x));
                }
                s.end()?
            }
            IS_MAP => {
                let count = words[at - 1];
                let mut s = s.serialize_map(Some(count as usize))?;
                self.entries(&mut s, count, &mut at)?;
                s.end()?
            }
            kind => rt::panic!("a value of the unknown kind {kind}"),
        };
        self.end.set(at);
        Ok(done)
    }

    /// The entries of an `Any` that is a map.
    fn entries<M: SerializeMap>(&self, s: &mut M, count: u64, at: &mut usize) -> Result<(), M::Error> {
        for _ in 0..count {
            let key = self.data.text(*at);
            let value = Part::new(self.data, self.node, *at + 2);
            s.serialize_entry(key, &value)?;
            *at = value.end();
        }
        Ok(())
    }

    fn tuple<S: Serializer>(
        &self,
        s: S,
        count: usize,
        of: impl Fn(usize) -> usize,
    ) -> Result<S::Ok, S::Error> {
        let mut s = s.serialize_tuple(count)?;
        let mut at = self.start;
        for i in 0..count {
            put!(self.data, of(i), at, |x| s.serialize_element(x));
        }
        self.end.set(at);
        s.end()
    }

    /// Puts the fields of a flat record, and those of the map in it, into one map. Gives the end of the last.
    fn flat_entries<M: SerializeMap>(
        &self,
        s: &mut M,
        record: &'static Record,
        start: usize,
    ) -> Result<usize, M::Error> {
        let data = self.data;
        let mut at = start + record.bit_words;
        for (i, field) in record.fields.iter().enumerate() {
            if !record.has(field, data.words, start) {
                continue;
            }
            match &data.nodes[field.of] {
                Node::Map(key, value) if record.rest == Some(i) => {
                    at += 1;
                    for _ in 0..data.words[at - 1] {
                        let value = Part::new(data, *value, data.skip(*key, at));
                        s.serialize_entry(&Part::new(data, *key, at), &value)?;
                        at = value.end();
                    }
                }
                _ => put!(data, field.of, at, |x| s.serialize_entry(field.name, x)),
            }
        }
        Ok(at)
    }

    /// A struct, or the fields of a variant as one. `tag` is the tag that stands before the fields, and its value.
    fn record<S: Serializer>(
        &self,
        s: S,
        record: &'static Record,
        name: &'static str,
        start: usize,
        tag: Option<(&'static str, &'static str)>,
    ) -> Result<(S::Ok, usize), S::Error> {
        if record.flat {
            let mut s = s.serialize_map(None)?;
            if let Some((tag, value)) = tag {
                s.serialize_entry(tag, value)?;
            }
            let end = self.flat_entries(&mut s, record, start)?;
            return Ok((s.end()?, end));
        }
        let count = self.data.count(record, start) + usize::from(tag.is_some());
        let mut s = s.serialize_struct(name, count)?;
        if let Some((tag, value)) = tag {
            s.serialize_field(tag, value)?;
        }
        let end =
            put_fields!(self.data, record, start, |name, x| s.serialize_field(name, x), s.skip_field(name));
        Ok((s.end()?, end))
    }

    fn variant<S: Serializer>(
        &self,
        s: S,
        e: &'static Enum,
        number: u32,
        record: &'static Record,
    ) -> Result<(S::Ok, usize), S::Error> {
        let start = self.start + 1;
        match e.tagging {
            Tagging::External => self.external(s, e, number, record, start),
            Tagging::Internal(tag) => self.internal(s, e, tag, record, start),
            Tagging::Adjacent([tag, content]) => {
                let body = Body { part: self, e, record, start, end: Cell::new(start) };
                let unit = record.form == Form::Unit;
                let mut s = s.serialize_struct(e.name, if unit { 1 } else { 2 })?;
                s.serialize_field(tag, &Name { of: e.name, number, name: record.name })?;
                if !unit {
                    s.serialize_field(content, &body)?;
                }
                Ok((s.end()?, body.end.get()))
            }
            Tagging::Untagged => {
                let body = Body { part: self, e, record, start, end: Cell::new(start) };
                Ok((body.serialize(s)?, body.end.get()))
            }
        }
    }

    fn external<S: Serializer>(
        &self,
        s: S,
        e: &'static Enum,
        number: u32,
        record: &'static Record,
        start: usize,
    ) -> Result<(S::Ok, usize), S::Error> {
        match record.form {
            Form::Unit => Ok((s.serialize_unit_variant(e.name, number, record.name)?, start)),
            Form::Newtype => {
                let part = Part::new(self.data, record.fields[0].of, start);
                let done = s.serialize_newtype_variant(e.name, number, record.name, &part)?;
                Ok((done, part.end()))
            }
            Form::Tuple => {
                let mut s = s.serialize_tuple_variant(e.name, number, record.name, record.fields.len())?;
                let end = put_fields!(self.data, record, start, |_name, x| s.serialize_field(x), Ok(()));
                Ok((s.end()?, end))
            }
            Form::Record if record.flat => {
                let body = Body { part: self, e, record, start, end: Cell::new(start) };
                let done = s.serialize_newtype_variant(e.name, number, record.name, &body)?;
                Ok((done, body.end.get()))
            }
            Form::Record => {
                let count = self.data.count(record, start);
                let mut s = s.serialize_struct_variant(e.name, number, record.name, count)?;
                let end = put_fields!(
                    self.data,
                    record,
                    start,
                    |name, x| s.serialize_field(name, x),
                    s.skip_field(name)
                );
                Ok((s.end()?, end))
            }
        }
    }

    fn internal<S: Serializer>(
        &self,
        s: S,
        e: &'static Enum,
        tag: &'static str,
        record: &'static Record,
        start: usize,
    ) -> Result<(S::Ok, usize), S::Error> {
        let tagged = Some((tag, record.name));
        if record.form != Form::Newtype {
            return self.record(s, record, e.name, start, tagged);
        }
        // What is in the variant gets the tag as well, so it has to be a map of some kind.
        let (mut of, mut at) = (record.fields[0].of, start);
        while let Node::Option(some) = &self.data.nodes[of] {
            if self.data.words[at] == 0 {
                break;
            }
            (of, at) = (*some, at + 1);
        }
        match &self.data.nodes[of] {
            Node::Struct(inner) => self.record(s, inner, inner.name, at, tagged),
            Node::Unit => {
                let mut s = s.serialize_map(Some(1))?;
                s.serialize_entry(tag, record.name)?;
                Ok((s.end()?, at))
            }
            Node::Map(key, value) => {
                let count = self.data.words[at];
                let mut s = s.serialize_map(Some(count as usize + 1))?;
                s.serialize_entry(tag, record.name)?;
                at += 1;
                for _ in 0..count {
                    let k = Part::new(self.data, *key, at);
                    at = self.data.skip(*key, at);
                    put!(self.data, *value, at, |x| s.serialize_entry(&k, x));
                }
                Ok((s.end()?, at))
            }
            Node::Enum(inner) => {
                let variant = &inner.variants[self.data.words[at] as usize];
                match inner.tagging {
                    Tagging::External => {
                        let mut s = s.serialize_map(Some(2))?;
                        s.serialize_entry(tag, record.name)?;
                        let body = Body {
                            part: self,
                            e: inner,
                            record: variant,
                            start: at + 1,
                            end: Cell::new(at + 1),
                        };
                        s.serialize_entry(variant.name, &body)?;
                        Ok((s.end()?, body.end.get()))
                    }
                    _ => Err(refused_inside(e, record, "an enum with a tag of its own")),
                }
            }
            Node::Any => match self.data.words[at] {
                IS_NULL => {
                    let mut s = s.serialize_map(Some(1))?;
                    s.serialize_entry(tag, record.name)?;
                    Ok((s.end()?, at + 1))
                }
                IS_MAP => {
                    let count = self.data.words[at + 1];
                    let mut s = s.serialize_map(Some(count as usize + 1))?;
                    s.serialize_entry(tag, record.name)?;
                    at += 2;
                    Part::new(self.data, of, at).entries(&mut s, count, &mut at)?;
                    Ok((s.end()?, at))
                }
                kind => {
                    let kinds = ["", "a boolean", "an integer", "an integer", "a float", "a string"];
                    Err(refused_inside(e, record, kinds.get(kind as usize).unwrap_or(&"a sequence")))
                }
            },
            Node::List(_) => Err(refused_inside(e, record, "a sequence")),
            Node::Tuple(_) | Node::Array(..) => Err(refused_inside(e, record, "a tuple")),
            Node::Option(_) => Err(refused_inside(e, record, "an optional")),
            Node::Bool => Err(refused_inside(e, record, "a boolean")),
            Node::F32 | Node::F64 => Err(refused_inside(e, record, "a float")),
            Node::Char => Err(refused_inside(e, record, "a char")),
            Node::Str => Err(refused_inside(e, record, "a string")),
            Node::Bytes => Err(refused_inside(e, record, "a byte array")),
            _ => Err(refused_inside(e, record, "an integer")),
        }
    }
}

#[cold]
fn refused_inside<E: super::serde::ser::Error>(e: &Enum, record: &Record, what: &str) -> E {
    E::custom(rt::format_args!(
        "cannot serialize tagged newtype variant {}::{} containing {what}",
        e.name,
        record.name
    ))
}

/// The value of an adjacent tag.
struct Name {
    of: &'static str,
    number: u32,
    name: &'static str,
}

impl Serialize for Name {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_unit_variant(self.of, self.number, self.name)
    }
}

/// What a variant holds, without a word about which one it is.
struct Body<'a> {
    part: &'a Part<'a>,
    e: &'static Enum,
    record: &'static Record,
    start: usize,
    end: Cell<usize>,
}

impl Serialize for Body<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let data = self.part.data;
        let (done, end) = match self.record.form {
            Form::Unit => (s.serialize_unit()?, self.start),
            Form::Newtype => {
                let part = Part::new(data, self.record.fields[0].of, self.start);
                (part.serialize(s)?, part.end())
            }
            Form::Tuple => {
                let mut s = s.serialize_tuple(self.record.fields.len())?;
                let end =
                    put_fields!(data, self.record, self.start, |_name, x| s.serialize_element(x), Ok(()));
                (s.end()?, end)
            }
            Form::Record => self.part.record(s, self.record, self.e.name, self.start, None)?,
        };
        self.end.set(end);
        Ok(done)
    }
}

