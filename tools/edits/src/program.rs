//! A random Blood program, and random edits of it. Everything that names something else holds its number, so a rename or
//! a new signature reaches all uses, as it does when a person edits.

use std::fmt::Write;

/// Splitmix64. The same seed gives the same edits.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
    fn pick<T: Clone>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())].clone()
    }
}

#[derive(Clone, PartialEq)]
enum Ty {
    U8,
    U16,
    U32,
    U64,
    Bool,
    Str,
    MaybeU32,
    Of(usize),
}

#[derive(Clone)]
struct Field {
    name: usize,
    ty: Ty,
    align: u64,
    /// Such a field is in no literal, so its functions keep their text when it comes or goes.
    default: bool,
}

#[derive(Clone)]
enum Shape {
    Struct(Vec<Field>),
    /// The name of a variant is its number, and its place is its tag.
    Enum(Vec<(usize, Option<Ty>)>),
}

#[derive(Clone)]
struct Type {
    name: String,
    align: u64,
    shape: Shape,
    make: &'static str,
    sum: &'static str,
    measure: (u64, u64),
}

#[derive(Clone)]
enum Const {
    Num(u64),
    Times(usize, u64),
    Nums(Vec<u64>),
    Text(String),
    Texts(Vec<String>),
    Value(usize, u64),
    Values(usize, Vec<u64>),
}

#[derive(Clone)]
enum Expr {
    Num(u64),
    Param,
    Const(usize),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, u64),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(usize, Box<Expr>),
    Pointer(usize, Box<Expr>),
    Closure(Box<Expr>, Box<Expr>),
    Sum(usize, Box<Expr>),
    Same(usize, Box<Expr>, u64),
    Total(usize, Box<Expr>),
    Copied(usize, Box<Expr>),
    Size(usize),
    Chain(Box<Expr>),
    Text(Box<Expr>),
    Rust(u64, Box<Expr>),
    /// Reads a list where it may not have an element.
    Beyond(Box<Expr>),
}

#[derive(Clone)]
struct Func {
    name: String,
    file: usize,
    attr: &'static str,
    /// After the first one, which is a `u64`.
    params: Vec<Ty>,
    fails: Option<usize>,
    body: Expr,
    blank: usize,
}

#[derive(Clone, PartialEq)]
enum Check {
    /// Fails with the value, so that it can be compared.
    Say,
    /// Holds as long as the value is the one that was once seen.
    Is(u64),
    Seeded,
}

#[derive(Clone)]
struct Test {
    name: String,
    file: usize,
    body: Expr,
    check: Check,
    /// What it computed before an edit took that out, for the edit that puts it back.
    hidden: Option<Expr>,
}

#[derive(Clone)]
pub struct Program {
    types: Vec<Type>,
    consts: Vec<(String, Const)>,
    funcs: Vec<Func>,
    tests: Vec<Test>,
    /// Which build of the Rust library it imports.
    pub library: usize,
    /// A function that Blood refuses.
    broken: Option<usize>,
    names: usize,
    /// Its values hold no text and its types mostly stay, so that few edits need a new image, and what an edit leaves
    /// behind has time to do harm.
    calm: bool,
    /// Edits that are to come, the last one first.
    plan: Vec<Step>,
}

#[derive(Clone, Copy)]
enum Step {
    Hide,
    Number,
    Any,
    Show,
}

const ATTRS: [&str; 4] = ["", "", "@inline ", "@inline(never) "];
pub const LIBRARIES: usize = 6;

/// The Rust library in each of its builds: other code, another order and width of fields, another order of an enum's
/// values, another signature, and a function that inlines differently.
pub fn library(build: usize) -> String {
    let point = if build & 1 == 0 { "pub a: u32, pub b: u64" } else { "pub b: u64, pub a: u32" };
    let kind = if build & 2 == 0 { "One, Two, Three" } else { "Three, One, Two" };
    let (extra, plus) = if build >= 4 { (", y: u64", "y") } else { ("", "11") };
    let factor = [3, 5, 3, 7, 5, 3][build];
    format!(
        "#[cfg_attr(blood, blood::visible)]\n#[derive(Clone, Copy, PartialEq)]\npub struct Pair {{ {point} }}\n\
         #[cfg_attr(blood, blood::visible)]\n#[derive(Clone, Copy, PartialEq)]\npub enum Kind {{ {kind} }}\n\
         #[cfg_attr(blood, blood::visible)]\npub fn mix(x: u64{extra}) -> u64 {{ x % 1000 * {factor} + {plus} }}\n\
         #[cfg_attr(blood, blood::visible)]\npub fn pair(x: u64) -> Pair {{ Pair {{ a: (x % 100) as u32, b: x % 1000 + {factor} }} }}\n\
         #[cfg_attr(blood, blood::visible)]\npub fn weight(p: Pair) -> u64 {{ p.a as u64 * 10 + p.b }}\n\
         #[cfg_attr(blood, blood::visible)]\npub fn kind(x: u64) -> Kind {{ [Kind::One, Kind::Two, Kind::Three][(x % 3) as usize] }}\n\
         #[cfg_attr(blood, blood::visible)]\npub fn rank(k: Kind) -> u64 {{ match k {{ Kind::One => 1, Kind::Two => 2, Kind::Three => {factor}0 }} }}\n"
    )
}

