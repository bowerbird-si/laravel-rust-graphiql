# Assets and views

Serve pinned CDN assets with Subresource Integrity by default, download local copies with `graphiql:download-assets`, or override the `graphiql::index` view.

## Default pinned CDN assets

By default, `Assets::cdn()` loads seven exact-version remote assets over HTTPS:

| Asset | Local path under `public/` | Default pinned CDN source |
| --- | --- | --- |
| React 18 | `vendor/graphiql/react.production.min.js` | `react@18.3.1` on jsDelivr (SHA-384 SRI) |
| ReactDOM 18 | `vendor/graphiql/react-dom.production.min.js` | `react-dom@18.3.1` on jsDelivr (SHA-384 SRI) |
| GraphiQL CSS | `vendor/graphiql/graphiql.css` | `graphiql@4.1.2` on jsDelivr (SHA-384 SRI) |
| Plugin Explorer CSS | `vendor/graphiql/graphiql-plugin-explorer.css` | `@graphiql/plugin-explorer@4.0.6` on jsDelivr (SHA-384 SRI) |
| GraphiQL JS | `vendor/graphiql/graphiql.js` | `graphiql@4.1.2` on jsDelivr (SHA-384 SRI) |
| Plugin Explorer JS | `vendor/graphiql/graphiql-plugin-explorer.js` | `@graphiql/plugin-explorer@4.0.6` on jsDelivr (SHA-384 SRI) |
| Favicon | `vendor/graphiql/favicon.ico` | Commit-pinned `graphql/graphql.github.io` `favicon.ico` (SHA-384 verified on download) |

Every script and stylesheet tag includes `integrity="sha384-..."` and `crossorigin="anonymous"`.
No third-party JS or CSS files are bundled inside the crate.

## Downloading local assets

Run the registered console command to fetch all seven assets into `public/vendor/graphiql/`:

```shellscript
cargo run -- graphiql:download-assets
```

What `graphiql:download-assets` guarantees:

1. Preflights all seven asset URLs and SRI digests before sending any HTTP request: when
   `verify_download_integrity = true` (default), every configured asset must carry an `SriHash`
   (`Error::MissingIntegrityHash`), or callers must explicitly set `verify_download_integrity = false`.
2. Downloads files in PHP's exact order with a 30-second whole-attempt deadline covering connect,
   headers, and full body transfer (stricter than PHP's stream read timeout) and `[1000, 2000, 4000]`
   ms retry backoff.
3. Requires `https://` by default (unless `allow_insecure_download_http = true`) and refuses HTTP
   redirects unless the target host is listed in `allowed_download_redirect_hosts`. The downloader
   follows up to five redirects per attempt.
4. Streams responses with a 5 MiB per-file limit (`Error::DownloadTooLarge`).
5. Verifies each file's bytes in constant time against its configured `SriHash` before writing
   (`CoreError::IntegrityMismatch`); tampered bytes are never written to disk.
6. Anchors writes to `<base_path>/public` through capability-based directory handles (`cap-std`),
   refusing symlink traversal, creating temporary files exclusively, and renaming atomically in place.

Whenever a regular (non-symlink) file exists under `public/vendor/graphiql/<name>`,
`assets::available_assets_for_config` serves its local URL (using `ASSET_URL` when set, otherwise
`laravel::url::to`) and falls back to the CDN asset for any remaining files. Local files omit the
cross-origin CDN SRI attribute, so write access to `public/vendor/graphiql/` grants control over
JavaScript served on your application origin.

If your application serves `/vendor/graphiql/` at the site root behind a reverse proxy, set
`GRAPHIQL_ROOT_RELATIVE_LOCAL_ASSETS=true` or set
`GraphiQLConfig::root_relative_local_assets` to `true` in `with_config`. Local overrides then use
URLs such as `/vendor/graphiql/graphiql.js`, independent of the request origin and `ASSET_URL`.
Assets without a local override keep their configured CDN URLs and SRI hashes.

## Customizing the view

`GraphiQLServiceProvider` automatically registers the `graphiql` view namespace pointing to
`resources/views/vendor/graphiql`. When Laravel's MiniJinja engine is enabled (feature `minijinja`
on `laravel-rust` or `laravel-rust-graphiql`) and `resources/views/vendor/graphiql/index.html`
exists, the route handler automatically renders `graphiql::index` with `GraphiQLViewData`. You can
also override the directory in `with_views`:

```rust
use laravel::Application;
use laravel_rust_graphiql::GraphiQLServiceProvider;

let _builder = Application::configure()
    .with_providers(|providers| {
        providers.add(GraphiQLServiceProvider::new());
    })
    .with_views(|views, _| {
        views.namespace("graphiql", "resources/views/vendor/graphiql");
    });
```

Available template variables in `GraphiQLViewData`: `url`, `subscription_url`, `title`, `lang`,
`csp_nonce`, `assets`, `csrf_token`, `csrf_header_name`, and `headers`. You can also set a
route-specific view name with `RouteConfig::view("custom.graphiql")`.

## Using `laravel-rust-graphiql-core` standalone

`laravel-rust-graphiql-core` has no dependency on `laravel-rust`. Build a `PageOptions` struct and
call `render_html(&options)` in any web framework or static generator. Override individual assets
with `Assets::set(AssetKind::GraphiqlJs, Asset::with_integrity(url, sri))`.
