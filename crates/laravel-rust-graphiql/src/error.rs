//! Error types for the `laravel-rust-graphiql` adapter.
//!
//! Provenance: derived from `mll-lab/laravel-graphiql` v4.2.0 (MIT).

use std::path::PathBuf;

use laravel_rust_graphiql_core::Error as CoreError;
use thiserror::Error;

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

    /// An asset download URL was relative or used non-HTTPS when HTTPS is required.
    #[error("refusing to download GraphiQL asset `{asset}` from non-HTTPS or relative URL `{url}`")]
    InsecureDownloadUrl {
        /// The asset local path.
        asset: String,
        /// The rejected URL.
        url: String,
    },

    /// Downloading an asset failed after all configured retry attempts.
    #[error("failed to download GraphiQL asset `{asset}` from `{url}`: {reason}")]
    DownloadFailed {
        /// The asset local path.
        asset: String,
        /// The source URL.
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