/// The first functions are what the backend compiles into their callers: a term or two, and nothing that can trap.
const SMALL: usize = 4;
/// The next ones call them, and little else.
const MIDDLE: usize = 10;

fn small_body(rng: &mut Rng) -> Expr {
    Expr::Add(bx(Expr::Param), bx(Expr::Num(rng.next() % 50)))
}

/// Whether an expression of another version names only what this one has.
fn fits(e: &Expr, funcs: usize, consts: usize) -> bool {
    match e {
        Expr::Num(_) | Expr::Param | Expr::Size(_) => true,
        Expr::Const(id) => *id < consts,
        Expr::Add(a, b) | Expr::Closure(a, b) => fits(a, funcs, consts) && fits(b, funcs, consts),
        Expr::If(a, b, c) => fits(a, funcs, consts) && fits(b, funcs, consts) && fits(c, funcs, consts),
        Expr::Call(f, a) | Expr::Pointer(f, a) => *f < funcs && fits(a, funcs, consts),
        Expr::Mul(a, _)
        | Expr::Sum(_, a)
        | Expr::Same(_, a, _)
        | Expr::Total(_, a)
        | Expr::Copied(_, a)
        | Expr::Chain(a)
        | Expr::Text(a)
        | Expr::Rust(_, a)
        | Expr::Beyond(a) => fits(a, funcs, consts),
    }
}

fn bx(e: Expr) -> Box<Expr> {
    Box::new(e)
}

impl Program {
    pub fn new(rng: &mut Rng, calm: bool) -> Program {
        let mut p = Program {
            types: vec![],
            consts: vec![],
            funcs: vec![],
            tests: vec![],
            library: 0,
            broken: None,
            names: 0,
            calm,
            plan: vec![],
        };
        for i in 0..4 {
            let shape = p.shape(rng, i, i % 2 == 0);
            let name = p.name("T");
            p.types.push(Type {
                name,
                align: 0,
                shape,
                make: rng.pick(&ATTRS),
                sum: rng.pick(&ATTRS),
                measure: (1, 0),
            });
        }
        for _ in 0..6 {
            p.add_const(rng);
        }
        for _ in 0..16 {
            p.add_func(rng);
        }
        for i in 0..10 {
            p.add_test(rng);
            if i + SMALL < MIDDLE {
                p.tests[i].body = Expr::Call(i + SMALL, bx(Expr::Num(i as u64)));
            }
        }
        p
    }

    fn name(&mut self, kind: &str) -> String {
        self.names += 1;
        format!("{kind}{}", self.names)
    }

    fn ty(&self, rng: &mut Rng, below: usize) -> Ty {
        let of = 7 + if below > 0 { 4 } else { 0 };
        match rng.below(of) {
            0 => Ty::U8,
            1 => Ty::U16,
            2 => Ty::U32,
            3 => Ty::U64,
            4 => Ty::Bool,
            5 if !self.calm => Ty::Str,
            5 => Ty::U64,
            6 => Ty::MaybeU32,
            _ => Ty::Of(rng.below(below)),
        }
    }

    fn shape(&mut self, rng: &mut Rng, id: usize, is_struct: bool) -> Shape {
        if is_struct {
            let n = 2 + rng.below(3);
            Shape::Struct(
                (0..n).map(|name| Field { name, ty: self.ty(rng, id), align: 0, default: false }).collect(),
            )
        } else {
            let n = 2 + rng.below(3);
            Shape::Enum(
                (0..n)
                    .map(|name| (name, if rng.one_in(2) { Some(self.ty(rng, id)) } else { None }))
                    .collect(),
            )
        }
    }

    /// A number that a function computes from its parameter, with calls of functions before `below` only.
    fn expr(&self, rng: &mut Rng, below: usize, depth: usize) -> Expr {
        if depth == 0 {
            return match rng.below(4) {
                0 => Expr::Num(rng.next() % 50),
                1 if !self.consts.is_empty() => Expr::Const(rng.below(self.consts.len())),
                _ => Expr::Param,
            };
        }
        let of = |rng: &mut Rng| bx(self.expr(rng, below, depth - 1));
        // Mostly not one of the middle, so that what one test calls is not also called by others.
        let callee = |rng: &mut Rng| {
            let f = rng.below(below);
            if (SMALL..MIDDLE).contains(&f) && !rng.one_in(4) { rng.below(SMALL) } else { f }
        };
        let t = rng.below(self.types.len());
        match rng.below(20) {
            0 | 1 => Expr::Add(of(rng), of(rng)),
            2 => Expr::Mul(of(rng), 1 + rng.next() % 9),
            3 => Expr::If(of(rng), of(rng), of(rng)),
            4 => Expr::Closure(of(rng), of(rng)),
            5 => Expr::Sum(t, of(rng)),
            6 => Expr::Same(t, of(rng), rng.next() % 9),
            7 => Expr::Total(t, of(rng)),
            8 => Expr::Copied(t, of(rng)),
            9 => Expr::Size(t),
            10 => Expr::Chain(of(rng)),
            11 => Expr::Text(of(rng)),
            12 => Expr::Rust(rng.next() % 3, of(rng)),
            13 if below > 0 => Expr::Pointer(callee(rng), of(rng)),
            14 => self.expr(rng, below, 0),
            _ if below > 0 => Expr::Call(callee(rng), of(rng)),
            _ => Expr::Add(of(rng), of(rng)),
        }
    }

