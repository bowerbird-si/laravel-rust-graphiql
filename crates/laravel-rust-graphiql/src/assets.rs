//! Local asset path and URL resolution matching `MLL\GraphiQL\GraphiQLAsset`.
//!
//! Provenance: ported from `src/GraphiQLAsset.php` in `mll-lab/laravel-graphiql` v4.2.0 (MIT).

use std::path::{Path, PathBuf};

use cap_std::fs::Dir;
use laravel_rust_graphiql_core::{AssetUrl, Assets, validate_local_asset_path};

use crate::{Error, GraphiQLConfig};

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
/// PHP equivalent: `GraphiQLAsset::localURL($path)` when `ASSET_URL` is unset.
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

/// Builds the application URL for a local asset path. Root-relative mode takes precedence.
/// Otherwise, use [`GraphiQLConfig::asset_url`] (`ASSET_URL`) when configured or [`local_url`]
/// to resolve against the request origin.
///
/// PHP equivalent: `GraphiQLAsset::localURL($path)` (`UrlGenerator::asset()`).
///
/// # Errors
///
/// Returns [`Error::Core`] if `relative_path` or the resolved URL is invalid.
///
/// # Panics
///
/// Panics outside an active Laravel application context when root-relative mode is off and
/// [`GraphiQLConfig::asset_url`] is `None`.
pub fn local_url_for_config(config: &GraphiQLConfig, relative_path: &str) -> Result<AssetUrl, Error> {
    match configured_asset_origin(config) {
        Some(origin) => local_url_with_origin(origin, relative_path),
        None => local_url(relative_path),
    }
}

/// Builds the application URL for a local asset path against an explicit `origin` (for example
/// `"https://api.example.com"` or `"https://assets.example.com/static"`).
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

/// Resolves all seven GraphiQL assets against `<base_path>/public/`, preferring local regular
/// files (refusing symlinks) and falling back to `configured` CDN assets (with SRI hashes)
/// otherwise.
///
/// PHP equivalent: `GraphiQLAsset::availableURL($local, $sourceURL)` across all seven accessors.
///
/// # Errors
///
/// Returns [`Error`] if a local path or generated asset URL is invalid.
pub fn available_assets(configured: &Assets, base_path: &Path) -> Result<Assets, Error> {
    Ok(configured.resolve_with_local_check(
        |rel| local_asset_file_exists(base_path, rel),
        |rel| {
            let clean = validate_local_asset_path(rel)?;
            let url = laravel::url::to(&format!("/{clean}"));
            AssetUrl::parse(url)
        },
    )?)
}

/// Resolves all seven GraphiQL assets against `<base_path>/public/`.
/// Local overrides use the same origin selection as [`local_url_for_config`].
///
/// # Errors
///
/// Returns [`Error`] if a local path or generated asset URL is invalid.
pub fn available_assets_for_config(
    configured: &Assets,
    config: &GraphiQLConfig,
    base_path: &Path,
) -> Result<Assets, Error> {
    match configured_asset_origin(config) {
        Some(origin) => available_assets_with_origin(configured, base_path, origin),
        None => available_assets(configured, base_path),
    }
}

fn configured_asset_origin(config: &GraphiQLConfig) -> Option<&str> {
    if config.root_relative_local_assets {
        Some("")
    } else {
        config.asset_url.as_ref().map(AssetUrl::as_str)
    }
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
        |rel| local_asset_file_exists(base_path, rel),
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

/// Opens a single child directory segment strictly relative to `parent` without following
/// symlinks (atomic `openat` + `O_NOFOLLOW` via `cap_primitives::fs::open_dir_nofollow`).
pub(crate) fn open_child_dir_nofollow(
    parent: &Dir,
    segment: &str,
    create_if_missing: bool,
) -> std::io::Result<Dir> {
    // Borrow the underlying directory handle without dropping it.
    let parent_clone = parent.try_clone()?;
    let parent_std = parent_clone.into_std_file();
    let seg_path = Path::new(segment);

    match cap_primitives::fs::open_dir_nofollow(&parent_std, seg_path) {
        Ok(child) => Ok(Dir::from_std_file(child)),
        Err(err) if create_if_missing && err.kind() == std::io::ErrorKind::NotFound => {
            match parent.create_dir(segment) {
                Ok(()) => {}
                Err(create_err) if create_err.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(create_err) => return Err(create_err),
            }
            let child = cap_primitives::fs::open_dir_nofollow(&parent_std, seg_path)?;
            Ok(Dir::from_std_file(child))
        }
        Err(err) => Err(err),
    }
}

/// Checks whether `relative_path` exists as a non-symlink regular file anchored strictly beneath
/// `<base_path>/public`, opening `base_path` once and traversing `public` and every child segment
/// with atomic no-follow directory opens.
pub(crate) fn local_asset_file_exists(base_path: &Path, relative_path: &str) -> bool {
    let Ok(clean) = validate_local_asset_path(relative_path) else {
        return false;
    };
    let Ok(base_dir) = Dir::open_ambient_dir(base_path, cap_std::ambient_authority()) else {
        return false;
    };
    let Ok(mut dir) = open_child_dir_nofollow(&base_dir, "public", false) else {
        return false;
    };

    let segments: Vec<&str> = clean.split('/').collect();
    let Some((file_name, parent_segments)) = segments.split_last() else {
        return false;
    };

    for segment in parent_segments {
        let Ok(next_dir) = open_child_dir_nofollow(&dir, segment, false) else {
            return false;
        };
        dir = next_dir;
    }

    dir.symlink_metadata(file_name)
        .is_ok_and(|meta| !meta.file_type().is_symlink() && meta.is_file())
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
    fn local_url_root_relative_mode_needs_no_application_context() {
        let mut config = GraphiQLConfig::default();
        assert!(!config.root_relative_local_assets);
        config.asset_url = Some(AssetUrl::parse("https://assets.example.com/static").unwrap());

        let config = config.with_root_relative_local_assets(true);
        assert_eq!(
            local_url_for_config(&config, GRAPHIQL_JS_LOCAL_PATH)
                .unwrap()
                .as_str(),
            "/vendor/graphiql/graphiql.js"
        );
        assert!(local_url_for_config(&config, "../.env").is_err());
    }

    #[test]
    fn local_url_with_origin_formats_http_https_and_asset_root_urls() {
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
        assert_eq!(
            local_url_with_origin("https://assets.example.com/static", GRAPHIQL_JS_LOCAL_PATH)
                .unwrap()
                .as_str(),
            "https://assets.example.com/static/vendor/graphiql/graphiql.js"
        );
    }
}
