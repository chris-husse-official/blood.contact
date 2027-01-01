//! Keys of one's own: `new_key_type!` makes a type of Rust's, so every one that the tests have is made here, and with it
//! its slot map.

use crate::{DefaultKey, KeyData};
use upstream::{Key as _, SlotMap, new_key_type};

new_key_type! {
    /// By hand: crate-traits.
    #[cfg_attr(blood, blood::visible)]
    pub struct PositionKey;

    /// By hand: crate-traits.
    #[cfg_attr(blood, blood::visible)]
    pub struct MessageKey;

    /// By hand: crate-traits.
    #[cfg_attr(blood, blood::visible)]
    pub struct PlayerKey;

    /// By hand: crate-traits.
    #[cfg_attr(blood, blood::visible)]
    pub struct MyKey;

    /// By hand: crate-traits.
    #[cfg_attr(blood, blood::visible)]
    pub struct RocketKey;

    /// By hand: crate-traits.
    #[cfg_attr(blood, blood::visible)]
    pub struct UserKey;

    /// By hand: crate-traits.
    #[cfg_attr(blood, blood::visible)]
    pub struct SavedKey;
}

#[cfg_attr(blood, blood::expose(methods = [with_key]))]
pub type PositionMap<V> = SlotMap<PositionKey, V>;
#[cfg_attr(blood, blood::expose(methods = [with_capacity_and_key, insert]))]
pub type MessageMap<V> = SlotMap<MessageKey, V>;
#[cfg_attr(blood, blood::expose(methods = [with_key]))]
pub type PlayerMap<V> = SlotMap<PlayerKey, V>;
#[cfg_attr(blood, blood::expose(methods = [with_key, insert]))]
pub type RocketMap<V> = SlotMap<RocketKey, V>;
#[cfg_attr(blood, blood::expose(methods = [with_key, insert]))]
pub type UserMap<V> = SlotMap<UserKey, V>;

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn rocket_key_from(data: KeyData) -> RocketKey {
    data.into()
}

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn user_key_from(data: KeyData) -> UserKey {
    data.into()
}

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn rocket_at<V>(map: &RocketMap<V>, key: RocketKey) -> &V {
    &map[key]
}

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn user_at<V>(map: &UserMap<V>, key: UserKey) -> &V {
    &map[key]
}

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn key_to_json(key: DefaultKey) -> Result<String, crate::JsonError> {
    serde_json::to_string(&key)
}

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn key_from_json(text: &str) -> Result<DefaultKey, crate::JsonError> {
    serde_json::from_str(text)
}

/// By hand: crate-traits.
#[cfg_attr(blood, blood::visible)]
pub fn my_key_null() -> MyKey {
    MyKey::null()
}

/// By hand: crate-traits.
#[cfg_attr(blood, blood::visible)]
pub fn my_key_is_null(key: MyKey) -> bool {
    key.is_null()
}

/// By hand: crate-traits.
#[cfg_attr(blood, blood::visible)]
pub fn my_key_data(key: MyKey) -> KeyData {
    key.data()
}

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn key_data_from_json(text: &str) -> Result<KeyData, crate::JsonError> {
    serde_json::from_str(text)
}

/// By hand: crate-traits.
#[cfg_attr(blood, blood::visible)]
pub fn user_key_data(key: UserKey) -> KeyData {
    key.data()
}

/// By hand: crate-traits.
#[cfg_attr(blood, blood::visible)]
pub fn rocket_key_data(key: RocketKey) -> KeyData {
    key.data()
}