    fn add_const(&mut self, rng: &mut Rng) {
        let c = self.const_value(rng, self.consts.len());
        let name = self.name("C");
        self.consts.push((name, c));
    }

    fn const_value(&self, rng: &mut Rng, id: usize) -> Const {
        let t = rng.below(self.types.len());
        let n = 1 + rng.below(4);
        let before: Vec<usize> = (0..id).filter(|&i| matches!(self.consts[i].1, Const::Num(_))).collect();
        match rng.below(8) {
            0 => Const::Nums((0..n).map(|_| rng.next() % 100).collect()),
            1 => Const::Text("x".repeat(rng.below(40))),
            2 => Const::Texts((0..n).map(|_| "y".repeat(rng.below(40))).collect()),
            3 => Const::Value(t, rng.next() % 90),
            4 => Const::Values(t, (0..n).map(|_| rng.next() % 90).collect()),
            5 if !before.is_empty() => Const::Times(rng.pick(&before), 1 + rng.next() % 5),
            _ => Const::Num(rng.next() % 1000),
        }
    }

    fn body(&self, rng: &mut Rng, id: usize) -> Expr {
        if id < SMALL {
            return small_body(rng);
        }
        if id < MIDDLE && !rng.one_in(3) {
            let mut call = || bx(Expr::Call(rng.below(SMALL), bx(Expr::Param)));
            let (one, other) = (call(), call());
            return Expr::Add(bx(Expr::Mul(one, 1 + rng.next() % 9)), other);
        }
        let depth = 1 + rng.below(3);
        self.expr(rng, id, depth)
    }

    fn add_func(&mut self, rng: &mut Rng) {
        let below = self.funcs.len();
        let body = self.body(rng, below);
        let params = (0..if below < MIDDLE { 0 } else { rng.below(5).saturating_sub(2) })
            .map(|_| self.ty(rng, self.types.len()))
            .collect();
        let fails = if below >= MIDDLE && rng.one_in(5) { Some(rng.below(self.types.len())) } else { None };
        let name = self.name("f");
        self.funcs.push(Func {
            name,
            file: rng.below(2),
            attr: rng.pick(&ATTRS),
            params,
            fails,
            body,
            blank: 0,
        });
    }

    fn add_test(&mut self, rng: &mut Rng) {
        let body = self.test_body(rng);
        let name = self.name("t");
        let check = if rng.one_in(8) { Check::Seeded } else { Check::Say };
        let at = rng.below(self.tests.len() + 1);
        self.tests.insert(at, Test { name, file: rng.below(2), body, check, hidden: None });
    }

    fn test_body(&self, rng: &mut Rng) -> Expr {
        let call = Expr::Call(rng.below(self.funcs.len()), bx(Expr::Num(rng.next() % 20)));
        match rng.below(12) {
            0 => Expr::Beyond(bx(call)),
            1 | 2 => Expr::Add(
                bx(call),
                bx(Expr::Call(rng.below(self.funcs.len()), bx(Expr::Num(rng.next() % 20)))),
            ),
            _ => call,
        }
    }

    /// What a run said about tests that name their value, by the test's name.
    pub fn learn(&mut self, rng: &mut Rng, seen: impl Fn(&str) -> Option<u64>) {
        for t in &mut self.tests {
            if t.check == Check::Say && rng.one_in(3) {
                if let Some(value) = seen(&t.name) {
                    t.check = Check::Is(value);
                }
            }
        }
    }

    /// Whether the next edits start from an image that is made from nothing. Only in such a one are functions compiled into
    /// others, and only until those change: so then the things that they call change while nothing calls them.
    pub fn starts_over(&mut self, rng: &mut Rng) -> bool {
        if !self.plan.is_empty() || !rng.one_in(if self.calm { 2 } else { 12 }) {
            return false;
        }
        for step in [Step::Show, Step::Any, Step::Number, Step::Number, Step::Hide, Step::Hide] {
            if !matches!(step, Step::Any) || rng.one_in(2) {
                self.plan.push(step);
            }
        }
        true
    }

