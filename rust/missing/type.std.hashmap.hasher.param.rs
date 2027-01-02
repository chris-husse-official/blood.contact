// refused: `f` cannot be exposed: `x` has the type `HashMap<u8, u8, Seeded>`, which crosses to Blood only, as its hasher has no `Default`
pub struct Seeded(u64);
impl std::hash::BuildHasher for Seeded { type Hasher = std::hash::DefaultHasher; fn build_hasher(&self) -> Self::Hasher { loop {} } }
#[blood::visible] pub fn f(x: std::collections::HashMap<u8, u8, Seeded>) { loop {} }
