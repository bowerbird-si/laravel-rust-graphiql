//! Configuration section and route descriptors for `laravel-rust-graphiql`.
//!
//! Provenance: ported from `src/graphiql.php` in `mll-lab/laravel-graphiql` v4.2.0 (MIT), with a
//! deliberate security hardening that disables routes outside `APP_ENV=local` unless explicitly
//! enabled.

use std::collections::{BTreeMap, HashSet};
use std::fmt;

use laravel::config::app::Environment;
use laravel::config::{Env, Section};
use laravel::http::{IntoMiddleware, MiddlewareGroup};
use laravel::time::ExactDuration;
use laravel_rust_graphiql_core::{AssetUrl, Assets, EndpointUrl, PageOptions, SubscriptionUrl};

use crate::Error;

/// Default maximum asset download size per file (5 MiB).
pub const DEFAULT_MAX_DOWNLOAD_BYTES: usize = 5 * 1024 * 1024;
/// Default retry backoff delays in milliseconds, matching PHP's `retry([1000, 2000, 4000], ...)`.
pub const DEFAULT_RETRY_BACKOFF_MS: [u64; 3] = [1000, 2000, 4000];
/// Default GraphiQL route path. PHP: `'/graphiql'`.
pub const DEFAULT_ROUTE_URI: &str = "/graphiql";
/// Default GraphiQL route name. PHP: `'graphiql'`.
pub const DEFAULT_ROUTE_NAME: &str = "graphiql";

/// Which Laravel for Rust middleware group a GraphiQL route registers inside.
///
/// PHP equivalent: specifying `'middleware' => ['web']`, `'middleware' => ['api']`, or omitting
/// `middleware` in `config/graphiql.php`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum RouteGroupKind {
    /// Register directly without a framework middleware group (matches PHP's default).
    #[default]
    None,
    /// Register inside Laravel's `web` middleware group (sessions, cookies, CSRF).
    Web,
    /// Register inside Laravel's `api` middleware group (under the application's API prefix).
    Api,
}

/// Configuration for one GraphiQL IDE route.
///
/// PHP equivalent: one entry under `config('graphiql.routes')` in `src/graphiql.php`.
///
/// ```
/// use laravel_rust_graphiql::{EndpointUrl, RouteConfig, SubscriptionUrl};
///
/// let route = RouteConfig::new("/admin/graphiql")
///     .name("graphiql.admin")
///     .endpoint(EndpointUrl::parse("/admin/graphql")?)
///     .subscription_endpoint(Some(SubscriptionUrl::parse("wss://admin.example.com/graphql")?))
///     .web();
///
/// assert_eq!(route.normalized_path(), "/admin/graphiql");
/// # Ok::<(), laravel_rust_graphiql::CoreError>(())
/// ```
#[derive(Clone)]
#[non_exhaustive]
pub struct RouteConfig {
    /// Route URI path (default: `"/graphiql"`). PHP: key in `config('graphiql.routes')`.
    pub uri: String,
    /// Logical route identifier (default: `Some("graphiql")`).
    ///
    /// Laravel for Rust 0.3 identifies routes by handler function rather than string names, so this
    /// field is preserved for configuration parity and [`GraphiQLConfig::route_by_name`] lookup.
    /// PHP: `routes.<uri>.name`.
    pub name: Option<String>,
    /// GraphQL HTTP endpoint URL (default: `"/graphql"`). PHP: `routes.<uri>.endpoint`.
    pub endpoint: EndpointUrl,
    /// Optional GraphQL subscription endpoint URL. PHP: `routes.<uri>.subscription-endpoint`.
    pub subscription_endpoint: Option<SubscriptionUrl>,
    /// Optional route URI prefix. PHP: `routes.<uri>.prefix`.
    pub prefix: Option<String>,
    /// Optional host pattern restricting the route to a domain. PHP: `routes.<uri>.domain`.
    pub domain: Option<String>,
    /// Framework middleware group (`None`, `Web`, or `Api`).
    pub group: RouteGroupKind,
    /// Additional typed Laravel middleware attached to this route. PHP: `routes.<uri>.middleware`.
    pub middleware: MiddlewareGroup,
    /// HTML `<title>` text (default: `"GraphiQL"`).
    pub title: String,
    /// HTML `<html lang="...">` language tag (default: `"en"`).
    pub lang: String,
    /// Optional per-route asset override. When `None`, inherits [`GraphiQLConfig::assets`].
    pub assets: Option<Assets>,
    /// Static HTTP headers added to `GraphiQL.createFetcher({ headers })`.
    headers: BTreeMap<String, String>,
    /// When `true`, injects the current session's CSRF token into `<meta name="csrf-token">` and
    /// forwards it via `csrf_header_name` (requires [`RouteGroupKind::Web`] or session middleware).
    pub csrf: bool,
    /// Header name sent for the CSRF token when `csrf` is `true` (default: `"X-CSRF-TOKEN"`).
    pub csrf_header_name: String,
    /// Optional custom view name to render instead of the built-in HTML renderer. When `None`,
    /// renders `graphiql::index` if registered in `laravel::view`, otherwise uses
    /// `laravel_rust_graphiql_core::render_html`.
    pub view: Option<String>,
}

