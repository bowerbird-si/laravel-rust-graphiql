# laravel-rust-graphiql

Rust port of `mll-lab/laravel-graphiql` v4.2.0 serving the GraphiQL 4 IDE on Laravel for Rust 0.4 with SRI-pinned assets, CSP nonces, and opt-in production gating.

This package serves the [GraphiQL 4](https://github.com/graphql/graphiql) browser IDE from one or
more configurable routes. It does not implement a GraphQL server; point it at your existing
GraphQL endpoint.

The workspace publishes two crates:

- `laravel-rust-graphiql`: Laravel for Rust 0.4 service provider, route registration, configuration,
  local asset resolution, custom view override, and the `graphiql:download-assets` command.
- `laravel-rust-graphiql-core`: framework-free HTML renderer, URL and CSP nonce validators, and
  Subresource Integrity (SRI) hash verification.

| If you want to… | Read |
| --- | --- |
| Install the package and serve `/graphiql` locally | [Getting started](getting-started.md) |
| Configure routes, endpoints, domains, prefixes, middleware, and env vars | [Configuration](configuration.md) |
| Use local assets, `graphiql:download-assets`, custom views, or the core crate | [Assets and views](assets-and-views.md) |
| Follow complete recipes for CSRF, CSP nonces, multi-endpoint setups, and self-hosted assets | [Cookbook](cookbook.md) |
| Map PHP `mll-lab/laravel-graphiql` settings and understand deliberate differences | [Migrating from PHP](migrating-from-php.md) |
| Fix 404s, SRI mismatches, CSP violations, or startup validation errors | [Troubleshooting](troubleshooting.md) |
| Review trust boundaries, security guarantees, and deployment requirements | [Security](security.md) |

Community package, not affiliated with Laravel.
