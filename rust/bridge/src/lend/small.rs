//! Objects smaller than a word. A `Vec` keeps them where no word could start, or all at one address.

/// Asks what every `&` promises.
pub(crate) fn check<T>(this: &T) {
    assert!(std::ptr::from_ref(this).is_aligned());
}

/// Has no bytes, and yet an alignment.
#[cfg_attr(blood, blood::visible)]
pub struct Mark {
    _words: [u64; 0],
}

impl Mark {
    pub fn seen(&self) -> bool {
        check(self);
        true
    }
    pub fn touch(&mut self) -> bool {
        check(self);
        true
    }
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone)]
pub struct Pixel {
    light: u8,
    alpha: u8,
}

impl Pixel {
    pub fn new(light: u8, alpha: u8) -> Pixel {
        Pixel { light, alpha }
    }
    pub fn light(&self) -> u8 {
        check(self);
        self.light
    }
    pub fn alpha(&self) -> u8 {
        check(self);
        self.alpha
    }
    pub fn set(&mut self, light: u8) {
        check(self);
        self.light = light;
    }
    pub fn is_lighter(&self, other: &Pixel) -> bool {
        check(self);
        check(other);
        self.light > other.light
    }
    pub fn lighter<'a>(&'a self, other: &'a Pixel) -> &'a Pixel {
        check(other);
        if self.light >= other.light {
            self
        } else {
            other
        }
    }
}

/// Three numbers of 4 bytes.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone)]
pub struct LendToken {
    kind: u32,
    from: u32,
    size: u32,
}

impl LendToken {
    pub fn new(kind: u32, from: u32, size: u32) -> LendToken {
        LendToken { kind, from, size }
    }
    pub fn kind(&self) -> &u32 {
        check(self);
        &self.kind
    }
    pub fn end(&self) -> u32 {
        check(self);
        self.from + self.size
    }
    pub fn grow(&mut self, by: u32) {
        check(self);
        self.size += by;
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn is_before(a: &LendToken, b: &LendToken) -> bool {
    check(a);
    check(b);
    a.end() <= b.from
}

#[cfg_attr(blood, blood::visible)]
pub fn end_of(token: Option<&LendToken>) -> u32 {
    token.map_or(0, LendToken::end)
}

#[cfg_attr(blood, blood::visible)]
pub fn light_of(pixel: Option<&Pixel>) -> u8 {
    pixel.map_or(0, Pixel::light)
}

#[cfg_attr(blood, blood::visible)]
pub fn has_mark(mark: Option<&Mark>) -> bool {
    mark.is_some_and(Mark::seen)
}

/// `n` of each.
#[cfg_attr(blood, blood::visible)]
pub struct Lists {
    marks: Vec<Mark>,
    pixels: Vec<Pixel>,
    tokens: Vec<LendToken>,
}

impl Lists {
    pub fn new(n: u8) -> Lists {
        Lists {
            marks: (0..n).map(|_| Mark { _words: [] }).collect(),
            pixels: (0..n).map(|i| Pixel { light: i, alpha: 255 }).collect(),
            tokens: (0..n.into()).map(|i| LendToken { kind: i, from: 10 * i, size: 5 }).collect(),
        }
    }
    pub fn mark(&self, i: usize) -> Option<&Mark> {
        self.marks.get(i)
    }
    pub fn pixel(&self, i: usize) -> Option<&Pixel> {
        self.pixels.get(i)
    }
    pub fn token(&self, i: usize) -> Option<&LendToken> {
        self.tokens.get(i)
    }
    pub fn mark_mut(&mut self, i: usize) -> Option<&mut Mark> {
        self.marks.get_mut(i)
    }
    pub fn pixel_mut(&mut self, i: usize) -> Option<&mut Pixel> {
        self.pixels.get_mut(i)
    }
    pub fn token_mut(&mut self, i: usize) -> Option<&mut LendToken> {
        self.tokens.get_mut(i)
    }
    pub fn marks(&self) -> Marks<'_> {
        self.marks.iter()
    }
    pub fn pixels(&self) -> Pixels<'_> {
        self.pixels.iter()
    }
    pub fn tokens(&self) -> Tokens<'_> {
        self.tokens.iter()
    }
}

#[cfg_attr(blood, blood::expose(methods = [next]))]
pub type Marks<'l> = std::slice::Iter<'l, Mark>;

#[cfg_attr(blood, blood::expose(methods = [next]))]
pub type Pixels<'l> = std::slice::Iter<'l, Pixel>;

#[cfg_attr(blood, blood::expose(methods = [next]))]
pub type Tokens<'l> = std::slice::Iter<'l, LendToken>;

// ---- `Copy` objects, of which up to four words cross in registers

/// 12 bytes, of which 6 are padding.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Uneven {
    a: u8,
    b: u32,
    c: u8,
}

/// More than four words.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct Wide {
    words: [u64; 4],
    last: u8,
}

/// No byte at all.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct Nothing(());

impl Uneven {
    pub fn new(a: u8, b: u32, c: u8) -> Uneven {
        Uneven { a, b, c }
    }
    pub fn number(&self) -> u64 {
        self.a as u64 * 10_000 + self.b as u64 * 100 + self.c as u64
    }
    pub fn turned(self) -> Uneven {
        Uneven { a: self.c, b: self.b, c: self.a }
    }
}

impl Wide {
    pub fn new(first: u64, last: u8) -> Wide {
        Wide { words: [first, 2, 3, 4], last }
    }
    pub fn sum(&self) -> u64 {
        self.words.iter().sum::<u64>() + self.last as u64
    }
    pub fn first(self) -> u64 {
        self.words[0]
    }
}

impl Nothing {
    pub fn new() -> Nothing {
        Nothing(())
    }
    pub fn count(&self, other: Nothing) -> usize {
        size_of_val(self) + size_of_val(&other) + 2
    }
}

/// So many parameters that some of them cross on the stack.
#[cfg_attr(blood, blood::visible)]
pub fn copies(
    a: Uneven,
    w: &Wide,
    b: &Uneven,
    n: Nothing,
    c: Option<Uneven>,
    v: Option<Wide>,
    end: &str,
) -> String {
    let c = c.map(|c| c.number());
    let v = v.map(|v| v.sum());
    format!("{} {} {} {} {c:?} {v:?} {end}", a.number(), w.sum(), b.number(), n.count(n))
}
