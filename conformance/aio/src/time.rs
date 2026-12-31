//! Clocks. A `timeout` around any operation is `wait_timeout` in Blood.

use tokio_stream::wrappers::IntervalStream;

pub use tokio_stream::StreamExt;

#[cfg_attr(blood, blood::expose)]
pub use tokio::time::Instant;
#[cfg_attr(blood, blood::expose)]
pub use tokio::time::Interval;
#[cfg_attr(blood, blood::expose)]
pub use tokio::time::MissedTickBehavior;
#[cfg_attr(blood, blood::expose)]
pub use tokio::time::interval;
#[cfg_attr(blood, blood::expose)]
pub use tokio::time::interval_at;
#[cfg_attr(blood, blood::expose)]
pub use tokio::time::sleep;
#[cfg_attr(blood, blood::expose)]
pub use tokio::time::sleep_until;

#[cfg_attr(blood, blood::expose(methods = [new, next], traits = [StreamExt]))]
pub type Ticks = IntervalStream;