impl Default for RouteConfig {
    fn default() -> Self {
        Self::new(DEFAULT_ROUTE_URI).name(DEFAULT_ROUTE_NAME)
    }
}

impl fmt::Debug for RouteConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let header_names: Vec<&str> = self.headers.keys().map(String::as_str).collect();
        f.debug_struct("RouteConfig")
            .field("uri", &self.uri)
            .field("name", &self.name)
            .field("endpoint", &self.endpoint)
            .field("subscription_endpoint", &self.subscription_endpoint)
            .field("prefix", &self.prefix)
            .field("domain", &self.domain)
            .field("group", &self.group)
            .field("middleware", &self.middleware)
            .field("title", &self.title)
            .field("lang", &self.lang)
            .field("assets", &self.assets)
            .field("header_names", &header_names)
            .field("csrf", &self.csrf)
            .field("csrf_header_name", &self.csrf_header_name)
            .field("view", &self.view)
            .finish()
    }
}

impl RouteConfig {
    /// Creates a new route at `uri` pointing to `"/graphql"` with default GraphiQL settings.
    #[must_use]
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: None,
            endpoint: EndpointUrl::default(),
            subscription_endpoint: None,
            prefix: None,
            domain: None,
            group: RouteGroupKind::None,
            middleware: MiddlewareGroup::default(),
            title: "GraphiQL".to_owned(),
            lang: "en".to_owned(),
            assets: None,
            headers: BTreeMap::new(),
            csrf: false,
            csrf_header_name: "X-CSRF-TOKEN".to_owned(),
            view: None,
        }
    }

    /// Sets the logical route name (`routes.<uri>.name`).
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Clears the logical route name.
    #[must_use]
    pub fn without_name(mut self) -> Self {
        self.name = None;
        self
    }

    /// Sets the GraphQL HTTP endpoint URL (`routes.<uri>.endpoint`).
    #[must_use]
    pub fn endpoint(mut self, endpoint: EndpointUrl) -> Self {
        self.endpoint = endpoint;
        self
    }

    /// Sets the GraphQL subscription endpoint URL (`routes.<uri>.subscription-endpoint`).
    #[must_use]
    pub fn subscription_endpoint(mut self, subscription_endpoint: Option<SubscriptionUrl>) -> Self {
        self.subscription_endpoint = subscription_endpoint;
        self
    }

    /// Sets a route URI prefix (`routes.<uri>.prefix`).
    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    /// Restricts this route to a host pattern (`routes.<uri>.domain`).
    #[must_use]
    pub fn domain(mut self, domain: impl Into<String>) -> Self {
        self.domain = Some(domain.into());
        self
    }

    /// Registers this route in Laravel's `web` middleware group.
    #[must_use]
    pub const fn web(mut self) -> Self {
        self.group = RouteGroupKind::Web;
        self
    }

    /// Registers this route in Laravel's `api` middleware group.
    #[must_use]
    pub const fn api(mut self) -> Self {
        self.group = RouteGroupKind::Api;
        self
    }

    /// Sets the framework middleware group for this route.
    #[must_use]
    pub const fn group(mut self, group: RouteGroupKind) -> Self {
        self.group = group;
        self
    }

    /// Appends custom Laravel middleware to this route (`routes.<uri>.middleware`).
    #[must_use]
    pub fn middleware(mut self, middleware: impl IntoMiddleware) -> Self {
        self.middleware.append(middleware);
        self
    }

    /// Sets the HTML `<title>` text for this route.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Sets the HTML `<html lang="...">` tag for this route.
    #[must_use]
    pub fn lang(mut self, lang: impl Into<String>) -> Self {
        self.lang = lang.into();
        self
    }

    /// Overrides the asset URLs and SRI hashes for this route.
    #[must_use]
    pub fn assets(mut self, assets: Assets) -> Self {
        self.assets = Some(assets);
        self
    }

    /// Adds a static HTTP header to `GraphiQL.createFetcher({ headers })`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Core`] if the header name or value is invalid.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Result<Self, Error> {
        let name = name.into();
        let value = value.into();
        // Reuse core validation via PageOptions so header rules stay identical across crates.
        let _ = PageOptions::new().header(name.clone(), value.clone())?;
        self.headers.insert(name, value);
        Ok(self)
    }

    /// Enables or disables automatic session CSRF token injection (`<meta name="csrf-token">`
    /// and the CSRF fetcher header).
    #[must_use]
    pub const fn with_csrf(mut self, enabled: bool) -> Self {
        self.csrf = enabled;
        self
    }

    /// Overrides the CSRF header name sent when [`Self::with_csrf`] is enabled.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Core`] if `name` is not a valid HTTP header token.
    pub fn csrf_header_name(mut self, name: impl Into<String>) -> Result<Self, Error> {
        let name = name.into();
        let _ = PageOptions::new().csrf_header_name(name.clone())?;
        self.csrf_header_name = name;
        Ok(self)
    }

    /// Forces this route to render the named view (for example `"graphiql::index"` or
    /// `"custom.graphiql"`).
    #[must_use]
    pub fn view(mut self, view_name: impl Into<String>) -> Self {
        self.view = Some(view_name.into());
        self
    }

    /// Returns the static fetcher headers configured on this route.
    #[must_use]
    pub const fn headers(&self) -> &BTreeMap<String, String> {
        &self.headers
    }

    /// Returns the normalized path combining [`Self::prefix`] and [`Self::uri`], matching
    /// Laravel's router path joining.
    #[must_use]
    pub fn normalized_path(&self) -> String {
        let prefix = self.prefix.as_deref().unwrap_or("");
        join_paths(prefix, &self.uri)
    }

    /// Validates this route configuration.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidConfig`] or [`Error::Core`] when any field is malformed.
    pub fn validate(&self) -> Result<(), Error> {
        validate_route_segment(&self.uri, "routes[].uri", true)?;
        if let Some(prefix) = &self.prefix {
            validate_route_segment(prefix, "routes[].prefix", false)?;
        }
        if let Some(domain) = &self.domain
            && (domain.trim().is_empty()
                || domain.contains(['/', '?', '#', ' ', '\t', '\r', '\n'])
                || domain.bytes().any(|b| b < 0x20 || b == 0x7f))
        {
            return Err(Error::InvalidConfig {
                field: "routes[].domain".to_owned(),
                reason: "domain must be a valid host pattern without scheme, path, or whitespace".to_owned(),
            });
        }
        let mut probe = PageOptions::new()
            .lang(self.lang.clone())?
            .csrf_header_name(self.csrf_header_name.clone())?;
        for (name, value) in &self.headers {
            probe = probe.header(name.clone(), value.clone())?;
        }
        Ok(())
    }
}

