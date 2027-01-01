// refused: `blood::visible` takes no arguments, except `data` on a struct or an enum
#[blood::visible(traits = [Clone])] #[derive(Clone)] pub struct X { v: u8 }
