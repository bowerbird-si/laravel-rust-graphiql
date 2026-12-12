# Cookbook

End-to-end recipes for session CSRF authentication, strict CSP nonces, multiple GraphQL endpoints, and self-hosted assets.

## Session authentication with CSRF

**Goal:** Serve GraphiQL only to signed-in browser users against a session-authenticated GraphQL
API that requires an `X-CSRF-TOKEN` header.

**Setup:** Configure `APP_KEY` in `.env` (or your environment), put the GraphiQL route in the `web`
middleware group, enable `.with_csrf(true)`, and attach session-backed authentication middleware
(such as `laravel::auth::Authenticate` or a middleware that checks the signed-in session state).

```rust
use laravel::Application;
use laravel::http::{Middleware, Next, Request, Response};
use laravel_rust_graphiql::{EndpointUrl, GraphiQLConfig, GraphiQLServiceProvider, RouteConfig};

#[derive(Clone)]
struct RequireSignedInSession;

impl Middleware for RequireSignedInSession {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let session = request.session()?;
        if session.get::<u64>("user_id").is_none() {
            return Err(laravel::abort(403));
        }
        Ok(next.run(request).await)
    }
}

fn app_with_session_csrf() -> Application {
    // Loads APP_ENV and APP_KEY from the process environment / .env file.
    Application::configure()
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(|config, _| {
            config.section_mut::<GraphiQLConfig>().set_routes(vec![
                RouteConfig::new("/graphiql")
                    .name("graphiql")
                    .endpoint(EndpointUrl::parse("/graphql").unwrap())
                    .web()
                    .with_csrf(true)
                    .middleware(RequireSignedInSession),
            ]);
        })
        .create()
}
```

**How it works:** At request time, the handler reads `laravel::session::csrf_token()`, emits
`<meta name="csrf-token" content="...">` in `<head>`, and wires
`document.querySelector('meta[name="csrf-token"]')?.content ?? ''` into `GraphiQL.createFetcher`
under `X-CSRF-TOKEN`. Calling `.with_csrf(true)` without session middleware fails with a 500 error
because no session exists to provide a token.

## Strict Content Security Policy with per-request nonces

**Goal:** Run GraphiQL under a strict nonce-based CSP without `'unsafe-inline'`.

**Setup:** Attach middleware that generates a random nonce per request, registers it with
`laravel::view::use_csp_nonce`, and sends the `Content-Security-Policy` header.

```rust
use laravel::Application;
use laravel::config::Env;
use laravel::http::{Middleware, Next, Request, Response};
use laravel_rust_graphiql::{GraphiQLConfig, GraphiQLServiceProvider, RouteConfig};

#[derive(Clone)]
struct GraphiqlCspMiddleware;

impl Middleware for GraphiqlCspMiddleware {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let nonce = laravel::str::random(32);
        laravel::view::use_csp_nonce(&nonce);

        let response = next.run(request).await;
        Ok(response.with_header(
            "content-security-policy",
            format!(
                "default-src 'self'; \
                 script-src 'nonce-{nonce}' 'strict-dynamic'; \
                 style-src 'nonce-{nonce}'; \
                 connect-src 'self' wss:; \
                 img-src 'self' https://raw.githubusercontent.com data:"
            ),
        ))
    }
}

fn app_with_csp() -> Application {
    Application::configure()
        .replace_env(Env::from_iter([("APP_ENV", "local")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(|config, _| {
            config.section_mut::<GraphiQLConfig>().set_routes(vec![
                RouteConfig::new("/graphiql")
                    .name("graphiql")
                    .middleware(GraphiqlCspMiddleware),
            ]);
        })
        .create()
}
```

**How it works:** The handler reads `laravel::view::csp_nonce()`, validates it with `CspNonce`,
and adds `nonce="..."` to the inline `<style>`, both external `<link rel="stylesheet">` tags, all
four external `<script>` tags, and the inline bootstrap `<script>`. Ensure `connect-src` allows
your GraphQL HTTP and WebSocket endpoints.

## Multiple GraphQL endpoints by prefix and subdomain

**Goal:** Expose separate public and internal GraphQL schemas in one application.

```rust
use laravel::Application;
use laravel::config::Env;
use laravel_rust_graphiql::{
    EndpointUrl, GraphiQLConfig, GraphiQLServiceProvider, RouteConfig, SubscriptionUrl,
};

fn app_with_multiple_schemas() -> Application {
    Application::configure()
        .replace_env(Env::from_iter([("APP_ENV", "local")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(|config, _| {
            config.section_mut::<GraphiQLConfig>().set_routes(vec![
                RouteConfig::new("/graphiql")
                    .name("graphiql.v1")
                    .endpoint(EndpointUrl::parse("/graphql").unwrap())
                    .title("Public GraphQL"),
                RouteConfig::new("/graphiql")
                    .name("graphiql.internal")
                    .prefix("internal")
                    .domain("ops.example.com")
                    .endpoint(EndpointUrl::parse("https://ops.example.com/internal/graphql").unwrap())
                    .subscription_endpoint(Some(
                        SubscriptionUrl::parse("wss://ops.example.com/internal/graphql").unwrap(),
                    ))
                    .title("Internal GraphQL"),
            ]);
        })
        .create()
}
```

**How it works:** Each route captures its own `RouteConfig` at registration time, so prefixed and
domain-scoped routes work independently without colliding.

## Custom CDN mirror with explicit SRI hashes

**Goal:** Serve GraphiQL assets from your own corporate CDN mirror while keeping strict SRI checks.

```rust
use laravel_rust_graphiql_core::{
    Asset, AssetKind, AssetUrl, Assets, PageOptions, SriAlgorithm, SriHash, render_html,
};

fn render_from_mirror(mirror_js_bytes: &[u8]) -> Result<String, laravel_rust_graphiql_core::Error> {
    let mut assets = Assets::cdn();
    let mirror_url = AssetUrl::parse("https://assets.example.com/graphiql/4.1.2/index.umd.js")?;
    let sri = SriHash::compute(SriAlgorithm::Sha384, mirror_js_bytes);
    assets.set(AssetKind::GraphiqlJs, Asset::with_integrity(mirror_url, sri));

    let options = PageOptions::new().assets(assets);
    Ok(render_html(&options))
}
```

**How it works:** `Asset::with_integrity` pairs the custom HTTPS URL with its SHA-384 digest and
sets `crossorigin="anonymous"`. Running `graphiql:download-assets` against the same `Assets`
configuration verifies downloaded bytes against that exact digest before writing to disk.
