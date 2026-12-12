# Troubleshooting

Common symptoms, root causes, and fixes when serving GraphiQL or downloading assets locally.

## `GET /graphiql` returns `404 Not Found`

- **Cause:** `APP_ENV` is not `local` (for example `production`, `staging`, or `testing`) and
  `GRAPHIQL_ENABLED` is unset, or `GRAPHIQL_ENABLED=false`.
- **Fix:** Set `APP_ENV=local` in development, or explicitly set `GRAPHIQL_ENABLED=true` (or
  `config.section_mut::<GraphiQLConfig>().enabled = Some(true)`) alongside authentication
  middleware.

## Application fails to start with `DuplicateRoute` or `InvalidConfig`

- **Cause:** `GraphiQLServiceProvider::boot` validates all configured routes on startup. Two routes
  normalized to the same `(group, domain, path)` (such as `"/graphiql"` and `"graphiql/"`), or a
  URI contained `?`, `#`, `{`, `}`, or whitespace.
- **Fix:** Give each route a distinct path, prefix, or domain, and pass static paths only.

## `graphiql:download-assets` fails with `integrity check failed`

- **Cause:** The remote server returned bytes whose SHA-256/384/512 digest did not match the
  configured `SriHash` on that `Asset` (`CoreError::IntegrityMismatch`). No file was written.
- **Fix:** If you replaced a CDN asset URL with a newer version or custom mirror, update its
  `Asset::integrity` digest with `SriHash::compute` to match the exact artifact. Do not disable
  `verify_download_integrity` against third-party CDNs.

## `graphiql:download-assets` fails with `non-HTTPS or relative URL`

- **Cause:** An asset URL used `http://`, redirected from `https://` to `http://`, or used a
  relative path (`Error::InsecureDownloadUrl`).
- **Fix:** Configure an `https://` asset URL. Only set `allow_insecure_download_http = true` for
  trusted local loopback testing.

## Browser console blocks GraphiQL scripts or styles under CSP

- **Cause:** Your application sends a `Content-Security-Policy` header without a nonce or without
  allowing your GraphQL endpoint in `connect-src`.
- **Fix:** Generate a per-request nonce in middleware, call `laravel::view::use_csp_nonce(&nonce)`,
  and include `'nonce-<nonce>'` in both `script-src` and `style-src`. See the
  [CSP recipe](cookbook.md#strict-content-security-policy-with-per-request-nonces).

## `with_csrf(true)` returns `500 Internal Server Error`

- **Cause:** The route did not run inside the `web` middleware group (or another session middleware),
  so `laravel::session::csrf_token()` found no active session.
- **Fix:** Chain `.web()` on the `RouteConfig` whenever `.with_csrf(true)` is enabled.

## Custom `graphiql::index` view is ignored

- **Cause:** `GraphiQLServiceProvider` automatically registers the `graphiql` view namespace at
  `resources/views/vendor/graphiql`, so a custom view is ignored when `index.html` is missing from
  that directory, `APP_BASE_PATH` points elsewhere, or the `minijinja` feature is disabled.
- **Fix:** Enable `laravel-rust-graphiql`'s `minijinja` feature (or `laravel-rust/minijinja`) and
  place `index.html` in `resources/views/vendor/graphiql/` (or override the directory in
  `with_views`).
