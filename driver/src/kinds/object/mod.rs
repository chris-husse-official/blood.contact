//! Types with something private in them. Blood holds their address, or their bytes if they are `Copy`.

pub mod boxed;
pub mod closure;
pub mod dynamic;
pub mod fields;
pub mod implemented;
pub mod lends;
pub mod listed;
pub mod make;
pub mod streamed;
pub mod take;
pub mod union;
