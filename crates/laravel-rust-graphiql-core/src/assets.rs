//! GraphiQL asset descriptors, local paths, and pinned CDN defaults with SRI hashes.
//!
//! Provenance: ported from `MLL\GraphiQL\GraphiQLAsset` in `mll-lab/laravel-graphiql` v4.2.0
//! (MIT), hardened to pin exact CDN package versions with verified SHA-384 Subresource Integrity
//! digests and `crossorigin="anonymous"` by default.

use serde::{Deserialize, Serialize};

use crate::{AssetUrl, CrossOrigin, Error, SriHash, validate_local_asset_path};

/// Local path relative to `public/` for React 18 UMD bundle.
/// PHP: `GraphiQLAsset::REACT_JS_LOCAL_PATH`.
pub const REACT_JS_LOCAL_PATH: &str = "vendor/graphiql/react.production.min.js";
/// Local path relative to `public/` for ReactDOM 18 UMD bundle.
/// PHP: `GraphiQLAsset::REACT_DOM_JS_LOCAL_PATH`.
pub const REACT_DOM_JS_LOCAL_PATH: &str = "vendor/graphiql/react-dom.production.min.js";
/// Local path relative to `public/` for GraphiQL 4 stylesheet.
/// PHP: `GraphiQLAsset::GRAPHIQL_CSS_LOCAL_PATH`.
pub const GRAPHIQL_CSS_LOCAL_PATH: &str = "vendor/graphiql/graphiql.css";
/// Local path relative to `public/` for GraphiQL Plugin Explorer 4 stylesheet.
/// PHP: `GraphiQLAsset::PLUGIN_EXPLORER_CSS_LOCAL_PATH`.
pub const PLUGIN_EXPLORER_CSS_LOCAL_PATH: &str = "vendor/graphiql/graphiql-plugin-explorer.css";
/// Local path relative to `public/` for GraphQL favicon.
/// PHP: `GraphiQLAsset::FAVICON_LOCAL_PATH`.
pub const FAVICON_LOCAL_PATH: &str = "vendor/graphiql/favicon.ico";
/// Local path relative to `public/` for GraphiQL 4 UMD bundle.
/// PHP: `GraphiQLAsset::GRAPHIQL_JS_LOCAL_PATH`.
pub const GRAPHIQL_JS_LOCAL_PATH: &str = "vendor/graphiql/graphiql.js";
/// Local path relative to `public/` for GraphiQL Plugin Explorer 4 UMD bundle.
/// PHP: `GraphiQLAsset::PLUGIN_EXPLORER_JS_LOCAL_PATH`.
pub const PLUGIN_EXPLORER_JS_LOCAL_PATH: &str = "vendor/graphiql/graphiql-plugin-explorer.js";

/// Pinned CDN URL for `react@18.3.1` UMD production bundle.
pub const REACT_JS_CDN_URL: &str = "https://cdn.jsdelivr.net/npm/react@18.3.1/umd/react.production.min.js";
/// Verified SHA-384 Subresource Integrity hash for [`REACT_JS_CDN_URL`].
pub const REACT_JS_CDN_SRI: &str = "sha384-DGyLxAyjq0f9SPpVevD6IgztCFlnMF6oW/XQGmfe+IsZ8TqEiDrcHkMLKI6fiB/Z";

/// Pinned CDN URL for `react-dom@18.3.1` UMD production bundle.
pub const REACT_DOM_JS_CDN_URL: &str =
    "https://cdn.jsdelivr.net/npm/react-dom@18.3.1/umd/react-dom.production.min.js";
/// Verified SHA-384 Subresource Integrity hash for [`REACT_DOM_JS_CDN_URL`].
pub const REACT_DOM_JS_CDN_SRI: &str =
    "sha384-gTGxhz21lVGYNMcdJOyq01Edg0jhn/c22nsx0kyqP0TxaV5WVdsSH1fSDUf5YJj1";

