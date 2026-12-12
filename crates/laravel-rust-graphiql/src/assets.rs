//! Local asset path and URL resolution matching `MLL\GraphiQL\GraphiQLAsset`.
//!
//! Provenance: ported from `src/GraphiQLAsset.php` in `mll-lab/laravel-graphiql` v4.2.0 (MIT).

use std::path::{Path, PathBuf};

use laravel_rust_graphiql_core::{AssetUrl, Assets, validate_local_asset_path};

use crate::Error;

/// Resolves a relative local asset path (such as `"vendor/graphiql/graphiql.js"`) inside
/// `<base_path>/public/`, rejecting path traversal attempts.
///
/// PHP equivalent: `GraphiQLAsset::publicPath($path)`.
///
/// # Errors
///
/// Returns [`Error::Core`] (`InvalidLocalAssetPath`) when `relative_path` attempts directory
/// traversal or contains invalid separators or control bytes.
pub fn public_path(base_path: &Path, relative_path: &str) -> Result<PathBuf, Error> {
    let clean = validate_local_asset_path(relative_path)?;
    Ok(base_path.join("public").join(clean))
}

/// Builds the application URL for a local asset path using Laravel's current request origin (or
/// `APP_URL` outside a request).
///
/// PHP equivalent: `GraphiQLAsset::localURL($path)`.
///
/// # Errors
///
/// Returns [`Error::Core`] if `relative_path` or the resolved URL is invalid.
///
/// # Panics
///
/// Panics outside an active Laravel application context (same contract as `laravel::url::to`).
pub fn local_url(relative_path: &str) -> Result<AssetUrl, Error> {
    let clean = validate_local_asset_path(relative_path)?;
    let url = laravel::url::to(&format!("/{clean}"));
    Ok(AssetUrl::parse(url)?)
}

/// Builds the application URL for a local asset path against an explicit `origin` (for example
/// `"https://api.example.com"`).
///
/// Useful outside an active request context or in standalone tests.
///
/// # Errors
///
/// Returns [`Error::Core`] if `relative_path` or the combined URL is invalid.
pub fn local_url_with_origin(origin: &str, relative_path: &str) -> Result<AssetUrl, Error> {
    let clean = validate_local_asset_path(relative_path)?;
    let base = origin.trim_end_matches('/');
    let url = if base.is_empty() {
        format!("/{clean}")
    } else {
        format!("{base}/{clean}")
    };
    Ok(AssetUrl::parse(url)?)
}

/// Resolves all seven GraphiQL assets against `<base_path>/public/`, preferring local files that
/// exist on disk and falling back to `configured` CDN assets (with SRI hashes) otherwise.
///
/// PHP equivalent: `GraphiQLAsset::availableURL($local, $sourceURL)` across all seven accessors.
///
/// # Errors
///
/// Returns [`Error`] if a local path or generated asset URL is invalid.
pub fn available_assets(configured: &Assets, base_path: &Path) -> Result<Assets, Error> {
    Ok(configured.resolve_with_local_check(
        |rel| {
            public_path(base_path, rel)
                .ok()
                .and_then(|full| std::fs::metadata(full).ok())
                .is_some_and(|meta| meta.is_file())
        },
        |rel| {
            let clean = validate_local_asset_path(rel)?;
            let url = laravel::url::to(&format!("/{clean}"));
            AssetUrl::parse(url)
        },
    )?)
}

/// Resolves all seven GraphiQL assets against `<base_path>/public/` using an explicit `origin`
/// instead of reading the active request context.
///
/// # Errors
///
/// Returns [`Error`] if a local path or generated asset URL is invalid.
pub fn available_assets_with_origin(
    configured: &Assets,
    base_path: &Path,
    origin: &str,
) -> Result<Assets, Error> {
    Ok(configured.resolve_with_local_check(
        |rel| {
            public_path(base_path, rel)
                .ok()
                .and_then(|full| std::fs::metadata(full).ok())
                .is_some_and(|meta| meta.is_file())
        },
        |rel| {
            let clean = validate_local_asset_path(rel)?;
            let base = origin.trim_end_matches('/');
            let url = if base.is_empty() {
                format!("/{clean}")
            } else {
                format!("{base}/{clean}")
            };
            AssetUrl::parse(url)
        },
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laravel_rust_graphiql_core::GRAPHIQL_JS_LOCAL_PATH;

    #[test]
    fn public_path_joins_under_public_and_rejects_traversal() {
        let base = Path::new("/srv/app");
        assert_eq!(
            public_path(base, GRAPHIQL_JS_LOCAL_PATH).unwrap(),
            PathBuf::from("/srv/app/public/vendor/graphiql/graphiql.js")
        );
        assert!(public_path(base, "../.env").is_err());
    }

    #[test]
    fn local_url_with_origin_formats_http_and_https_urls() {
        assert_eq!(
            local_url_with_origin("http://localhost", GRAPHIQL_JS_LOCAL_PATH)
                .unwrap()
                .as_str(),
            "http://localhost/vendor/graphiql/graphiql.js"
        );
        assert_eq!(
            local_url_with_origin("https://api.example.com/", GRAPHIQL_JS_LOCAL_PATH)
                .unwrap()
                .as_str(),
            "https://api.example.com/vendor/graphiql/graphiql.js"
        );
    }
}
