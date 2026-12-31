# Contributing

Bug reports, documentation fixes and code are welcome. For a large change, open
an issue first.

Stable Rust. These are the commands CI runs:

```bash
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The tests against a real server are run by hand. They delete what their tenant
holds, so use a server made for that:

```bash
export KUMBUKUMBU_RAG_URL=http://localhost:8000 KUMBUKUMBU_RAG_API_KEY=my-key
cargo test --test live -- --ignored
```

Contributions are accepted under the [Apache License 2.0](LICENSE).
