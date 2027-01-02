//! Its code in the wrappers, and its part of the view.

use crate::erased::{self, Parameter};
use crate::kinds::own_trait;
use crate::subset::Crate;

/// The type inside of a wrapper, where its number is a parameter of the function: `P0` for the first type.
pub fn path_of_any(p: usize, element: &Parameter) -> String {
    erased::path_of_any_size(p, element).replace(&format!("<N{p}, {p}>"), &format!("<{}, P{p}>", erased::WORDS))
}

/// The wrapper that gives a type of Blood its number.
pub fn source(symbol: &str, count: usize) -> String {
    SOURCE.replace("@COUNT@", &count.to_string()).replace("@SYMBOL@", symbol)
}

/// The first number that no operation of a glue has.
pub fn count_of_operations(krate: &Crate) -> usize {
    krate.own_traits.iter().flat_map(|of| &of.functions).map(|f| f.number + 1).fold(own_trait::FIRST, usize::max)
}

/// The operations of the glue for a value with the needs of `element`: the numbers of `kinds/element/any` and `kinds/serde/any.rs`.
/// Dropping, copying and moving lists are in each.
pub fn operations(element: &Parameter, krate: &Crate) -> Vec<usize> {
    let mut all = vec![0, 1, 6, 7, 8, 9];
    for need in &element.needs {
        match (*need, own_trait::need::parts(need)) {
            ("eq", _) => all.extend([2, 21]),
            ("ord", _) => all.extend([3, 13]),
            ("partial_ord", _) => all.push(13),
            ("hash", _) => all.extend([4, 5]),
            ("show", _) => all.extend([10, 11]),
            ("default", _) => all.push(12),
            ("write", _) => all.extend([16, 17, 18, 20]),
            ("read", _) => all.extend([17, 18, 19, 20]),
            (_, Some((name, _))) => {
                all.push(22);
                all.extend(krate.own_traits.iter().filter(|of| of.name == name).flat_map(|of| &of.functions).map(|f| f.number));
            }
            _ => {}
        }
    }
    all
}

/// Those that are there are never changed, so whoever reads one asks nobody.
const SOURCE: &str = r#"
    static TYPES: [[rt::sync::atomic::AtomicU64; 2]; @COUNT@] = [const { [const { rt::sync::atomic::AtomicU64::new(0) }; 2] }; @COUNT@];
    static KNOWN: rt::sync::atomic::AtomicUsize = rt::sync::atomic::AtomicUsize::new(0);
    static NEW: rt::sync::Mutex<()> = rt::sync::Mutex::new(());

    fn number(low: u64, high: u64) -> rt::option::Option<usize> {
        use rt::sync::atomic::Ordering::Relaxed;
        let known = KNOWN.load(rt::sync::atomic::Ordering::Acquire);
        TYPES[..known].iter().position(|of| of[0].load(Relaxed) == low && of[1].load(Relaxed) == high)
    }

    /// The number of the type of Blood with this identity.
    #[unsafe(no_mangle)]
    pub extern "C" fn @SYMBOL@(low: u64, high: u64) -> Reply {
        guard(|| {
            if let rt::option::Option::Some(i) = number(low, high) {
                return Reply { status: 0, word: i as u64 };
            }
            let _new = NEW.lock().unwrap_or_else(rt::sync::PoisonError::into_inner);
            let i = number(low, high).unwrap_or_else(|| {
                let i = KNOWN.load(rt::sync::atomic::Ordering::Relaxed);
                rt::assert!(
                    i < @COUNT@,
                    "the library tells @COUNT@ types of Blood apart, and this is one more: its bridge has to ask for more with `blood::tells_types`"
                );
                TYPES[i][0].store(low, rt::sync::atomic::Ordering::Relaxed);
                TYPES[i][1].store(high, rt::sync::atomic::Ordering::Relaxed);
                KNOWN.store(i + 1, rt::sync::atomic::Ordering::Release);
                i
            });
            Reply { status: 0, word: i as u64 }
        })
    }
"#;
