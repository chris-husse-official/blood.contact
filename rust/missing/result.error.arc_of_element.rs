// refused: the text of the error `Arc<E>` has that of a value of Blood in it
use std::sync::Arc;

#[blood::visible]
pub fn get_with<E: Send + Sync + 'static>(f: impl FnOnce() -> Result<u64, E>) -> Result<u64, Arc<E>> {
    f().map_err(Arc::new)
}
