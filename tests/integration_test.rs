use kumbukumbu_rag_sdk_rust::{client, retry::RetryConfig, Error};
use std::time::Duration;

#[test]
fn builder_requires_base_url() {
    let result = client().build();
    assert!(result.is_err());
    match result.unwrap_err() {
        Error::Config(msg) => assert!(msg.contains("base_url")),
        other => panic!("expected Config error, got: {other}"),
    }
}

#[test]
fn builder_rejects_invalid_url() {
    let result = client().base_url("not a url").build();
    assert!(result.is_err());
    match result.unwrap_err() {
        Error::Config(msg) => assert!(msg.contains("invalid base_url")),
        other => panic!("expected Config error, got: {other}"),
    }
}

#[test]
fn builder_accepts_valid_url() {
    let c = client().base_url("http://localhost:8000").build().unwrap();
    assert_eq!(c.base_url().as_str(), "http://localhost:8000/");
}

#[test]
fn the_api_key_never_shows_in_debug_output() {
    let c = client()
        .base_url("http://localhost:8000")
        .api_key("test-key")
        .build()
        .unwrap();
    assert!(!format!("{c:?}").contains("test-key"));
}

#[test]
fn a_tenant_that_cannot_be_sent_is_refused() {
    let built = client()
        .base_url("http://localhost:8000")
        .tenant_id(
            "a
b",
        )
        .build();
    assert!(matches!(built, Err(Error::Config(m)) if m.contains("tenant_id")));
}

