//! What a type parameter needs for a trait of the crate, as a text: `trait Key`, and `trait Weighter<1, 2>` if the trait has type
//! parameters. The numbers are those of the function's own parameters, or of the type's, and the view has their names.

use super::NEED;
use rustc_span::Symbol;
use std::collections::{BTreeSet, HashSet};
use std::sync::Mutex;

/// The text for the trait `name` with these parameters.
pub fn need(name: &str, of: &[usize]) -> &'static str {
    written(name, of.iter().map(usize::to_string))
}

fn written(name: &str, of: impl Iterator<Item = String>) -> &'static str {
    let of: Vec<_> = of.collect();
    kept(if of.is_empty() { format!("{NEED}{name}") } else { format!("{NEED}{name}<{}>", of.join(", ")) })
}

/// The name of the trait and its parameters, if the need is one for a trait of the crate.
pub fn parts(need: &str) -> Option<(&str, Vec<usize>)> {
    let own = need.strip_prefix(NEED)?;
    let Some((name, of)) = own.split_once('<') else { return Some((own, Vec::new())) };
    // In the view they are names.
    let numbers = of.trim_end_matches('>').split(", ").filter_map(|number| number.parse().ok());
    Some((name, numbers.collect()))
}

/// The need where its parameters have other numbers. `None` if one of them is not there.
pub fn moved(need: &'static str, to: impl Fn(usize) -> Option<usize>) -> Option<&'static str> {
    match parts(need) {
        Some((name, of)) if !of.is_empty() => {
            Some(self::need(name, &of.into_iter().map(to).collect::<Option<Vec<_>>>()?))
        }
        _ => Some(need),
    }
}

/// The need with the names of the parameters in place of their numbers.
pub fn with_names(need: &'static str, names: &[Symbol]) -> &'static str {
    match parts(need) {
        Some((name, of)) if !of.is_empty() => written(name, of.into_iter().map(|p| names[p].to_string())),
        _ => need,
    }
}

/// A trait that `needs` ask of one parameter with two sets of its own: the glue of a value has room for one.
pub fn asked_twice(needs: &BTreeSet<(usize, &'static str)>) -> Option<(usize, String)> {
    let mut seen = HashSet::new();
    let own = needs.iter().filter_map(|(p, need)| Some((*p, parts(need)?.0)));
    own.into_iter().find(|one| !seen.insert(*one)).map(|(p, name)| (p, name.to_string()))
}

/// The same text lives for ever. There is one for each bound of the crate.
fn kept(text: String) -> &'static str {
    let mut all = ALL.lock().expect("nothing panics with it");
    let all = all.get_or_insert_with(HashSet::new);
    match all.get(text.as_str()) {
        Some(known) => known,
        None => {
            let text: &'static str = text.leak();
            all.insert(text);
            text
        }
    }
}

static ALL: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
