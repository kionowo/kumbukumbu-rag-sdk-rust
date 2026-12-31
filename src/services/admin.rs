use crate::client::KumbukumbuRAGClient;
use crate::error::Result;

/// Service for administrative operations.
pub struct AdminService<'a> {
    client: &'a KumbukumbuRAGClient,
}

impl<'a> AdminService<'a> {
    pub(crate) fn new(client: &'a KumbukumbuRAGClient) -> Self {
        Self { client }
    }

    /// Delete everything of this client's tenant in its application.
    pub async fn reset(&self) -> Result<()> {
        self.client
            .post_empty("admin/reset", &serde_json::json!({}))
            .await
    }

    /// Delete everything of this client's tenant, in every application.
    pub async fn reset_tenant(&self) -> Result<()> {
        self.client
            .post_empty("admin/tenant-reset", &serde_json::json!({}))
            .await
    }
}
