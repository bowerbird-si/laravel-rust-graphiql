//! End-to-end Laravel for Rust 0.3 adapter and PHP parity conformance tests.
//!
//! Exercises configuration, environment gating, route registration (multiple routes, middleware,
//! prefix, domain, root path, trailing slashes, 404s), per-request CSP nonces, session CSRF,
//! custom `graphiql::index` view overrides, local asset overrides, and the
//! `graphiql:download-assets` console command against the PHP fixtures from
//! `mll-lab/laravel-graphiql` v4.2.0.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::Application;
use laravel::config::Env;
use laravel::http::{Middleware, Next, Request, Response, client};
use laravel::testing::{MakesConsoleRequests, MakesHttpRequests};
use laravel_rust_graphiql::assets::{local_url_with_origin, public_path};
use laravel_rust_graphiql::{
    Asset, AssetKind, AssetUrl, Assets, EndpointUrl, GraphiQLConfig, GraphiQLServiceProvider, RouteConfig,
    SriAlgorithm, SriHash, SubscriptionUrl, normalize_path,
};
use serde_json::Value;

const TEST_APP_KEY: &str = "base64:AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=";

fn load_fixture_cases(filename: &str) -> HashMap<String, Value> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/fixtures")
        .join(filename);
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read fixture {}: {err}", path.display()));
    let parsed: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|err| panic!("failed to parse fixture {}: {err}", path.display()));
    parsed["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("fixture {filename} missing top-level `cases` array"))
        .iter()
        .map(|case| {
            let id = case["id"]
                .as_str()
                .unwrap_or_else(|| panic!("case in {filename} missing string `id`"))
                .to_owned();
            (id, case.clone())
        })
        .collect()
}

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "laravel-rust-graphiql-test-{label}-{}-{id}",
            std::process::id()
        ));
        if let Err(err) = std::fs::create_dir_all(&dir) {
            panic!("failed to create test dir {}: {err}", dir.display());
        }
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone)]
struct MarkerHeaderMiddleware(&'static str);

impl Middleware for MarkerHeaderMiddleware {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let response = next.run(request).await;
        Ok(response.with_header("x-graphiql-test", self.0))
    }
}

#[derive(Clone)]
struct CspNonceMiddleware(&'static str);

impl Middleware for CspNonceMiddleware {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        laravel::view::use_csp_nonce(self.0);
        let response = next.run(request).await;
        Ok(response.with_header(
            "content-security-policy",
            format!(
                "script-src 'nonce-{}' 'strict-dynamic'; style-src 'nonce-{}'",
                self.0, self.0
            ),
        ))
    }
}

fn base_env(pairs: &[(&str, &str)]) -> Env {
    let mut entries: Vec<(&str, &str)> = vec![("APP_KEY", TEST_APP_KEY), ("APP_URL", "http://localhost")];
    entries.extend_from_slice(pairs);
    Env::from_iter(entries)
}

