//! PHP parity conformance tests for `laravel-rust-graphiql-core`.
//!
//! Compares core asset constants, local fallback resolution, HTML structure, URL validation,
//! and escaping against fixtures generated from `mll-lab/laravel-graphiql` v4.2.0.

use std::collections::HashMap;
use std::path::PathBuf;

use laravel_rust_graphiql_core::{
    AssetKind, AssetUrl, Assets, CrossOrigin, EndpointUrl, PageOptions, SubscriptionUrl, render_html,
};
use serde_json::Value;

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

fn asset_kind_by_fixture_key(key: &str) -> AssetKind {
    match key {
        "react_js" => AssetKind::ReactJs,
        "react_dom_js" => AssetKind::ReactDomJs,
        "graphiql_css" => AssetKind::GraphiqlCss,
        "plugin_explorer_css" => AssetKind::PluginExplorerCss,
        "favicon" => AssetKind::Favicon,
        "graphiql_js" => AssetKind::GraphiqlJs,
        "plugin_explorer_js" => AssetKind::PluginExplorerJs,
        other => panic!("unknown fixture asset key: {other}"),
    }
}

#[test]
fn asset_local_paths_match_php_constants() {
    let cases = load_fixture_cases("assets.json");
    let case_id = "asset:constants";
    let case = &cases[case_id];
    let assets_obj = case["assets"]
        .as_object()
        .unwrap_or_else(|| panic!("{case_id}: missing assets object"));

    assert_eq!(assets_obj.len(), 7, "{case_id}: expected 7 assets");
    for (key, entry) in assets_obj {
        let kind = asset_kind_by_fixture_key(key);
        let expected_local = entry["local_path"]
            .as_str()
            .unwrap_or_else(|| panic!("{case_id}: missing local_path for {key}"));
        assert_eq!(
            kind.local_path(),
            expected_local,
            "{case_id}: local_path mismatch for {key}"
        );
    }
}

#[test]
fn asset_cdn_defaults_pin_exact_versions_with_sri_diverging_from_php_floating_tags() {
    let cases = load_fixture_cases("assets.json");
    let case_id = "asset:constants";
    let assets_obj = cases[case_id]["assets"].as_object().unwrap();
    let cdn = Assets::cdn();

    for (key, entry) in assets_obj {
        let kind = asset_kind_by_fixture_key(key);
        let php_url = entry["source_url"].as_str().unwrap();
        let rust_asset = cdn.get(kind);

        assert!(
            rust_asset.url.is_https(),
            "{case_id}: Rust CDN URL for {key} must use HTTPS"
        );
        // Rust pins exact versions rather than PHP's floating major tags or branch ref.
        assert_ne!(
            rust_asset.url.as_str(),
            php_url,
            "{case_id}: Rust CDN URL for {key} should pin an exact version/commit instead of PHP's floating URL"
        );
        assert!(
            rust_asset
                .integrity
                .as_ref()
                .is_some_and(|h| h.as_str().starts_with("sha384-")),
            "{case_id}: Rust CDN asset for {key} must carry a sha384 SRI digest"
        );
        if kind.supports_html_sri() {
            assert_eq!(
                rust_asset.crossorigin,
                Some(CrossOrigin::Anonymous),
                "{case_id}: Rust CDN asset for {key} must set crossorigin=anonymous"
            );
        }
    }
}

