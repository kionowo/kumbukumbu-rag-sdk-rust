use crate::segment;

use crate::client::KumbukumbuRAGClient;
use crate::error::Result;
use crate::models::{Collection, CreateCollectionRequest, ListCollectionsResponse};

/// Service for managing collections.
pub struct CollectionService<'a> {
    client: &'a KumbukumbuRAGClient,
}

impl<'a> CollectionService<'a> {
    pub(crate) fn new(client: &'a KumbukumbuRAGClient) -> Self {
        Self { client }
    }

    /// List all collections.
    pub async fn list(&self) -> Result<ListCollectionsResponse> {
        self.client.get("collections").await
    }

    /// Create a new collection.
    pub async fn create(&self, name: &str) -> Result<Collection> {
        let body = CreateCollectionRequest {
            name: name.to_string(),
        };
        self.client.post("collections", &body).await
    }

    /// Get a collection by name.
    pub async fn get(&self, name: &str) -> Result<Collection> {
        let encoded_name = segment(name)?;
        self.client
            .get(&format!("collections/{encoded_name}"))
            .await
    }

    /// Delete a collection by name.
    pub async fn delete(&self, name: &str) -> Result<()> {
        let encoded_name = segment(name)?;
        self.client
            .delete(&format!("collections/{encoded_name}"))
            .await
    }
}
