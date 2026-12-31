use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

// ---------------------------------------------------------------------------
// Request models
// ---------------------------------------------------------------------------

/// A single document to ingest.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocumentInput {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub metadata: HashMap<String, Value>,
    /// Tag for scoped search; the request's own when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    /// Collection to file it in; the request's own when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
}

impl DocumentInput {
    /// A document with no metadata, domain or collection.
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            ..Self::default()
        }
    }
}

/// Request body for `POST /ingest` and `POST /ingest/batch`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestRequest {
    pub documents: Vec<DocumentInput>,
    /// Characters per chunk.
    #[serde(default = "default_chunk_size")]
    pub chunk_size: usize,
    /// Characters two consecutive chunks share; less than `chunk_size`.
    #[serde(default = "default_overlap")]
    pub overlap: usize,
    /// Domain of the documents that name none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    /// Collection of the documents that name none. The server creates it if it
    /// does not exist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
}

impl IngestRequest {
    /// `documents` with the server's own chunking.
    pub fn new(documents: Vec<DocumentInput>) -> Self {
        Self {
            documents,
            ..Self::default()
        }
    }
}

impl Default for IngestRequest {
    fn default() -> Self {
        Self {
            documents: Vec::new(),
            chunk_size: default_chunk_size(),
            overlap: default_overlap(),
            domain: None,
            collection: None,
        }
    }
}

fn default_chunk_size() -> usize {
    256
}
fn default_overlap() -> usize {
    50
}

/// Request body for `POST /search`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchRequest {
    pub query: String,
    /// How many results to return.
    #[serde(default = "default_k")]
    pub k: usize,
    /// Leave out the results that score less.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f32>,
    /// Search the documents of this domain only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    /// Order the candidates with the server's reranker. A server without one
    /// refuses the request (501).
    #[serde(default)]
    pub rerank: bool,
}

impl SearchRequest {
    /// The five best results for `query`.
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            ..Self::default()
        }
    }
}

impl Default for SearchRequest {
    fn default() -> Self {
        Self {
            query: String::new(),
            k: default_k(),
            threshold: None,
            domain: None,
            rerank: false,
        }
    }
}

fn default_k() -> usize {
    5
}

/// Request body for `POST /collections`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCollectionRequest {
    pub name: String,
}

// ---------------------------------------------------------------------------
// Response models
// ---------------------------------------------------------------------------

/// Response from `POST /ingest` and `POST /ingest/batch`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct IngestResponse {
    pub success: bool,
    pub message: String,
    pub documents_processed: usize,
    pub chunks_created: usize,
}

/// A single search result.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SearchResult {
    pub id: String,
    pub score: f32,
    pub text: String,
    pub metadata: HashMap<String, Value>,
}

/// Response from `POST /search`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SearchResponse {
    pub query: String,
    pub results: Vec<SearchResult>,
    pub latency_ms: f64,
    /// Whether the server reranked these results.
    #[serde(default)]
    pub reranked: bool,
}

/// A stored document.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Document {
    pub id: String,
    pub text: String,
    pub metadata: HashMap<String, Value>,
    #[serde(default)]
    pub workspace_id: Option<String>,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub collection: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

/// Response from `GET /documents`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ListDocumentsResponse {
    pub documents: Vec<Document>,
    pub total: usize,
    pub limit: usize,
    pub offset: usize,
}

/// A collection of documents.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Collection {
    pub name: String,
    pub document_count: usize,
    pub created_at: String,
    #[serde(default)]
    pub workspace_id: Option<String>,
}

/// Response from `GET /collections`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ListCollectionsResponse {
    pub collections: Vec<Collection>,
}

/// Response from `GET /health`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub uptime_seconds: u64,
    pub timestamp: u64,
}

/// Response from `GET /health/live`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LivenessResponse {
    pub live: bool,
}

/// Response from `GET /health/ready`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ReadinessResponse {
    pub ready: bool,
    pub checks: HashMap<String, bool>,
}

/// Response from `GET /info`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct InfoResponse {
    pub name: String,
    pub version: String,
    pub os: String,
    pub arch: String,
}
