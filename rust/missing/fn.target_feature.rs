// refused: `f` cannot be exposed: unsafe to call: expose a safe free function around it
#[blood::visible] #[target_feature(enable = "avx2")] pub fn f() {}
