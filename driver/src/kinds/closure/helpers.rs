//! The functions that move a value between Rust and a closure of Blood's: `0put` and `0take`.

use super::Helped;
use crate::borrows::Source;
use crate::erased::Parameter;
use crate::subset::{Function, Object, Plain, PlainKind, Shape, Variant};

/// Names the helpers of all closures, and describes each as a function. One for a generic object has the type parameters of the
/// function that takes the closure, so these have to be settled.
pub fn helpers(prefix: &str, functions: &mut [Function]) -> Vec<Function> {
    let mut made = Helpers { prefix, symbols: Vec::new(), functions: Vec::new() };
    let parameters =
        functions.iter_mut().flat_map(|f| f.parameters.iter_mut().map(|(_, shape)| (shape, &f.elements)));
    for (shape, elements) in parameters {
        let Shape::Closure(closure) = shape else { continue };
        for given in &mut closure.parameters {
            if let Some(object) = given.shape.opaque() {
                given.taken = Some(made.take(object, elements));
            }
            if let Some(Helped { source, symbol }) = &mut given.changed {
                let path = format!(
                    "(|to: u64, value: {source}| unsafe {{ *(to as usize as *mut {source}) = value }})"
                );
                *symbol = made.put(path, &given.shape, elements_in(&given.shape, elements));
            }
        }
        let is_result = closure.error.is_some() && !closure.is_parted();
        // A helper that writes a whole `Result` has the type of its other part, too.
        let of_each = closure.answers().map(|answer| elements_in(&answer.shape, elements));
        let of_whole = of_each.max_by_key(Vec::len).unwrap_or_default();
        let answers =
            [(&mut closure.result, "Ok")].into_iter().chain(closure.error.as_mut().map(|e| (e, "Err")));
        for (answer, variant) in answers {
            let Some(Helped { source, symbol }) = &mut answer.put else { continue };
            let (value, of) = match is_result {
                true => (format!("rt::result::Result::{variant}(value)"), of_whole.clone()),
                false => ("value".into(), elements_in(&answer.shape, elements)),
            };
            let path =
                format!("(|to: u64, value| unsafe {{ (to as usize as *mut {source}).write({value}) }})");
            *symbol = made.put(path, &answer.shape, of);
        }
    }
    made.functions
}

/// `elements`, if an object in the value has any of them.
fn elements_in(value: &Shape, elements: &[Parameter]) -> Vec<Parameter> {
    if value.objects().iter().any(|object| !object.of.is_empty()) { elements.to_vec() } else { Vec::new() }
}

struct Helpers<'a> {
    prefix: &'a str,
    /// By what the helper does, and for which type parameters.
    symbols: Vec<(String, Vec<Parameter>, String)>,
    functions: Vec<Function>,
}

impl Helpers<'_> {
    fn put(&mut self, path: String, value: &Shape, elements: Vec<Parameter>) -> String {
        let parameters = vec![("to".into(), Shape::Scalar("u64")), ("value".into(), value.clone())];
        self.add("put", (path, elements), parameters, unit(), Vec::new())
    }

    fn take(&mut self, object: &Object, elements: &[Parameter]) -> String {
        let of = &object.path;
        // The value borrows for the length of the call only. What lends to it in Blood is one of its own locals.
        let (lender, lends) = match object.lifetimes {
            0 => ("", None),
            _ => (", _: &str", Some(("lender".into(), Shape::Str))),
        };
        let path = format!("(|from: u64{lender}| unsafe {{ (from as usize as *const {of}).read() }})");
        let parameters = [("from".into(), Shape::Scalar("u64"))].into_iter().chain(lends).collect();
        let borrows = vec![vec![Source { parameter: 1, lifetime: None }]; object.lifetimes];
        let result = Shape::Object(object.clone());
        self.add("take", (path, elements_in(&result, elements)), parameters, result, borrows)
    }

    fn add(
        &mut self,
        name: &str,
        (path, elements): (String, Vec<Parameter>),
        parameters: Vec<(String, Shape)>,
        result: Shape,
        borrows: Vec<Vec<Source>>,
    ) -> String {
        if let Some((.., symbol)) = self.symbols.iter().find(|(p, e, _)| (p, e) == (&path, &elements)) {
            return symbol.clone();
        }
        let name = format!("{name}{}", self.functions.len());
        let symbol = format!("{}__0{name}", self.prefix);
        self.symbols.push((path.clone(), elements.clone(), symbol.clone()));
        self.functions.push(Function {
            owner: None,
            name,
            path,
            symbol: symbol.clone(),
            lent_symbol: None,
            parameters,
            result,
            error: None,
            borrows,
            elements,
            generics: Vec::new(),
            awaited: None,
            around: Default::default(),
            is_turned: false,
            through: "",
            arrays: Vec::new(),
        });
        symbol
    }
}

pub fn unit() -> Shape {
    let unit = Variant { name: String::new(), path: String::new(), fields: Vec::new() };
    Shape::Plain(Plain { kind: PlainKind::Unit, variants: vec![unit] })
}
