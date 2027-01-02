// refused: `Kind` cannot be a trait in Blood: `kind` gives a borrow that lives for ever, which no function of a trait in Blood can promise
#[blood::visible] pub trait Kind { fn kind(&self) -> &'static str; }