#[tokio::test]
async fn a_refusal_keeps_the_words_of_the_server() {
    use kumbukumbu_rag_sdk_rust::models::IngestRequest;
    for (body, said) in [
        (
            r#"{"success":false,"message":"too many chunks"}"#,
            "too many chunks",
        ),
        (r#"{"error":"no such thing"}"#, "no such thing"),
        ("length limit exceeded", "length limit exceeded"),
    ] {
        let mut server = mockito::Server::new_async().await;
        server
            .mock("POST", "/ingest")
            .with_status(413)
            .with_body(body)
            .create_async()
            .await;
        let c = client().base_url(server.url()).build().unwrap();
        let refused = c.ingest().ingest(IngestRequest::default()).await;
        assert!(
            matches!(&refused, Err(Error::ServerError { status: 413, message }) if message == said),
            "{refused:?}"
        );
    }
}

#[test]
fn builder_with_custom_timeouts() {
    let c = client()
        .base_url("http://localhost:8000")
        .timeout(Duration::from_secs(60))
        .connect_timeout(Duration::from_secs(10))
        .connection_pool_size(20)
        .build()
        .unwrap();
    assert_eq!(c.base_url().as_str(), "http://localhost:8000/");
}

#[test]
fn builder_with_custom_retry() {
    let config = RetryConfig {
        max_attempts: 5,
        initial_delay: Duration::from_millis(100),
        max_delay: Duration::from_secs(10),
        backoff_multiplier: 3.0,
        jitter: false,
    };
    let c = client()
        .base_url("http://localhost:8000")
        .retry_config(config)
        .build()
        .unwrap();
    assert_eq!(c.base_url().as_str(), "http://localhost:8000/");
}

#[test]
fn url_building() {
    let c = client().base_url("http://localhost:8000").build().unwrap();
    assert_eq!(c.url("health"), "http://localhost:8000/health");
    assert_eq!(
        c.url("documents/abc"),
        "http://localhost:8000/documents/abc"
    );
    assert_eq!(
        c.url("documents?limit=10&offset=0"),
        "http://localhost:8000/documents?limit=10&offset=0"
    );
}

#[test]
fn url_building_with_trailing_slash() {
    let c = client().base_url("http://localhost:8000/").build().unwrap();
    assert_eq!(c.url("health"), "http://localhost:8000/health");
}

#[test]
fn error_is_transient() {
    let timeout_err = Error::Timeout;
    assert!(timeout_err.is_transient());

    let not_found = Error::NotFound("doc-1".into());
    assert!(!not_found.is_transient());

    let server_503 = Error::ServerError {
        status: 503,
        message: "unavailable".into(),
    };
    assert!(server_503.is_transient());

    let server_400 = Error::ServerError {
        status: 400,
        message: "bad request".into(),
    };
    assert!(!server_400.is_transient());

    let config_err = Error::Config("bad".into());
    assert!(!config_err.is_transient());
}

#[tokio::test]
async fn retry_succeeds_on_transient_error() {
    use kumbukumbu_rag_sdk_rust::retry::RetryPolicy;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    let attempts = Arc::new(AtomicU32::new(0));
    let attempts_clone = attempts.clone();

    let policy = RetryPolicy::new(RetryConfig {
        max_attempts: 3,
        initial_delay: Duration::from_millis(10),
        max_delay: Duration::from_millis(50),
        backoff_multiplier: 2.0,
        jitter: false,
    });

    let result: kumbukumbu_rag_sdk_rust::Result<&str> = policy
        .execute(|| {
            let attempts = attempts_clone.clone();
            async move {
                let n = attempts.fetch_add(1, Ordering::SeqCst);
                if n < 2 {
                    Err(Error::Timeout)
                } else {
                    Ok("success")
                }
            }
        })
        .await;

    assert_eq!(result.unwrap(), "success");
    assert_eq!(attempts.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn retry_fails_on_permanent_error() {
    use kumbukumbu_rag_sdk_rust::retry::RetryPolicy;

    let policy = RetryPolicy::new(RetryConfig {
        max_attempts: 3,
        initial_delay: Duration::from_millis(10),
        max_delay: Duration::from_millis(50),
        backoff_multiplier: 2.0,
        jitter: false,
    });

    let result: kumbukumbu_rag_sdk_rust::Result<&str> = policy
        .execute(|| async { Err(Error::NotFound("nope".into())) })
        .await;

    assert!(result.is_err());
    assert!(!result.unwrap_err().is_transient());
}

#[tokio::test]
async fn document_upsert_mock() {
    use kumbukumbu_rag_sdk_rust::models::DocumentInput;
    use std::collections::HashMap;

    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    // Mock the POST /documents endpoint
    let _m = server
        .mock("POST", "/documents")
        .with_status(201)
        .with_header("content-type", "application/json")
        .with_body(r#"{"id":"test-doc","text":"test content","metadata":{"key":"value"}}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let input = DocumentInput {
        id: "test-doc".to_string(),
        text: "test content".to_string(),
        metadata: HashMap::from([(
            "key".to_string(),
            serde_json::Value::String("value".to_string()),
        )]),
        ..Default::default()
    };

    let result = client.document().upsert(input).await;
    assert!(result.is_ok());
    let doc = result.unwrap();
    assert_eq!(doc.id, "test-doc");
    assert_eq!(doc.text, "test content");
    assert_eq!(
        doc.metadata.get("key"),
        Some(&serde_json::Value::String("value".to_string()))
    );
}

#[tokio::test]
async fn document_upsert_replace_mock() {
    use kumbukumbu_rag_sdk_rust::models::DocumentInput;
    use std::collections::HashMap;

    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    // First upsert
    let _m1 = server
        .mock("POST", "/documents")
        .with_status(201)
        .with_header("content-type", "application/json")
        .with_body(r#"{"id":"doc-1","text":"original","metadata":{}}"#)
        .create_async()
        .await;

    // Second upsert (replace)
    let _m2 = server
        .mock("POST", "/documents")
        .with_status(201)
        .with_header("content-type", "application/json")
        .with_body(r#"{"id":"doc-1","text":"updated","metadata":{"updated":"true"}}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    // First insert
    let input1 = DocumentInput {
        id: "doc-1".to_string(),
        text: "original".to_string(),
        metadata: HashMap::new(),
        ..Default::default()
    };
    let doc1 = client.document().upsert(input1).await.unwrap();
    assert_eq!(doc1.text, "original");

    // Replace
    let input2 = DocumentInput {
        id: "doc-1".to_string(),
        text: "updated".to_string(),
        metadata: HashMap::from([(
            "updated".to_string(),
            serde_json::Value::String("true".to_string()),
        )]),
        ..Default::default()
    };
    let doc2 = client.document().upsert(input2).await.unwrap();
    assert_eq!(doc2.text, "updated");
    assert_eq!(
        doc2.metadata.get("updated"),
        Some(&serde_json::Value::String("true".to_string()))
    );
}

#[tokio::test]
async fn health_check_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("GET", "/health")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(
            r#"{"status":"healthy","version":"0.1.0","uptime_seconds":120,"timestamp":1700000000}"#,
        )
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let health = client.health().health().await.unwrap();
    assert_eq!(health.status, "healthy");
    assert_eq!(health.version, "0.1.0");
    assert_eq!(health.uptime_seconds, 120);
}

#[tokio::test]
async fn liveness_probe_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("GET", "/health/live")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"live":true}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let resp = client.health().liveness().await.unwrap();
    assert!(resp.live);
}

#[tokio::test]
async fn collection_create_and_list_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m_create = server
        .mock("POST", "/collections")
        .with_status(201)
        .with_header("content-type", "application/json")
        .with_body(r#"{"name":"test-col","document_count":0,"created_at":"2024-01-01T00:00:00Z"}"#)
        .create_async()
        .await;

    let _m_list = server
        .mock("GET", "/collections")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"collections":[{"name":"test-col","document_count":0,"created_at":"2024-01-01T00:00:00Z"}]}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let col = client.collection().create("test-col").await.unwrap();
    assert_eq!(col.name, "test-col");
    assert_eq!(col.document_count, 0);

    let list = client.collection().list().await.unwrap();
    assert_eq!(list.collections.len(), 1);
    assert_eq!(list.collections[0].name, "test-col");
}

#[tokio::test]
async fn search_mock() {
    use kumbukumbu_rag_sdk_rust::models::SearchRequest;

    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("POST", "/search")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"query":"rust","results":[{"id":"r1","score":0.95,"text":"Rust is fast","metadata":{}}],"latency_ms":1.5}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let req = SearchRequest {
        query: "rust".to_string(),
        k: 5,
        ..Default::default()
    };
    let resp = client.search().search(req).await.unwrap();
    assert_eq!(resp.query, "rust");
    assert_eq!(resp.results.len(), 1);
    assert_eq!(resp.results[0].id, "r1");
    assert!((resp.results[0].score - 0.95).abs() < f32::EPSILON);
}

