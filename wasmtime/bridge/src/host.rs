//! Functions of Blood's that WebAssembly calls.

use crate::externals::to_vals;
use crate::{Caller, Context, Failure, Func, Linker, Reason, Store, Value};
use upstream::{AsContextMut, FuncType, Val};

fn answer(ty: &FuncType, given: Result<Vec<Value>, Reason>, results: &mut [Val]) -> upstream::Result<()> {
    let given = to_vals(&given?, ty.results())?;
    upstream::ensure!(given.len() == results.len(), "a host function gave {} values instead of {}", given.len(), results.len());
    results.iter_mut().zip(given).for_each(|(result, value)| *result = value);
    Ok(())
}

/// `Linker::func_new`. By hand: `&[Val]` and `&mut [Val]` in the closure, whose references Blood cannot see into.
#[cfg_attr(blood, blood::visible)]
pub fn func_new<T: 'static>(
    linker: &mut Linker<T>,
    module: &str,
    name: &str,
    ty: FuncType,
    f: impl Fn(Caller<'_, T>, Vec<Value>) -> Result<Vec<Value>, Reason> + Send + Sync + 'static,
) -> Result<(), Failure> {
    let results = ty.clone();
    linker.func_new(module, name, ty, move |caller, params, out| {
        answer(&results, f(caller, params.iter().map(Value::from).collect()), out)
    })?;
    Ok(())
}

/// `Func::new`. By hand: as `func_new`.
#[cfg_attr(blood, blood::visible)]
pub fn new_func<T: 'static>(
    context: &mut Context<'_, T>,
    ty: FuncType,
    f: impl Fn(Caller<'_, T>, Vec<Value>) -> Result<Vec<Value>, Reason> + Send + Sync + 'static,
) -> Func {
    let results = ty.clone();
    Func::new(context.as_context_mut(), ty, move |caller, params, out| {
        answer(&results, f(caller, params.iter().map(Value::from).collect()), out)
    })
}

/// `Linker::func_wrap` for each of these types. By hand: generic-traits (`IntoFunc`).
macro_rules! wraps {
    ($($name:ident($($x:ident: $ty:ty),*) -> $result:ty;)*) => { $(
        #[cfg_attr(blood, blood::visible)]
        pub fn $name<T: 'static>(
            linker: &mut Linker<T>,
            module: &str,
            name: &str,
            f: impl Fn(Caller<'_, T>, $($ty),*) -> Result<$result, Reason> + Send + Sync + 'static,
        ) -> Result<(), Failure> {
            linker.func_wrap(module, name, move |caller: Caller<'_, T>, $($x: $ty),*| -> upstream::Result<$result> {
                Ok(f(caller, $($x),*)?)
            })?;
            Ok(())
        }
    )* };
}

wraps! {
    wrap_0() -> ();
    wrap_i32(a: i32) -> ();
    wrap_i32_i32(a: i32, b: i32) -> ();
    wrap_0_to_i32() -> i32;
    wrap_i32_to_i32(a: i32) -> i32;
    wrap_i32_i32_to_i32(a: i32, b: i32) -> i32;
    wrap_i32x4_to_i32(a: i32, b: i32, c: i32, d: i32) -> i32;
    wrap_i64_to_i64(a: i64) -> i64;
    wrap_f64_to_f64(a: f64) -> f64;
}

/// `Store::epoch_deadline_callback`: the closure says for how many ticks to go on, or stops the call.
/// By hand: generic in `UpdateDeadline`, an enum with a future in it.
#[cfg_attr(blood, blood::visible)]
pub fn on_epoch<T: 'static>(store: &mut Store<T>, f: impl FnMut(Context<'_, T>) -> Result<u64, Reason> + Send + Sync + 'static) {
    let mut f = f;
    store.epoch_deadline_callback(move |context| Ok(upstream::UpdateDeadline::Continue(f(context)?)));
}
