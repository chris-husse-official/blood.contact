//! Exposes the tokenizer of `tiktoken-rs`: lists and texts that a result owns, an error that is plain data
//! and one that is not.

/// `decode` fails with an `anyhow::Error`, of which Blood gets the text.
#[cfg_attr(blood, blood::expose(methods = [encode_ordinary, decode_bytes, decode]))]
pub use tiktoken_rs::CoreBPE;

#[cfg_attr(blood, blood::expose)]
pub use tiktoken_rs::DecodeKeyError;

/// A new tokenizer for `cl100k_base`. Takes a while: it reads a table of 100,000 entries.
#[cfg_attr(blood, blood::visible)]
pub fn cl100k() -> Result<CoreBPE, String> {
    tiktoken_rs::cl100k_base().map_err(|e| e.to_string())
}

/// What `encode_ordinary` has to return, without a tokenizer that has been through Blood.
#[cfg_attr(blood, blood::visible)]
pub fn oracle_encode(text: &str) -> Vec<u32> {
    tiktoken_rs::cl100k_base_singleton().encode_ordinary(text)
}
