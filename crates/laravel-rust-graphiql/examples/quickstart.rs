//! Quick start: registers `GraphiQLServiceProvider` and renders the GraphiQL HTML page.

use laravel::Application;
use laravel::config::Env;
use laravel_rust_graphiql::{
    EndpointUrl, GraphiQLConfig, GraphiQLServiceProvider, PageOptions, SubscriptionUrl, render_html,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Register GraphiQL in a Laravel for Rust application (enabled by default in APP_ENV=local).
    let _app = Application::configure()
        .replace_env(Env::from_iter([("APP_ENV", "local")]))
        .with_providers(|providers| {
            providers.add(GraphiQLServiceProvider::new());
        })
        .with_config(|config, _| {
            let graphiql = config.section_mut::<GraphiQLConfig>();
            graphiql.enabled = Some(true);
        })
        .create();

    // 2. Render a GraphiQL page directly with validated endpoints and SRI-pinned CDN assets.
    let options = PageOptions::new()
        .endpoint(EndpointUrl::parse("/graphql")?)
        .subscription_endpoint(Some(SubscriptionUrl::parse("wss://api.example.com/graphql")?))
        .title("API Explorer");

    let html = render_html(&options);
    println!("Rendered {} bytes of GraphiQL HTML", html.len());
    Ok(())
}
