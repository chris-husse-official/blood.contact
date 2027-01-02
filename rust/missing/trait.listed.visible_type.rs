// refused: `blood::visible` takes no arguments, except `data` or `one_owner` on a struct or an enum
#[blood::visible(traits = [Clone])] #[derive(Clone)] pub struct X { v: u8 }
