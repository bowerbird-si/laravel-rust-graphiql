# Configuration

Configure `GraphiQLConfig` and per-route `RouteConfig` entries via environment variables or inside `Application::configure().with_config(...)`.

## Environment variables

`GraphiQLConfig` reads these variables automatically when `GraphiQLServiceProvider` runs:

| Variable | Type | Default | Purpose |
| --- | --- | --- | --- |
| `GRAPHIQL_ENABLED` | `bool` | unset (`local` only) | Explicitly enable (`true`) or disable (`false`) route registration in any environment |
| `GRAPHIQL_SUBSCRIPTION_ENDPOINT` | `SubscriptionUrl` | unset | Sets `subscription_endpoint` on the default `/graphiql` route (`ws://`, `wss://`, `http://`, `https://`, or `/...`) |
| `ASSET_URL` | `AssetUrl` | unset | Optional base URL root for locally served assets under `public/vendor/graphiql/` (matches PHP's `config('app.asset_url')`) |
| `GRAPHIQL_ROOT_RELATIVE_LOCAL_ASSETS` | `bool` | `false` | Use `/vendor/graphiql/...` URLs for local assets, overriding `ASSET_URL` when enabled |
| `GRAPHIQL_DOWNLOAD_TIMEOUT` | seconds (`u64`) | `30` | Per-attempt whole-transfer deadline for `graphiql:download-assets` |
| `GRAPHIQL_DOWNLOAD_RETRY_BACKOFF_MS` | comma-separated `u64` | `1000,2000,4000` | Backoff delays in milliseconds between failed download attempts |
| `GRAPHIQL_MAX_DOWNLOAD_BYTES` | `usize` | `5242880` (5 MiB) | Maximum allowed byte size for each downloaded asset |
| `GRAPHIQL_VERIFY_DOWNLOAD_INTEGRITY` | `bool` | `true` | Require and verify an SRI digest on every downloaded asset before writing |
| `GRAPHIQL_ALLOW_INSECURE_DOWNLOAD_HTTP` | `bool` | `false` | Permit plain `http://` URLs during `graphiql:download-assets` (off by default) |
| `GRAPHIQL_ALLOWED_REDIRECT_HOSTS` | comma-separated hostnames | empty | Allowlist of redirect target hosts during `graphiql:download-assets` (empty refuses all redirects) |

## Environment gating

When `GRAPHIQL_ENABLED` is unset (`enabled: None`), `GraphiQLConfig::is_enabled(&env)` returns
`true` only for `Environment::Local` and `false` for `Production`, `Staging`, `Testing`, and
`Other(_)`. Setting `GRAPHIQL_ENABLED=false` disables routes even in `local`. Setting
`GRAPHIQL_ENABLED=true` enables them in any environment.

## Route options (`RouteConfig`)

Default configuration registers one route:

- `uri`: `"/graphiql"`
- `name`: `Some("graphiql")`
- `endpoint`: `"/graphql"`
- `subscription_endpoint`: value of `GRAPHIQL_SUBSCRIPTION_ENDPOINT` (or `None`)
- `group`: `RouteGroupKind::None`
- `title`: `"GraphiQL"`
- `lang`: `"en"`

Use `with_config` to add or replace routes:

```rust
use laravel::Application;
use laravel_rust_graphiql::{
    EndpointUrl, GraphiQLConfig, GraphiQLServiceProvider, RouteConfig, SubscriptionUrl,
};

let _builder = Application::configure()
    .with_providers(|providers| {
        providers.add(GraphiQLServiceProvider::new());
    })
    .with_config(|config, _| {
        let graphiql = config.section_mut::<GraphiQLConfig>();
        graphiql.set_routes(vec![
            RouteConfig::new("/graphiql")
                .name("graphiql.public")
                .endpoint(EndpointUrl::parse("/graphql").unwrap()),
            RouteConfig::new("/graphiql")
                .name("graphiql.admin")
                .prefix("admin")
                .domain("admin.example.com")
                .endpoint(EndpointUrl::parse("/admin/graphql").unwrap())
                .subscription_endpoint(Some(
                    SubscriptionUrl::parse("wss://admin.example.com/graphql").unwrap(),
                ))
                .title("Admin GraphiQL")
                .web()
                .with_csrf(true),
        ]);
    });
```

### Middleware groups and custom middleware

- `RouteConfig::group(RouteGroupKind::None)` (default): registers via `routing.routes(...)` without
  the `web` or `api` middleware groups, matching PHP when `middleware` is omitted.
- `RouteConfig::web()`: registers inside Laravel's `web` middleware group (sessions, cookies, CSRF).
- `RouteConfig::api()`: registers inside Laravel's `api` middleware group (under the application's
  configured API prefix, default `/api`).
- `RouteConfig::middleware(m)`: appends any typed Laravel `Middleware`, `MiddlewareGroup`, or
  wrapped Tower layer to the route.

### Startup validation errors

`GraphiQLServiceProvider::boot` calls `GraphiQLConfig::validate()` and stops application startup
with an `Error` if:

- a route URI or prefix is empty or contains `?`, `#`, `{`, `}`, spaces, or control bytes
  (`Error::InvalidConfig`);
- a route domain contains a scheme, path, or whitespace (`Error::InvalidConfig`);
- two routes share the same `(group, domain, normalized_path)` (`Error::DuplicateRoute`);
- a route's `lang`, static header name/value, or CSRF header name is invalid (`Error::Core`);
- `max_download_bytes` or `download_timeout` is zero (`Error::InvalidConfig`).
