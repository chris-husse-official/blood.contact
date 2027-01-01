// ---- from Blood

struct Data<'a> {
    nodes: &'static [Node],
    words: &'a [u64],
    text: &'a str,
}

/// A part of a value: what serde sees as a value of its own.
struct Part<'a> {
    data: &'a Data<'a>,
    node: usize,
    start: usize,
    /// Where it ends, once a format has gone through it.
    end: Cell<usize>,
}

const UNREAD: usize = usize::MAX;

impl<'a> Part<'a> {
    fn new(data: &'a Data<'a>, node: usize, start: usize) -> Self {
        Part { data, node, start, end: Cell::new(UNREAD) }
    }

    /// Where the next part starts. A format may leave a part out.
    #[inline]
    fn end(&self) -> usize {
        let end = self.end.get();
        if end == UNREAD { self.data.skip(self.node, self.start) } else { end }
    }

    /// The only word of the part.
    #[inline]
    fn word(&self) -> u64 {
        self.end.set(self.start + 1);
        self.data.words[self.start]
    }
}

impl Data<'_> {
    fn text(&self, start: usize) -> &str {
        let from = self.words[start] as usize;
        &self.text[from..from + self.words[start + 1] as usize]
    }

    #[cold]
    fn skip(&self, node: usize, start: usize) -> usize {
        match &self.nodes[node] {
            Node::Unit => start,
            Node::Str => start + 2,
            Node::Bytes => start + 1 + (self.words[start] as usize).div_ceil(8),
            Node::Option(of) if self.words[start] != 0 => self.skip(*of, start + 1),
            Node::List(of) => (0..self.words[start]).fold(start + 1, |at, _| self.skip(*of, at)),
            Node::Map(key, value) => {
                (0..self.words[start]).fold(start + 1, |at, _| self.skip(*value, self.skip(*key, at)))
            }
            Node::Tuple(parts) => parts.iter().fold(start, |at, of| self.skip(*of, at)),
            Node::Array(count, of) => (0..*count).fold(start, |at, _| self.skip(*of, at)),
            Node::Struct(record) => self.skip_record(record, start),
            Node::Enum(e) => self.skip_record(&e.variants[self.words[start] as usize], start + 1),
            Node::Any => match self.words[start] {
                IS_NULL => start + 1,
                IS_STR => start + 3,
                IS_LIST => (0..self.words[start + 1]).fold(start + 2, |at, _| self.skip(node, at)),
                // The key is a text.
                IS_MAP => (0..self.words[start + 1]).fold(start + 2, |at, _| self.skip(node, at + 2)),
                _ => start + 2,
            },
            _ => start + 1,
        }
    }

    fn skip_record(&self, record: &Record, start: usize) -> usize {
        let there = record.fields.iter().filter(|f| record.has(f, self.words, start));
        there.fold(start + record.bit_words, |at, f| self.skip(f.of, at))
    }

    /// Puts the part at the end of `out`, with its texts, and says where the next one starts.
    fn copy(&self, node: usize, start: usize, out: &mut Out) -> usize {
        let as_it_is = |out: &mut Out, end: usize| {
            out.words.extend_from_slice(&self.words[start..end]);
            end
        };
        match &self.nodes[node] {
            Node::Str => {
                out.put_text(self.text(start));
                start + 2
            }
            Node::Option(of) if self.words[start] != 0 => {
                let at = as_it_is(out, start + 1);
                self.copy(*of, at, out)
            }
            Node::List(of) => {
                let at = as_it_is(out, start + 1);
                (0..self.words[start]).fold(at, |at, _| self.copy(*of, at, out))
            }
            Node::Map(key, value) => {
                let at = as_it_is(out, start + 1);
                (0..self.words[start]).fold(at, |at, _| {
                    let at = self.copy(*key, at, out);
                    self.copy(*value, at, out)
                })
            }
            Node::Tuple(parts) => parts.iter().fold(start, |at, of| self.copy(*of, at, out)),
            Node::Array(count, of) => (0..*count).fold(start, |at, _| self.copy(*of, at, out)),
            Node::Struct(record) => self.copy_record(record, start, out),
            Node::Enum(e) => {
                let at = as_it_is(out, start + 1);
                self.copy_record(&e.variants[self.words[start] as usize], at, out)
            }
            Node::Any => match self.words[start] {
                IS_STR => {
                    out.words.push(IS_STR);
                    out.put_text(self.text(start + 1));
                    start + 3
                }
                IS_LIST => {
                    let at = as_it_is(out, start + 2);
                    (0..self.words[start + 1]).fold(at, |at, _| self.copy(node, at, out))
                }
                IS_MAP => {
                    let at = as_it_is(out, start + 2);
                    (0..self.words[start + 1]).fold(at, |at, _| {
                        out.put_text(self.text(at));
                        self.copy(node, at + 2, out)
                    })
                }
                _ => as_it_is(out, self.skip(node, start)),
            },
            // No text in it.
            _ => as_it_is(out, self.skip(node, start)),
        }
    }

    fn copy_record(&self, record: &Record, start: usize, out: &mut Out) -> usize {
        let first = start + record.bit_words;
        out.words.extend_from_slice(&self.words[start..first]);
        let there = record.fields.iter().filter(|f| record.has(f, self.words, start));
        there.fold(first, |at, f| self.copy(f.of, at, out))
    }

    /// How many fields are there.
    fn count(&self, record: &Record, start: usize) -> usize {
        if record.bit_words == 0 {
            return record.fields.len();
        }
        record.fields.iter().filter(|f| record.has(f, self.words, start)).count()
    }
}

/// Evaluates `$put` with `$x` as the value at `$at`, and goes on to the next one. The frequent kinds have a call of
/// their own with Rust's own type, as in the code that serde's derive makes: that is a third faster.
macro_rules! put {
    ($data:expr, $of:expr, $at:ident, |$x:ident| $put:expr) => {{
        let data = $data;
        macro_rules! word {
            ($value:expr) => {{
                let $x = &$value;
                $put?;
                $at += 1;
            }};
        }
        match &data.nodes[$of] {
            Node::Str => {
                let $x = data.text($at);
                $put?;
                $at += 2;
            }
            Node::Bool => word!(data.words[$at] != 0),
            Node::U32 => word!(data.words[$at] as u32),
            Node::U64 => word!(data.words[$at]),
            Node::I32 => word!(data.words[$at] as i32),
            Node::I64 => word!(data.words[$at] as i64),
            Node::F64 => word!(f64::from_bits(data.words[$at])),
            _ => {
                let part = Part::new(data, $of, $at);
                let $x = &part;
                $put?;
                $at = part.end();
            }
        }
    }};
}

/// Puts the fields of `$record`, whose words start at `$start`, with `$put` into anything of serde's that takes fields,
/// and says with `$skip` which one is missing. Gives the end of the last.
macro_rules! put_fields {
    ($data:expr, $record:expr, $start:expr, |$name:ident, $x:ident| $put:expr, $skip:expr) => {{
        let (data, record, start): (&Data<'_>, &'static Record, usize) = ($data, $record, $start);
        let mut at = start + record.bit_words;
        for field in &record.fields {
            let $name = field.name;
            if record.has(field, data.words, start) {
                put!(data, field.of, at, |$x| $put);
            } else {
                $skip?;
            }
        }
        at
    }};
}