    /// One edit, and what it was. `past` has the program after each of the edits before.
    pub fn edit(&mut self, rng: &mut Rng, past: &[Program]) -> String {
        if self.broken.take().is_some() {
            return "the refused function is repaired".into();
        }
        // Mostly one that others call.
        let f = rng.below(self.funcs.len()).min(rng.below(self.funcs.len()));
        let c = rng.below(self.consts.len());
        let ty = rng.below(self.types.len());
        let test = rng.below(self.tests.len());
        let old = &past[rng.below(past.len())];
        let mut kind = rng.below(37);
        if let Some(step) = self.plan.pop() {
            match step {
                Step::Hide => kind = 18,
                Step::Show => kind = 33,
                Step::Number => {
                    let f = rng.below(SMALL);
                    self.funcs[f].body = small_body(rng);
                    return format!("the number in {}", self.funcs[f].name);
                }
                Step::Any => {}
            }
        } else if self.calm && !rng.one_in(8) {
            kind = [0, 3, 5, 18, 20, 22, 24, 30, 33][rng.below(9)];
        }
        match kind {
            0..=2 => {
                self.funcs[f].body = self.body(rng, f);
                format!("the body of {}", self.funcs[f].name)
            }
            3 | 4 => {
                // Only a number changes, so the types and what it calls stay.
                if f < SMALL {
                    self.funcs[f].body = small_body(rng);
                    return format!("the number in {}", self.funcs[f].name);
                }
                let body = std::mem::replace(&mut self.funcs[f].body, Expr::Param);
                self.funcs[f].body = Expr::Add(bx(body), bx(Expr::Num(1 + rng.next() % 9)));
                format!("one more term in {}", self.funcs[f].name)
            }
            5 | 6 => {
                // An earlier constant may name only those before it, and `Times` only a number.
                let named = self.consts.iter().any(|(_, v)| matches!(v, Const::Times(of, _) if *of == c));
                self.consts[c].1 =
                    if named { Const::Num(rng.next() % 1000) } else { self.const_value(rng, c) };
                format!("the constant {}", self.consts[c].0)
            }
            7 => {
                self.add_const(rng);
                "a new constant".into()
            }
            8..=11 => self.edit_type(rng, ty),
            12 => {
                let t = &mut self.types[ty];
                match rng.below(3) {
                    0 => t.make = rng.pick(&ATTRS),
                    1 => t.sum = rng.pick(&ATTRS),
                    _ => t.measure = (1 + rng.next() % 5, rng.next() % 5),
                }
                format!("a function of {}", self.types[ty].name)
            }
            13 | 14 => {
                let new = self.ty(rng, self.types.len());
                let params = &mut self.funcs[f].params;
                match rng.below(3) {
                    0 if !params.is_empty() => _ = params.remove(rng.below(params.len())),
                    1 if !params.is_empty() => {
                        let i = rng.below(params.len());
                        params[i] = new;
                    }
                    _ => params.insert(rng.below(params.len() + 1), new),
                }
                format!("the parameters of {}", self.funcs[f].name)
            }
            15 => {
                self.funcs[f].fails = match self.funcs[f].fails {
                    Some(_) if rng.one_in(2) => None,
                    _ => Some(ty),
                };
                format!("how {} fails", self.funcs[f].name)
            }
            16 => {
                self.funcs[f].attr = rng.pick(&ATTRS);
                format!("whether {} is inlined", self.funcs[f].name)
            }
            17 => {
                self.add_func(rng);
                let new = self.funcs.len() - 1;
                self.tests[test].body = Expr::Call(new, bx(Expr::Num(rng.next() % 20)));
                "a new function, and a test that calls it".into()
            }
            18 | 19 => {
                // What only this test called leaves the program, and with the next one comes back.
                let t = &mut self.tests[test];
                let number = Expr::Num(rng.next() % 9);
                t.hidden = Some(std::mem::replace(&mut t.body, number))
                    .filter(|e| !matches!(e, Expr::Num(_)))
                    .or(t.hidden.take());
                format!("{} calls nothing", t.name)
            }
            33..=36 => {
                let mut back = vec!["these"];
                let (funcs, consts) = (self.funcs.len(), self.consts.len());
                for t in &mut self.tests {
                    if let Some(body) = t.hidden.take_if(|_| rng.one_in(2)) {
                        if fits(&body, funcs, consts) {
                            t.body = body;
                            back.push(t.name.as_str());
                        }
                    }
                }
                format!("{} call what they did before", back.join(" "))
            }
            20 | 21 => {
                self.tests[test].body = self.test_body(rng);
                format!("{} calls something else", self.tests[test].name)
            }
            22 | 23 => {
                // As it was once: the functions that it calls may have changed since.
                let mut back = 0;
                let (funcs, consts) = (self.funcs.len(), self.consts.len());
                for t in &mut self.tests {
                    if let Some(was) = old.tests.iter().find(|o| o.name == t.name) {
                        if rng.one_in(2) && fits(&was.body, funcs, consts) {
                            t.body = was.body.clone();
                            t.check = was.check.clone();
                            back += 1;
                        }
                    }
                }
                format!("{back} tests are as they once were")
            }
            24 | 25 => {
                let mut back = 0;
                for (i, was) in old.funcs.iter().take(self.funcs.len()).enumerate() {
                    if rng.one_in(2) && fits(&was.body, i, self.consts.len()) {
                        self.funcs[i].body = was.body.clone();
                        back += 1;
                    }
                }
                format!("{back} functions are as they once were")
            }
            26 => {
                let (names, library, plan) = (self.names, self.library, std::mem::take(&mut self.plan));
                *self = old.clone();
                self.plan = plan;
                self.names = names;
                self.library = library;
                self.broken = None;
                "all is as it once was".into()
            }
            27 => {
                self.add_test(rng);
                "a new test".into()
            }
            28 => {
                if self.tests.len() > 4 {
                    return format!("without {}", self.tests.remove(test).name);
                }
                let name = self.name("t");
                format!("{} is {name} now", std::mem::replace(&mut self.tests[test].name, name.clone()))
            }
            29 => {
                let kind = rng.below(4);
                let name = self.name(["T", "f", "C", "t"][kind]);
                let place = match kind {
                    0 => &mut self.types[ty].name,
                    1 => &mut self.funcs[f].name,
                    2 => &mut self.consts[c].0,
                    _ => &mut self.tests[test].name,
                };
                format!("{} is {name} now", std::mem::replace(place, name.clone()))
            }
            30 => {
                if rng.one_in(2) {
                    self.funcs[f].file ^= 1;
                    format!("{} is in the other file", self.funcs[f].name)
                } else {
                    self.funcs[f].blank = rng.below(3);
                    format!("{} is on another line", self.funcs[f].name)
                }
            }
            31 => {
                self.library = rng.below(LIBRARIES);
                format!("the Rust library, build {}", self.library)
            }
            _ => {
                self.broken = Some(f);
                format!("{} is refused", self.funcs[f].name)
            }
        }
    }

