// refused: `f` cannot be exposed
#[blood::visible] #[derive(PartialEq, Eq, Hash)] pub struct Key { pub at: Option<[u8; 2]> }
#[blood::visible] pub fn f(x: std::collections::HashMap<Key, u8>) { loop {} }
