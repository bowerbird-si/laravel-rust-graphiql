#![no_main]

use laravel_rust_graphiql_core::{
    AssetUrl, CspNonce, EndpointUrl, SriHash, SubscriptionUrl, validate_local_asset_path,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        if let Ok(endpoint) = EndpointUrl::parse(text) {
            let lower = endpoint.as_str().to_ascii_lowercase();
            assert!(!lower.starts_with("javascript:"));
            assert!(!lower.starts_with("data:"));
            assert!(!lower.starts_with("//"));
        }
        if let Ok(sub) = SubscriptionUrl::parse(text) {
            let lower = sub.as_str().to_ascii_lowercase();
            assert!(!lower.starts_with("javascript:"));
            assert!(!lower.starts_with("data:"));
            assert!(!lower.starts_with("//"));
        }
        if let Ok(asset) = AssetUrl::parse(text) {
            let lower = asset.as_str().to_ascii_lowercase();
            assert!(!lower.starts_with("javascript:"));
            assert!(!lower.starts_with("data:"));
            assert!(!lower.starts_with("//"));
        }
        if let Ok(hash) = SriHash::parse(text) {
            assert_eq!(SriHash::parse(hash.as_str()), Ok(hash));
        }
        if let Ok(nonce) = CspNonce::parse(text) {
            assert!(!nonce.as_str().contains('"'));
            assert!(!nonce.as_str().contains('<'));
            assert!(!nonce.as_str().contains('>'));
        }
        if let Ok(local) = validate_local_asset_path(text) {
            assert!(!local.starts_with('/'));
            assert!(local.split('/').all(|seg| !seg.is_empty() && seg != "." && seg != ".."));
            assert!(!local.contains('\\'));
        }
    }
});
