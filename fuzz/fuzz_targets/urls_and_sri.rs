#![no_main]

use laravel_rust_graphiql_core::{
    AssetUrl, CspNonce, EndpointUrl, SriHash, SubscriptionUrl, validate_local_asset_path,
};
use libfuzzer_sys::fuzz_target;
use url::Url;

fn assert_same_origin_or_allowed(raw: &str, allowed_schemes: &[&str]) {
    let base = Url::parse("https://app.example.test/").expect("valid base URL");
    if raw.starts_with('/') {
        let resolved = base.join(raw).expect("accepted relative URL must join base");
        assert_eq!(resolved.scheme(), "https");
        assert_eq!(resolved.host_str(), Some("app.example.test"));
    } else {
        let parsed = Url::parse(raw).expect("accepted absolute URL must parse");
        assert!(allowed_schemes.contains(&parsed.scheme()));
        assert!(parsed.host_str().is_some_and(|h| !h.is_empty()));
    }
}

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        if let Ok(endpoint) = EndpointUrl::parse(text) {
            assert_same_origin_or_allowed(endpoint.as_str(), &["http", "https"]);
        }
        if let Ok(sub) = SubscriptionUrl::parse(text) {
            assert_same_origin_or_allowed(sub.as_str(), &["ws", "wss", "http", "https"]);
        }
        if let Ok(asset) = AssetUrl::parse(text) {
            assert_same_origin_or_allowed(asset.as_str(), &["http", "https"]);
            if asset.is_https() {
                let parsed = Url::parse(asset.as_str()).expect("https asset URL must parse");
                assert_eq!(parsed.scheme(), "https");
            }
        }
        if let Ok(hash) = SriHash::parse(text) {
            assert_eq!(SriHash::parse(hash.as_str()), Ok(hash));
        }
        if let Ok(nonce) = CspNonce::parse(text) {
            assert!(nonce.as_str().bytes().all(|b| {
                b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'_' | b'-')
            }));
        }
        if let Ok(local) = validate_local_asset_path(text) {
            assert!(!local.starts_with('/'));
            assert!(local
                .split('/')
                .all(|seg| !seg.is_empty() && seg != "." && seg != ".."));
            assert!(!local.contains('\\'));
        }
    }
});
