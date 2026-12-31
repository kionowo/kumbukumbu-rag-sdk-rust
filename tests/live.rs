//! Against a real server, with `KUMBUKUMBU_RAG_URL` and `KUMBUKUMBU_RAG_API_KEY`:
//! `cargo test --test live -- --ignored`. It deletes what its own tenant holds.

use kumbukumbu_rag_sdk_rust::{client, models::*, Error, KumbukumbuRAGClient};

fn connect(workspace: Option<&str>) -> KumbukumbuRAGClient {
    let url = std::env::var("KUMBUKUMBU_RAG_URL").unwrap_or("http://localhost:8000".into());
    let mut builder = client().base_url(url).tenant_id("sdk-rust-live");
    if let Ok(key) = std::env::var("KUMBUKUMBU_RAG_API_KEY") {
        builder = builder.api_key(key);
    }
    if let Some(id) = workspace {
        builder = builder.workspace_id(id);
    }
    builder.build().unwrap()
}

#[tokio::test]
#[ignore = "needs a server"]
async fn the_whole_api() {
    let c = connect(None);
    c.admin().reset_tenant().await.unwrap();
    assert_eq!(c.health().health().await.unwrap().status, "healthy");
    assert!(c.health().liveness().await.unwrap().live);
    assert!(c.health().readiness().await.unwrap().ready);
    c.health().info().await.unwrap();
    assert!(!c.health().metrics().await.unwrap().is_empty());

    // A document's own collection wins over the request's.
    let mut own = DocumentInput::new("a/b é", "filed apart");
    own.collection = Some("own".into());
    own.domain = Some("law".into());
    let mut request = IngestRequest::new(vec![own, DocumentInput::new("shared", "filed there")]);
    request.collection = Some("shared".into());
    assert_eq!(
        c.ingest()
            .ingest(request.clone())
            .await
            .unwrap()
            .documents_processed,
        2
    );
    c.ingest().ingest_batch(request).await.unwrap();
    let stored = c.document().get("a/b é").await.unwrap();
    assert_eq!(stored.collection.as_deref(), Some("own"));
    assert_eq!(stored.domain.as_deref(), Some("law"));
    let shared = c.document().get("shared").await.unwrap();
    assert_eq!(shared.collection.as_deref(), Some("shared"));

    let found = c
        .search()
        .search(SearchRequest::new("filed"))
        .await
        .unwrap();
    assert_eq!(found.results.len(), 2);
    let found = c
        .search()
        .search_collection("own", SearchRequest::new("filed"))
        .await
        .unwrap();
    assert_eq!(found.results.len(), 1);

    c.document()
        .upsert(DocumentInput::new("one", "first"))
        .await
        .unwrap();
    let replaced = c
        .document()
        .upsert(DocumentInput::new("one", "second"))
        .await
        .unwrap();
    assert_eq!(replaced.text, "second");
    assert_eq!(c.document().list(Some(10), Some(0)).await.unwrap().total, 3);
    c.document().delete("one").await.unwrap();
    assert!(matches!(
        c.document().get("one").await,
        Err(Error::NotFound(_))
    ));

    c.collection().create("made").await.unwrap();
    assert_eq!(c.collection().get("made").await.unwrap().document_count, 0);
    assert_eq!(c.collection().list().await.unwrap().collections.len(), 3);
    c.collection().delete("made").await.unwrap();

    // A workspace sees its own documents only.
    let w = connect(Some("w1"));
    w.document()
        .upsert(DocumentInput::new("in-w1", "apart"))
        .await
        .unwrap();
    assert_eq!(w.document().list(None, None).await.unwrap().total, 1);

    let mut wrong = IngestRequest::new(vec![DocumentInput::new("x", "x")]);
    (wrong.chunk_size, wrong.overlap) = (10, 20);
    let refused = c.ingest().ingest(wrong).await.unwrap_err();
    assert!(refused.to_string().contains("overlap"), "{refused}");

    c.admin().reset().await.unwrap();
    c.admin().reset_tenant().await.unwrap();
    assert_eq!(c.document().list(None, None).await.unwrap().total, 0);
}
