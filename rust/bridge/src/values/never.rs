//! Functions that do not return.

/// Ends the process if there is a code, and panics if there is none.
#[cfg_attr(blood, blood::visible)]
pub fn never_back(code: Option<i32>) -> ! {
    match code {
        Some(code) => std::process::exit(code),
        None => panic!("no way back"),
    }
}

#[cfg_attr(blood, blood::visible)]
pub struct NeverDone(String);

impl NeverDone {
    pub fn new(why: &str) -> Self {
        NeverDone(why.into())
    }

    pub fn fail(&self, with: &[u32]) -> ! {
        panic!("{} {with:?}", self.0)
    }

    pub fn finish(self) -> ! {
        panic!("{} at the end", self.0)
    }
}

#[cfg_attr(blood, blood::visible)]
pub async fn never_awaited(why: String) -> ! {
    panic!("{why}")
}
