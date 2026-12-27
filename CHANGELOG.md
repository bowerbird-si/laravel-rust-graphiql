# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
While the major version is `0`, breaking changes bump the minor version (`0.x.0`).

## [Unreleased]

## [0.4.0] - 2026-12-27

Requires `laravel-rust` 0.7 (was 0.5).

### Changed

- **Breaking:** requires `laravel-rust` 0.7 (was 0.5).

### Migration from 0.3
Update both dependencies if you use the Laravel adapter.
Before:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-graphiql = "0.3"
```

After:

```toml
[dependencies]
laravel-rust = "0.7"
laravel-rust-graphiql = "0.4"
```

If you use only `laravel-rust-graphiql-core`, update it to `"0.4"`. The core crate remains independent of Laravel.

## [0.3.0] - 2026-12-23

Requires `laravel-rust` 0.5 (was 0.4).

### Changed

- **Breaking:** requires `laravel-rust` 0.5 (was 0.4).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Fixed

- The install commands and requirement lines in the README and the guides name the current versions.

### Migration from 0.2

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-graphiql = "0.2"
```

After:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-graphiql = "0.3"
```

If you use only `laravel-rust-graphiql-core`, update it to `"0.3"`. The core crate remains independent of Laravel.

## [0.2.0] - 2026-12-17

Requires `laravel-rust` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `laravel-rust` 0.4 (was 0.3).

### Migration from 0.1

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-graphiql = "0.1"
```

After:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-graphiql = "0.2"
```

If you use only `laravel-rust-graphiql-core`, update it to `"0.2"`. The core crate remains independent of Laravel.

## [0.1.1] - 2026-12-13

### Added

- Opt in to root-relative URLs for local assets using `GRAPHIQL_ROOT_RELATIVE_LOCAL_ASSETS`
  or `GraphiQLConfig::root_relative_local_assets`. The default keeps the existing URL resolution.

### Security

- Disable automatic `Referer` headers on `graphiql:download-assets` HTTP redirects so signed mirror URL query parameters are not leaked to allowlisted redirect targets.

### Tests

- Verify an explicitly allowlisted redirect host (including absence of `Referer` headers) and the five-redirect limit over loopback HTTP.

## [0.1.0] - 2026-12-12

Requires `laravel-rust` 0.3 and Rust 1.99 or newer (edition 2024).

### Added

- **`laravel-rust-graphiql-core`** (framework-free crate):
  - `render_html(&PageOptions)` rendering the GraphiQL 4 HTML5 document with context-aware HTML escaping (`escape_html`) and `<script>`-safe JavaScript/JSON string escaping (`escape_js_string`), optional per-request CSP nonces (`CspNonce`), optional static fetcher headers, and optional CSRF meta/header wiring.
  - `SriHash`, `SriAlgorithm` (`Sha256`, `Sha384`, `Sha512`), and `CrossOrigin` with strict parsing and constant-time digest verification (`subtle::ConstantTimeEq`).
  - `Assets` and `AssetKind` with exact pinned CDN defaults (`react@18.3.1`, `react-dom@18.3.1`, `graphiql@4.1.2`, `@graphiql/plugin-explorer@4.0.6`, commit-pinned GraphQL favicon) carrying verified SHA-384 digests, plus local asset fallback matching `mll-lab/laravel-graphiql` v4.2.0 (`vendor/graphiql/...`).
  - Strict validators `EndpointUrl`, `SubscriptionUrl`, `AssetUrl`, `CspNonce`, and `validate_local_asset_path`.
- **`laravel-rust-graphiql`** (Laravel for Rust 0.3 adapter):
  - `GraphiQLServiceProvider` registering `GraphiQLConfig`, the `graphiql` view namespace (`resources/views/vendor/graphiql`), the `graphiql:download-assets` console command, and conditional route registration with startup validation.
  - `GraphiQLConfig` (`Section`) and `RouteConfig` supporting multiple routes, `endpoint`, `subscription_endpoint` (`GRAPHIQL_SUBSCRIPTION_ENDPOINT`), `prefix`, `domain`, `RouteGroupKind` (`None`, `Web`, `Api`), custom typed middleware, `ASSET_URL` local asset root resolution, optional session CSRF injection (`with_csrf`), and per-request CSP nonce propagation (`laravel::view::csp_nonce()`).
  - `DownloadAssetsCommand` (`graphiql:download-assets`) and `download_assets()` with preflight SRI checks, HTTPS enforcement, fail-closed redirect refusal (with optional `GRAPHIQL_ALLOWED_REDIRECT_HOSTS` allowlist), hard 30-second whole-attempt deadlines, `[1000, 2000, 4000]` ms retry backoff, 5 MiB per-file cap, constant-time SRI verification, and `cap-std` capability-anchored symlink-safe atomic writes.
- PHP parity conformance suite with 31 deterministic fixtures generated from `mll-lab/laravel-graphiql` v4.2.0 (`b70645ca18eb`) covering all 24 upstream abilities (`full` parity), plus two `cargo-fuzz` targets (`urls_and_sri`, `render_escaping`) and package documentation.

### Security

- Routes default to enabled only in `APP_ENV=local` and disabled outside local (`production`, `staging`, `testing`, custom) unless explicitly opted in with `GRAPHIQL_ENABLED=true`.
- Default CDN assets pin exact versions with verified SHA-384 SRI hashes and `crossorigin="anonymous"` instead of PHP's unpinned major CDN tags.
- `CspNonce`, static fetcher header values, CSRF tokens (`PageOptions`, `RouteConfig`, `GraphiQLViewData`), and download URL credentials/queries are redacted from `Debug` and diagnostic output.
