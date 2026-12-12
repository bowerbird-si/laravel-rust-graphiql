//! Rust port of mll-lab/laravel-graphiql: graphiQL IDE routes, HTML renderer with SRI and CSP nonces, configuration and asset downloader.
//!
//! Upstream: <https://github.com/mll-lab/laravel-graphiql>
//!
//! ```
//! assert_eq!(laravel_rust_graphiql::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_graphiql::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
