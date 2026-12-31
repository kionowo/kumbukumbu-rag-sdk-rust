use std::future::Future;
use std::time::Duration;

use rand::RngExt;
use tracing::warn;

use crate::error::Result;

/// Configuration for retry behaviour with exponential backoff.
#[derive(Debug, Clone)]
pub struct RetryConfig {
    /// Maximum number of attempts (including the initial one).
    pub max_attempts: u32,
    /// Delay before the first retry.
    pub initial_delay: Duration,
    /// Upper bound on delay between retries.
    pub max_delay: Duration,
    /// Multiplier applied to the delay after each attempt.
    pub backoff_multiplier: f64,
    /// Whether to add random jitter to the delay.
    pub jitter: bool,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            initial_delay: Duration::from_millis(500),
            max_delay: Duration::from_secs(30),
            backoff_multiplier: 2.0,
            jitter: true,
        }
    }
}

/// Retry policy that executes an async operation with exponential backoff.
#[derive(Debug, Clone)]
pub struct RetryPolicy {
    config: RetryConfig,
}

impl RetryPolicy {
    /// Create a new retry policy from the given config.
    pub fn new(config: RetryConfig) -> Self {
        Self { config }
    }

    /// Execute `op` with retries on transient errors.
    pub async fn execute<F, Fut, T>(&self, mut op: F) -> Result<T>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T>>,
    {
        let mut attempt = 0u32;
        loop {
            attempt += 1;
            match op().await {
                Ok(val) => return Ok(val),
                Err(e) if e.is_transient() && attempt < self.config.max_attempts => {
                    let delay = self.compute_delay(attempt);
                    warn!(
                        attempt,
                        max = self.config.max_attempts,
                        delay_ms = delay.as_millis() as u64,
                        error = %e,
                        "transient error, retrying"
                    );
                    tokio::time::sleep(delay).await;
                }
                Err(e) => return Err(e),
            }
        }
    }

    fn compute_delay(&self, attempt: u32) -> Duration {
        let base = self.config.initial_delay.as_millis() as f64
            * self.config.backoff_multiplier.powi((attempt - 1) as i32);
        let capped = base.min(self.config.max_delay.as_millis() as f64);

        let millis = if self.config.jitter {
            rand::rng().random_range(0.0..=capped)
        } else {
            capped
        };

        Duration::from_millis(millis as u64)
    }
}