/// Pinned CDN URL for `graphiql@4.1.2` stylesheet.
pub const GRAPHIQL_CSS_CDN_URL: &str = "https://cdn.jsdelivr.net/npm/graphiql@4.1.2/dist/style.css";
/// Verified SHA-384 Subresource Integrity hash for [`GRAPHIQL_CSS_CDN_URL`].
pub const GRAPHIQL_CSS_CDN_SRI: &str =
    "sha384-1el1QShFBnnXTx9x/Cprg82hZWKt0ry29OAYIXt05swbi0KcZDFoj0CWguMpopJr";

/// Pinned CDN URL for `@graphiql/plugin-explorer@4.0.6` stylesheet.
pub const PLUGIN_EXPLORER_CSS_CDN_URL: &str =
    "https://cdn.jsdelivr.net/npm/@graphiql/plugin-explorer@4.0.6/dist/style.css";
/// Verified SHA-384 Subresource Integrity hash for [`PLUGIN_EXPLORER_CSS_CDN_URL`].
pub const PLUGIN_EXPLORER_CSS_CDN_SRI: &str =
    "sha384-XffIsImDMwexX8UM/Bg3tss0MZOeQmZcnHzk0avUrw9ff0IQ2g9j7QLA6m2lz5D0";

/// Commit-pinned raw URL for the GraphQL favicon.
pub const FAVICON_CDN_URL: &str = "https://raw.githubusercontent.com/graphql/graphql.github.io/4152af78ff12aeb4e961a0a03e904b6f7aef2a2b/public/favicon.ico";
/// Verified SHA-384 digest for [`FAVICON_CDN_URL`], checked when downloading assets locally.
pub const FAVICON_CDN_SRI: &str = "sha384-92gmAnW7zW6OyrpOtJZRDDrEc3mGfL4o8ty6PhvYn2xdJlMBqkH4E1JrNiAaJmKe";

/// Pinned CDN URL for `graphiql@4.1.2` UMD bundle.
pub const GRAPHIQL_JS_CDN_URL: &str = "https://cdn.jsdelivr.net/npm/graphiql@4.1.2/dist/index.umd.js";
/// Verified SHA-384 Subresource Integrity hash for [`GRAPHIQL_JS_CDN_URL`].
pub const GRAPHIQL_JS_CDN_SRI: &str =
    "sha384-9XdHu7ajgGJziD4J1zNBKQ842Q/+zZfDv+ib1eMhZWBH6hPAs806x+Jbcf0yNO6B";

/// Pinned CDN URL for `@graphiql/plugin-explorer@4.0.6` UMD bundle.
pub const PLUGIN_EXPLORER_JS_CDN_URL: &str =
    "https://cdn.jsdelivr.net/npm/@graphiql/plugin-explorer@4.0.6/dist/index.umd.js";
/// Verified SHA-384 Subresource Integrity hash for [`PLUGIN_EXPLORER_JS_CDN_URL`].
pub const PLUGIN_EXPLORER_JS_CDN_SRI: &str =
    "sha384-gXYG2RCFRuAiKUaKTbKxOVlvr0U9z0D/V/l5jdvRSH46vQ+9cpkG2d3ByiggUYvD";

/// Identifies each of the seven assets that make up the GraphiQL 4 page.
///
/// PHP equivalent: the seven asset methods and constants on `MLL\GraphiQL\GraphiQLAsset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AssetKind {
    /// React 18 production UMD script (`GraphiQLAsset::reactJS()`).
    ReactJs,
    /// ReactDOM 18 production UMD script (`GraphiQLAsset::reactDOMJS()`).
    ReactDomJs,
    /// GraphiQL 4 stylesheet (`GraphiQLAsset::graphiQLCSS()`).
    GraphiqlCss,
    /// GraphiQL Plugin Explorer 4 stylesheet (`GraphiQLAsset::pluginExplorerCSS()`).
    PluginExplorerCss,
    /// GraphiQL 4 UMD script (`GraphiQLAsset::graphiQLJS()`).
    GraphiqlJs,
    /// GraphiQL Plugin Explorer 4 UMD script (`GraphiQLAsset::pluginExplorerJS()`).
    PluginExplorerJs,
    /// GraphQL favicon (`GraphiQLAsset::favicon()`).
    Favicon,
}

