// refused: `Bytes` has no public method `swap`, neither of its own nor from a trait that Blood knows. For a method of another trait, name that: `traits = [Trait]
#[blood::expose(methods = [swap])]
pub type Bytes = std::vec::Vec<std::cell::Cell<u8>>;
