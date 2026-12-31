use kumbukumbu_rag_sdk_rust::models::*;

#[tokio::main]
async fn main() -> kumbukumbu_rag_sdk_rust::Result<()> {
    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(std::env::var("KUMBUKUMBU_RAG_URL").unwrap_or("http://localhost:8000".into()))
        .api_key(std::env::var("KUMBUKUMBU_RAG_API_KEY").unwrap_or_default())
        .build()?;

    // Create a collection
    let collection = client.collection().create("my-collection").await?;
    println!(
        "Created collection: {} ({})",
        collection.name, collection.created_at
    );

    // List all collections
    let list = client.collection().list().await?;
    println!("Collections:");
    for c in &list.collections {
        println!("  - {} ({} docs)", c.name, c.document_count);
    }

    // Get a specific collection
    let fetched = client.collection().get("my-collection").await?;
    println!(
        "Fetched: {} with {} docs",
        fetched.name, fetched.document_count
    );

    // Search within a collection
    let results = client
        .search()
        .search_collection(
            "my-collection",
            SearchRequest {
                query: "test query".into(),
                k: 5,
                ..Default::default()
            },
        )
        .await?;
    println!("Collection search: {} results", results.results.len());

    // Delete the collection
    client.collection().delete("my-collection").await?;
    println!("Deleted my-collection");

    Ok(())
}
