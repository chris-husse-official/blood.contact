// refused: the result `Arc<K>` is generic
#[blood::visible]
pub struct Shared<K> { all: Vec<std::sync::Arc<K>> }
impl<K> Shared<K> { pub fn next(&mut self) -> Option<std::sync::Arc<K>> { self.all.pop() } }
