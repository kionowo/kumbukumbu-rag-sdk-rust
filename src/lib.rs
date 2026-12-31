//! # Kumbukumbu RAG SDK for Rust
//!
//! An async client for the Kumbukumbu RAG server: ingestion, search, documents
//! and collections, with retries and one connection pool.
//!
//! ```rust,no_run
//! use kumbukumbu_rag_sdk_rust::{client, models::*};
//!
//! #[tokio::main]
//! async fn main() -> kumbukumbu_rag_sdk_rust::Result<()> {
//!     let client = client()
//!         .base_url("http://localhost:8000")
//!         .api_key("my-key")
//!         .build()?;
//!
//!     let mut document = DocumentInput::new("doc-1", "Rust is a systems programming language.");
//!     document.collection = Some("languages".into());
//!     client.ingest().ingest(IngestRequest::new(vec![document])).await?;
//!
//!     let found = client.search().search(SearchRequest::new("systems programming")).await?;
//!     for result in found.results {
//!         println!("{:.3} {}", result.score, result.text);
//!     }
//!     Ok(())
//! }
//! ```

use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};

/// What is unsafe inside one segment of a URL path. `\` is there because a URL
/// reads it as `/`.
const PATH_SEGMENT: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'/')
    .add(b'\\')
    .add(b'?')
    .add(b'#')
    .add(b'%');

/// `name` as one segment of a path. No URL can hold an empty segment, `.` or
/// `..`: sent, the request would reach another route.
pub(crate) fn segment(name: &str) -> Result<String> {
    if matches!(name, "" | "." | "..") {
        return Err(Error::Config(format!(
            "{name:?} cannot be asked for by name"
        )));
    }
    Ok(utf8_percent_encode(name, PATH_SEGMENT).to_string())
}

pub mod client;
pub mod error;
pub mod models;
pub mod retry;
pub mod services;

pub use client::{KumbukumbuRAGClient, KumbukumbuRAGClientBuilder};
pub use error::{Error, Result};

/// Create a new [`KumbukumbuRAGClientBuilder`].
pub fn client() -> KumbukumbuRAGClientBuilder {
    KumbukumbuRAGClientBuilder::new()
}

impl KumbukumbuRAGClient {
    /// Access the document management service.
    pub fn document(&self) -> services::DocumentService<'_> {
        services::DocumentService::new(self)
    }

    /// Access the ingestion service.
    pub fn ingest(&self) -> services::IngestService<'_> {
        services::IngestService::new(self)
    }

    /// Access the search service.
    pub fn search(&self) -> services::SearchService<'_> {
        services::SearchService::new(self)
    }

    /// Access the collection management service.
    pub fn collection(&self) -> services::CollectionService<'_> {
        services::CollectionService::new(self)
    }

    /// Access the health and monitoring service.
    pub fn health(&self) -> services::HealthService<'_> {
        services::HealthService::new(self)
    }

    /// Access the admin service.
    pub fn admin(&self) -> services::AdminService<'_> {
        services::AdminService::new(self)
    }
}

/// The README's example, compiled with the documentation tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
