use kumbukumbu_rag_sdk_rust::models::*;
use std::collections::HashMap;

#[tokio::main]
async fn main() -> kumbukumbu_rag_sdk_rust::Result<()> {
    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(std::env::var("KUMBUKUMBU_RAG_URL").unwrap_or("http://localhost:8000".into()))
        .api_key(std::env::var("KUMBUKUMBU_RAG_API_KEY").unwrap_or_default())
        .build()?;

    // Ingest documents
    let resp = client
        .ingest()
        .ingest(IngestRequest {
            documents: vec![
                DocumentInput {
                    id: "doc-1".into(),
                    text: "Rust is a systems programming language focused on safety.".into(),
                    metadata: HashMap::from([(
                        "topic".into(),
                        serde_json::Value::String("programming".into()),
                    )]),
                    ..Default::default()
                },
                DocumentInput {
                    id: "doc-2".into(),
                    text: "Python is great for data science and machine learning.".into(),
                    metadata: HashMap::from([(
                        "topic".into(),
                        serde_json::Value::String("programming".into()),
                    )]),
                    ..Default::default()
                },
            ],
            chunk_size: 256,
            overlap: 50,
            ..Default::default()
        })
        .await?;
    println!(
        "Ingested {} docs, {} chunks",
        resp.documents_processed, resp.chunks_created
    );

    // Search
    let search_resp = client
        .search()
        .search(SearchRequest {
            query: "systems programming safety".into(),
            k: 5,
            ..Default::default()
        })
        .await?;
    println!(
        "Search returned {} results in {:.1}ms",
        search_resp.results.len(),
        search_resp.latency_ms
    );
    for r in &search_resp.results {
        println!("  [{:.3}] {}: {}", r.score, r.id, r.text);
    }

    // Upsert a document (insert or replace)
    let upserted = client
        .document()
        .upsert(DocumentInput {
            id: "doc-3".into(),
            text: "Go is a compiled language designed for simplicity.".into(),
            metadata: HashMap::from([(
                "topic".into(),
                serde_json::Value::String("programming".into()),
            )]),
            ..Default::default()
        })
        .await?;
    println!("Upserted document: {} - {}", upserted.id, upserted.text);

    // Upsert again to demonstrate replace behavior
    let replaced = client
        .document()
        .upsert(DocumentInput {
            id: "doc-3".into(),
            text: "Go is a statically typed, compiled language from Google.".into(),
            metadata: HashMap::from([
                (
                    "topic".into(),
                    serde_json::Value::String("programming".into()),
                ),
                ("author".into(), serde_json::Value::String("Google".into())),
            ]),
            ..Default::default()
        })
        .await?;
    println!("Replaced doc-3: {}", replaced.text);

    // List documents
    let docs = client.document().list(Some(10), None).await?;
    println!("Total documents: {}", docs.total);

    // Get a single document
    let doc = client.document().get("doc-1").await?;
    println!("Document {}: {}", doc.id, doc.text);

    // Delete a document
    client.document().delete("doc-2").await?;
    println!("Deleted doc-2");

    Ok(())
}
