//! What Rust gets for the same queries, as text.

use crate::SessionContext;

#[cfg_attr(blood, blood::visible)]
pub async fn native(ctx: &SessionContext, queries: Vec<String>) -> Vec<String> {
    let mut said = Vec::new();
    for query in &queries {
        said.push(match ctx.sql(query).await {
            Ok(frame) => frame.to_string().await.unwrap_or_else(|e| e.to_string()),
            Err(e) => e.to_string(),
        });
    }
    said
}