#[test]
fn asset_local_fallback_matches_php_override_and_partial_rules() {
    let cases = load_fixture_cases("assets.json");

    // Full local override case
    let full_id = "asset:available-local-override";
    let full_expected = cases[full_id]["resolved"].as_object().unwrap();
    let cdn = Assets::cdn();
    let all_local = cdn
        .resolve_with_local_check(
            |_| true,
            |path| AssetUrl::parse(format!("http://localhost/{path}")),
        )
        .unwrap();
    for (key, expected_url) in full_expected {
        let kind = asset_kind_by_fixture_key(key);
        assert_eq!(
            all_local.get(kind).url.as_str(),
            expected_url.as_str().unwrap(),
            "{full_id}: mismatch for {key}"
        );
        assert!(
            all_local.get(kind).integrity.is_none(),
            "{full_id}: local asset for {key} should omit CDN SRI hash"
        );
    }

    // Partial local override case
    let partial_id = "asset:available-partial-local";
    let present: Vec<&str> = cases[partial_id]["present_locally"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let present_paths: Vec<&str> = present
        .iter()
        .map(|k| asset_kind_by_fixture_key(k).local_path())
        .collect();
    let partial_resolved = cdn
        .resolve_with_local_check(
            |path| present_paths.contains(&path),
            |path| AssetUrl::parse(format!("http://localhost/{path}")),
        )
        .unwrap();

    for (key, expected_url) in cases[partial_id]["resolved"].as_object().unwrap() {
        let kind = asset_kind_by_fixture_key(key);
        if present.contains(&key.as_str()) {
            assert_eq!(
                partial_resolved.get(kind).url.as_str(),
                expected_url.as_str().unwrap(),
                "{partial_id}: local asset mismatch for {key}"
            );
        } else {
            assert_eq!(
                partial_resolved.get(kind),
                cdn.get(kind),
                "{partial_id}: remote fallback mismatch for {key}"
            );
        }
    }
}

#[test]
fn rendered_html_structure_matches_php_facts() {
    let cases = load_fixture_cases("render.json");
    let case_id = "render:default";
    let facts = &cases[case_id]["facts"];

    let html = render_html(&PageOptions::new());

    assert!(
        facts["has_doctype"].as_bool().unwrap() && html.starts_with("<!DOCTYPE html>"),
        "{case_id}: doctype mismatch"
    );
    let expected_lang = facts["html_lang"].as_str().unwrap();
    assert!(
        html.contains(&format!(r#"<html lang="{expected_lang}">"#)),
        "{case_id}: html lang mismatch"
    );
    let expected_charset = facts["meta_charset"].as_str().unwrap();
    assert!(
        html.contains(&format!(r#"<meta charset="{expected_charset}" />"#)),
        "{case_id}: meta charset mismatch"
    );
    let expected_viewport = facts["meta_viewport"].as_str().unwrap();
    assert!(
        html.contains(&format!(
            r#"<meta name="viewport" content="{expected_viewport}" />"#
        )),
        "{case_id}: meta viewport mismatch"
    );
    let expected_title = facts["title"].as_str().unwrap();
    assert!(
        html.contains(&format!("<title>{expected_title}</title>")),
        "{case_id}: title mismatch"
    );

    for (token, present) in facts["css_tokens"].as_object().unwrap() {
        if present.as_bool().unwrap() {
            assert!(
                html.contains(token.as_str()),
                "{case_id}: missing CSS token `{token}`"
            );
        }
    }

    assert!(
        facts["has_graphiql_div"].as_bool().unwrap() && html.contains(r#"<div id="graphiql">"#),
        "{case_id}: missing #graphiql div"
    );
    let expected_loading = facts["loading_text"].as_str().unwrap();
    assert!(
        html.contains(&format!(r#"<div id="graphiql-loading">{expected_loading}</div>"#)),
        "{case_id}: loading text mismatch"
    );
    assert!(
        facts["has_explorer_plugin"].as_bool().unwrap()
            && html.contains("GraphiQLPluginExplorer.explorerPlugin()"),
        "{case_id}: missing explorer plugin bootstrap"
    );
    assert!(
        facts["has_react_dom_render"].as_bool().unwrap() && html.contains("ReactDOM.render("),
        "{case_id}: missing ReactDOM.render"
    );

    let expected_url = facts["fetcher_url"].as_str().unwrap();
    let expected_sub = facts["fetcher_subscription_url"].as_str().unwrap();
    assert!(
        html.contains(&format!("url: \"{expected_url}\",")),
        "{case_id}: fetcher url mismatch"
    );
    assert!(
        html.contains(&format!("subscriptionUrl: \"{expected_sub}\",")),
        "{case_id}: fetcher subscriptionUrl mismatch"
    );
    // Security divergence verified: PHP has no SRI; Rust defaults include SRI.
    assert!(!facts["has_sri_attributes"].as_bool().unwrap());
    assert!(html.contains("integrity=\"sha384-"));
}

#[test]
fn rendered_custom_endpoints_and_local_assets_match_php_facts() {
    let cases = load_fixture_cases("render.json");

    let custom_id = "render:custom-endpoints";
    let custom_facts = &cases[custom_id]["facts"];
    let url = custom_facts["fetcher_url"].as_str().unwrap();
    let sub = custom_facts["fetcher_subscription_url"].as_str().unwrap();
    let html = render_html(
        &PageOptions::new()
            .endpoint(EndpointUrl::parse(url).unwrap())
            .subscription_endpoint(Some(SubscriptionUrl::parse(sub).unwrap())),
    );
    assert!(
        html.contains(&format!("url: \"{url}\",")),
        "{custom_id}: custom fetcher url mismatch"
    );
    assert!(
        html.contains(&format!("subscriptionUrl: \"{sub}\",")),
        "{custom_id}: custom subscriptionUrl mismatch"
    );

    let local_id = "render:local-assets";
    let local_facts = &cases[local_id]["facts"];
    let local_assets = Assets::cdn()
        .resolve_with_local_check(
            |_| true,
            |path| AssetUrl::parse(format!("http://localhost/{path}")),
        )
        .unwrap();
    let local_html = render_html(&PageOptions::new().assets(local_assets));

    for src in local_facts["head_scripts"].as_array().unwrap() {
        let s = src.as_str().unwrap();
        assert!(
            local_html.contains(&format!(r#"<script src="{s}"></script>"#)),
            "{local_id}: missing head script `{s}`"
        );
    }
    for href in local_facts["head_stylesheets"].as_array().unwrap() {
        let h = href.as_str().unwrap();
        assert!(
            local_html.contains(&format!(r#"<link rel="stylesheet" href="{h}" />"#)),
            "{local_id}: missing stylesheet `{h}`"
        );
    }
    let favicon = local_facts["favicon_href"].as_str().unwrap();
    assert!(
        local_html.contains(&format!(r#"<link rel="shortcut icon" href="{favicon}" />"#)),
        "{local_id}: missing favicon `{favicon}`"
    );
    for src in local_facts["body_scripts"].as_array().unwrap() {
        let s = src.as_str().unwrap();
        assert!(
            local_html.contains(&format!(r#"<script src="{s}"></script>"#)),
            "{local_id}: missing body script `{s}`"
        );
    }
}

#[test]
fn escaping_and_url_scheme_validation_harden_php_behavior() {
    let render_cases = load_fixture_cases("render.json");
    let esc_id = "render:escaping-special-chars";
    let endpoint_input = render_cases[esc_id]["endpoint_input"].as_str().unwrap();
    // Fixture proves PHP leaves raw backslash and embeds HTML entities inside JS.
    assert!(
        render_cases[esc_id]["php_uses_html_entities_in_js"]
            .as_bool()
            .unwrap()
    );
    assert!(
        render_cases[esc_id]["php_leaves_raw_backslash"]
            .as_bool()
            .unwrap()
    );

    let html = render_html(&PageOptions::new().endpoint(EndpointUrl::parse(endpoint_input).unwrap()));
    assert!(
        !html.contains("&#039;"),
        "{esc_id}: JS string must not contain HTML entities"
    );
    assert_eq!(
        html.matches("</script>").count(),
        5,
        "{esc_id}: endpoint input must not break out of <script>"
    );
    assert!(
        html.contains(r#"url: "/graphql?a=\u0027\u0026b=\u003c/script\u003e\\","#),
        "{esc_id}: expected JSON/JS-escaped url line"
    );

    let route_cases = load_fixture_cases("routes.json");
    let url_id = "controller:maybe-url";
    let inputs = route_cases[url_id]["inputs"].as_object().unwrap();
    // Valid URLs accepted just like PHP.
    assert_eq!(
        EndpointUrl::parse(inputs["relative"].as_str().unwrap())
            .unwrap()
            .as_str(),
        "/graphql",
        "{url_id}: relative URL"
    );
    assert_eq!(
        EndpointUrl::parse(inputs["https"].as_str().unwrap())
            .unwrap()
            .as_str(),
        "https://api.example.com/graphql",
        "{url_id}: https URL"
    );
    assert_eq!(
        SubscriptionUrl::parse(inputs["wss"].as_str().unwrap())
            .unwrap()
            .as_str(),
        "wss://api.example.com/graphql",
        "{url_id}: wss URL"
    );
    // PHP 8.5 FILTER_VALIDATE_URL returns false for javascript:alert(1), so maybeURL returns it
    // through its fallback branch; Rust rejects it.
    assert_eq!(
        route_cases[url_id]["javascript_filter_validate_url"].as_bool(),
        Some(false),
        "{url_id}: PHP 8.5 FILTER_VALIDATE_URL should be false for javascript:alert(1)"
    );
    let js_url = inputs["javascript"].as_str().unwrap();
    assert_eq!(
        js_url, "javascript:alert(1)",
        "{url_id}: fixture javascript input"
    );
    assert!(
        EndpointUrl::parse(js_url).is_err(),
        "{url_id}: Rust must reject javascript: endpoint URL"
    );
    assert!(
        SubscriptionUrl::parse(js_url).is_err(),
        "{url_id}: Rust must reject javascript: subscription URL"
    );
    assert!(
        AssetUrl::parse(js_url).is_err(),
        "{url_id}: Rust must reject javascript: asset URL"
    );
}

#[test]
fn download_order_matches_php_command_fixture() {
    let cases = load_fixture_cases("assets.json");
    let case_id = "command:download-assets-metadata";
    let php_order: Vec<&str> = cases[case_id]["download_order"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let rust_order: Vec<&str> = AssetKind::ALL_DOWNLOAD_ORDER
        .iter()
        .map(|k| k.local_path())
        .collect();
    assert_eq!(rust_order, php_order, "{case_id}: download order mismatch");
}