impl AssetKind {
    /// All seven assets in the exact order downloaded by PHP's `DownloadAssetsCommand::handle()`.
    pub const ALL_DOWNLOAD_ORDER: [Self; 7] = [
        Self::ReactJs,
        Self::ReactDomJs,
        Self::GraphiqlCss,
        Self::PluginExplorerCss,
        Self::GraphiqlJs,
        Self::PluginExplorerJs,
        Self::Favicon,
    ];

    /// The relative path under `public/` where this asset is stored locally.
    ///
    /// PHP equivalent: `GraphiQLAsset::*_LOCAL_PATH`.
    #[must_use]
    pub const fn local_path(self) -> &'static str {
        match self {
            Self::ReactJs => REACT_JS_LOCAL_PATH,
            Self::ReactDomJs => REACT_DOM_JS_LOCAL_PATH,
            Self::GraphiqlCss => GRAPHIQL_CSS_LOCAL_PATH,
            Self::PluginExplorerCss => PLUGIN_EXPLORER_CSS_LOCAL_PATH,
            Self::GraphiqlJs => GRAPHIQL_JS_LOCAL_PATH,
            Self::PluginExplorerJs => PLUGIN_EXPLORER_JS_LOCAL_PATH,
            Self::Favicon => FAVICON_LOCAL_PATH,
        }
    }

    /// Whether browsers enforce HTML `integrity` attributes on the element that loads this asset.
    ///
    /// `<script>` and `<link rel="stylesheet">` support HTML SRI; `<link rel="shortcut icon">`
    /// does not (its digest is still used during local asset download verification).
    #[must_use]
    pub const fn supports_html_sri(self) -> bool {
        !matches!(self, Self::Favicon)
    }

    /// The default pinned CDN [`Asset`] descriptor with its verified SHA-384 digest.
    #[must_use]
    pub fn default_cdn(self) -> Asset {
        let (url, sri, crossorigin) = match self {
            Self::ReactJs => (REACT_JS_CDN_URL, REACT_JS_CDN_SRI, Some(CrossOrigin::Anonymous)),
            Self::ReactDomJs => (
                REACT_DOM_JS_CDN_URL,
                REACT_DOM_JS_CDN_SRI,
                Some(CrossOrigin::Anonymous),
            ),
            Self::GraphiqlCss => (
                GRAPHIQL_CSS_CDN_URL,
                GRAPHIQL_CSS_CDN_SRI,
                Some(CrossOrigin::Anonymous),
            ),
            Self::PluginExplorerCss => (
                PLUGIN_EXPLORER_CSS_CDN_URL,
                PLUGIN_EXPLORER_CSS_CDN_SRI,
                Some(CrossOrigin::Anonymous),
            ),
            Self::GraphiqlJs => (
                GRAPHIQL_JS_CDN_URL,
                GRAPHIQL_JS_CDN_SRI,
                Some(CrossOrigin::Anonymous),
            ),
            Self::PluginExplorerJs => (
                PLUGIN_EXPLORER_JS_CDN_URL,
                PLUGIN_EXPLORER_JS_CDN_SRI,
                Some(CrossOrigin::Anonymous),
            ),
            Self::Favicon => (FAVICON_CDN_URL, FAVICON_CDN_SRI, None),
        };
        Asset {
            url: parse_const_asset_url(url),
            integrity: Some(parse_const_sri(sri)),
            crossorigin,
        }
    }
}

