//! Compile- and behavior-checks for the snippets shown in `docs/cookbook.md` and `docs/home.toml`.

use laravel::Application;
use laravel::config::Env;
use laravel::http::{Middleware, Next, Request, Response};
use laravel::testing::MakesHttpRequests;
use laravel_rust_graphiql::{
    EndpointUrl, GraphiQLConfig, GraphiQLServiceProvider, RouteConfig, SubscriptionUrl,
};
use laravel_rust_graphiql_core::{
    Asset, AssetKind, AssetUrl, Assets, CspNonce, PageOptions, SriAlgorithm, SriHash, render_html,
};
use serde_json::json;

const TEST_APP_KEY: &str = "base64:AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=";

#[derive(Clone)]
struct RequireSignedInSession;

impl Middleware for RequireSignedInSession {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let session = request.session()?;
        if session.get::<u64>("user_id").is_none() {
            return Err(laravel::abort(403));
        }
        Ok(next.run(request).await)
    }
}

#[derive(Clone)]
struct GraphiqlCspMiddleware;

impl Middleware for GraphiqlCspMiddleware {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let nonce = laravel::str::random(32);
        laravel::view::use_csp_nonce(&nonce);

        let response = next.run(request).await;
        Ok(response.with_header(
            "content-security-policy",
            format!(
                "default-src 'self'; \
                 script-src 'nonce-{nonce}' 'strict-dynamic'; \
                 style-src 'nonce-{nonce}'; \
                 connect-src 'self' wss:; \
                 img-src 'self' https://raw.githubusercontent.com data:"
            ),
        ))
    }
}

#[tokio::test]
async fn cookbook_session_csrf_recipe_guards_and_injects_csrf() {
    let app = Application::configure()
        .replace_env(Env::from_iter([("APP_ENV", "local"), ("APP_KEY", TEST_APP_KEY)]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(|config, _| {
            config.section_mut::<GraphiQLConfig>().set_routes(vec![
                RouteConfig::new("/graphiql")
                    .name("graphiql")
                    .endpoint(EndpointUrl::parse("/graphql").unwrap())
                    .web()
                    .with_csrf(true)
                    .middleware(RequireSignedInSession),
            ]);
        })
        .create();

    app.get("/graphiql").await.assert_forbidden();

    app.get("/graphiql")
        .with_session(json!({ "user_id": 42_u64 }))
        .await
        .assert_ok()
        .assert_see(r#"<meta name="csrf-token" content=""#)
        .assert_see("X-CSRF-TOKEN");
}

#[tokio::test]
async fn cookbook_csp_nonce_recipe_sets_header_and_matching_nonces() {
    let app = Application::configure()
        .replace_env(Env::from_iter([("APP_ENV", "local"), ("APP_KEY", TEST_APP_KEY)]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(|config, _| {
            config.section_mut::<GraphiQLConfig>().set_routes(vec![
                RouteConfig::new("/graphiql")
                    .name("graphiql")
                    .middleware(GraphiqlCspMiddleware),
            ]);
        })
        .create();

    let resp = app.get("/graphiql").await;
    resp.assert_ok();
    let csp = resp
        .header("content-security-policy")
        .expect("CSP header should be set");
    let marker = "script-src 'nonce-";
    let start = csp.find(marker).expect("nonce marker") + marker.len();
    let end = csp[start..].find('\'').expect("closing quote") + start;
    let nonce = &csp[start..end];
    assert_eq!(nonce.len(), 32);

    let body = resp.text();
    assert_eq!(body.matches(&format!(r#"nonce="{nonce}""#)).count(), 8);
}

#[tokio::test]
async fn cookbook_multiple_schemas_recipe_routes_prefix_and_domain() {
    let app = Application::configure()
        .replace_env(Env::from_iter([("APP_ENV", "local"), ("APP_KEY", TEST_APP_KEY)]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(|config, _| {
            config.section_mut::<GraphiQLConfig>().set_routes(vec![
                RouteConfig::new("/graphiql")
                    .name("graphiql.v1")
                    .endpoint(EndpointUrl::parse("/graphql").unwrap())
                    .title("Public GraphQL"),
                RouteConfig::new("/graphiql")
                    .name("graphiql.internal")
                    .prefix("internal")
                    .domain("ops.example.com")
                    .endpoint(EndpointUrl::parse("https://ops.example.com/internal/graphql").unwrap())
                    .subscription_endpoint(Some(
                        SubscriptionUrl::parse("wss://ops.example.com/internal/graphql").unwrap(),
                    ))
                    .title("Internal GraphQL"),
            ]);
        })
        .create();

    app.get("/graphiql")
        .await
        .assert_ok()
        .assert_see("<title>Public GraphQL</title>");

    app.get("http://ops.example.com/internal/graphiql")
        .await
        .assert_ok()
        .assert_see("<title>Internal GraphQL</title>")
        .assert_see(r#"url: "https://ops.example.com/internal/graphql""#);
}

#[test]
fn cookbook_mirror_and_home_core_examples_render_expected_markup() {
    let mut assets = Assets::cdn();
    let mirror_url = AssetUrl::parse("https://assets.example.com/graphiql/4.1.2/index.umd.js").unwrap();
    let sri = SriHash::compute(SriAlgorithm::Sha384, b"/* mirror bundle */");
    assets.set(
        AssetKind::GraphiqlJs,
        Asset::with_integrity(mirror_url, sri.clone()),
    );

    let mirror_html = render_html(&PageOptions::new().assets(assets));
    assert!(mirror_html.contains("https://assets.example.com/graphiql/4.1.2/index.umd.js"));
    assert!(mirror_html.contains(sri.as_str()));

    let standalone_html = render_html(
        &PageOptions::new()
            .endpoint(EndpointUrl::parse("/graphql").unwrap())
            .title("Schema Explorer")
            .csp_nonce(Some(CspNonce::parse("abcDEF012345").unwrap())),
    );
    assert!(standalone_html.contains("<title>Schema Explorer</title>"));
    assert_eq!(standalone_html.matches(r#"nonce="abcDEF012345""#).count(), 8);
}