#[tokio::test]
async fn server_error_returns_proper_error() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("GET", "/health")
        .with_status(500)
        .with_header("content-type", "application/json")
        .with_body(r#"{"error":"internal server error"}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .retry_config(RetryConfig {
            max_attempts: 1,
            initial_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(1),
            backoff_multiplier: 1.0,
            jitter: false,
        })
        .build()
        .unwrap();

    let result = client.health().health().await;
    assert!(result.is_err());
    match result.unwrap_err() {
        Error::ServerError { status, message } => {
            assert_eq!(status, 500);
            assert_eq!(message, "internal server error");
        }
        other => panic!("expected ServerError, got: {other}"),
    }
}

#[tokio::test]
async fn not_found_returns_not_found_error() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("GET", "/documents/missing-doc")
        .with_status(404)
        .with_header("content-type", "application/json")
        .with_body(r#"{"error":"document not found"}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .retry_config(RetryConfig {
            max_attempts: 1,
            initial_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(1),
            backoff_multiplier: 1.0,
            jitter: false,
        })
        .build()
        .unwrap();

    let result = client.document().get("missing-doc").await;
    assert!(result.is_err());
    match result.unwrap_err() {
        Error::NotFound(msg) => assert_eq!(msg, "document not found"),
        other => panic!("expected NotFound, got: {other}"),
    }
}

