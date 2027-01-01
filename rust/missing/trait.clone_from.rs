// refused: `Bytes` has no public method `clone_from`, neither of its own nor from a trait that Blood knows. For a method of another trait, name that: `traits = [
#[blood::expose(methods = [clone_from])]
pub type Bytes = std::collections::VecDeque<u8>;
