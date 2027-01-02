// refused: has the type `Arguments<'_>`, which is not exposed
#[blood::visible]
pub fn said(x: std::fmt::Arguments<'_>) -> String {
    x.to_string()
}
