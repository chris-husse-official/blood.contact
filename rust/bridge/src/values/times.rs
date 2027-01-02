//! `Instant` and `SystemTime` are readings of the clocks that Blood reads, too.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

super::everywhere! { Instant: at at_maybe at_pair at_all at_lent at_asked at_kept at_awaited AtHolder at_held at_changed }
super::everywhere! { SystemTime: wall wall_maybe wall_pair wall_all wall_lent wall_asked wall_kept wall_awaited WallHolder wall_held wall_changed }

#[cfg_attr(blood, blood::visible)]
pub fn now() -> Instant {
    Instant::now()
}

#[cfg_attr(blood, blood::visible)]
pub fn has_passed(deadline: Instant) -> bool {
    deadline <= Instant::now()
}

#[cfg_attr(blood, blood::visible)]
pub fn wall_now() -> SystemTime {
    SystemTime::now()
}

/// The milliseconds from 1970 to it, and how many it lies before that.
#[cfg_attr(blood, blood::visible)]
pub fn wall_millis(at: SystemTime) -> (u64, u64) {
    let millis = |from: SystemTime, to: SystemTime| to.duration_since(from).map_or(0, |d| d.as_millis() as u64);
    (millis(UNIX_EPOCH, at), millis(at, UNIX_EPOCH))
}

/// Further away than Blood can say: it gets the nearest that it can.
#[cfg_attr(blood, blood::visible)]
pub fn wall_far() -> (SystemTime, SystemTime) {
    let far = Duration::from_secs(1 << 40);
    (UNIX_EPOCH - far, UNIX_EPOCH + far)
}