#[test]
fn builder_with_tenant_and_app_id() {
    let c = client()
        .base_url("http://localhost:8000")
        .tenant_id("tenant-abc")
        .app_id("app-xyz")
        .build()
        .unwrap();
    assert_eq!(c.tenant_id(), "tenant-abc");
    assert_eq!(c.app_id(), "app-xyz");
}

#[test]
fn builder_default_tenant_and_app_id() {
    let c = client().base_url("http://localhost:8000").build().unwrap();
    assert_eq!(c.tenant_id(), "default_tenant");
    assert_eq!(c.app_id(), "default_app");
}

#[test]
fn builder_default_impl() {
    use kumbukumbu_rag_sdk_rust::client::KumbukumbuRAGClientBuilder;
    let builder = KumbukumbuRAGClientBuilder::default();
    let c = builder.base_url("http://localhost:8000").build().unwrap();
    assert_eq!(c.base_url().as_str(), "http://localhost:8000/");
}

#[tokio::test]
async fn document_list_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("GET", "/documents?limit=10&offset=5")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"documents":[{"id":"d1","text":"hello","metadata":{}}],"total":1,"limit":10,"offset":5}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let resp = client.document().list(Some(10), Some(5)).await.unwrap();
    assert_eq!(resp.total, 1);
    assert_eq!(resp.documents[0].id, "d1");
}

#[tokio::test]
async fn document_list_no_params_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("GET", "/documents")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"documents":[],"total":0,"limit":20,"offset":0}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let resp = client.document().list(None, None).await.unwrap();
    assert_eq!(resp.total, 0);
}

#[tokio::test]
async fn document_get_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("GET", "/documents/doc-42")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"id":"doc-42","text":"test doc","metadata":{"k":"v"}}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let doc = client.document().get("doc-42").await.unwrap();
    assert_eq!(doc.id, "doc-42");
    assert_eq!(doc.text, "test doc");
}

#[tokio::test]
async fn document_delete_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("DELETE", "/documents/doc-99")
        .with_status(204)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    client.document().delete("doc-99").await.unwrap();
}

#[tokio::test]
async fn collection_get_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("GET", "/collections/my-col")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"name":"my-col","document_count":5,"created_at":"2024-01-01T00:00:00Z"}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let col = client.collection().get("my-col").await.unwrap();
    assert_eq!(col.name, "my-col");
    assert_eq!(col.document_count, 5);
}

#[tokio::test]
async fn collection_delete_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("DELETE", "/collections/old-col")
        .with_status(204)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    client.collection().delete("old-col").await.unwrap();
}

#[tokio::test]
async fn ingest_mock() {
    use kumbukumbu_rag_sdk_rust::models::{DocumentInput, IngestRequest};
    use std::collections::HashMap;

    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("POST", "/ingest")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"success":true,"message":"ok","documents_processed":1,"chunks_created":3}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let req = IngestRequest {
        documents: vec![DocumentInput {
            id: "d1".into(),
            text: "hello world".into(),
            metadata: HashMap::new(),
            ..Default::default()
        }],
        chunk_size: 256,
        overlap: 50,
        ..Default::default()
    };
    let resp = client.ingest().ingest(req).await.unwrap();
    assert!(resp.success);
    assert_eq!(resp.documents_processed, 1);
    assert_eq!(resp.chunks_created, 3);
}

