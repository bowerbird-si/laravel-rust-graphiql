//! Typed errors returned by `laravel-rust-graphiql-core`.
//!
//! Provenance: derived from `mll-lab/laravel-graphiql` v4.2.0 (MIT).

use thiserror::Error;

/// Errors produced when validating GraphiQL URLs, Subresource Integrity hashes, CSP nonces,
/// headers, local asset paths, or downloaded asset integrity.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Error {
    /// A GraphQL HTTP endpoint URL was empty, contained control characters, or used a disallowed scheme.
    #[error("invalid GraphQL endpoint URL `{value}`: {reason}")]
    InvalidEndpointUrl {
        /// The rejected endpoint value.
        value: String,
        /// Why the endpoint URL was rejected.
        reason: String,
    },

    /// A GraphQL subscription URL was empty, contained control characters, or used a disallowed scheme.
    #[error("invalid GraphQL subscription URL `{value}`: {reason}")]
    InvalidSubscriptionUrl {
        /// The rejected subscription endpoint value.
        value: String,
        /// Why the subscription URL was rejected.
        reason: String,
    },

    /// A GraphiQL script, stylesheet, or favicon URL was invalid or used a disallowed scheme.
    #[error("invalid GraphiQL asset URL `{value}`: {reason}")]
    InvalidAssetUrl {
        /// The rejected asset URL.
        value: String,
        /// Why the asset URL was rejected.
        reason: String,
    },

    /// A Subresource Integrity hash string was malformed or had an invalid digest length.
    #[error("invalid Subresource Integrity hash `{value}`: {reason}")]
    InvalidSriHash {
        /// The rejected integrity string.
        value: String,
        /// Why the integrity string was rejected.
        reason: String,
    },

    /// A Content Security Policy nonce was empty, too long, or contained invalid characters.
    ///
    /// The rejected nonce value is intentionally omitted so it cannot leak into logs or error pages.
    #[error("invalid CSP nonce: {reason}")]
    InvalidNonce {
        /// Why the nonce was rejected.
        reason: String,
    },

    /// The HTML `lang` attribute was empty, too long, or contained invalid characters.
    #[error("invalid HTML lang attribute `{value}`: {reason}")]
    InvalidLang {
        /// The rejected language tag.
        value: String,
        /// Why the language tag was rejected.
        reason: String,
    },

    /// A configured HTTP header name for the GraphiQL fetcher was invalid.
    #[error("invalid fetcher header name `{value}`: {reason}")]
    InvalidHeaderName {
        /// The rejected header name.
        value: String,
        /// Why the header name was rejected.
        reason: String,
    },

    /// A configured HTTP header value for the GraphiQL fetcher was invalid.
    ///
    /// The rejected header value is intentionally omitted because headers may hold credentials.
    #[error("invalid fetcher header value for `{name}`: {reason}")]
    InvalidHeaderValue {
        /// The name of the header whose value was rejected.
        name: String,
        /// Why the header value was rejected.
        reason: String,
    },

    /// A CSRF token for `<meta name="csrf-token">` was empty or contained control characters.
    ///
    /// The rejected token value is intentionally omitted so it cannot leak into logs.
    #[error("invalid CSRF token: {reason}")]
    InvalidCsrfToken {
        /// Why the token was rejected.
        reason: String,
    },

    /// A local asset path under `public/` contained path traversal segments or invalid characters.
    #[error("invalid local asset path `{path}`: {reason}")]
    InvalidLocalAssetPath {
        /// The rejected path.
        path: String,
        /// Why the path was rejected.
        reason: String,
    },

    /// Downloaded asset bytes did not match the expected Subresource Integrity digest.
    #[error("integrity check failed for asset `{asset}`: expected {expected}, got {actual}")]
    IntegrityMismatch {
        /// The asset identifier or local path.
        asset: String,
        /// The expected SRI hash.
        expected: String,
        /// The computed SRI hash of the downloaded bytes.
        actual: String,
    },
}
