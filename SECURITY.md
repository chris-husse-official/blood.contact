# Security

Please report a vulnerability privately: on the **Security** tab of this repository, "Report a vulnerability". Do not open an issue for it.

Of interest above all: a Blood program without `unsafe` that compiles and breaks the memory safety of Rust or Blood through an imported crate,
and anything in the install scripts or the release workflow that would let somebody else's code run.

Only the newest release and `main` get fixes. This is early software; known bugs are in [docs/status.md](docs/status.md).