#[tokio::test]
async fn ingest_batch_mock() {
    use kumbukumbu_rag_sdk_rust::models::{DocumentInput, IngestRequest};
    use std::collections::HashMap;

    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("POST", "/ingest/batch")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(
            r#"{"success":true,"message":"batch ok","documents_processed":2,"chunks_created":6}"#,
        )
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let req = IngestRequest {
        documents: vec![
            DocumentInput {
                id: "d1".into(),
                text: "one".into(),
                metadata: HashMap::new(),
                ..Default::default()
            },
            DocumentInput {
                id: "d2".into(),
                text: "two".into(),
                metadata: HashMap::new(),
                ..Default::default()
            },
        ],
        chunk_size: 256,
        overlap: 50,
        domain: Some("test-domain".into()),
        ..Default::default()
    };
    let resp = client.ingest().ingest_batch(req).await.unwrap();
    assert_eq!(resp.documents_processed, 2);
}

#[tokio::test]
async fn admin_reset_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("POST", "/admin/reset")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body("{}")
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    client.admin().reset().await.unwrap();
}

#[tokio::test]
async fn health_readiness_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("GET", "/health/ready")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"ready":true,"checks":{"db":true,"qdrant":true}}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let resp = client.health().readiness().await.unwrap();
    assert!(resp.ready);
    assert_eq!(resp.checks.get("db"), Some(&true));
}

#[tokio::test]
async fn health_info_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("GET", "/info")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"name":"kumbukumbu","version":"0.2.0","os":"linux","arch":"x86_64"}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let info = client.health().info().await.unwrap();
    assert_eq!(info.name, "kumbukumbu");
    assert_eq!(info.version, "0.2.0");
}

#[tokio::test]
async fn health_metrics_mock() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("GET", "/metrics")
        .with_status(200)
        .with_header("content-type", "text/plain")
        .with_body("# HELP docs Total documents\ndocs 42\n")
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let text = client.health().metrics().await.unwrap();
    assert!(text.contains("docs 42"));
}

#[tokio::test]
async fn search_collection_mock() {
    use kumbukumbu_rag_sdk_rust::models::SearchRequest;

    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("POST", "/search/my-col")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"query":"test","results":[],"latency_ms":0.5}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .build()
        .unwrap();

    let req = SearchRequest {
        query: "test".into(),
        k: 5,
        ..Default::default()
    };
    let resp = client
        .search()
        .search_collection("my-col", req)
        .await
        .unwrap();
    assert_eq!(resp.query, "test");
    assert!(resp.results.is_empty());
}

#[tokio::test]
async fn delete_error_returns_server_error() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("DELETE", "/documents/bad")
        .with_status(500)
        .with_header("content-type", "application/json")
        .with_body(r#"{"error":"internal error"}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .retry_config(RetryConfig {
            max_attempts: 1,
            initial_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(1),
            backoff_multiplier: 1.0,
            jitter: false,
        })
        .build()
        .unwrap();

    let result = client.document().delete("bad").await;
    assert!(result.is_err());
    match result.unwrap_err() {
        Error::ServerError { status, .. } => assert_eq!(status, 500),
        other => panic!("expected ServerError, got: {other}"),
    }
}

