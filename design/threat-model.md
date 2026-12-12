# Threat Model: `laravel-rust-graphiql`

This document covers the security boundaries of `laravel-rust-graphiql` and `laravel-rust-graphiql-core`,
which serve the GraphiQL 4 browser IDE and load third-party JavaScript and CSS assets.

## Assets and trust boundaries

1. **Application configuration (`GraphiQLConfig`, `PageOptions`, environment variables):**
   - Controls whether routes are registered, which paths/domains/middleware guard them, the GraphQL
     endpoint URLs, title, custom headers, and asset URLs/SRI hashes.
   - Treated as operator-controlled, yet validated defensively so misconfiguration or untrusted
     request-derived values cannot inject script tags, arbitrary URL schemes, or header newlines.
2. **Third-party CDN assets (React 18, ReactDOM 18, GraphiQL 4, Plugin Explorer 4, favicon):**
   - Loaded by the user's browser from third-party origins when local assets are absent, or fetched
     from remote origins by `graphiql:download-assets`.
   - Treated as untrusted over the network; the four scripts and two stylesheets carry browser HTML
     Subresource Integrity (`integrity="sha384-..."` + `crossorigin="anonymous"`), and all seven
     assets (including `favicon.ico`) are verified against their SHA-384 digests in constant time
     during `graphiql:download-assets`.
3. **Browser DOM & same-origin session:**
   - Because the GraphiQL page runs on the application's origin, any XSS on the GraphiQL route
     compromises user sessions and cookies on that origin.
4. **Local filesystem (`public/vendor/graphiql/`):**
   - Checked at request time for local asset overrides and written by `graphiql:download-assets`.
   - Local overrides omit cross-origin CDN SRI attributes, so write access to `public/vendor/graphiql/`
     is equivalent to control over JavaScript served on the application origin.

## Threats and mitigations

| Threat | Mitigation |
| --- | --- |
| **Unintended production exposure** (PHP defaults `GRAPHIQL_ENABLED=true` everywhere) | When `GRAPHIQL_ENABLED` is unset, `GraphiQLConfig::is_enabled()` enables routes only in `Environment::Local` and fails closed (routes not registered) in `production`, `staging`, `testing`, and custom environments unless explicitly enabled. |
| **XSS / `<script>` breakout via endpoint URL, title, header, or CSRF token** | All HTML text and attributes are HTML-escaped (`&`, `<`, `>`, `"`, `'`). All JavaScript string literals embedded inside `<script>` use `escape_js_string`, escaping `\`, `"`, control characters, `<` (`\u003c`), `>` (`\u003e`), `&` (`\u0026`), `'` (`\u0027`), `U+2028`, and `U+2029`. Verified by unit tests and `fuzz/fuzz_targets/render_escaping.rs`. |
| **Dangerous URL schemes (`javascript:`, `data:`, `vbscript:`) or protocol-relative redirects (`//`)** | `EndpointUrl`, `SubscriptionUrl`, and `AssetUrl` reject empty strings, whitespace padding, ASCII control characters, protocol-relative URLs (`//`, `/\`), and disallowed schemes (`http`/`https` only for endpoints/assets; `ws`/`wss`/`http`/`https` for subscriptions). Verified by `fuzz/fuzz_targets/urls_and_sri.rs`. |
| **Compromised CDN or floating version tampering** | Default CDN assets pin exact package versions (`react@18.3.1`, `react-dom@18.3.1`, `graphiql@4.1.2`, `@graphiql/plugin-explorer@4.0.6`, commit-pinned favicon) with verified SHA-384 digests; scripts and stylesheets emit `integrity` and `crossorigin="anonymous"`. |
| **Strict Content Security Policy (CSP)** | Reads the per-request CSP nonce (`laravel::view::csp_nonce()` or `PageOptions::csp_nonce`), validates it (`[A-Za-z0-9+/=_-]`, `<= 512` bytes), redacts it from `Debug`/errors, and emits `nonce="..."` on inline `<style>`, external `<link rel="stylesheet">`, external `<script>`, and inline `<script>` tags. |
| **Unpinned custom mirror, SSRF via redirect, slow-drip DoS, or symlink escape in `graphiql:download-assets`** | Preflights all seven SRI digests before sending any request when `verify_download_integrity = true` (`Error::MissingIntegrityHash`); refuses HTTP redirects by default unless the target host is in `allowed_download_redirect_hosts`; enforces HTTPS by default; wraps each full fetch attempt in a hard `tokio::time::timeout` deadline (`download_timeout`, default 30s) with bounded retries (`[1s, 2s, 4s]`); caps per-file size (`5 MiB`); verifies SRI hashes in constant time (`subtle::ConstantTimeEq`) before writing; opens the trusted `base_path` once and traverses `public` and every child directory via atomic `open_dir_nofollow` handles, creating temporary files exclusively (`create_new(true)`) before renaming inside the leaf directory handle. Operators must still protect `base_path` and `public/vendor/graphiql/` from untrusted concurrent writers because temporary-file cleanup and final rename address entries by name within the leaf directory. |
| **Secret leakage in logs/Debug** | `CspNonce`, `PageOptions` headers/CSRF token, `RouteConfig` headers, and `GraphiQLViewData` (`csp_nonce`, `csrf_token`, `headers`) are redacted in `Debug` output and omitted from errors. Download diagnostics strip URL userinfo, query parameters, and fragments and report status-only HTTP failures without echoing remote response body excerpts. |
| **Misconfigured authentication/access control** | `RouteGroupKind::Web` enables sessions and CSRF but does **not** authenticate or authorize visitors on its own. Applications enabling GraphiQL outside `local` must attach explicit authentication and authorization middleware via `RouteConfig::middleware(...)` (for example `laravel::auth::Authenticate` or a session check). |

## Fuzz targets

- `fuzz/fuzz_targets/urls_and_sri.rs`: fuzzes `EndpointUrl`, `SubscriptionUrl`, `AssetUrl`, `SriHash`, `CspNonce`, and `validate_local_asset_path` against arbitrary byte inputs, asserting same-origin resolution for relative paths and allowed schemes/authorities for absolute URLs.
- `fuzz/fuzz_targets/render_escaping.rs`: fuzzes `escape_html`, `escape_js_string`, and full `render_html` output invariants across varying titles, URLs, nonces, language tags, headers, CSRF tokens, and custom assets (checking case-insensitive `<script`/`</script` counts and JSON round-trip).
