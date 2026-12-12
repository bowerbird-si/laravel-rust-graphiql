# Migrating from PHP

Map `mll-lab/laravel-graphiql` v4.2.0 configuration, classes, and commands to `laravel-rust-graphiql` and review every deliberate divergence.

## Equivalent APIs

| PHP (`mll-lab/laravel-graphiql` 4.2) | Rust (`laravel-rust-graphiql`) |
| --- | --- |
| `MLL\GraphiQL\GraphiQLServiceProvider` (auto-discovered) | `providers.add(GraphiQLServiceProvider::new())` in `with_providers` |
| `config('graphiql.enabled')` / `GRAPHIQL_ENABLED` | `GraphiQLConfig::enabled` / `GRAPHIQL_ENABLED` (defaults to `local` only) |
| `config('graphiql.routes')` | `GraphiQLConfig::routes` (`Vec<RouteConfig>`) |
| `routes.<uri>.name` | `RouteConfig::name` (lookup via `GraphiQLConfig::route_by_name`) |
| `routes.<uri>.endpoint` | `RouteConfig::endpoint` (`EndpointUrl`, default `"/graphql"`) |
| `routes.<uri>.subscription-endpoint` / `GRAPHIQL_SUBSCRIPTION_ENDPOINT` | `RouteConfig::subscription_endpoint` (`Option<SubscriptionUrl>`) |
| `routes.<uri>.middleware` | `RouteConfig::web()`, `.api()`, `.middleware(...)` |
| `routes.<uri>.prefix` | `RouteConfig::prefix(...)` |
| `routes.<uri>.domain` | `RouteConfig::domain(...)` |
| `MLL\GraphiQL\GraphiQLAsset::*()` | `laravel_rust_graphiql::assets::available_assets` and `Assets::cdn()` |
| `GraphiQLAsset::publicPath($path)` | `laravel_rust_graphiql::assets::public_path(&base_path, path)` |
| `GraphiQLAsset::localURL($path)` | `laravel_rust_graphiql::assets::local_url_for_config(&config, path)` (honors `ASSET_URL`) |
| `php artisan graphiql:download-assets` | `cargo run -- graphiql:download-assets` (`DownloadAssetsCommand`) |
| `vendor:publish --tag=graphiql-view` | Place `resources/views/vendor/graphiql/index.html` (auto-registered) or use `PageOptions` |

## Before and after

PHP `config/graphiql.php`:

```php
return [
    'routes' => [
        '/graphiql' => [
            'name' => 'graphiql',
            'middleware' => ['web'],
            'endpoint' => '/graphql',
            'subscription-endpoint' => env('GRAPHIQL_SUBSCRIPTION_ENDPOINT', null),
        ],
    ],
    'enabled' => env('GRAPHIQL_ENABLED', true),
];
```

Rust in `Application::configure()`:

```rust
use laravel::Application;
use laravel_rust_graphiql::{EndpointUrl, GraphiQLConfig, GraphiQLServiceProvider, RouteConfig};

let _builder = Application::configure()
    .with_providers(|providers| {
        providers.add(GraphiQLServiceProvider::new());
    })
    .with_config(|config, _| {
        let graphiql = config.section_mut::<GraphiQLConfig>();
        graphiql.set_routes(vec![
            RouteConfig::new("/graphiql")
                .name("graphiql")
                .endpoint(EndpointUrl::parse("/graphql").unwrap())
                .web()
                .with_csrf(true),
        ]);
    });
```

## Deliberate differences from PHP

1. **Disabled outside `local` by default (`config.enabled`):** PHP enables GraphiQL in production
   unless `GRAPHIQL_ENABLED=false`. Rust enables it only in `APP_ENV=local` when `GRAPHIQL_ENABLED`
   is unset. Set `GRAPHIQL_ENABLED=true` explicitly (with auth middleware) to expose it in staging
   or production.
2. **Pinned CDN versions with SRI (`asset.cdn-defaults`):** PHP uses floating `@18` and `@4` CDN
   tags without integrity attributes. Rust pins exact versions (`react@18.3.1`, `react-dom@18.3.1`,
   `graphiql@4.1.2`, `@graphiql/plugin-explorer@4.0.6`, commit-pinned favicon) with verified SHA-384
   SRI hashes and `crossorigin="anonymous"`.
3. **Default non-empty endpoint on custom routes (`config.route.endpoint`):** The default route
   uses `/graphql` in both PHP and Rust. When a custom route omits `endpoint` in PHP,
   `GraphiQLController` passes `null` and renders `url: ''`. Rust's `RouteConfig::new` defaults
   every route's endpoint to `/graphql` and requires a valid non-empty `EndpointUrl`.
4. **Context-aware HTML and JavaScript escaping (`view.escaping`):** PHP interpolates `$url` and
   `$subscriptionUrl` through Blade HTML escaping inside single-quoted JS strings, emitting HTML
   entities (`&#039;`, `&amp;`, `&lt;/script&gt;`) while leaving backslashes unescaped (corrupting
   URL characters and risking malformed JavaScript when a trailing backslash escapes the closing
   quote). Rust HTML-escapes attributes and text, JSON/JS-escapes script values (escaping `<`, `>`,
   `&`, `'`, `U+2028`, `U+2029`), and adds CSP nonces when configured.
5. **URL scheme validation (`controller.maybe-url`):** On PHP 8.5, `FILTER_VALIDATE_URL` returns
   `false` for `javascript:alert(1)`, so PHP's `maybeURL()` returns it unchanged through its
   fallback branch straight into the view. Rust validates every URL and rejects unsafe schemes,
   protocol-relative URLs (`//`), and ASCII control characters.
6. **Prefixed routes work out of the box (`route.prefix`):** In PHP 4.2.0, setting `prefix` on a
   route registers `/<prefix>/<uri>` on the router, but `GraphiQLController` looks up the full
   prefixed path in `graphiql.routes` and returns `404`. Rust binds each route handler directly to
   its `RouteConfig`, so prefixed routes return `200`.
7. **Logical route names (`route.name`):** Laravel for Rust 0.3 routes by handler function rather
   than string names. `RouteConfig::name` stays available for config parity and
   `GraphiQLConfig::route_by_name()`.
8. **No `vendor:publish` (`provider.publish`):** Configure via `GraphiQLConfig` and override views
   by placing `resources/views/vendor/graphiql/index.html` (or registering a custom namespace)
   rather than publishing PHP files.
9. **No Lumen branch (`provider.lumen`):** Use `laravel-rust-graphiql` on Laravel for Rust 0.3 or
   `laravel-rust-graphiql-core` standalone.

Note on download timeouts: PHP's `DownloadAssetsCommand` passes `'timeout' => 30` to PHP's HTTP
stream context (a socket read timeout), whereas Rust enforces a hard 30-second whole-attempt
deadline covering connect, headers, and full body transfer.