    fn edit_type(&mut self, rng: &mut Rng, id: usize) -> String {
        let new = self.ty(rng, id);
        let align = [0, 16, 32, 64][rng.below(4)];
        let t = &mut self.types[id];
        let what = match (&mut t.shape, rng.below(6)) {
            (_, 0) => {
                t.align = align;
                "the alignment"
            }
            (Shape::Struct(fields), 1 | 2) => {
                let (a, b) = (rng.below(fields.len()), rng.below(fields.len()));
                fields.swap(a, b);
                "the order of the fields"
            }
            (Shape::Struct(fields), 3) => {
                let i = rng.below(fields.len());
                if !fields[i].default {
                    fields[i].ty = new;
                }
                "a field's type"
            }
            (Shape::Struct(fields), 4) => {
                match fields.iter().position(|f| f.default) {
                    Some(i) => _ = fields.remove(i),
                    None => {
                        let name = fields.iter().map(|f| f.name + 1).max().unwrap_or(0);
                        let new = Field { name, ty: Ty::U16, align: 0, default: true };
                        fields.insert(rng.below(fields.len() + 1), new);
                    }
                }
                "a field that no literal names"
            }
            (Shape::Struct(fields), _) => {
                let i = rng.below(fields.len());
                fields[i].align = align;
                "a field's alignment"
            }
            (Shape::Enum(variants), 1 | 2) => {
                let (a, b) = (rng.below(variants.len()), rng.below(variants.len()));
                variants.swap(a, b);
                "the order of the values"
            }
            (Shape::Enum(variants), 3) => {
                let i = rng.below(variants.len());
                variants[i].1 = if rng.one_in(3) { None } else { Some(new) };
                "what a value holds"
            }
            (Shape::Enum(variants), _) => {
                if variants.len() > 3 {
                    variants.remove(rng.below(variants.len()));
                } else {
                    let name = variants.iter().map(|v| v.0 + 1).max().unwrap_or(0);
                    variants.insert(rng.below(variants.len() + 1), (name, Some(new)));
                }
                "the values"
            }
        };
        format!("{what} of {}", t.name)
    }

    // What Blood reads.

    fn ty_text(&self, ty: &Ty) -> String {
        match ty {
            Ty::U8 => "u8".into(),
            Ty::U16 => "u16".into(),
            Ty::U32 => "u32".into(),
            Ty::U64 => "u64".into(),
            Ty::Bool => "bool".into(),
            Ty::Str => "str".into(),
            Ty::MaybeU32 => "Option<u32>".into(),
            Ty::Of(id) => self.types[*id].name.clone(),
        }
    }

    /// A value made of the number `x`, which is an expression.
    fn value(&self, ty: &Ty, x: &str) -> String {
        match ty {
            Ty::U8 => format!("(({x}) % 200).to_u8()"),
            Ty::U16 => format!("(({x}) % 900).to_u16()"),
            Ty::U32 => format!("(({x}) % 9000).to_u32()"),
            Ty::U64 => format!("(({x}) % 90000)"),
            Ty::Bool => format!("(({x}) % 2 == 0)"),
            Ty::Str => format!("\"text ${{({x}) % 700}}\""),
            Ty::MaybeU32 => format!(
                "(if ({x}) % 3 == 0 {{ Option<u32>.None }} else {{ Option<u32>.Some((({x}) % 99).to_u32()) }})"
            ),
            Ty::Of(id) => format!("make_{}(({x}) % 1009)", self.types[*id].name),
        }
    }

    /// The same for a constant, whose number is known here.
    fn literal(&self, ty: &Ty, x: u64) -> String {
        match ty {
            Ty::U8 => format!("{}", x % 200),
            Ty::U16 => format!("{}", x % 900),
            Ty::U32 => format!("{}", x % 9000),
            Ty::U64 => format!("{}", x % 90000),
            Ty::Bool => format!("{}", x % 2 == 0),
            Ty::Str => format!("\"text {}\"", x % 700),
            Ty::MaybeU32 if x % 3 == 0 => ".None".into(),
            Ty::MaybeU32 => format!(".Some({})", x % 99),
            Ty::Of(id) => {
                let t = &self.types[*id];
                match &t.shape {
                    Shape::Struct(fields) => {
                        let mut named: Vec<&Field> = fields.iter().filter(|f| !f.default).collect();
                        named.sort_by_key(|f| f.name);
                        let fields: Vec<String> = named
                            .iter()
                            .map(|f| format!("m{}: {}", f.name, self.literal(&f.ty, x + f.name as u64)))
                            .collect();
                        format!("{} {{ {} }}", t.name, fields.join(", "))
                    }
                    Shape::Enum(variants) => {
                        let mut names: Vec<_> = variants.clone();
                        names.sort_by_key(|v| v.0);
                        let (name, held) = &names[x as usize % names.len()];
                        match held {
                            Some(ty) => format!("{}.V{name} {{ v: {} }}", t.name, self.literal(ty, x + 1)),
                            None => format!("{}.V{name}", t.name),
                        }
                    }
                }
            }
        }
    }