/// A single GraphiQL script, stylesheet, or favicon asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Asset {
    /// The asset URL (`https://...`, `http://...`, or root-relative `/vendor/...`).
    pub url: AssetUrl,
    /// Optional W3C Subresource Integrity hash (`sha256-...`, `sha384-...`, or `sha512-...`).
    pub integrity: Option<SriHash>,
    /// Optional `crossorigin` attribute (`anonymous` or `use-credentials`).
    pub crossorigin: Option<CrossOrigin>,
}

impl Asset {
    /// Creates an asset with a URL and no integrity hash or `crossorigin` attribute.
    #[must_use]
    pub fn new(url: AssetUrl) -> Self {
        Self {
            url,
            integrity: None,
            crossorigin: None,
        }
    }

    /// Creates an asset with a URL, a Subresource Integrity hash, and `crossorigin="anonymous"`.
    #[must_use]
    pub fn with_integrity(url: AssetUrl, integrity: SriHash) -> Self {
        Self {
            url,
            integrity: Some(integrity),
            crossorigin: Some(CrossOrigin::Anonymous),
        }
    }

    /// Sets the `crossorigin` attribute.
    #[must_use]
    pub const fn crossorigin(mut self, crossorigin: CrossOrigin) -> Self {
        self.crossorigin = Some(crossorigin);
        self
    }

    /// Clears the `crossorigin` attribute.
    #[must_use]
    pub const fn without_crossorigin(mut self) -> Self {
        self.crossorigin = None;
        self
    }
}

/// The complete set of seven assets required to render GraphiQL 4.
///
/// Defaults to [`Assets::cdn()`], which uses pinned CDN URLs with verified SHA-384 Subresource
/// Integrity hashes and `crossorigin="anonymous"`.
///
/// PHP equivalent: `MLL\GraphiQL\GraphiQLAsset`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Assets {
    /// React 18 production UMD script.
    pub react_js: Asset,
    /// ReactDOM 18 production UMD script.
    pub react_dom_js: Asset,
    /// GraphiQL 4 stylesheet.
    pub graphiql_css: Asset,
    /// GraphiQL Plugin Explorer 4 stylesheet.
    pub plugin_explorer_css: Asset,
    /// GraphQL favicon.
    pub favicon: Asset,
    /// GraphiQL 4 UMD script.
    pub graphiql_js: Asset,
    /// GraphiQL Plugin Explorer 4 UMD script.
    pub plugin_explorer_js: Asset,
}

impl Assets {
    /// Returns the default pinned CDN assets with verified SHA-384 Subresource Integrity hashes.
    #[must_use]
    pub fn cdn() -> Self {
        Self {
            react_js: AssetKind::ReactJs.default_cdn(),
            react_dom_js: AssetKind::ReactDomJs.default_cdn(),
            graphiql_css: AssetKind::GraphiqlCss.default_cdn(),
            plugin_explorer_css: AssetKind::PluginExplorerCss.default_cdn(),
            favicon: AssetKind::Favicon.default_cdn(),
            graphiql_js: AssetKind::GraphiqlJs.default_cdn(),
            plugin_explorer_js: AssetKind::PluginExplorerJs.default_cdn(),
        }
    }

    /// Returns a reference to the asset for `kind`.
    #[must_use]
    pub const fn get(&self, kind: AssetKind) -> &Asset {
        match kind {
            AssetKind::ReactJs => &self.react_js,
            AssetKind::ReactDomJs => &self.react_dom_js,
            AssetKind::GraphiqlCss => &self.graphiql_css,
            AssetKind::PluginExplorerCss => &self.plugin_explorer_css,
            AssetKind::Favicon => &self.favicon,
            AssetKind::GraphiqlJs => &self.graphiql_js,
            AssetKind::PluginExplorerJs => &self.plugin_explorer_js,
        }
    }

