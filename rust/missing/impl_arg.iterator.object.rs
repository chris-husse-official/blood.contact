// refused: `all` has the type `Vec<Row>`, which is no data
#[blood::visible]
pub struct Row(Vec<u8>);

#[blood::visible]
pub fn total<I>(all: I) -> usize
where
    I: IntoIterator<Item = Row>,
{
    all.into_iter().map(|x| x.0.len()).sum()
}
