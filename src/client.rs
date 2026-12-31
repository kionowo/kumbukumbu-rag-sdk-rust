use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE, LOCATION};
use tracing::debug;
use url::Url;

use crate::error::{Error, Result};
use crate::retry::{RetryConfig, RetryPolicy};

/// Builder for constructing a [`KumbukumbuRAGClient`] with custom configuration.
/// Not `Debug`: it holds the API key.
pub struct KumbukumbuRAGClientBuilder {
    base_url: Option<String>,
    timeout: Duration,
    connect_timeout: Duration,
    pool_max_idle_per_host: usize,
    retry_config: RetryConfig,
    api_key: Option<String>,
    tenant_id: String,
    app_id: String,
    workspace_id: Option<String>,
    extra_headers: HeaderMap,
}

impl KumbukumbuRAGClientBuilder {
    /// Create a new builder with sensible defaults.
    pub fn new() -> Self {
        Self {
            base_url: None,
            timeout: Duration::from_secs(30),
            connect_timeout: Duration::from_secs(5),
            pool_max_idle_per_host: 10,
            retry_config: RetryConfig::default(),
            api_key: None,
            tenant_id: "default_tenant".into(),
            app_id: "default_app".into(),
            workspace_id: None,
            extra_headers: HeaderMap::new(),
        }
    }

    /// Set extra HTTP headers merged after the built-in ones
    /// (`Content-Type`, `X-Tenant-ID`, `X-App-ID`, `Authorization`, `x-api-key`).
    /// Later entries override earlier ones.
    pub fn extra_headers(mut self, headers: HeaderMap) -> Self {
        self.extra_headers = headers;
        self
    }

    /// Set the base URL of the RAG compute server (e.g. `http://localhost:8000`).
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = Some(url.into());
        self
    }

    /// Set the request timeout (default 30s).
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Set the connection timeout (default 5s).
    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// Set the maximum number of idle connections per host (default 10).
    pub fn connection_pool_size(mut self, size: usize) -> Self {
        self.pool_max_idle_per_host = size;
        self
    }

    /// Configure retry behaviour.
    pub fn retry_config(mut self, config: RetryConfig) -> Self {
        self.retry_config = config;
        self
    }

    /// Set an API key sent via the `Authorization: Bearer <key>` header.
    pub fn api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());
        self
    }

    /// Set the tenant identifier the documents belong to (default: `default_tenant`).
    pub fn tenant_id(mut self, id: impl Into<String>) -> Self {
        self.tenant_id = id.into();
        self
    }

    /// Set the application identifier the documents belong to (default: `default_app`).
    pub fn app_id(mut self, id: impl Into<String>) -> Self {
        self.app_id = id.into();
        self
    }

    /// Work in one workspace of the tenant: writes are filed in it and reads see
    /// nothing else. Unset, reads see every workspace.
    pub fn workspace_id(mut self, id: impl Into<String>) -> Self {
        self.workspace_id = Some(id.into());
        self
    }

    /// Build the [`KumbukumbuRAGClient`]. Fails without a `base_url`, or on a
    /// value that cannot travel in a header.
    pub fn build(self) -> Result<KumbukumbuRAGClient> {
        let base_url_str = self
            .base_url
            .ok_or_else(|| Error::Config("base_url is required".into()))?;

        let base_url = Url::parse(&base_url_str)
            .map_err(|e| Error::Config(format!("invalid base_url: {e}")))?;

        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        // A name that cannot be sent is refused, never dropped: without its
        // header the request would land in the default tenant.
        headers.insert("X-Tenant-ID", header("tenant_id", &self.tenant_id)?);
        headers.insert("X-App-ID", header("app_id", &self.app_id)?);
        if let Some(ref id) = self.workspace_id {
            headers.insert("X-Workspace-ID", header("workspace_id", id)?);
        }
        if let Some(ref key) = self.api_key {
            let mut bearer = header("api_key", &format!("Bearer {key}"))?;
            let mut plain = header("api_key", key)?;
            // Kept out of any debug output.
            bearer.set_sensitive(true);
            plain.set_sensitive(true);
            headers.insert(AUTHORIZATION, bearer);
            headers.insert("x-api-key", plain);
        }
        // Merge extra headers last so callers can override built-ins.
        headers.extend(self.extra_headers);

        let http_client = reqwest::Client::builder()
            .timeout(self.timeout)
            .connect_timeout(self.connect_timeout)
            .pool_max_idle_per_host(self.pool_max_idle_per_host)
            .default_headers(headers)
            // The API key also travels in `x-api-key`, which reqwest would repeat
            // to whatever host a redirect names.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(Error::from)?;

        Ok(KumbukumbuRAGClient {
            base_url,
            http_client,
            retry_policy: RetryPolicy::new(self.retry_config),
            tenant_id: self.tenant_id,
            app_id: self.app_id,
        })
    }
}

fn header(name: &str, value: &str) -> Result<HeaderValue> {
    HeaderValue::from_str(value)
        .map_err(|_| Error::Config(format!("{name} holds a character no header can carry")))
}

impl Default for KumbukumbuRAGClientBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// HTTP client for the Kumbukumbu RAG server.
#[derive(Debug, Clone)]
pub struct KumbukumbuRAGClient {
    pub(crate) base_url: Url,
    pub(crate) http_client: reqwest::Client,
    pub(crate) retry_policy: RetryPolicy,
    pub(crate) tenant_id: String,
    pub(crate) app_id: String,
}

impl KumbukumbuRAGClient {
    /// Returns the base URL of this client.
    pub fn base_url(&self) -> &Url {
        &self.base_url
    }

    /// Returns the tenant ID.
    pub fn tenant_id(&self) -> &str {
        &self.tenant_id
    }

    /// Returns the app ID.
    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    /// Resolve a relative path against the base URL.
    pub fn url(&self, path: &str) -> String {
        let mut url = self.base_url.clone();
        // Ensure base path ends with /
        if !url.path().ends_with('/') {
            url.set_path(&format!("{}/", url.path()));
        }
        url.join(path)
            .map(|u| u.to_string())
            .unwrap_or_else(|_| format!("{}{}", self.base_url, path))
    }

    /// Perform a GET request with automatic retry.
    pub(crate) async fn get<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T> {
        let url = self.url(path);
        debug!(url = %url, "GET");
        self.retry_policy
            .execute(|| async {
                let resp = self
                    .http_client
                    .get(&url)
                    .send()
                    .await
                    .map_err(Error::from)?;
                Self::handle_response(resp).await
            })
            .await
    }

    /// Perform a GET request that returns raw text.
    pub(crate) async fn get_text(&self, path: &str) -> Result<String> {
        let url = self.url(path);
        debug!(url = %url, "GET (text)");
        self.retry_policy
            .execute(|| async {
                let resp = self
                    .http_client
                    .get(&url)
                    .send()
                    .await
                    .map_err(Error::from)?;
                let status = resp.status();
                if !status.is_success() {
                    return Err(Self::error_from_response(resp).await);
                }
                resp.text().await.map_err(Error::from)
            })
            .await
    }

    /// Perform a POST request with a JSON body and automatic retry.
    pub(crate) async fn post<B: serde::Serialize + Clone, T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let url = self.url(path);
        debug!(url = %url, "POST");
        let body = body.clone();
        self.retry_policy
            .execute(|| {
                let body = body.clone();
                let url = url.clone();
                async move {
                    let resp = self
                        .http_client
                        .post(&url)
                        .json(&body)
                        .send()
                        .await
                        .map_err(Error::from)?;
                    Self::handle_response(resp).await
                }
            })
            .await
    }

    /// Perform a POST that expects no meaningful response body.
    pub(crate) async fn post_empty<B: serde::Serialize + Clone>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<()> {
        let url = self.url(path);
        debug!(url = %url, "POST (empty response)");
        let body = body.clone();
        self.retry_policy
            .execute(|| {
                let body = body.clone();
                let url = url.clone();
                async move {
                    let resp = self
                        .http_client
                        .post(&url)
                        .json(&body)
                        .send()
                        .await
                        .map_err(Error::from)?;
                    let status = resp.status();
                    if !status.is_success() {
                        return Err(Self::error_from_response(resp).await);
                    }
                    Ok(())
                }
            })
            .await
    }

    /// Perform a DELETE request with automatic retry.
    pub(crate) async fn delete(&self, path: &str) -> Result<()> {
        let url = self.url(path);
        debug!(url = %url, "DELETE");
        self.retry_policy
            .execute(|| async {
                let resp = self
                    .http_client
                    .delete(&url)
                    .send()
                    .await
                    .map_err(Error::from)?;
                let status = resp.status();
                if !status.is_success() {
                    return Err(Self::error_from_response(resp).await);
                }
                Ok(())
            })
            .await
    }

    /// Deserialize a successful response or convert an error response.
    async fn handle_response<T: serde::de::DeserializeOwned>(resp: reqwest::Response) -> Result<T> {
        let status = resp.status();
        if !status.is_success() {
            return Err(Self::error_from_response(resp).await);
        }
        resp.json::<T>().await.map_err(|e| {
            if e.is_decode() {
                Error::Parse(format!("failed to deserialize response: {e}"))
            } else {
                Error::from(e)
            }
        })
    }

    /// Build an [`Error`] from a non-success HTTP response.
    async fn error_from_response(resp: reqwest::Response) -> Error {
        let status = resp.status().as_u16();
        if resp.status().is_redirection() {
            let to = resp.headers().get(LOCATION);
            let to = to.and_then(|to| to.to_str().ok()).unwrap_or("elsewhere");
            let message = format!("redirected to {to}: use that address as base_url");
            return Error::ServerError { status, message };
        }
        let body = resp.text().await.unwrap_or_default();
        // `error` on most routes, `message` on ingestion, plain text when the
        // body itself was refused.
        let message = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|json| {
                let told = json.get("error").or_else(|| json.get("message"))?;
                told.as_str().map(str::to_string)
            })
            .unwrap_or(body);

        if status == 404 {
            Error::NotFound(message)
        } else {
            Error::ServerError { status, message }
        }
    }
}