    /// A number that depends on all of the value `x`, which is an expression.
    fn read(&self, ty: &Ty, x: &str) -> String {
        match ty {
            Ty::U8 | Ty::U16 | Ty::U32 => format!("{x}.to_u64()"),
            Ty::U64 => x.into(),
            Ty::Bool => format!("(if {x} {{ 1u64 }} else {{ 0u64 }})"),
            Ty::Str => format!("{x}.len()"),
            Ty::MaybeU32 => format!("(match {x} {{ .Some(some) => some.to_u64(), .None => 5u64 }})"),
            Ty::Of(id) => format!("sum_{}({x})", self.types[*id].name),
        }
    }

    fn type_text(&self, t: &Type) -> String {
        let mut out = String::from("@derive(std.Eq)\n");
        if t.align > 0 {
            writeln!(out, "@align({})", t.align).unwrap();
        }
        // The functions list fields and values by their names, so they keep their text when only the order changes.
        let (made, read) = match &t.shape {
            Shape::Struct(fields) => {
                let all: Vec<String> = fields
                    .iter()
                    .map(|f| {
                        let align = if f.align > 0 { format!("@align({}) ", f.align) } else { String::new() };
                        format!(
                            "{align}m{}: {}{}",
                            f.name,
                            self.ty_text(&f.ty),
                            if f.default { " = 7" } else { "" }
                        )
                    })
                    .collect();
                writeln!(out, "pub struct {} {{ {} }}", t.name, all.join(", ")).unwrap();
                let mut named: Vec<&Field> = fields.iter().filter(|f| !f.default).collect();
                named.sort_by_key(|f| f.name);
                let make: Vec<String> = named
                    .iter()
                    .map(|f| format!("m{}: {}", f.name, self.value(&f.ty, &format!("x + {}", f.name))))
                    .collect();
                let sum: Vec<String> = named
                    .iter()
                    .map(|f| format!("{} * {}", self.read(&f.ty, &format!("x.m{}", f.name)), 2 * f.name + 1))
                    .collect();
                (format!("{} {{ {} }}", t.name, make.join(", ")), format!("({}) % 10007", sum.join(" + ")))
            }
            Shape::Enum(variants) => {
                let all: Vec<String> = variants
                    .iter()
                    .map(|(n, held)| match held {
                        Some(ty) => format!("V{n} {{ v: {} }}", self.ty_text(ty)),
                        None => format!("V{n}"),
                    })
                    .collect();
                writeln!(out, "pub enum {} {{ {} }}", t.name, all.join(", ")).unwrap();
                let mut names: Vec<_> = variants.clone();
                names.sort_by_key(|v| v.0);
                let mut make = String::new();
                for (i, (n, held)) in names.iter().enumerate() {
                    let value = match held {
                        Some(ty) => format!("{}.V{n} {{ v: {} }}", t.name, self.value(ty, "x + 1")),
                        None => format!("{}.V{n}", t.name),
                    };
                    if i + 1 < names.len() {
                        write!(make, "if x % {} == {i} {{ {value} }} else ", names.len()).unwrap();
                    } else {
                        write!(make, "{{ {value} }}").unwrap();
                    }
                }
                let arms: Vec<String> = names
                    .iter()
                    .map(|(n, held)| match held {
                        Some(ty) => format!(".V{n} {{ v }} => ({}) % 9001 + {n}", self.read(ty, "v")),
                        None => format!(".V{n} => {}u64", 100 + n),
                    })
                    .collect();
                (make, format!("match x {{ {} }}", arms.join(", ")))
            }
        };
        let n = &t.name;
        writeln!(out, "{}fn make_{n}(x: u64) -> {n} {{ {made} }}", t.make).unwrap();
        writeln!(out, "{}fn sum_{n}(x: {n}) -> u64 {{ {read} }}", t.sum).unwrap();
        writeln!(
            out,
            "impl Meas for {n} {{ fn meas(x: {n}) -> u64 {{ sum_{n}(x) * {} + {} }} }}",
            t.measure.0, t.measure.1
        )
        .unwrap();
        out
    }

    fn const_text(&self, name: &str, c: &Const) -> String {
        let list = |xs: Vec<String>| format!("[{}]", xs.join(", "));
        let (ty, value) = match c {
            Const::Num(n) => ("u64".into(), n.to_string()),
            Const::Times(of, n) => ("u64".into(), format!("{} * {n}", self.consts[*of].0)),
            Const::Nums(ns) => {
                (format!("[u64; {}]", ns.len()), list(ns.iter().map(u64::to_string).collect()))
            }
            Const::Text(s) => ("str".into(), format!("\"{s}\"")),
            Const::Texts(ss) => ("Vec<str>".into(), list(ss.iter().map(|s| format!("\"{s}\"")).collect())),
            Const::Value(t, n) => (self.types[*t].name.clone(), self.literal(&Ty::Of(*t), *n)),
            Const::Values(t, ns) => (
                format!("[{}; {}]", self.types[*t].name, ns.len()),
                list(ns.iter().map(|n| self.literal(&Ty::Of(*t), *n)).collect()),
            ),
        };
        format!("pub const {name}: {ty} = {value}\n")
    }

