//! HTTP handler rendering the GraphiQL IDE response or a custom `graphiql::index` view.
//!
//! Provenance: ported from `src/GraphiQLController.php` in `mll-lab/laravel-graphiql` v4.2.0 (MIT).

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use laravel::http::{IntoResponse, Response};
use laravel::view::{Html, View, csp_nonce, exists as view_exists, view};
use laravel_rust_graphiql_core::{Assets, CspNonce, PageOptions, render_html};
use serde::Serialize;

use crate::assets::available_assets_for_config;
use crate::{Error, GraphiQLConfig, RouteConfig};

/// Default namespaced view name checked before falling back to the built-in HTML renderer.
///
/// PHP equivalent: `'graphiql::index'` registered via `loadViewsFrom(..., 'graphiql')`.
pub const DEFAULT_VIEW_NAME: &str = "graphiql::index";

/// Data passed to a custom `graphiql::index` view when an application overrides the built-in
/// GraphiQL markup.
///
/// Sensitive fields (`csp_nonce`, `csrf_token`, and `headers` values) are redacted in [`fmt::Debug`]
/// output while remaining available when serialized into templates.
///
/// PHP equivalent: `['url' => ..., 'subscriptionUrl' => ...]` passed to `graphiql::index`,
/// extended with resolved assets, title, CSP nonce, and optional CSRF/header settings.
#[derive(Clone, Serialize)]
#[non_exhaustive]
pub struct GraphiQLViewData {
    /// GraphQL HTTP endpoint URL (`$url` in PHP).
    pub url: String,
    /// Optional GraphQL subscription endpoint URL (`$subscriptionUrl` in PHP).
    pub subscription_url: Option<String>,
    /// HTML `<title>` text.
    pub title: String,
    /// HTML `<html lang="...">` language tag.
    pub lang: String,
    /// Per-request Content Security Policy nonce, if one was set via `laravel::view::use_csp_nonce`.
    pub csp_nonce: Option<String>,
    /// Resolved local or CDN assets.
    pub assets: Assets,
    /// Session CSRF token when `RouteConfig::csrf` is enabled.
    pub csrf_token: Option<String>,
    /// CSRF header name (default: `"X-CSRF-TOKEN"`).
    pub csrf_header_name: String,
    /// Static fetcher headers configured on the route.
    pub headers: BTreeMap<String, String>,
}

impl fmt::Debug for GraphiQLViewData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let header_names: Vec<&str> = self.headers.keys().map(String::as_str).collect();
        f.debug_struct("GraphiQLViewData")
            .field("url", &self.url)
            .field("subscription_url", &self.subscription_url)
            .field("title", &self.title)
            .field("lang", &self.lang)
            .field("csp_nonce", &self.csp_nonce.as_ref().map(|_| "[redacted]"))
            .field("assets", &self.assets)
            .field("csrf_token", &self.csrf_token.as_ref().map(|_| "[redacted]"))
            .field("csrf_header_name", &self.csrf_header_name)
            .field("header_names", &header_names)
            .finish()
    }
}

/// Renders the GraphiQL response for a single configured [`RouteConfig`].
///
/// Checks `route.view` (or [`DEFAULT_VIEW_NAME`] if registered in `laravel::view`), falling back
/// to the framework-free HTML renderer with SRI hashes and the current request's CSP nonce.
///
/// # Errors
///
/// Returns a framework HTTP error if asset URL resolution, CSP nonce validation, CSRF token
/// lookup (when enabled), or custom view rendering fails.
pub(crate) fn render_route(
    route: &RouteConfig,
    config: &GraphiQLConfig,
    base_path: &Path,
) -> laravel::Result<Response> {
    let configured_assets = route.assets.as_ref().unwrap_or(&config.assets);
    let resolved_assets =
        available_assets_for_config(configured_assets, config, base_path).map_err(Error::into_http)?;

    let request_nonce = match csp_nonce() {
        Some(raw) => Some(CspNonce::parse(raw).map_err(|err| Error::Core(err).into_http())?),
        None => None,
    };

    let csrf_token = if route.csrf {
        Some(laravel::session::csrf_token()?)
    } else {
        None
    };

    let custom_view_name = match &route.view {
        Some(name) => Some(name.as_str()),
        None if view_exists(DEFAULT_VIEW_NAME) => Some(DEFAULT_VIEW_NAME),
        None => None,
    };

    if let Some(view_name) = custom_view_name {
        let data = GraphiQLViewData {
            url: route.endpoint.as_str().to_owned(),
            subscription_url: route
                .subscription_endpoint
                .as_ref()
                .map(|s| s.as_str().to_owned()),
            title: route.title.clone(),
            lang: route.lang.clone(),
            csp_nonce: request_nonce.as_ref().map(|n| n.as_str().to_owned()),
            assets: resolved_assets,
            csrf_token,
            csrf_header_name: route.csrf_header_name.clone(),
            headers: route.headers().clone(),
        };
        let rendered: View = view(view_name, data);
        return Ok(rendered.into_response());
    }

    let mut options = PageOptions::new()
        .endpoint(route.endpoint.clone())
        .subscription_endpoint(route.subscription_endpoint.clone())
        .title(route.title.clone())
        .lang(route.lang.clone())
        .map_err(|err| Error::Core(err).into_http())?
        .csp_nonce(request_nonce)
        .assets(resolved_assets)
        .csrf_header_name(route.csrf_header_name.clone())
        .map_err(|err| Error::Core(err).into_http())?;

    for (name, value) in route.headers() {
        options = options
            .header(name.clone(), value.clone())
            .map_err(|err| Error::Core(err).into_http())?;
    }
    if let Some(token) = csrf_token {
        options = options
            .csrf_token(token)
            .map_err(|err| Error::Core(err).into_http())?;
    }

    Ok(Html::raw(render_html(&options)).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_data_debug_redacts_secrets_while_serialize_preserves_them() {
        let mut headers = BTreeMap::new();
        headers.insert(
            "Authorization".to_owned(),
            "Bearer SENTINEL_AUTH_SECRET".to_owned(),
        );
        let data = GraphiQLViewData {
            url: "/graphql".to_owned(),
            subscription_url: None,
            title: "GraphiQL".to_owned(),
            lang: "en".to_owned(),
            csp_nonce: Some("SENTINEL_CSP_NONCE".to_owned()),
            assets: Assets::cdn(),
            csrf_token: Some("SENTINEL_CSRF_TOKEN".to_owned()),
            csrf_header_name: "X-CSRF-TOKEN".to_owned(),
            headers,
        };

        let debug = format!("{data:?}");
        assert!(!debug.contains("SENTINEL_CSP_NONCE"));
        assert!(!debug.contains("SENTINEL_CSRF_TOKEN"));
        assert!(!debug.contains("SENTINEL_AUTH_SECRET"));
        assert!(debug.contains("Authorization"));

        let serialized = serde_json::to_value(&data).unwrap();
        assert_eq!(serialized["csp_nonce"], "SENTINEL_CSP_NONCE");
        assert_eq!(serialized["csrf_token"], "SENTINEL_CSRF_TOKEN");
        assert_eq!(
            serialized["headers"]["Authorization"],
            "Bearer SENTINEL_AUTH_SECRET"
        );
    }
}
