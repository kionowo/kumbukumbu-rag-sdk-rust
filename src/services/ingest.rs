use crate::client::KumbukumbuRAGClient;
use crate::error::Result;
use crate::models::{IngestRequest, IngestResponse};

/// Service for ingesting documents.
pub struct IngestService<'a> {
    client: &'a KumbukumbuRAGClient,
}

impl<'a> IngestService<'a> {
    pub(crate) fn new(client: &'a KumbukumbuRAGClient) -> Self {
        Self { client }
    }

    /// Ingest documents into the store.
    pub async fn ingest(&self, request: IngestRequest) -> Result<IngestResponse> {
        self.client.post("ingest", &request).await
    }

    /// Batch-ingest documents.
    pub async fn ingest_batch(&self, request: IngestRequest) -> Result<IngestResponse> {
        self.client.post("ingest/batch", &request).await
    }
}
