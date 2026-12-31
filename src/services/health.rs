use crate::client::KumbukumbuRAGClient;
use crate::error::Result;
use crate::models::{HealthResponse, InfoResponse, LivenessResponse, ReadinessResponse};

/// Service for health and monitoring endpoints.
pub struct HealthService<'a> {
    client: &'a KumbukumbuRAGClient,
}

impl<'a> HealthService<'a> {
    pub(crate) fn new(client: &'a KumbukumbuRAGClient) -> Self {
        Self { client }
    }

    /// Get the health status of the server.
    pub async fn health(&self) -> Result<HealthResponse> {
        self.client.get("health").await
    }

    /// Kubernetes-style liveness probe.
    pub async fn liveness(&self) -> Result<LivenessResponse> {
        self.client.get("health/live").await
    }

    /// Kubernetes-style readiness probe.
    pub async fn readiness(&self) -> Result<ReadinessResponse> {
        self.client.get("health/ready").await
    }

    /// Get Prometheus-format metrics as raw text.
    pub async fn metrics(&self) -> Result<String> {
        self.client.get_text("metrics").await
    }

    /// Get system info (name, version, OS, arch).
    pub async fn info(&self) -> Result<InfoResponse> {
        self.client.get("info").await
    }
}