    fn uses_rust(&self, e: &Expr) -> bool {
        match e {
            Expr::Rust(..) => true,
            Expr::Num(_) | Expr::Param | Expr::Const(_) | Expr::Size(_) => false,
            Expr::Add(a, b) | Expr::Closure(a, b) => self.uses_rust(a) || self.uses_rust(b),
            Expr::If(a, b, c) => self.uses_rust(a) || self.uses_rust(b) || self.uses_rust(c),
            Expr::Call(f, a) | Expr::Pointer(f, a) => {
                self.uses_rust(&self.funcs[*f].body) || self.uses_rust(a)
            }
            Expr::Mul(a, _)
            | Expr::Sum(_, a)
            | Expr::Same(_, a, _)
            | Expr::Total(_, a)
            | Expr::Copied(_, a)
            | Expr::Chain(a)
            | Expr::Text(a)
            | Expr::Beyond(a) => self.uses_rust(a),
        }
    }

    /// Each expression is less than 10,007, so nothing overflows.
    fn expr_text(&self, e: &Expr) -> String {
        let t = |id: &usize| &self.types[*id].name;
        match e {
            Expr::Num(n) => format!("{n}u64"),
            Expr::Param => "x".into(),
            Expr::Const(id) => {
                let (name, c) = &self.consts[*id];
                match c {
                    Const::Num(_) | Const::Times(..) => format!("({name} % 10007)"),
                    Const::Nums(ns) => format!("{name}[x % {}]", ns.len()),
                    Const::Text(_) => format!("{name}.len()"),
                    Const::Texts(ss) => format!("{name}[x % {}].len()", ss.len()),
                    Const::Value(t, _) => format!("sum_{}({name})", self.types[*t].name),
                    Const::Values(t, ns) => format!("sum_{}({name}[x % {}])", self.types[*t].name, ns.len()),
                }
            }
            Expr::Add(a, b) => format!("(({} + {}) % 10007)", self.expr_text(a), self.expr_text(b)),
            Expr::Mul(a, n) => format!("({} * {n} % 10007)", self.expr_text(a)),
            Expr::If(a, b, c) => {
                format!(
                    "(if {} % 2 == 0 {{ {} }} else {{ {} }})",
                    self.expr_text(a),
                    self.expr_text(b),
                    self.expr_text(c)
                )
            }
            Expr::Call(f, a) => self.call_text(*f, &self.expr_text(a)),
            Expr::Pointer(f, a) => {
                let func = &self.funcs[*f];
                if !func.params.is_empty() || func.fails.is_some() || self.uses_rust(&func.body) {
                    return self.call_text(*f, &self.expr_text(a));
                }
                format!("{{ let f: fn(u64) -> u64 = {}; f({}) }}", func.name, self.expr_text(a))
            }
            Expr::Closure(a, b) if self.uses_rust(b) => {
                format!("(({} + {}) % 10007)", self.expr_text(a), self.expr_text(b))
            }
            Expr::Closure(a, b) => {
                format!("(apply({}) {{ i => (i + {}) % 5003 }})", self.expr_text(a), self.expr_text(b))
            }
            Expr::Sum(id, a) => format!("sum_{0}(make_{0}({1}))", t(id), self.expr_text(a)),
            Expr::Same(id, a, n) => {
                format!(
                    "(if make_{0}({1}) == make_{0}({n}u64) {{ 1u64 }} else {{ 0u64 }})",
                    t(id),
                    self.expr_text(a)
                )
            }
            Expr::Total(id, a) => {
                format!("(total([make_{0}({1}), make_{0}(4)]) % 10007)", t(id), self.expr_text(a))
            }
            Expr::Copied(id, a) => format!("sum_{0}(id(make_{0}({1})))", t(id), self.expr_text(a)),
            Expr::Size(id) => format!("std.mem.size_of<{}>()", t(id)),
            Expr::Chain(a) => format!("chain({} % 4)", self.expr_text(a)),
            Expr::Text(a) => format!("\"v ${{{}}}\".len()", self.expr_text(a)),
            Expr::Rust(0, a) if self.library >= 4 => {
                format!("(edited.mix({}, 6) % 10007)", self.expr_text(a))
            }
            Expr::Rust(0, a) => format!("(edited.mix({}) % 10007)", self.expr_text(a)),
            Expr::Rust(1, a) => format!(
                "{{ let p = edited.pair({}); (edited.weight(p) + p.a.to_u64()) % 10007 }}",
                self.expr_text(a)
            ),
            Expr::Rust(_, a) => format!(
                "{{ let k = edited.kind({}); edited.rank(k) + edited.rank(.Two) + (match k {{ .One => 7, .Two => 8, .Three => 9u64 }}) }}",
                self.expr_text(a)
            ),
            Expr::Beyond(a) => format!("{{ let xs: Vec<u64> = [1, 2, 3]; xs[{} % 5] }}", self.expr_text(a)),
        }
    }

    fn call_text(&self, f: usize, x: &str) -> String {
        let func = &self.funcs[f];
        let mut args = vec![x.to_string()];
        args.extend(
            func.params.iter().enumerate().map(|(i, ty)| self.value(ty, &format!("{}u64", 3 + 7 * i))),
        );
        let call = format!("{}({})", func.name, args.join(", "));
        match func.fails {
            Some(e) => format!("(try {{ {call}? }} catch {{ e => sum_{}(e) }})", self.types[e].name),
            None => call,
        }
    }

