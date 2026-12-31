use crate::segment;

use crate::client::KumbukumbuRAGClient;
use crate::error::Result;
use crate::models::{SearchRequest, SearchResponse};

/// Service for searching documents.
pub struct SearchService<'a> {
    client: &'a KumbukumbuRAGClient,
}

impl<'a> SearchService<'a> {
    pub(crate) fn new(client: &'a KumbukumbuRAGClient) -> Self {
        Self { client }
    }

    /// Search across all documents.
    pub async fn search(&self, request: SearchRequest) -> Result<SearchResponse> {
        self.client.post("search", &request).await
    }

    /// Search within a specific collection.
    pub async fn search_collection(
        &self,
        collection: &str,
        request: SearchRequest,
    ) -> Result<SearchResponse> {
        let encoded_collection = segment(collection)?;
        self.client
            .post(&format!("search/{encoded_collection}"), &request)
            .await
    }
}
