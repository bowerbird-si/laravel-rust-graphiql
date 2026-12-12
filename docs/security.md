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
- **Hardened local asset downloads:** `graphiql:download-assets` preflights all seven SRI digests
  before sending any request (requiring every asset to carry a digest unless
  `verify_download_integrity = false`), refuses HTTP redirects unless explicitly allowlisted via
  `allowed_download_redirect_hosts`, enforces HTTPS and a hard whole-attempt deadline, caps each
  file at 5 MiB, checks SRI hashes in constant time before writing, anchors all disk writes to
  `public/` with `cap-std` directory handles refusing symlinks, and strips credentials/queries from
  diagnostic URLs.
- **Secret redaction:** `CspNonce`, static fetcher header values, and CSRF tokens are redacted in
  `Debug` output across `PageOptions`, `RouteConfig`, and `GraphiQLViewData`, and omitted from
  error messages.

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
- **Restrict write access to `public/vendor/graphiql/`:** Local asset overrides omit cross-origin
  CDN SRI attributes, so any account able to write files into `public/vendor/graphiql/` controls
  JavaScript served on your application origin.
- **Audit custom views:** If you override `graphiql::index` with your own template, ensure your
  template escapes `url`, `subscription_url`, `title`, and `csp_nonce` appropriately and preserves
  `integrity` and `crossorigin` attributes on CDN assets.
