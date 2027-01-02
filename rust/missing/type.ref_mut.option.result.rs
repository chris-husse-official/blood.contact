// refused: the result `&mut Option<usize>` is `&mut`
#[blood::visible]
pub struct State(Option<usize>);

impl State {
    pub fn selected_mut(&mut self) -> &mut Option<usize> {
        &mut self.0
    }
}
