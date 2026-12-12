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
   - Treated as untrusted over the network; verified via W3C Subresource Integrity (`sha384-...`)
     both in browser HTML (`integrity` + `crossorigin="anonymous"`) and during local download.
3. **Browser DOM & same-origin session:**
   - Because the GraphiQL page runs on the application's origin, any XSS on the GraphiQL route
     compromises user sessions and cookies on that origin.
4. **Local filesystem (`public/vendor/graphiql/`):**
   - Checked at request time for local asset overrides and written by `graphiql:download-assets`.

## Threats and mitigations

| Threat | Mitigation |
| --- | --- |
| **Unintended production exposure** (PHP defaults `GRAPHIQL_ENABLED=true` everywhere) | When `GRAPHIQL_ENABLED` is unset, `GraphiQLConfig::is_enabled()` enables routes only in `Environment::Local` and fails closed (routes not registered) in `production`, `staging`, `testing`, and custom environments unless explicitly enabled. |
| **XSS / `<script>` breakout via endpoint URL, title, header, or CSRF token** | All HTML text and attributes are HTML-escaped (`&`, `<`, `>`, `"`, `'`). All JavaScript string literals embedded inside `<script>` use `escape_js_string`, escaping `\`, `"`, control characters, `<` (`\u003c`), `>` (`\u003e`), `&` (`\u0026`), `'` (`\u0027`), `U+2028`, and `U+2029`. Verified by unit tests and `fuzz/fuzz_targets/render_escaping.rs`. |
| **Dangerous URL schemes (`javascript:`, `data:`, `vbscript:`) or protocol-relative redirects (`//`)** | `EndpointUrl`, `SubscriptionUrl`, and `AssetUrl` reject empty strings, whitespace padding, ASCII control characters, protocol-relative URLs (`//`, `/\`), and disallowed schemes (`http`/`https` only for endpoints/assets; `ws`/`wss`/`http`/`https` for subscriptions). Verified by `fuzz/fuzz_targets/urls_and_sri.rs`. |
| **Compromised CDN or floating version tampering** | Default CDN assets pin exact package versions (`react@18.3.1`, `react-dom@18.3.1`, `graphiql@4.1.2`, `@graphiql/plugin-explorer@4.0.6`, commit-pinned favicon) with verified SHA-384 SRI digests and `crossorigin="anonymous"`. |
| **Strict Content Security Policy (CSP)** | Reads the per-request CSP nonce (`laravel::view::csp_nonce()` or `PageOptions::csp_nonce`), validates it (`[A-Za-z0-9+/=_-]`, `<= 512` bytes), redacts it from `Debug`/errors, and emits `nonce="..."` on inline `<style>`, external `<link rel="stylesheet">`, external `<script>`, and inline `<script>` tags. |
| **Tampered or oversized downloads in `graphiql:download-assets`** | Enforces HTTPS by default for remote downloads, caps per-file download size (`5 MiB`), enforces a 30-second per-attempt timeout with bounded retries (`[1s, 2s, 4s]`), verifies SHA-256/384/512 SRI hashes in constant time (`subtle::ConstantTimeEq`) before writing, writes atomically to a sibling temp file, and rejects path traversal (`validate_local_asset_path`). |
| **Secret leakage in logs/Debug** | `CspNonce`, `PageOptions` fetcher header values, and CSRF tokens are redacted in `Debug` output and omitted from error messages. |
| **Misconfigured authentication/access control** | Applications enabling GraphiQL outside `local` remain responsible for attaching authentication/authorization middleware via `RouteConfig::middleware(...)` or `MiddlewarePreset::Web`. |

## Fuzz targets

- `fuzz/fuzz_targets/urls_and_sri.rs`: fuzzes `EndpointUrl`, `SubscriptionUrl`, `AssetUrl`, `SriHash`, `CspNonce`, and `validate_local_asset_path` against arbitrary byte inputs.
- `fuzz/fuzz_targets/render_escaping.rs`: fuzzes `escape_html`, `escape_js_string`, and full `render_html` output invariants (no unescaped HTML chars, JSON round-trip of JS strings, exact `</script>` count).
