//! Framework-free core for `laravel-rust-graphiql`, the Rust port of `mll-lab/laravel-graphiql`
//! v4.2.0.
//!
//! Renders the GraphiQL 4 HTML page from typed, validated options with Subresource Integrity (SRI)
//! hashes, Content Security Policy (CSP) nonces, strict URL scheme validation, and context-aware
//! HTML and JavaScript escaping.
//!
//! Provenance: ported from `mll-lab/laravel-graphiql` v4.2.0 (MIT).

mod assets;
mod error;
mod escape;
mod render;
mod sri;
mod url_validation;

pub use crate::assets::{
    Asset, AssetKind, Assets, FAVICON_CDN_SRI, FAVICON_CDN_URL, FAVICON_LOCAL_PATH, GRAPHIQL_CSS_CDN_SRI,
    GRAPHIQL_CSS_CDN_URL, GRAPHIQL_CSS_LOCAL_PATH, GRAPHIQL_JS_CDN_SRI, GRAPHIQL_JS_CDN_URL,
    GRAPHIQL_JS_LOCAL_PATH, PLUGIN_EXPLORER_CSS_CDN_SRI, PLUGIN_EXPLORER_CSS_CDN_URL,
    PLUGIN_EXPLORER_CSS_LOCAL_PATH, PLUGIN_EXPLORER_JS_CDN_SRI, PLUGIN_EXPLORER_JS_CDN_URL,
    PLUGIN_EXPLORER_JS_LOCAL_PATH, REACT_DOM_JS_CDN_SRI, REACT_DOM_JS_CDN_URL, REACT_DOM_JS_LOCAL_PATH,
    REACT_JS_CDN_SRI, REACT_JS_CDN_URL, REACT_JS_LOCAL_PATH,
};
pub use crate::error::Error;
pub use crate::escape::{escape_html, escape_js_string};
pub use crate::render::{PageOptions, render_html};
pub use crate::sri::{CrossOrigin, SriAlgorithm, SriHash};
pub use crate::url_validation::{
    AssetUrl, CspNonce, EndpointUrl, SubscriptionUrl, validate_local_asset_path,
};
