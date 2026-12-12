//! Service provider for `laravel-rust-graphiql`.
//!
//! Provenance: ported from `src/GraphiQLServiceProvider.php` and `src/routes.php` in
//! `mll-lab/laravel-graphiql` v4.2.0 (MIT).

use std::sync::Arc;

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;
use laravel::routing::Router;

use crate::command::DownloadAssetsCommand;
use crate::config::{GraphiQLConfig, RouteConfig, RouteGroupKind};
use crate::error::Error;
use crate::http::render_route;

/// Registers the `graphiql` config section, the `graphiql:download-assets` console command, and
/// each configured GraphiQL IDE route when enabled for the application's environment.
///
/// PHP equivalent: `MLL\GraphiQL\GraphiQLServiceProvider`.
///
/// ```
/// use laravel::Application;
/// use laravel_rust_graphiql::GraphiQLServiceProvider;
///
/// let _builder = Application::configure().with_providers(|providers| {
///     providers.add(GraphiQLServiceProvider::new());
/// });
/// ```
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct GraphiQLServiceProvider;

impl GraphiQLServiceProvider {
    /// Creates a new [`GraphiQLServiceProvider`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl ServiceProvider for GraphiQLServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.commands().add::<DownloadAssetsCommand>();
        app.views()
            .namespace("graphiql", "resources/views/vendor/graphiql");

        let app_config = app.config();
        let graphiql = app_config.section::<GraphiQLConfig>().clone();
        let enabled = graphiql.is_enabled(&app_config.app.env);
        let base_path = Arc::new(app_config.app.base_path.clone());

        if !enabled {
            return;
        }

        let shared_config = Arc::new(graphiql.clone());
        let routing = app.routing();

        for route_cfg in graphiql.routes {
            let group = route_cfg.group;
            let shared_config = Arc::clone(&shared_config);
            let base_path = Arc::clone(&base_path);
            let register_one = move |router: &mut Router| {
                register_route(router, route_cfg, shared_config, base_path);
            };

            match group {
                RouteGroupKind::None => {
                    routing.routes(register_one);
                }
                RouteGroupKind::Web => {
                    routing.web(register_one);
                }
                RouteGroupKind::Api => {
                    routing.api(register_one);
                }
            }
        }
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.config()
            .section::<GraphiQLConfig>()
            .validate()
            .map_err(Error::into_http)
    }
}

fn register_route(
    router: &mut Router,
    route_cfg: RouteConfig,
    shared_config: Arc<GraphiQLConfig>,
    base_path: Arc<std::path::PathBuf>,
) {
    let uri = route_cfg.uri.clone();
    let prefix = route_cfg.prefix.clone();
    let domain = route_cfg.domain.clone();
    let middleware = route_cfg.middleware.clone();
    let shared_route = Arc::new(route_cfg);

    let handler = move || {
        let route = Arc::clone(&shared_route);
        let config = Arc::clone(&shared_config);
        let base_path = Arc::clone(&base_path);
        async move { render_route(&route, &config, &base_path) }
    };

    match (domain, prefix) {
        (Some(domain), Some(prefix)) => {
            router.domain(&domain).prefix(&prefix).group(move |r| {
                r.get(&uri, handler).middleware(middleware);
            });
        }
        (Some(domain), None) => {
            router.domain(&domain).group(move |r| {
                r.get(&uri, handler).middleware(middleware);
            });
        }
        (None, Some(prefix)) => {
            router.prefix(&prefix).group(move |r| {
                r.get(&uri, handler).middleware(middleware);
            });
        }
        (None, None) => {
            router.get(&uri, handler).middleware(middleware);
        }
    }
}