    fn func_text(&self, id: usize) -> String {
        let f = &self.funcs[id];
        if id < SMALL && f.params.is_empty() && f.fails.is_none() && self.broken != Some(id) {
            if let Expr::Add(_, n) = &f.body {
                return format!(
                    "{}{}fn {}(x: u64) -> u64 {{ x + {} }}\n",
                    "\n".repeat(f.blank),
                    f.attr,
                    f.name,
                    self.expr_text(n)
                );
            }
        }
        let mut params = vec!["x: u64".to_string()];
        params.extend(f.params.iter().enumerate().map(|(i, ty)| format!("p{i}: {}", self.ty_text(ty))));
        let mut sum = vec![self.expr_text(&f.body)];
        sum.extend(f.params.iter().enumerate().map(|(i, ty)| self.read(ty, &format!("p{i}"))));
        if self.broken == Some(id) {
            sum.push("no_such_name".into());
        }
        let needs = if self.uses_rust(&f.body) { " needs { edited.Rust }" } else { "" };
        let (fails, fail) = match f.fails {
            Some(t) => {
                let name = &self.types[t].name;
                (format!(" fails {{ {name} }}"), format!("if x % 5 == 0 {{ fail make_{name}(x) }}; "))
            }
            None => Default::default(),
        };
        format!(
            "{}{}fn {}({}) -> u64{needs}{fails} {{ {fail}({}) % 10007 }}\n",
            "\n".repeat(f.blank),
            f.attr,
            f.name,
            params.join(", "),
            sum.join(" + ")
        )
    }

    fn test_text(&self, t: &Test) -> String {
        let body = self.expr_text(&t.body);
        let (open, close) =
            if self.uses_rust(&t.body) { ("provide { edited.Rust } { ", " }") } else { ("", "") };
        match t.check {
            Check::Say => format!("test \"{0}\" {{ {open}say(\"{0}\", {body}){close} }}\n", t.name),
            Check::Is(value) => {
                format!("test \"{}\" {{ {open}let r = {body}; assert r == {value}{close} }}\n", t.name)
            }
            Check::Seeded => format!(
                "test \"{}\"(seed: u64) {{ {open}let r = {body} + seed % 9; assert r == {body} + seed % 9 && r < 30000{close} }}\n",
                t.name
            ),
        }
    }

    pub fn files(&self) -> [String; 2] {
        let first = &self.types[0].name;
        let last = &self.types[self.types.len() - 1].name;
        let mut a = format!(
            "namespace app\n\
             pub trait Meas {{ fn meas(x: Self) -> u64 }}\n\
             fn total<X: Meas>(xs: [X]) -> u64 {{ let t: u64 = 0; for x in xs {{ t += Meas.meas(x) }}; t }}\n\
             fn id<X: std.Clone>(x: X) -> X {{ x.clone() }}\n\
             fn apply(x: u64, f: u64 -> u64) -> u64 {{ f(x) + f(1) }}\n\
             pub enum Tree {{ Leaf, Node {{ v: {last}, next: std.Box<Tree> }} }}\n\
             @inline(never) fn deep(t: Tree) -> u64 {{ match t {{ .Leaf => 1, .Node {{ v, next }} => sum_{last}(v) % 99 + deep(next.view_of()[0]) }} }}\n\
             fn chain(n: u64) -> u64 {{ let t = Tree.Leaf; for i in 0..n {{ t = .Node {{ v: make_{last}(i), next: std.Box.new(t) }} }}; deep(t) + std.mem.size_of<{first}>() }}\n\
             priv fn say(name: str, v: u64) needs {{ std.r#test.Asserts }} {{ std.r#test.assert_msg(false, \"$name=$v;\") }}\n"
        );
        let mut b = String::from("namespace app\n");
        for t in &self.types {
            a += &self.type_text(t);
        }
        for (name, c) in &self.consts {
            b += &self.const_text(name, c);
        }
        for id in 0..self.funcs.len() {
            let out = if self.funcs[id].file == 0 { &mut a } else { &mut b };
            *out += &self.func_text(id);
        }
        for t in &self.tests {
            let out = if t.file == 0 { &mut a } else { &mut b };
            *out += &self.test_text(t);
        }
        let mut calls = String::new();
        let mut lines = vec![];
        for (i, t) in self.tests.iter().filter(|t| !matches!(t.body, Expr::Beyond(_))).enumerate() {
            let needs = if self.uses_rust(&t.body) { " needs { edited.Rust }" } else { "" };
            writeln!(calls, "@inline(never) fn shown{i}() -> u64{needs} {{ {} }}", self.expr_text(&t.body))
                .unwrap();
            lines.push(format!("std.sys.Stdio.write_out(\"{}=${{shown{i}()}};\\n\")?", t.name));
        }
        b += &calls;
        writeln!(
            b,
            "pub fn main() fails {{ std.sys.IoError }} {{ provide {{ std.sys.Host }} {{ provide {{ edited.Rust }} {{ {} }} }} }}",
            lines.join("; ")
        )
        .unwrap();
        [a, b]
    }
}
