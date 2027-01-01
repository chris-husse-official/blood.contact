//! What Rust gets from the same calls, for the tests to compare with.

use upstream::{Config, Engine, Instance, Module, Store};

/// The fuel that each call of `fibonacci` in `text` takes, for 1, 2 and so on, until one takes more than there is.
#[cfg_attr(blood, blood::visible)]
pub fn oracle_fuel(text: &str, fuel: u64) -> Vec<u64> {
    let engine = Engine::new(Config::new().consume_fuel(true)).unwrap();
    let module = Module::new(&engine, text).unwrap();
    let mut store = Store::new(&engine, ());
    store.set_fuel(fuel).unwrap();
    let instance = Instance::new(&mut store, &module, &[]).unwrap();
    let fibonacci = instance.get_typed_func::<i32, i32>(&mut store, "fibonacci").unwrap();
    let mut burned = Vec::new();
    for n in 1.. {
        store.set_fuel(fuel).unwrap();
        if fibonacci.call(&mut store, n).is_err() {
            break;
        }
        burned.push(fuel - store.get_fuel().unwrap());
    }
    burned
}

/// Reads what nobody has mapped, as a bug in C would.
#[cfg_attr(blood, blood::visible)]
pub fn fault() -> u64 {
    unsafe { std::ptr::without_provenance::<u64>(8).read_volatile() }
}

/// The bytes that `malloc` has given out and not got back, for a test that nothing is left behind. 0 where that is not
/// known.
#[cfg_attr(blood, blood::visible)]
pub fn heap_in_use() -> u64 {
    #[cfg(target_env = "gnu")]
    {
        #[repr(C)]
        struct Info([usize; 10]);
        unsafe extern "C" {
            safe fn mallinfo2() -> Info;
        }
        let Info(all) = mallinfo2();
        // `uordblks`, and `hblkhd` for the blocks that are mapped.
        (all[7] + all[4]) as u64
    }
    #[cfg(not(target_env = "gnu"))]
    0
}