    /// Replaces the asset for `kind`.
    pub fn set(&mut self, kind: AssetKind, asset: Asset) {
        match kind {
            AssetKind::ReactJs => self.react_js = asset,
            AssetKind::ReactDomJs => self.react_dom_js = asset,
            AssetKind::GraphiqlCss => self.graphiql_css = asset,
            AssetKind::PluginExplorerCss => self.plugin_explorer_css = asset,
            AssetKind::Favicon => self.favicon = asset,
            AssetKind::GraphiqlJs => self.graphiql_js = asset,
            AssetKind::PluginExplorerJs => self.plugin_explorer_js = asset,
        }
    }

    /// Resolves each asset against local files, preferring a local URL whenever `local_exists`
    /// reports that the local file is present and falling back to `self`'s configured asset
    /// otherwise.
    ///
    /// Local files are served without the cross-origin CDN SRI hash so locally customized assets
    /// remain usable; remote CDN fallbacks preserve their configured SRI hashes.
    ///
    /// PHP equivalent: `GraphiQLAsset::availableURL($local, $sourceURL)` across all seven assets.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidLocalAssetPath`] or [`Error::InvalidAssetUrl`] if a local path or
    /// generated URL is invalid.
    pub fn resolve_with_local_check<E, U>(&self, local_exists: E, local_url: U) -> Result<Self, Error>
    where
        E: Fn(&str) -> bool,
        U: Fn(&str) -> Result<AssetUrl, Error>,
    {
        let mut resolved = self.clone();
        for kind in AssetKind::ALL_DOWNLOAD_ORDER {
            let local_path = validate_local_asset_path(kind.local_path())?;
            if local_exists(local_path) {
                let url = local_url(local_path)?;
                resolved.set(kind, Asset::new(url));
            }
        }
        Ok(resolved)
    }
}

impl Default for Assets {
    fn default() -> Self {
        Self::cdn()
    }
}

/// Parses one of the compile-time CDN URL constants without panicking or using `unwrap`.
fn parse_const_asset_url(url: &'static str) -> AssetUrl {
    match AssetUrl::parse(url) {
        Ok(parsed) => parsed,
        Err(_) => unreachable!("built-in CDN URL constants are validated by unit tests"),
    }
}

/// Parses one of the compile-time SRI hash constants without panicking or using `unwrap`.
fn parse_const_sri(hash: &'static str) -> SriHash {
    match SriHash::parse(hash) {
        Ok(parsed) => parsed,
        Err(_) => unreachable!("built-in SRI hash constants are validated by unit tests"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_cdn_assets_are_valid_https_with_sri() {
        let assets = Assets::cdn();
        for kind in AssetKind::ALL_DOWNLOAD_ORDER {
            let asset = assets.get(kind);
            assert!(asset.url.is_https(), "{kind:?} should use HTTPS");
            assert!(asset.integrity.is_some(), "{kind:?} should carry an SRI digest");
            if kind.supports_html_sri() {
                assert_eq!(asset.crossorigin, Some(CrossOrigin::Anonymous));
            } else {
                assert_eq!(asset.crossorigin, None);
            }
            assert!(validate_local_asset_path(kind.local_path()).is_ok());
        }
    }

    #[test]
    fn resolve_with_local_check_substitutes_only_present_files() {
        let cdn = Assets::cdn();
        let resolved = cdn
            .resolve_with_local_check(
                |path| path == REACT_JS_LOCAL_PATH || path == FAVICON_LOCAL_PATH,
                |path| AssetUrl::parse(format!("http://localhost/{path}")),
            )
            .unwrap();

        assert_eq!(
            resolved.react_js.url.as_str(),
            "http://localhost/vendor/graphiql/react.production.min.js"
        );
        assert!(resolved.react_js.integrity.is_none());
        assert_eq!(
            resolved.favicon.url.as_str(),
            "http://localhost/vendor/graphiql/favicon.ico"
        );
        assert_eq!(resolved.graphiql_js, cdn.graphiql_js);
        assert_eq!(resolved.graphiql_css, cdn.graphiql_css);
    }
}