/// Package configuration section for `laravel-rust-graphiql`.
///
/// PHP equivalent: `config/graphiql.php` (`src/graphiql.php`).
///
/// Unlike PHP, where `GRAPHIQL_ENABLED` defaults to `true` in every environment, leaving
/// `GRAPHIQL_ENABLED` unset (`enabled: None`) enables GraphiQL only when `APP_ENV=local` and
/// disables it in `production`, `staging`, `testing`, and custom environments unless opted in.
///
/// ```
/// use laravel::Application;
/// use laravel::config::Env;
/// use laravel_rust_graphiql::{GraphiQLConfig, GraphiQLServiceProvider};
///
/// let _app = Application::configure()
///     .replace_env(Env::default())
///     .with_providers(|providers| {
///         providers.add(GraphiQLServiceProvider::new());
///     })
///     .with_config(|config, _| {
///         config.section_mut::<GraphiQLConfig>().enabled = Some(true);
///     });
/// ```
#[derive(Debug, Clone, Section)]
#[non_exhaustive]
pub struct GraphiQLConfig {
    /// Explicit enable override (`GRAPHIQL_ENABLED`).
    ///
    /// - `Some(true)`: register routes in any environment.
    /// - `Some(false)`: register no routes in any environment.
    /// - `None` (default): enabled only in [`Environment::Local`], disabled outside local.
    #[env("GRAPHIQL_ENABLED")]
    pub enabled: Option<bool>,

