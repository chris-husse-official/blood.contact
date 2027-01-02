//! Packed structs, whose fields have no alignment: each is read as a copy. In lists and the like, too.

#[cfg_attr(blood, blood::visible)]
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct PackedRow {
    pub tag: u8,
    pub at: u64,
    pub part: (u16, bool),
    pub maybe: Option<u32>,
}

#[cfg_attr(blood, blood::visible)]
pub struct PackedRows(Vec<PackedRow>);

impl PackedRows {
    pub fn new(rows: Vec<PackedRow>) -> PackedRows {
        PackedRows(rows)
    }

    /// Every field of every row, the other way round.
    pub fn turned(&self) -> Vec<PackedRow> {
        self.0.iter().rev().copied().collect()
    }

    pub fn all(&self) -> &[PackedRow] {
        &self.0
    }

    pub fn first(&self) -> Option<&PackedRow> {
        self.0.first()
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn packed_sum(rows: &[PackedRow], boxed: Option<Box<PackedRow>>) -> u64 {
    rows.iter().chain(boxed.as_deref()).map(|row| row.tag as u64 + row.at + { row.part }.0 as u64).sum()
}
