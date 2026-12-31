use crate::segment;

use crate::client::KumbukumbuRAGClient;
use crate::error::Result;
use crate::models::{Document, DocumentInput, ListDocumentsResponse};

/// Service for managing documents.
pub struct DocumentService<'a> {
    client: &'a KumbukumbuRAGClient,
}

impl<'a> DocumentService<'a> {
    pub(crate) fn new(client: &'a KumbukumbuRAGClient) -> Self {
        Self { client }
    }

    /// Upsert (insert or replace) a document.
    /// If a document with the same ID exists, it will be replaced.
    pub async fn upsert(&self, input: DocumentInput) -> Result<Document> {
        self.client.post("documents", &input).await
    }

    /// List documents with optional pagination.
    pub async fn list(
        &self,
        limit: Option<usize>,
        offset: Option<usize>,
    ) -> Result<ListDocumentsResponse> {
        let mut path = "documents".to_string();
        let mut params = Vec::new();
        if let Some(l) = limit {
            params.push(format!("limit={l}"));
        }
        if let Some(o) = offset {
            params.push(format!("offset={o}"));
        }
        if !params.is_empty() {
            path = format!("{}?{}", path, params.join("&"));
        }
        self.client.get(&path).await
    }

    /// Get a single document by ID.
    pub async fn get(&self, id: &str) -> Result<Document> {
        let encoded_id = segment(id)?;
        self.client.get(&format!("documents/{encoded_id}")).await
    }

    /// Delete a document by ID.
    pub async fn delete(&self, id: &str) -> Result<()> {
        let encoded_id = segment(id)?;
        self.client.delete(&format!("documents/{encoded_id}")).await
    }
}