    /// Default subscription endpoint read from `GRAPHIQL_SUBSCRIPTION_ENDPOINT`.
    ///
    /// Applied to the default `/graphiql` route when loaded from the environment.
    /// PHP: `routes./graphiql.subscription-endpoint`.
    #[env("GRAPHIQL_SUBSCRIPTION_ENDPOINT")]
    pub default_subscription_endpoint: Option<SubscriptionUrl>,

    /// Configured GraphiQL IDE routes (default: one `/graphiql` route pointing to `/graphql`).
    /// PHP: `config('graphiql.routes')`.
    #[env(with = read_default_routes, default = vec![RouteConfig::default()])]
    pub routes: Vec<RouteConfig>,

    /// Optional base URL for local assets (`ASSET_URL`), matching PHP's `config('app.asset_url')`.
    ///
    /// When set, locally downloaded assets under `public/vendor/graphiql/` resolve against this
    /// root instead of the current request origin / `APP_URL`.
    #[env("ASSET_URL")]
    pub asset_url: Option<AssetUrl>,

    /// Emit root-relative URLs for local overrides (`GRAPHIQL_ROOT_RELATIVE_LOCAL_ASSETS`,
    /// default: `false`). When enabled, local URLs use the origin root regardless of `ASSET_URL`
    /// or request origin. The PHP `GraphiQLAsset::localURL` has no equivalent switch.
    #[env("GRAPHIQL_ROOT_RELATIVE_LOCAL_ASSETS", default = false)]
    pub root_relative_local_assets: bool,

    /// Default assets used when local files under `public/vendor/graphiql/` are absent.
    /// Defaults to pinned CDN URLs with verified SHA-384 SRI hashes.
    pub assets: Assets,

    /// Per-attempt deadline for `graphiql:download-assets` (`GRAPHIQL_DOWNLOAD_TIMEOUT`,
    /// default: 30 seconds), covering connect, headers, and full body transfer.
    #[env("GRAPHIQL_DOWNLOAD_TIMEOUT", seconds, default = 30)]
    pub download_timeout: ExactDuration,

    /// Retry backoff delays in milliseconds between failed download attempts
    /// (`GRAPHIQL_DOWNLOAD_RETRY_BACKOFF_MS`, default: `[1000, 2000, 4000]`, matching PHP's
    /// `DownloadAssetsCommand`).
    #[env(with = read_retry_backoff, default = DEFAULT_RETRY_BACKOFF_MS.to_vec())]
    pub download_retry_backoff_ms: Vec<u64>,

    /// Maximum allowed size in bytes for a single downloaded asset
    /// (`GRAPHIQL_MAX_DOWNLOAD_BYTES`, default: 5 MiB).
    #[env("GRAPHIQL_MAX_DOWNLOAD_BYTES", default = DEFAULT_MAX_DOWNLOAD_BYTES)]
    pub max_download_bytes: usize,

    /// Whether `graphiql:download-assets` verifies downloaded bytes against each asset's SRI hash
    /// before writing to disk (`GRAPHIQL_VERIFY_DOWNLOAD_INTEGRITY`, default: `true`).
    ///
    /// When `true`, every configured asset must carry an SRI digest or the download fails before
    /// sending any HTTP request.
    #[env("GRAPHIQL_VERIFY_DOWNLOAD_INTEGRITY", default = true)]
    pub verify_download_integrity: bool,

    /// Whether `graphiql:download-assets` permits plain `http://` URLs
    /// (`GRAPHIQL_ALLOW_INSECURE_DOWNLOAD_HTTP`, default: `false`, HTTPS required).
    #[env("GRAPHIQL_ALLOW_INSECURE_DOWNLOAD_HTTP", default = false)]
    pub allow_insecure_download_http: bool,

