//! Error types for the `laravel-rust-graphiql` adapter.
//!
//! Provenance: derived from `mll-lab/laravel-graphiql` v4.2.0 (MIT).

use std::path::PathBuf;

use laravel_rust_graphiql_core::Error as CoreError;
use thiserror::Error;
use url::Url;

/// Errors returned by `laravel-rust-graphiql` configuration validation, route lookup, asset
/// resolution, and asset downloading.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    /// A core validation or integrity error from `laravel-rust-graphiql-core`.
    #[error(transparent)]
    Core(#[from] CoreError),

    /// A field in [`crate::GraphiQLConfig`] or [`crate::RouteConfig`] was invalid.
    #[error("invalid GraphiQL configuration for `{field}`: {reason}")]
    InvalidConfig {
        /// The configuration field name.
        field: String,
        /// Why the value is invalid.
        reason: String,
    },

    /// Two configured GraphiQL routes resolved to the same domain and URI path.
    #[error("duplicate GraphiQL route configured for `{route}`")]
    DuplicateRoute {
        /// The colliding route key (`<domain>:<path>` or `<path>`).
        route: String,
    },

    /// No configured GraphiQL route matched the requested path.
    ///
    /// PHP equivalent: `NotFoundHttpException("No graphiql route config found for '{$path}'.")`.
    #[error("No graphiql route config found for '{path}'.")]
    RouteNotFound {
        /// The normalized request path.
        path: String,
    },

    /// Integrity verification is enabled, but a configured asset carries no SRI digest.
    #[error(
        "GraphiQL asset `{asset}` has no Subresource Integrity hash configured while integrity verification is enabled; attach an SRI hash with `Asset::with_integrity` or opt out with `verify_download_integrity = false`"
    )]
    MissingIntegrityHash {
        /// The asset local path.
        asset: String,
    },

    /// An asset download URL was relative or used non-HTTPS when HTTPS is required.
    #[error("refusing to download GraphiQL asset `{asset}` from non-HTTPS or relative URL `{url}`")]
    InsecureDownloadUrl {
        /// The asset local path.
        asset: String,
        /// The sanitized URL (credentials, query, and fragment stripped).
        url: String,
    },

    /// Downloading an asset failed after all configured retry attempts.
    #[error("failed to download GraphiQL asset `{asset}` from `{url}`: {reason}")]
    DownloadFailed {
        /// The asset local path.
        asset: String,
        /// The sanitized source URL (credentials, query, and fragment stripped).
        url: String,
        /// The failure cause.
        reason: String,
    },

    /// A downloaded asset exceeded [`crate::GraphiQLConfig::max_download_bytes`].
    #[error("GraphiQL asset `{asset}` exceeded maximum allowed size of {max_bytes} bytes")]
    DownloadTooLarge {
        /// The asset local path.
        asset: String,
        /// The configured byte limit.
        max_bytes: usize,
    },

    /// A filesystem operation failed while preparing or writing a local asset.
    #[error("filesystem error at `{}`: {reason}", path.display())]
    Io {
        /// The filesystem path involved.
        path: PathBuf,
        /// The error message.
        reason: String,
    },
}

impl Error {
    /// Converts this error into a framework HTTP error (`404` for [`Self::RouteNotFound`], `500`
    /// for all other errors).
    pub fn into_http(self) -> laravel::Error {
        match self {
            Self::RouteNotFound { .. } => laravel::abort_with(404, self.to_string()),
            other => laravel::abort_with(500, other.to_string()),
        }
    }
}

/// Strips userinfo, query parameters, and fragments from a URL before including it in logs or
/// error messages so signed mirror tokens or embedded credentials cannot leak.
pub(crate) fn sanitize_url_for_diagnostics(raw: &str) -> String {
    if let Ok(mut parsed) = Url::parse(raw) {
        let _ = parsed.set_username("");
        let _ = parsed.set_password(None);
        parsed.set_query(None);
        parsed.set_fragment(None);
        return parsed.into();
    }
    raw.split(['?', '#']).next().unwrap_or("").to_owned()
}