#[tokio::test]
async fn config_defaults_and_subscription_env_match_php() {
    let cases = load_fixture_cases("config.json");
    let defaults_id = "config:defaults";
    let php_default_route = &cases[defaults_id]["config"]["routes"]["/graphiql"];

    let app = Application::configure()
        .replace_env(base_env(&[("APP_ENV", "local")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .create();

    let cfg = app.config().section::<GraphiQLConfig>();
    assert_eq!(cfg.routes.len(), 1, "{defaults_id}: expected 1 default route");
    let route = &cfg.routes[0];
    assert_eq!(route.uri, "/graphiql", "{defaults_id}: default uri");
    assert_eq!(
        route.name.as_deref(),
        php_default_route["name"].as_str(),
        "{defaults_id}: default route name"
    );
    assert_eq!(
        route.endpoint.as_str(),
        php_default_route["endpoint"].as_str().unwrap(),
        "{defaults_id}: default endpoint"
    );
    assert!(
        route.subscription_endpoint.is_none() && php_default_route["subscription-endpoint"].is_null(),
        "{defaults_id}: default subscription-endpoint should be None"
    );

    // GRAPHIQL_SUBSCRIPTION_ENDPOINT env var
    let sub_id = "config:subscription-endpoint-env";
    let expected_sub = cases[sub_id]["subscription_endpoint"].as_str().unwrap();
    let app_with_sub = Application::configure()
        .replace_env(base_env(&[
            ("APP_ENV", "local"),
            ("GRAPHIQL_SUBSCRIPTION_ENDPOINT", expected_sub),
        ]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .create();

    let sub_cfg = app_with_sub.config().section::<GraphiQLConfig>();
    assert_eq!(
        sub_cfg.routes[0]
            .subscription_endpoint
            .as_ref()
            .map(SubscriptionUrl::as_str),
        Some(expected_sub),
        "{sub_id}: GRAPHIQL_SUBSCRIPTION_ENDPOINT mismatch"
    );

    let resp = app_with_sub.get("/graphiql").await;
    resp.assert_ok()
        .assert_see(&format!(r#"subscriptionUrl: "{expected_sub}""#));
}

#[tokio::test]
async fn config_enabled_defaults_disabled_outside_local_and_respects_env_overrides() {
    let cases = load_fixture_cases("config.json");
    let prod_id = "config:enabled-unset-in-production";
    // PHP enables routes in production by default; Rust diverges and fails closed.
    assert_eq!(cases[prod_id]["enabled"].as_bool(), Some(true));
    assert_eq!(cases[prod_id]["routes_registered"].as_u64(), Some(1));

    let prod_default = Application::configure()
        .replace_env(base_env(&[("APP_ENV", "production")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .create();
    prod_default.get("/graphiql").await.assert_not_found();

    let staging_default = Application::configure()
        .replace_env(base_env(&[("APP_ENV", "staging")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .create();
    staging_default.get("/graphiql").await.assert_not_found();

    // Explicit GRAPHIQL_ENABLED=true opts in for production.
    let true_id = "config:enabled-env-true";
    assert_eq!(cases[true_id]["enabled"].as_bool(), Some(true));
    let prod_opt_in = Application::configure()
        .replace_env(base_env(&[
            ("APP_ENV", "production"),
            ("GRAPHIQL_ENABLED", "true"),
        ]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .create();
    prod_opt_in
        .get("/graphiql")
        .await
        .assert_ok()
        .assert_see("<title>GraphiQL</title>");

    // Explicit GRAPHIQL_ENABLED=false disables even in local.
    let false_id = "config:enabled-env-false";
    assert_eq!(cases[false_id]["enabled"].as_bool(), Some(false));
    let local_opt_out = Application::configure()
        .replace_env(base_env(&[("APP_ENV", "local"), ("GRAPHIQL_ENABLED", "false")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .create();
    local_opt_out.get("/graphiql").await.assert_not_found();
}

#[tokio::test]
async fn routes_registration_multiple_and_disabled_match_php() {
    let cases = load_fixture_cases("routes.json");

    // Default registered
    let def_id = "route:default-registered";
    let default_app = Application::configure()
        .replace_env(base_env(&[("APP_ENV", "local")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .create();
    let default_resp = default_app.get("/graphiql").await;
    assert_eq!(
        default_resp.status().as_u16(),
        cases[def_id]["response_status"].as_u64().unwrap() as u16,
        "{def_id}: status mismatch"
    );
    assert!(
        default_resp
            .header("content-type")
            .is_some_and(|ct| ct.starts_with("text/html")),
        "{def_id}: expected text/html content-type"
    );

    // Disabled
    let dis_id = "route:disabled-not-registered";
    let disabled_app = Application::configure()
        .replace_env(base_env(&[("APP_ENV", "local"), ("GRAPHIQL_ENABLED", "false")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .create();
    assert_eq!(
        disabled_app.get("/graphiql").await.status().as_u16(),
        cases[dis_id]["response_status"].as_u64().unwrap() as u16,
        "{dis_id}: expected 404 when disabled"
    );

    // Multiple routes
    let multi_id = "route:multiple-routes";
    let multi_app = Application::configure()
        .replace_env(base_env(&[("APP_ENV", "local")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(|config, _| {
            let graphiql = config.section_mut::<GraphiQLConfig>();
            graphiql.set_routes(vec![
                RouteConfig::new("/graphiql")
                    .name("graphiql.v1")
                    .endpoint(EndpointUrl::parse("/graphql").unwrap()),
                RouteConfig::new("/v2/graphiql")
                    .name("graphiql.v2")
                    .endpoint(EndpointUrl::parse("/v2/graphql").unwrap())
                    .subscription_endpoint(Some(
                        SubscriptionUrl::parse("wss://example.com/v2/graphql").unwrap(),
                    )),
            ]);
        })
        .create();

    let v1_resp = multi_app.get("/graphiql").await;
    v1_resp.assert_ok().assert_see(&format!(
        r#"url: "{}""#,
        cases[multi_id]["v1_fetcher_url"].as_str().unwrap()
    ));

    let v2_resp = multi_app.get("/v2/graphiql").await;
    v2_resp
        .assert_ok()
        .assert_see(&format!(
            r#"url: "{}""#,
            cases[multi_id]["v2_fetcher_url"].as_str().unwrap()
        ))
        .assert_see(&format!(
            r#"subscriptionUrl: "{}""#,
            cases[multi_id]["v2_fetcher_subscription_url"].as_str().unwrap()
        ));

    // Name lookup preserved on RouteConfig (route.name divergence)
    let name_id = "route:name-custom";
    let cfg = multi_app.config().section::<GraphiQLConfig>();
    assert_eq!(
        cfg.route_by_name("graphiql.v2").map(|r| r.uri.as_str()),
        Some("/v2/graphiql"),
        "{name_id}: route_by_name lookup"
    );
}

#[tokio::test]
async fn route_middleware_csp_nonce_and_web_csrf_work_end_to_end() {
    let cases = load_fixture_cases("routes.json");
    let mw_id = "route:middleware-attached";
    let expected_marker = cases[mw_id]["marker_header"].as_str().unwrap();

    let app = Application::configure()
        .replace_env(base_env(&[("APP_ENV", "local")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(|config, _| {
            let graphiql = config.section_mut::<GraphiQLConfig>();
            graphiql.set_routes(vec![
                RouteConfig::new("/graphiql")
                    .name("graphiql")
                    .web()
                    .with_csrf(true)
                    .middleware(MarkerHeaderMiddleware("custom-tag"))
                    .middleware(CspNonceMiddleware("testNonceABC123")),
            ]);
        })
        .create();

    let resp = app.get("/graphiql").await;
    resp.assert_ok();
    assert_eq!(
        resp.header("x-graphiql-test"),
        Some(expected_marker),
        "{mw_id}: middleware marker header missing"
    );
    let body = resp.text();
    assert_eq!(
        body.matches(r#"nonce="testNonceABC123""#).count(),
        8,
        "CSP nonce must be applied to style, stylesheets, external scripts, and inline script"
    );
    assert!(
        body.contains(r#"<meta name="csrf-token" content=""#),
        "web + with_csrf(true) must emit csrf-token meta tag"
    );
    assert!(
        body.contains(r#""X-CSRF-TOKEN": document.querySelector('meta[name="csrf-token"]')?.content ?? '',"#),
        "web + with_csrf(true) must wire X-CSRF-TOKEN in fetcher headers"
    );
}

#[tokio::test]
async fn route_prefix_serves_200_fixing_php_controller_lookup_bug() {
    let cases = load_fixture_cases("routes.json");
    let prefix_id = "route:prefix";
    // PHP registers admin/graphiql but returns 404 because GraphiQLController re-queries config by full path.
    assert_eq!(
        cases[prefix_id]["routes"][0]["uri"].as_str(),
        Some("admin/graphiql")
    );
    assert_eq!(cases[prefix_id]["get_prefixed_status"].as_u64(), Some(404));

    let app = Application::configure()
        .replace_env(base_env(&[("APP_ENV", "local")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(|config, _| {
            let graphiql = config.section_mut::<GraphiQLConfig>();
            graphiql.set_routes(vec![
                RouteConfig::new("/graphiql")
                    .name("graphiql")
                    .prefix("admin")
                    .endpoint(EndpointUrl::parse("/admin/graphql").unwrap()),
            ]);
        })
        .create();

    app.get("/admin/graphiql")
        .await
        .assert_ok()
        .assert_see(r#"url: "/admin/graphql""#);
    app.get("/graphiql").await.assert_not_found();
}

#[tokio::test]
async fn route_domain_and_path_normalization_match_php() {
    let cases = load_fixture_cases("routes.json");

    // Domain scoping
    let domain_id = "route:domain";
    let domain_app = Application::configure()
        .replace_env(base_env(&[("APP_ENV", "local")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(|config, _| {
            let graphiql = config.section_mut::<GraphiQLConfig>();
            graphiql.set_routes(vec![
                RouteConfig::new("/graphiql")
                    .name("graphiql")
                    .domain("graphql.example.com"),
            ]);
        })
        .create();

    assert_eq!(
        domain_app
            .get("http://graphql.example.com/graphiql")
            .await
            .status()
            .as_u16(),
        cases[domain_id]["matching_host_status"].as_u64().unwrap() as u16,
        "{domain_id}: matching host status"
    );
    assert_eq!(
        domain_app
            .get("http://other.example.com/graphiql")
            .await
            .status()
            .as_u16(),
        cases[domain_id]["other_host_status"].as_u64().unwrap() as u16,
        "{domain_id}: non-matching host status"
    );

    // Root path `/`
    let root_id = "route:path-root";
    let root_app = Application::configure()
        .replace_env(base_env(&[("APP_ENV", "local")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(|config, _| {
            let graphiql = config.section_mut::<GraphiQLConfig>();
            graphiql.set_routes(vec![RouteConfig::new("/").name("graphiql.root")]);
        })
        .create();
    root_app
        .get("/")
        .await
        .assert_ok()
        .assert_see(r#"url: "/graphql""#);
    assert_eq!(normalize_path("/"), "/", "{root_id}: normalize /");
    assert_eq!(normalize_path(""), "/", "{root_id}: normalize empty");

    // Trailing slash + unknown path 404
    let trailing_id = "route:path-trailing-slash";
    let unknown_id = "route:path-unconfigured-404";
    let std_app = Application::configure()
        .replace_env(base_env(&[("APP_ENV", "local")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .create();
    assert_eq!(
        std_app.get("/graphiql/").await.status().as_u16(),
        cases[trailing_id]["response_status"].as_u64().unwrap() as u16,
        "{trailing_id}: trailing slash status"
    );
    assert_eq!(
        std_app.get("/unknown").await.status().as_u16(),
        cases[unknown_id]["error"]["status"].as_u64().unwrap() as u16,
        "{unknown_id}: unknown path returns 404"
    );
    assert!(
        std_app
            .config()
            .section::<GraphiQLConfig>()
            .route_for_path("/unknown", None)
            .is_none(),
        "{unknown_id}: route_for_path returns None"
    );
}

#[tokio::test]
async fn custom_graphiql_view_namespace_override_matches_php() {
    let cases = load_fixture_cases("render.json");
    let view_id = "render:custom-view-override";
    let expected_body = cases[view_id]["body"].as_str().unwrap();

    let temp = TempDirGuard::new("custom-view");
    let view_dir = temp.path().join("resources/views/vendor/graphiql");
    std::fs::create_dir_all(&view_dir).unwrap();
    std::fs::write(
        view_dir.join("index.html"),
        "CUSTOM_VIEW url={{ url }} sub={{ subscription_url }}",
    )
    .unwrap();

    let app = Application::configure()
        .replace_env(base_env(&[
            ("APP_ENV", "local"),
            ("APP_BASE_PATH", temp.path().to_str().unwrap()),
        ]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_views(|views, _| {
            views.namespace("graphiql", "resources/views/vendor/graphiql");
        })
        .with_config(|config, _| {
            let graphiql = config.section_mut::<GraphiQLConfig>();
            graphiql.set_routes(vec![
                RouteConfig::new("/graphiql")
                    .name("graphiql")
                    .endpoint(EndpointUrl::parse("/custom-graphql").unwrap())
                    .subscription_endpoint(Some(SubscriptionUrl::parse("wss://example.com/ws").unwrap())),
            ]);
        })
        .create();

    let resp = app.get("/graphiql").await;
    resp.assert_ok();
    assert_eq!(
        resp.text().trim(),
        expected_body,
        "{view_id}: custom view mismatch"
    );
}

#[tokio::test]
async fn local_assets_public_path_and_local_url_match_php() {
    let cases = load_fixture_cases("assets.json");
    let pub_id = "asset:public-path";
    let local_url_id = "asset:local-url";

    let temp = TempDirGuard::new("local-assets");
    let input = cases[pub_id]["input"].as_str().unwrap();
    let expected_rel = cases[pub_id]["relative_to_base_path"].as_str().unwrap();
    let resolved_path = public_path(temp.path(), input).unwrap();
    assert_eq!(
        resolved_path,
        temp.path().join(expected_rel),
        "{pub_id}: public_path mismatch"
    );

    assert_eq!(
        local_url_with_origin("http://localhost", input).unwrap().as_str(),
        cases[local_url_id]["http_localhost"].as_str().unwrap(),
        "{local_url_id}: http localhost mismatch"
    );
    assert_eq!(
        local_url_with_origin("https://api.example.com", input)
            .unwrap()
            .as_str(),
        cases[local_url_id]["https_custom"].as_str().unwrap(),
        "{local_url_id}: https custom origin mismatch"
    );

    // Create all 7 local assets and verify HTTP response serves local URLs without CDN SRI.
    for kind in AssetKind::ALL_DOWNLOAD_ORDER {
        let dest = public_path(temp.path(), kind.local_path()).unwrap();
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::write(&dest, "/* synthetic local asset */\n").unwrap();
    }

    let app = Application::configure()
        .replace_env(base_env(&[
            ("APP_ENV", "local"),
            ("APP_BASE_PATH", temp.path().to_str().unwrap()),
        ]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .create();

    let body = app.get("/graphiql").await.assert_ok().text();
    let local_override_expected = cases["asset:available-local-override"]["resolved"]
        .as_object()
        .unwrap();
    for (key, expected_url) in local_override_expected {
        let url_str = expected_url.as_str().unwrap();
        assert!(
            body.contains(url_str),
            "asset:available-local-override: missing local URL `{url_str}` for {key}"
        );
    }
    assert!(
        !body.contains("integrity="),
        "locally served files should omit cross-origin CDN SRI hashes"
    );
}

#[tokio::test]
async fn download_assets_command_downloads_verifies_sri_and_retries() {
    let cases = load_fixture_cases("assets.json");
    let cmd_id = "command:download-assets-metadata";
    assert_eq!(
        cases[cmd_id]["name"].as_str(),
        Some("graphiql:download-assets"),
        "{cmd_id}: command name"
    );

    let temp = TempDirGuard::new("download-cmd");

    // Synthetic payloads with matching SHA-384 SRI digests.
    let mut custom_assets = Assets::cdn();
    let mut expected_bodies: HashMap<String, Vec<u8>> = HashMap::new();
    for kind in AssetKind::ALL_DOWNLOAD_ORDER {
        let url = format!("https://cdn.example.test/{}", kind.local_path());
        let body = format!("/* synthetic payload for {} */\n", kind.local_path()).into_bytes();
        let sri = SriHash::compute(SriAlgorithm::Sha384, &body);
        custom_assets.set(kind, Asset::with_integrity(AssetUrl::parse(&url).unwrap(), sri));
        expected_bodies.insert(url, body);
    }

    // First attempt for react_js fails with 503 to verify retry behavior; all others succeed.
    let react_url = custom_assets.react_js.url.as_str().to_owned();
    let react_attempts = Arc::new(AtomicUsize::new(0));
    let react_attempts_cb = Arc::clone(&react_attempts);
    let bodies_cb = Arc::new(expected_bodies.clone());

    let app = Application::configure()
        .replace_env(base_env(&[
            ("APP_ENV", "local"),
            ("APP_BASE_PATH", temp.path().to_str().unwrap()),
        ]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(move |config, _| {
            let graphiql = config.section_mut::<GraphiQLConfig>();
            graphiql.assets = custom_assets.clone();
            graphiql.download_retry_backoff_ms = vec![0, 0, 0];
        })
        .create();

    app.scope(async || {
        let _fake = client::fake()
            .prevent_stray_requests()
            .with("*", move |request: &client::Request| {
                let url = request.url().to_owned();
                if url == react_url && react_attempts_cb.fetch_add(1, Ordering::SeqCst) == 0 {
                    return client::response().status(503).body("temporary failure");
                }
                let body = bodies_cb
                    .get(&url)
                    .cloned()
                    .unwrap_or_else(|| panic!("unexpected download URL: {url}"));
                client::response().status(200).body(body)
            });

        app.command("graphiql:download-assets")
            .await
            .assert_successful()
            .assert_error_output_contains("vendor/graphiql/graphiql.js");
    })
    .await;

    assert_eq!(
        react_attempts.load(Ordering::SeqCst),
        2,
        "{cmd_id}: react_js should have succeeded on retry #1"
    );

    for kind in AssetKind::ALL_DOWNLOAD_ORDER {
        let dest = public_path(temp.path(), kind.local_path()).unwrap();
        assert!(
            dest.is_file(),
            "{cmd_id}: downloaded file missing at {}",
            dest.display()
        );
        let written = std::fs::read(&dest).unwrap();
        let expected = &expected_bodies[&format!("https://cdn.example.test/{}", kind.local_path())];
        assert_eq!(
            &written, expected,
            "{cmd_id}: downloaded bytes mismatch for {kind:?}"
        );
    }
}

#[tokio::test]
async fn download_assets_rejects_sri_mismatch_oversize_and_http_urls() {
    let temp = TempDirGuard::new("download-security");

    // 1. SRI mismatch must fail without writing tampered bytes to disk.
    let mut sri_assets = Assets::cdn();
    let expected_sri = SriHash::compute(SriAlgorithm::Sha384, b"expected-good-js");
    sri_assets.react_js = Asset::with_integrity(
        AssetUrl::parse("https://cdn.example.test/react.js").unwrap(),
        expected_sri,
    );

    let sri_app = Application::configure()
        .replace_env(base_env(&[
            ("APP_ENV", "local"),
            ("APP_BASE_PATH", temp.path().to_str().unwrap()),
        ]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(move |config, _| {
            let graphiql = config.section_mut::<GraphiQLConfig>();
            graphiql.assets = sri_assets.clone();
            graphiql.download_retry_backoff_ms = vec![];
        })
        .create();

    sri_app
        .scope(async || {
            let _fake = client::fake()
                .prevent_stray_requests()
                .with("*", client::response().status(200).body("tampered-evil-js"));
            sri_app
                .command("graphiql:download-assets")
                .await
                .assert_failed()
                .assert_error_output_contains("integrity check failed");
        })
        .await;
    assert!(
        !public_path(temp.path(), AssetKind::ReactJs.local_path())
            .unwrap()
            .exists(),
        "tampered asset must never be written to disk"
    );

    // 2. Oversized asset must be rejected immediately.
    let mut size_assets = Assets::cdn();
    size_assets.react_js = Asset::new(AssetUrl::parse("https://cdn.example.test/big.js").unwrap());
    let size_app = Application::configure()
        .replace_env(base_env(&[
            ("APP_ENV", "local"),
            ("APP_BASE_PATH", temp.path().to_str().unwrap()),
        ]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(move |config, _| {
            let graphiql = config.section_mut::<GraphiQLConfig>();
            graphiql.assets = size_assets.clone();
            graphiql.max_download_bytes = 32;
            graphiql.verify_download_integrity = false;
            graphiql.download_retry_backoff_ms = vec![];
        })
        .create();

    size_app
        .scope(async || {
            let _fake = client::fake()
                .prevent_stray_requests()
                .with("*", client::response().status(200).body("x".repeat(128)));
            size_app
                .command("graphiql:download-assets")
                .await
                .assert_failed()
                .assert_error_output_contains("exceeded maximum allowed size");
        })
        .await;

    // 3. Plain HTTP URL must be rejected when allow_insecure_download_http is false (default).
    let mut http_assets = Assets::cdn();
    http_assets.react_js = Asset::new(AssetUrl::parse("http://insecure.example.test/react.js").unwrap());
    let http_app = Application::configure()
        .replace_env(base_env(&[
            ("APP_ENV", "local"),
            ("APP_BASE_PATH", temp.path().to_str().unwrap()),
        ]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(move |config, _| {
            let graphiql = config.section_mut::<GraphiQLConfig>();
            graphiql.assets = http_assets.clone();
            graphiql.download_retry_backoff_ms = vec![];
        })
        .create();

    http_app
        .command("graphiql:download-assets")
        .await
        .assert_failed()
        .assert_error_output_contains("non-HTTPS");
}