    /// Explicit allowlist of hosts that `graphiql:download-assets` may follow HTTP redirects to
    /// (`GRAPHIQL_ALLOWED_REDIRECT_HOSTS`, comma-separated, default empty = refuse all redirects).
    #[env("GRAPHIQL_ALLOWED_REDIRECT_HOSTS", separator = ",", default = Vec::new())]
    pub allowed_download_redirect_hosts: Vec<String>,
}

impl GraphiQLConfig {
    /// Returns whether GraphiQL routes should be registered in `env`.
    ///
    /// When [`Self::enabled`] is `Some(flag)`, returns `flag`. When `None`, returns `true` only
    /// for [`Environment::Local`] and `false` outside local (opt-in in production/staging/testing).
    #[must_use]
    pub fn is_enabled(&self, env: &Environment) -> bool {
        self.enabled.unwrap_or_else(|| env.is_local())
    }

    /// Sets whether local overrides use root-relative URLs.
    ///
    /// The PHP `GraphiQLAsset::localURL` has no equivalent switch.
    ///
    /// ```
    /// use laravel_rust_graphiql::GraphiQLConfig;
    ///
    /// let config = GraphiQLConfig::default().with_root_relative_local_assets(true);
    /// assert!(config.root_relative_local_assets);
    /// ```
    #[must_use]
    pub fn with_root_relative_local_assets(mut self, enabled: bool) -> Self {
        self.root_relative_local_assets = enabled;
        self
    }

    /// Appends a [`RouteConfig`] entry to [`Self::routes`].
    pub fn add_route(&mut self, route: RouteConfig) -> &mut Self {
        self.routes.push(route);
        self
    }

    /// Replaces [`Self::routes`] with `routes`.
    pub fn set_routes(&mut self, routes: Vec<RouteConfig>) -> &mut Self {
        self.routes = routes;
        self
    }

    /// Looks up a configured route by its logical [`RouteConfig::name`].
    #[must_use]
    pub fn route_by_name(&self, name: &str) -> Option<&RouteConfig> {
        self.routes
            .iter()
            .find(|route| route.name.as_deref() == Some(name))
    }

    /// Looks up a configured route by normalized path and optional host domain.
    ///
    /// PHP equivalent: the lookup performed by `GraphiQLController::__invoke`.
    #[must_use]
    pub fn route_for_path(&self, path: &str, domain: Option<&str>) -> Option<&RouteConfig> {
        let normalized = normalize_path(path);
        self.routes.iter().find(|route| {
            route.normalized_path() == normalized
                && match (&route.domain, domain) {
                    (Some(configured), Some(host)) => configured.eq_ignore_ascii_case(host),
                    (None, _) => true,
                    (Some(_), None) => false,
                }
        })
    }

    /// Validates all configured routes and downloader settings.
    ///
    /// # Errors
    ///
    /// Returns [`Error`] on invalid route definitions, duplicate `(domain, path)` registrations,
    /// or zero download limits.
    pub fn validate(&self) -> Result<(), Error> {
        if self.max_download_bytes == 0 {
            return Err(Error::InvalidConfig {
                field: "max_download_bytes".to_owned(),
                reason: "must be greater than zero".to_owned(),
            });
        }
        if std::time::Duration::from(self.download_timeout).is_zero() {
            return Err(Error::InvalidConfig {
                field: "download_timeout".to_owned(),
                reason: "must be greater than zero".to_owned(),
            });
        }
        for host in &self.allowed_download_redirect_hosts {
            if host.trim().is_empty()
                || host.contains(['/', '?', '#', ' ', '\t', '\r', '\n', ':'])
                || host.bytes().any(|b| b < 0x20 || b == 0x7f)
            {
                return Err(Error::InvalidConfig {
                    field: "allowed_download_redirect_hosts".to_owned(),
                    reason: format!(
                        "redirect host `{host}` must be a plain hostname without scheme, port, path, or whitespace"
                    ),
                });
            }
        }

        let mut seen = HashSet::new();
        for route in &self.routes {
            route.validate()?;
            let normalized = route.normalized_path();
            let domain = route
                .domain
                .as_deref()
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            let key = (route.group, domain.clone(), normalized.clone());
            if !seen.insert(key) {
                let display = if domain.is_empty() {
                    normalized
                } else {
                    format!("{domain}{normalized}")
                };
                return Err(Error::DuplicateRoute { route: display });
            }
        }
        Ok(())
    }
}

