//! Rust port of [`mll-lab/laravel-graphiql`](https://github.com/mll-lab/laravel-graphiql) v4.2.0
//! for Laravel for Rust 0.3.
//!
//! Serves the GraphiQL 4 browser IDE on one or more configurable routes with pinned CDN defaults
//! carrying Subresource Integrity (SRI) hashes, per-request Content Security Policy (CSP) nonce
//! support, opt-in production gating, custom `graphiql::index` view override support, local asset
//! overrides, and the `graphiql:download-assets` console command.
//!
//! Community package, not affiliated with Laravel.
//!
//! ```
//! use laravel::Application;
//! use laravel::config::Env;
//! use laravel_rust_graphiql::{GraphiQLConfig, GraphiQLServiceProvider};
//!
//! let _app = Application::configure()
//!     .replace_env(Env::default())
//!     .with_providers(|providers| {
//!         providers.add(GraphiQLServiceProvider::new());
//!     })
//!     .with_config(|config, _| {
//!         config.section_mut::<GraphiQLConfig>().enabled = Some(true);
//!     });
//! ```

pub mod assets;
mod command;
mod config;
mod download;
mod error;
mod http;
mod provider;

pub use crate::command::DownloadAssetsCommand;
pub use crate::config::{
    DEFAULT_MAX_DOWNLOAD_BYTES, DEFAULT_RETRY_BACKOFF_MS, DEFAULT_ROUTE_NAME, DEFAULT_ROUTE_URI,
    GraphiQLConfig, RouteConfig, RouteGroupKind, normalize_path,
};
pub use crate::download::{DownloadReport, DownloadedAsset, download_assets};
pub use crate::error::Error;
pub use crate::http::{DEFAULT_VIEW_NAME, GraphiQLViewData};
pub use crate::provider::GraphiQLServiceProvider;

pub use laravel_rust_graphiql_core::{
    Asset, AssetKind, AssetUrl, Assets, CrossOrigin, CspNonce, EndpointUrl, Error as CoreError,
    FAVICON_CDN_SRI, FAVICON_CDN_URL, FAVICON_LOCAL_PATH, GRAPHIQL_CSS_CDN_SRI, GRAPHIQL_CSS_CDN_URL,
    GRAPHIQL_CSS_LOCAL_PATH, GRAPHIQL_JS_CDN_SRI, GRAPHIQL_JS_CDN_URL, GRAPHIQL_JS_LOCAL_PATH,
    PLUGIN_EXPLORER_CSS_CDN_SRI, PLUGIN_EXPLORER_CSS_CDN_URL, PLUGIN_EXPLORER_CSS_LOCAL_PATH,
    PLUGIN_EXPLORER_JS_CDN_SRI, PLUGIN_EXPLORER_JS_CDN_URL, PLUGIN_EXPLORER_JS_LOCAL_PATH, PageOptions,
    REACT_DOM_JS_CDN_SRI, REACT_DOM_JS_CDN_URL, REACT_DOM_JS_LOCAL_PATH, REACT_JS_CDN_SRI, REACT_JS_CDN_URL,
    REACT_JS_LOCAL_PATH, SriAlgorithm, SriHash, SubscriptionUrl, escape_html, escape_js_string, render_html,
    validate_local_asset_path,
};
