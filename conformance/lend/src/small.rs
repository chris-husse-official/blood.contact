//! Objects smaller than a word. A `Vec` keeps them where no word could start, or all at one address.

/// Asks what every `&` promises.
fn check<T>(this: &T) {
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
pub struct Token {
    kind: u32,
    from: u32,
    size: u32,
}

impl Token {
    pub fn new(kind: u32, from: u32, size: u32) -> Token {
        Token { kind, from, size }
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
pub fn is_before(a: &Token, b: &Token) -> bool {
    check(a);
    check(b);
    a.end() <= b.from
}

#[cfg_attr(blood, blood::visible)]
pub fn end_of(token: Option<&Token>) -> u32 {
    token.map_or(0, Token::end)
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
    tokens: Vec<Token>,
}

impl Lists {
    pub fn new(n: u8) -> Lists {
        Lists {
            marks: (0..n).map(|_| Mark { _words: [] }).collect(),
            pixels: (0..n).map(|i| Pixel { light: i, alpha: 255 }).collect(),
            tokens: (0..n.into()).map(|i| Token { kind: i, from: 10 * i, size: 5 }).collect(),
        }
    }
    pub fn mark(&self, i: usize) -> Option<&Mark> {
        self.marks.get(i)
    }
    pub fn pixel(&self, i: usize) -> Option<&Pixel> {
        self.pixels.get(i)
    }
    pub fn token(&self, i: usize) -> Option<&Token> {
        self.tokens.get(i)
    }
    pub fn mark_mut(&mut self, i: usize) -> Option<&mut Mark> {
        self.marks.get_mut(i)
    }
    pub fn pixel_mut(&mut self, i: usize) -> Option<&mut Pixel> {
        self.pixels.get_mut(i)
    }
    pub fn token_mut(&mut self, i: usize) -> Option<&mut Token> {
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
pub type Tokens<'l> = std::slice::Iter<'l, Token>;