fn read_default_routes(env: &Env) -> Option<Vec<RouteConfig>> {
    let mut default_route = RouteConfig::default();
    if let Some(raw) = env.get::<String>("GRAPHIQL_SUBSCRIPTION_ENDPOINT")
        && !raw.is_empty()
        && let Ok(parsed) = SubscriptionUrl::parse(raw)
    {
        default_route.subscription_endpoint = Some(parsed);
    }
    Some(vec![default_route])
}

fn read_retry_backoff(env: &Env) -> Option<Vec<u64>> {
    let raw: String = env.get("GRAPHIQL_DOWNLOAD_RETRY_BACKOFF_MS")?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Some(Vec::new());
    }
    trimmed
        .split(',')
        .map(|part| part.trim().parse::<u64>().ok())
        .collect()
}

/// Normalizes a request or route path to match PHP's `'/' . trim($path, '/')`.
#[must_use]
pub fn normalize_path(path: &str) -> String {
    let trimmed = path.trim_matches('/');
    if trimmed.is_empty() {
        "/".to_owned()
    } else {
        format!("/{trimmed}")
    }
}

/// Joins an optional prefix and route URI without duplicate or trailing slashes.
#[must_use]
pub(crate) fn join_paths(prefix: &str, uri: &str) -> String {
    let prefix = prefix.trim_matches('/');
    let uri = uri.trim_matches('/');
    match (prefix.is_empty(), uri.is_empty()) {
        (true, true) => "/".to_owned(),
        (true, false) => format!("/{uri}"),
        (false, true) => format!("/{prefix}"),
        (false, false) => format!("/{prefix}/{uri}"),
    }
}

fn validate_route_segment(value: &str, field: &str, allow_root: bool) -> Result<(), Error> {
    if value.trim().is_empty() {
        return Err(Error::InvalidConfig {
            field: field.to_owned(),
            reason: "must not be empty".to_owned(),
        });
    }
    if !allow_root && value.trim_matches('/').is_empty() {
        return Err(Error::InvalidConfig {
            field: field.to_owned(),
            reason: "must contain at least one path segment".to_owned(),
        });
    }
    if value.contains(['?', '#', '{', '}', ' ', '\t', '\r', '\n', '\\'])
        || value.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return Err(Error::InvalidConfig {
            field: field.to_owned(),
            reason: "must be a plain static URI path without query, fragment, braces, or control characters"
                .to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabled_defaults_to_local_only_and_obeys_explicit_override() {
        let cfg = GraphiQLConfig::default();
        assert!(cfg.is_enabled(&Environment::Local));
        assert!(!cfg.is_enabled(&Environment::Production));
        assert!(!cfg.is_enabled(&Environment::Staging));
        assert!(!cfg.is_enabled(&Environment::Testing));
        assert!(!cfg.is_enabled(&Environment::Other("preview".to_owned())));

        let opt_in = GraphiQLConfig {
            enabled: Some(true),
            ..GraphiQLConfig::default()
        };
        assert!(opt_in.is_enabled(&Environment::Production));

        let opt_out = GraphiQLConfig {
            enabled: Some(false),
            ..GraphiQLConfig::default()
        };
        assert!(!opt_out.is_enabled(&Environment::Local));
    }

    #[test]
    fn route_config_debug_redacts_header_values() {
        let route = RouteConfig::default()
            .header("Authorization", "Bearer super-secret")
            .unwrap();
        let dbg = format!("{route:?}");
        assert!(!dbg.contains("super-secret"));
        assert!(dbg.contains("Authorization"));
    }

    #[test]
    fn validation_rejects_duplicate_and_malformed_routes() {
        let mut dup = GraphiQLConfig::default();
        dup.add_route(RouteConfig::new("graphiql/"));
        assert!(matches!(dup.validate(), Err(Error::DuplicateRoute { .. })));

        let mut bad_uri = GraphiQLConfig::default();
        bad_uri.set_routes(vec![RouteConfig::new("/graphiql?x=1")]);
        assert!(matches!(bad_uri.validate(), Err(Error::InvalidConfig { .. })));
    }
}
