// refused: `Ipv4Addr` has no public method `LOCALHOST`, neither of its own nor from a trait that Blood knows. For a method of another trait, name that: `traits =
#[blood::expose(methods = [LOCALHOST])]
pub use std::net::Ipv4Addr;