#[tokio::test]
async fn get_text_error_returns_server_error() {
    let mut server = mockito::Server::new_async().await;
    let mock_url = server.url();

    let _m = server
        .mock("GET", "/metrics")
        .with_status(503)
        .with_header("content-type", "application/json")
        .with_body(r#"{"error":"service unavailable"}"#)
        .create_async()
        .await;

    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(&mock_url)
        .retry_config(RetryConfig {
            max_attempts: 1,
            initial_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(1),
            backoff_multiplier: 1.0,
            jitter: false,
        })
        .build()
        .unwrap();

    let result = client.health().metrics().await;
    assert!(result.is_err());
}

#[test]
fn error_display_variants() {
    let parse_err = Error::Parse("bad json".into());
    assert!(format!("{parse_err}").contains("bad json"));

    let config_err = Error::Config("missing url".into());
    assert!(format!("{config_err}").contains("missing url"));
}

#[tokio::test]
async fn retry_with_jitter() {
    use kumbukumbu_rag_sdk_rust::retry::RetryPolicy;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    let attempts = Arc::new(AtomicU32::new(0));
    let attempts_clone = attempts.clone();

    let policy = RetryPolicy::new(RetryConfig {
        max_attempts: 3,
        initial_delay: Duration::from_millis(1),
        max_delay: Duration::from_millis(5),
        backoff_multiplier: 2.0,
        jitter: true,
    });

    let result: kumbukumbu_rag_sdk_rust::Result<&str> = policy
        .execute(|| {
            let attempts = attempts_clone.clone();
            async move {
                let n = attempts.fetch_add(1, Ordering::SeqCst);
                if n < 2 {
                    Err(Error::Timeout)
                } else {
                    Ok("ok")
                }
            }
        })
        .await;

    assert_eq!(result.unwrap(), "ok");
    assert_eq!(attempts.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn everything_the_caller_sets_reaches_the_server() {
    use kumbukumbu_rag_sdk_rust::models::{DocumentInput, IngestRequest, SearchRequest};
    let mut server = mockito::Server::new_async().await;
    let ingest = server
        .mock("POST", "/ingest")
        .match_header("x-workspace-id", "w1")
        .match_body(mockito::Matcher::Json(serde_json::json!({
            "documents": [{"id": "d", "text": "t", "metadata": {}, "domain": "law", "collection": "own"}],
            "chunk_size": 256, "overlap": 50, "collection": "shared"
        })))
        .with_body(r#"{"success":true,"message":"","documents_processed":1,"chunks_created":1}"#)
        .create_async()
        .await;
    let search = server
        .mock("POST", "/search")
        .match_body(mockito::Matcher::Json(
            serde_json::json!({"query": "q", "k": 5, "rerank": true}),
        ))
        .with_body(r#"{"query":"q","results":[],"latency_ms":1.0,"reranked":true}"#)
        .create_async()
        .await;
    let reset = server
        .mock("POST", "/admin/tenant-reset")
        .with_status(204)
        .create_async()
        .await;
    let c = client()
        .base_url(server.url())
        .workspace_id("w1")
        .build()
        .unwrap();

    let mut document = DocumentInput::new("d", "t");
    document.domain = Some("law".into());
    document.collection = Some("own".into());
    let mut request = IngestRequest::new(vec![document]);
    request.collection = Some("shared".into());
    c.ingest().ingest(request).await.unwrap();

    let mut query = SearchRequest::new("q");
    query.rerank = true;
    assert!(c.search().search(query).await.unwrap().reranked);
    c.admin().reset_tenant().await.unwrap();

    ingest.assert_async().await;
    search.assert_async().await;
    reset.assert_async().await;
}

#[tokio::test]
async fn a_redirect_does_not_carry_the_key_away() {
    let mut elsewhere = mockito::Server::new_async().await;
    let reached = elsewhere
        .mock("GET", mockito::Matcher::Any)
        .expect(0)
        .create_async()
        .await;
    let mut server = mockito::Server::new_async().await;
    server
        .mock("GET", "/health")
        .with_status(307)
        .with_header("location", &format!("{}/health", elsewhere.url()))
        .create_async()
        .await;
    let c = client()
        .base_url(server.url())
        .api_key("test-key")
        .build()
        .unwrap();
    let refused = c.health().health().await.unwrap_err();
    assert!(refused.to_string().contains(&elsewhere.url()), "{refused}");
    reached.assert_async().await;
}

#[tokio::test]
async fn a_name_stays_one_segment_of_the_path() {
    let mut server = mockito::Server::new_async().await;
    let asked = server
        .mock("DELETE", "/documents/..%5Ccollections%5Ckept")
        .with_status(200)
        .create_async()
        .await;
    let c = client().base_url(server.url()).build().unwrap();
    c.document().delete("..\\collections\\kept").await.unwrap();
    asked.assert_async().await;
    for name in ["", ".", ".."] {
        let refused = c.document().delete(name).await;
        assert!(matches!(refused, Err(Error::Config(_))), "{refused:?}");
    }
}
