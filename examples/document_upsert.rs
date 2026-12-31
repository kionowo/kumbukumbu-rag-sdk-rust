use kumbukumbu_rag_sdk_rust::models::*;
use std::collections::HashMap;

#[tokio::main]
async fn main() -> kumbukumbu_rag_sdk_rust::Result<()> {
    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(std::env::var("KUMBUKUMBU_RAG_URL").unwrap_or("http://localhost:8000".into()))
        .api_key(std::env::var("KUMBUKUMBU_RAG_API_KEY").unwrap_or_default())
        .build()?;

    println!("=== Document Upsert Example ===\n");

    // Insert a new document
    println!("1. Inserting new document 'tech-1'...");
    let doc1 = client
        .document()
        .upsert(DocumentInput {
            id: "tech-1".into(),
            text: "Rust is a systems programming language.".into(),
            metadata: HashMap::from([
                ("language".into(), serde_json::Value::String("Rust".into())),
                (
                    "category".into(),
                    serde_json::Value::String("systems".into()),
                ),
            ]),
            ..Default::default()
        })
        .await?;
    println!("   Created: {} - {}", doc1.id, doc1.text);
    println!("   Metadata: {:?}\n", doc1.metadata);

    // Retrieve the document
    println!("2. Retrieving document 'tech-1'...");
    let fetched = client.document().get("tech-1").await?;
    println!("   Fetched: {}\n", fetched.text);

    // Update (replace) the document with same ID
    println!("3. Upserting 'tech-1' again (should replace)...");
    let doc2 = client
        .document()
        .upsert(DocumentInput {
            id: "tech-1".into(),
            text: "Rust is a fast and memory-safe systems programming language.".into(),
            metadata: HashMap::from([
                ("language".into(), serde_json::Value::String("Rust".into())),
                (
                    "category".into(),
                    serde_json::Value::String("systems".into()),
                ),
                ("updated".into(), serde_json::Value::String("true".into())),
            ]),
            ..Default::default()
        })
        .await?;
    println!("   Replaced: {}", doc2.text);
    println!("   Metadata: {:?}\n", doc2.metadata);

    // Verify the replacement
    println!("4. Verifying replacement...");
    let verify = client.document().get("tech-1").await?;
    println!("   Current text: {}", verify.text);
    println!(
        "   Has 'updated' field: {}\n",
        verify.metadata.contains_key("updated")
    );

    // Upsert multiple documents
    println!("5. Upserting additional documents...");
    for i in 2..=5 {
        let doc = client
            .document()
            .upsert(DocumentInput {
                id: format!("tech-{}", i),
                text: format!("Technology document number {}", i),
                metadata: HashMap::from([(
                    "index".into(),
                    serde_json::Value::String(i.to_string()),
                )]),
                ..Default::default()
            })
            .await?;
        println!("   Created: {}", doc.id);
    }

    // List all documents
    println!("\n6. Listing all documents...");
    let list = client.document().list(Some(10), None).await?;
    println!("   Total: {}", list.total);
    for doc in &list.documents {
        println!(
            "   - {}: {}",
            doc.id,
            doc.text.chars().take(50).collect::<String>()
        );
    }

    // Clean up
    println!("\n7. Cleaning up (deleting tech-1)...");
    client.document().delete("tech-1").await?;
    println!("   Deleted tech-1");

    println!("\n=== Example Complete ===");
    Ok(())
}
