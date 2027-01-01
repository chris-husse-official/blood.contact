//! What Rust gets for the same operations that a test in Blood makes, one line for each.

use crate::Operator;
use crate::ListOptions;

#[cfg_attr(blood, blood::visible)]
pub async fn native(op: &Operator) -> Vec<String> {
    let mut said = Vec::new();
    macro_rules! say { ($of:expr) => { said.push(match $of { Ok(x) => format!("{x}"), Err(e) => e.to_string() }) } }
    say!(op.write("a/one.txt", "first").await.map(|m| m.content_length()));
    say!(op.write("a/b/two.txt", "zażółć").await.map(|m| m.content_length()));
    say!(op.write("a/b/three.bin", vec![0u8; 70_000]).await.map(|m| m.content_length()));
    say!(op.stat("a/one.txt").await.map(|m| format!("{} {}", m.mode(), m.content_length())));
    say!(op.stat("a/none").await.map(|m| m.content_length()));
    say!(op.read("a/none").await.map(|b| b.len()));
    say!(op.read("a/b/two.txt").await.map(|b| String::from_utf8_lossy(&b.to_vec()).into_owned()));
    say!(op.read_with("a/one.txt").range(1..3).await.map(|b| String::from_utf8_lossy(&b.to_vec()).into_owned()));
    say!(op.read_with("a/one.txt").range(9..).await.map(|b| String::from_utf8_lossy(&b.to_vec()).into_owned()));
    say!(op.write("a/", "text").await.map(|m| m.content_length()));
    say!(op.create_dir("a/no-slash").await.map(|()| "created"));
    for recursive in [false, true] {
        let opts = ListOptions { recursive, ..Default::default() };
        say!(op.list_options("a/", opts).await.map(|all| {
            let mut all: Vec<_> = all.iter().map(|e| format!("{} {}", e.path(), e.metadata().mode())).collect();
            all.sort();
            all.join(", ")
        }));
    }
    say!(op.copy("a/one.txt", "a/four.txt").await.map(|m| m.content_length()));
    say!(op.rename("a/one.txt", "a/five.txt").await.map(|()| "renamed"));
    say!(op.exists("a/one.txt").await);
    say!(op.delete("a/b/two.txt").await.map(|()| "deleted"));
    say!(op.delete("a/b/two.txt").await.map(|()| "deleted"));
    say!(op.delete_options("a/", crate::DeleteOptions { recursive: true, ..Default::default() }).await.map(|()| "removed"));
    say!(op.exists("a/b/three.bin").await);
    said
}
