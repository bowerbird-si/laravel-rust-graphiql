#![no_main]

use laravel_rust_graphiql_core::{
    CspNonce, EndpointUrl, PageOptions, SubscriptionUrl, escape_html, escape_js_string, render_html,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let escaped_html = escape_html(text);
        assert!(!escaped_html.contains('<'));
        assert!(!escaped_html.contains('>'));
        assert!(!escaped_html.contains('"'));
        assert!(!escaped_html.contains('\''));

        let escaped_js = escape_js_string(text);
        assert!(!escaped_js.contains('<'));
        assert!(!escaped_js.contains('>'));
        assert!(!escaped_js.contains('\u{2028}'));
        assert!(!escaped_js.contains('\u{2029}'));
        let decoded: String = serde_json::from_str(&escaped_js)
            .expect("escape_js_string must always produce valid JSON");
        assert_eq!(decoded, text);

        let mut opts = PageOptions::new().title(text);
        if let Ok(ep) = EndpointUrl::parse(text) {
            opts = opts.endpoint(ep);
        }
        if let Ok(sub) = SubscriptionUrl::parse(text) {
            opts = opts.subscription_endpoint(Some(sub));
        }
        if let Ok(nonce) = CspNonce::parse(text) {
            opts = opts.csp_nonce(Some(nonce));
        }
        if let Ok(with_hdr) = opts.clone().header("X-Fuzz", text) {
            opts = with_hdr;
        }
        if let Ok(with_csrf) = opts.clone().csrf_token(text) {
            opts = with_csrf;
        }
        let html = render_html(&opts);
        // Never allow closing </script> injection beyond the 5 known script tags.
        assert_eq!(html.matches("</script>").count(), 5);
    }
});
