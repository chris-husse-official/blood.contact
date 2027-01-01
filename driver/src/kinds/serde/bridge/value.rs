// ---- a value

/// A value of one of Blood's types, the `N`th of those that a function is generic over.
#[derive(Clone)]
pub struct Blood<'a, const N: usize> {
    shape: &'static Shape,
    words: Cow<'a, [u64]>,
    text: Cow<'a, str>,
}

impl<'a, const N: usize> Blood<'a, N> {
    /// For a call that does not keep the value.
    pub fn lent(shape: &'static Shape, words: &'a [u64], text: &'a str) -> Self {
        Blood { shape, words: Cow::Borrowed(words), text: Cow::Borrowed(text) }
    }

    pub fn owned(shape: &'static Shape, words: &[u64], text: &str) -> Self {
        Blood { shape, words: Cow::Owned(words.to_vec()), text: Cow::Owned(String::from(text)) }
    }

    /// The words and the text, for Blood to read as a value of the type `shape`.
    pub fn taken(self, shape: &'static Shape) -> (Vec<u64>, String) {
        rt::assert!(rt::ptr::eq(self.shape, shape), "Rust gives a value of another Blood type");
        (self.words.into_owned(), self.text.into_owned())
    }

    /// The elements of a list that Blood sent as one value: they share its text.
    pub fn all_lent(shape: &'static Shape, words: &'a [u64], text: &'a str) -> Vec<Self> {
        each(shape, words, text, |from, to| Blood::lent(shape, &words[from..to], text))
    }

    /// The same for a call that may keep them. Each has a text of its own, so one that is kept holds no other.
    pub fn all_owned(shape: &'static Shape, words: &[u64], text: &str) -> Vec<Self> {
        each(shape, words, text, |from, _| {
            let mut out = Out::new(shape);
            Data { nodes: &shape.nodes, words, text }.copy(shape.root, from, &mut out);
            Blood { shape, words: Cow::Owned(out.words), text: Cow::Owned(out.text) }
        })
    }

    /// The words and the text of all of them as one list, for Blood to read.
    pub fn all_taken(all: Vec<Self>, shape: &'static Shape) -> (Vec<u64>, String) {
        let mut out = Out::new(shape);
        out.words.reserve(1 + all.iter().map(|x| x.words.len()).sum::<usize>());
        out.words.push(all.len() as u64);
        for x in all {
            rt::assert!(rt::ptr::eq(x.shape, shape), "Rust gives a value of another Blood type");
            Data { nodes: &shape.nodes, words: &x.words, text: &x.text }.copy(shape.root, 0, &mut out);
        }
        (out.words, out.text)
    }
}

/// `make` gets where each element of the list starts and ends.
fn each<T>(shape: &'static Shape, words: &[u64], text: &str, make: impl Fn(usize, usize) -> T) -> Vec<T> {
    let data = Data { nodes: &shape.nodes, words, text };
    // Only elements without words can be more than there are words.
    let mut all = Vec::with_capacity(words.len().min(words[0] as usize));
    let mut at = 1;
    for _ in 0..words[0] {
        let end = data.skip(shape.root, at);
        all.push(make(at, end));
        at = end;
    }
    all
}

impl<const N: usize> fmt::Debug for Blood<'_, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a value of Blood's")
    }
}

impl<const N: usize> Serialize for Blood<'_, N> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let data = Data { nodes: &self.shape.nodes, words: &self.words, text: &self.text };
        Part::new(&data, self.shape.root, 0).serialize(s)
    }
}

impl<'de, const N: usize> Deserialize<'de> for Blood<'static, N> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let Some(shape) = EXPECTED.with(|e| e[N].get()) else {
            return Err(de::Error::custom(
                "the Rust library makes a Blood value where no call says of which type: on another thread, or in a drop",
            ));
        };
        let (words, text) = read(shape, d)?;
        Ok(Blood { shape, words: Cow::Owned(words), text: Cow::Owned(text) })
    }
}

/// The words and the text of a value of the type `shape`.
pub fn read<'de, D: Deserializer<'de>>(shape: &'static Shape, d: D) -> Result<(Vec<u64>, String), D::Error> {
    let mut out = Out::new(shape);
    Make { out: &mut out, node: shape.root }.deserialize(d)?;
    Ok((out.words, out.text))
}

/// Until this is dropped, a `Blood<N>` that is deserialized on this thread is of the type `shape`.
pub struct Expected<const N: usize> {
    before: Option<&'static Shape>,
    /// Not `Send`: it belongs to its thread.
    _thread: PhantomData<*const ()>,
}

pub fn expect<const N: usize>(shape: &'static Shape) -> Expected<N> {
    Expected { before: EXPECTED.with(|e| e[N].replace(Some(shape))), _thread: PhantomData }
}

impl<const N: usize> Drop for Expected<N> {
    fn drop(&mut self) {
        // A call within the call has its own types.
        let _ = EXPECTED.try_with(|e| e[N].set(self.before));
    }
}

/// A future that knows the type it is to read, wherever it is polled.
pub struct Expecting<const N: usize, F> {
    shape: &'static Shape,
    future: Pin<Box<F>>,
}

pub fn expecting<const N: usize, F: Future>(shape: &'static Shape, future: F) -> Expecting<N, F> {
    Expecting { shape, future: Box::pin(future) }
}

impl<const N: usize, F: Future> Future for Expecting<N, F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<F::Output> {
        let _expected = expect::<N>(self.shape);
        self.future.as_mut().poll(context)
    }
}

