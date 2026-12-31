# Kumbukumbu RAG SDK for Rust

Async client for the [Kumbukumbu RAG](https://github.com/kionowo/kumbukumbu-rag)
server: ingestion, search, documents and collections.

```bash
cargo add kumbukumbu-rag-sdk-rust
cargo add tokio --features macros,rt-multi-thread
```

Rust 1.88 or later.

A server to try it on:

```bash
docker run -p 8000:8000 -e KUMBUKUMBU_RAG_API_KEY=my-key -e KUMBUKUMBU_RAG_TRUSTED_GATEWAY=1 \
  -e PORT=8000 -e BIND_HOST=0.0.0.0 ghcr.io/kionowo/kumbukumbu-rag:0.1.1
```

## Use it

```rust,no_run
use kumbukumbu_rag_sdk_rust::{client, models::*};

#[tokio::main]
async fn main() -> kumbukumbu_rag_sdk_rust::Result<()> {
    let client = client()
        .base_url("http://localhost:8000")
        .api_key("my-key")
        .build()?;

    let mut document = DocumentInput::new("doc-1", "Rust is a systems programming language.");
    document.collection = Some("languages".into());
    client.ingest().ingest(IngestRequest::new(vec![document])).await?;

    let found = client.search().search(SearchRequest::new("systems programming")).await?;
    for result in found.results {
        println!("{:.3} {}: {}", result.score, result.id, result.text);
    }
    Ok(())
}
```

A search result carries the whole passage it found; server 0.1.0 cuts it to 100
characters. `client.document().get(&result.id)` returns the full document.

More in [examples](https://github.com/kionowo/kumbukumbu-rag-sdk-rust/tree/main/examples).

## The client

| Setting | Default | |
|---|---|---|
| `base_url` | required | |
| `api_key` | none | The server's `KUMBUKUMBU_RAG_API_KEY`; never shown in debug output |
| `tenant_id`, `app_id` | `default_tenant`, `default_app` | Whose documents these are |
| `workspace_id` | none | Part of a tenant; unset, reads see every workspace |
| `timeout`, `connect_timeout` | 30 s, 5 s | |
| `connection_pool_size` | 10 | Idle connections kept per host |
| `retry_config` | 3 attempts | After a timeout, a failed connection, or a 429, 502, 503 or 504 |
| `extra_headers` | none | Override the client's own |

Every request belongs to a tenant and an application, and may name a workspace.
The server trusts these names: they separate data, they do not prove who is
calling. If your users reach the server through you, set them on your side.

| Service | Methods |
|---|---|
| `client.ingest()` | `ingest`, `ingest_batch` |
| `client.search()` | `search`, `search_collection` |
| `client.document()` | `upsert`, `list`, `get`, `delete` |
| `client.collection()` | `create`, `list`, `get`, `delete` |
| `client.health()` | `health`, `liveness`, `readiness`, `info`, `metrics` |
| `client.admin()` | `reset` (deletes this tenant's documents in this application), `reset_tenant` (in all of them) |

An `IngestRequest` sets the `domain` and `collection` of the documents that name
none; a document's own win.

## Errors

`Error::NotFound` is a 404. `Error::ServerError { status, message }` is any other
refusal, in the server's words. `Error::Http` and `Error::Timeout` mean no answer
came, `Error::Parse` that it was not understood, and `Error::Config` that the
client cannot be built. `is_transient()` says whether trying again can help.

`Error` and the server's answers are `#[non_exhaustive]`: they can gain a variant
or a field without breaking your code.

## Versions

Until 1.0, a release that can break your code raises the middle number (0.1 to
0.2) and [CHANGELOG.md](CHANGELOG.md) says what to change; the last number
(0.1.0 to 0.1.1) is safe to take.

## License

[Apache-2.0](LICENSE).
