//! `TypedFunc`, by its parameters and its result.

use crate::{Context, Failure, Func};
use upstream::AsContextMut;

/// A type for each, which `Func::typed` gives and which is called without a look at the types. By hand: trait-parameters.
macro_rules! typed {
    ($($name:ident, $make:ident, $call:ident($($x:ident: $ty:ty),*) -> $result:ty;)*) => { $(
        #[cfg_attr(blood, blood::expose(methods = [func]))]
        pub type $name = upstream::TypedFunc<($($ty,)*), $result>;

        #[cfg_attr(blood, blood::visible)]
        pub fn $make<T: 'static>(func: &Func, context: &Context<'_, T>) -> Result<$name, Failure> {
            Ok(func.typed(context)?)
        }

        #[cfg_attr(blood, blood::visible)]
        pub fn $call<T: 'static>(func: &$name, context: &mut Context<'_, T>, $($x: $ty),*) -> Result<$result, Failure> {
            Ok(func.call(context.as_context_mut(), ($($x,)*))?)
        }
    )* };
}

typed! {
    Action, typed_action, call_action() -> ();
    ToI32, typed_to_i32, call_to_i32() -> i32;
    I32, typed_i32, call_i32(a: i32) -> i32;
    I32I32, typed_i32_i32, call_i32_i32(a: i32, b: i32) -> i32;
    I64, typed_i64, call_i64(a: i64) -> i64;
    F64, typed_f64, call_f64(a: f64) -> f64;
    I32I64ToBoth, typed_both, call_both(a: i32, b: i64) -> (i64, i32);
}
