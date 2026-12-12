# Security

Trust boundaries, built-in protections, and application responsibilities when exposing the GraphiQL IDE.

Report security vulnerabilities privately through GitHub private vulnerability reporting as
described in [SECURITY.md](../SECURITY.md). The full threat analysis is in
[design/threat-model.md](../design/threat-model.md).

## What this package enforces

- **Opt-in outside `local`:** Leaving `GRAPHIQL_ENABLED` unset registers zero routes in
  `production`, `staging`, `testing`, and custom environments.
- **Pinned CDN assets with Subresource Integrity:** Default remote JS and CSS assets pin exact
  package versions with verified SHA-384 `integrity` hashes and `crossorigin="anonymous"`.
- **Context-aware escaping:** HTML text and attributes are HTML-escaped; values interpolated into
  the bootstrap `<script>` are JSON/JS-escaped with `<`, `>`, `&`, `'`, `U+2028`, and `U+2029`
  encoded so `</script>` or backslash breakout cannot occur.
- **Strict URL scheme validation:** `EndpointUrl` and `AssetUrl` allow only root-relative paths
  (excluding `//` and `/\`) or `http://`/`https://`. `SubscriptionUrl` adds `ws://`/`wss://`.
  `javascript:`, `data:`, `vbscript:`, and ASCII control bytes are rejected.
- **CSP nonce propagation:** Any nonce registered via `laravel::view::use_csp_nonce` is validated
  against `[A-Za-z0-9+/=_-]` (max 512 bytes), redacted from `Debug` and errors, and emitted on all
  inline and external `<style>`, `<link rel="stylesheet">`, and `<script>` tags.
- **Hardened local asset downloads:** `graphiql:download-assets` enforces HTTPS across all redirect
  hops by default, enforces a 5 MiB per-file size limit, checks SRI hashes in constant time before
  writing, rejects path traversal outside `public/`, and writes atomically.
- **Secret redaction:** `CspNonce`, static fetcher header values, and CSRF tokens are redacted in
  `Debug` output and omitted from error messages.

## What your application must still do

- **Protect non-local routes with authentication:** If you enable `GRAPHIQL_ENABLED=true` outside
  local development, attach authentication and authorization middleware to every GraphiQL route.
  GraphiQL runs on your application's origin and can issue authenticated requests to your API.
- **Avoid placing user secrets in static `RouteConfig::header(...)`:** Any static header configured
  on a route is rendered into the HTML sent to every visitor who can load the GraphiQL page. Prefer
  session cookies with `.web().with_csrf(true)` or user-supplied headers in the IDE.
- **Send a Content Security Policy header:** `laravel-rust-graphiql` emits `nonce="..."` attributes
  when a nonce is set, but your middleware must send the `Content-Security-Policy` response header.
- **Configure trusted proxies behind TLS termination:** If your application runs behind a reverse
  proxy that terminates HTTPS, configure Laravel's `TrustProxies` middleware so `laravel::url::to`
  generates `https://` URLs for local assets.
- **Audit custom views:** If you override `graphiql::index` with your own template, ensure your
  template escapes `url`, `subscription_url`, `title`, and `csp_nonce` appropriately and preserves
  `integrity` and `crossorigin` attributes on CDN assets.
