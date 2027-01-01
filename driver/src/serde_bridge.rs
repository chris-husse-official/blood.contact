// The text of `kinds/serde/runtime.rs` as one module, for `conformance/formats`, which tests it against what serde's own
// derive does. No part of the driver: that puts the same files into the crate, one after the other.

include!("kinds/serde/bridge/head.rs");
include!("kinds/serde/bridge/description.rs");
include!("kinds/serde/bridge/value.rs");
include!("kinds/serde/bridge/data.rs");
include!("kinds/serde/bridge/writer.rs");
include!("kinds/serde/bridge/reader.rs");
include!("kinds/serde/bridge/records.rs");
include!("kinds/serde/bridge/enums.rs");
include!("kinds/serde/bridge/content.rs");
