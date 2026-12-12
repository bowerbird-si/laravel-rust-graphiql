# Getting started

Install `laravel-rust-graphiql`, register `GraphiQLServiceProvider`, and open `/graphiql` against a local Laravel for Rust 0.3 application.

## Prerequisites

- Rust 1.99 or newer (edition 2024).
- A Laravel for Rust 0.3 application with a running GraphQL endpoint (default `/graphql`).

## Installation

Add `laravel-rust-graphiql` to `Cargo.toml`:

```toml
[dependencies]
laravel-rust = { version = "0.3", default-features = false }
laravel-rust-graphiql = { git = "https://github.com/bowerbird-si/laravel-rust-graphiql" }
```

To use only the framework-free HTML renderer outside Laravel for Rust, depend on
`laravel-rust-graphiql-core` instead.

## Register the provider

Add `GraphiQLServiceProvider` inside `with_providers`:

```rust
use laravel::Application;
use laravel::config::Env;
use laravel_rust_graphiql::GraphiQLServiceProvider;

fn main() {
    let _app = Application::configure()
        .replace_env(Env::from_iter([("APP_ENV", "local")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .create();
}
```

When `APP_ENV=local`, the provider registers `GET /graphiql` pointing at `/graphql` using pinned
CDN assets with SHA-384 Subresource Integrity hashes.

Outside `local` (`production`, `staging`, `testing`, or custom environments), routes are **not**
registered unless you opt in with `GRAPHIQL_ENABLED=true` or set
`config.section_mut::<GraphiQLConfig>().enabled = Some(true)`.

## Render HTML directly

You can also call `render_html` directly from any handler or standalone service:

```rust
use laravel_rust_graphiql::{EndpointUrl, PageOptions, SubscriptionUrl, render_html};

fn main() -> Result<(), laravel_rust_graphiql::CoreError> {
    let options = PageOptions::new()
        .endpoint(EndpointUrl::parse("/graphql")?)
        .subscription_endpoint(Some(SubscriptionUrl::parse(
            "wss://api.example.com/graphql",
        )?))
        .title("API Explorer");

    let html = render_html(&options);
    println!("Rendered {} bytes of GraphiQL HTML", html.len());
    Ok(())
}
```

## Next steps

- Configure multiple endpoints, domains, prefixes, and middleware in [Configuration](configuration.md).
- Download assets locally or customize the HTML template in [Assets and views](assets-and-views.md).
- Copy working recipes for CSRF and CSP headers from the [Cookbook](cookbook.md).
- Review production hardening before enabling GraphiQL outside `local` in [Security](security.md).
