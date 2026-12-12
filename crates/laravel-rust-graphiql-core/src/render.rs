//! HTML renderer for the GraphiQL 4 IDE page.
//!
//! Provenance: ported from `views/index.blade.php` in `mll-lab/laravel-graphiql` v4.2.0 (MIT),
//! adding Subresource Integrity attributes, Content Security Policy nonces, context-aware HTML and
//! JavaScript escaping, and optional CSRF/custom fetcher headers.

use std::collections::BTreeMap;
use std::fmt;

use crate::escape::{write_escaped_html, write_js_string};
use crate::url_validation::{
    validate_csrf_token, validate_header_name, validate_header_value, validate_lang,
};
use crate::{Asset, Assets, CspNonce, EndpointUrl, Error, SubscriptionUrl};

/// Typed options for rendering the GraphiQL 4 HTML page.
///
/// All values are validated as they are configured, so [`render_html`] is infallible.
///
/// PHP equivalent: the view variables (`$url`, `$subscriptionUrl`) and customizations documented
/// for `views/index.blade.php`.
///
/// ```
/// use laravel_rust_graphiql_core::{EndpointUrl, PageOptions, render_html};
///
/// let options = PageOptions::new()
///     .endpoint(EndpointUrl::parse("/graphql")?)
///     .title("API Explorer");
///
/// let html = render_html(&options);
/// assert!(html.contains("<title>API Explorer</title>"));
/// assert!(html.contains(r#"url: "/graphql""#));
/// # Ok::<(), laravel_rust_graphiql_core::Error>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PageOptions {
    /// GraphQL HTTP endpoint URL passed to `GraphiQL.createFetcher({ url })`.
    pub endpoint: EndpointUrl,
    /// Optional GraphQL subscription endpoint passed to `GraphiQL.createFetcher({ subscriptionUrl })`.
    pub subscription_endpoint: Option<SubscriptionUrl>,
    /// HTML `<title>` text (default: `"GraphiQL"`).
    pub title: String,
    /// HTML `<html lang="...">` tag (default: `"en"`).
    pub lang: String,
    /// Optional per-request Content Security Policy nonce applied to `<style>`,
    /// `<link rel="stylesheet">`, and `<script>` tags.
    pub csp_nonce: Option<CspNonce>,
    /// Script, stylesheet, and favicon asset URLs and SRI hashes.
    pub assets: Assets,
    /// Optional static HTTP headers merged into `GraphiQL.createFetcher({ headers })`.
    headers: BTreeMap<String, String>,
    /// Optional CSRF token rendered into `<meta name="csrf-token">` and sent via `csrf_header_name`.
    csrf_token: Option<String>,
    /// Header name sent for `csrf_token` (default: `"X-CSRF-TOKEN"`).
    csrf_header_name: String,
}

impl Default for PageOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for PageOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let header_names: Vec<&str> = self.headers.keys().map(String::as_str).collect();
        f.debug_struct("PageOptions")
            .field("endpoint", &self.endpoint)
            .field("subscription_endpoint", &self.subscription_endpoint)
            .field("title", &self.title)
            .field("lang", &self.lang)
            .field("csp_nonce", &self.csp_nonce)
            .field("assets", &self.assets)
            .field("header_names", &header_names)
            .field("has_csrf_token", &self.csrf_token.is_some())
            .field("csrf_header_name", &self.csrf_header_name)
            .finish()
    }
}

impl PageOptions {
    /// Creates default GraphiQL page options pointing at `"/graphql"` with pinned CDN assets and
    /// Subresource Integrity hashes.
    #[must_use]
    pub fn new() -> Self {
        Self {
            endpoint: EndpointUrl::default(),
            subscription_endpoint: None,
            title: "GraphiQL".to_owned(),
            lang: "en".to_owned(),
            csp_nonce: None,
            assets: Assets::cdn(),
            headers: BTreeMap::new(),
            csrf_token: None,
            csrf_header_name: "X-CSRF-TOKEN".to_owned(),
        }
    }

    /// Sets the GraphQL HTTP endpoint URL.
    #[must_use]
    pub fn endpoint(mut self, endpoint: EndpointUrl) -> Self {
        self.endpoint = endpoint;
        self
    }

    /// Sets the GraphQL subscription endpoint URL.
    #[must_use]
    pub fn subscription_endpoint(mut self, subscription_endpoint: Option<SubscriptionUrl>) -> Self {
        self.subscription_endpoint = subscription_endpoint;
        self
    }

    /// Sets the HTML `<title>` text.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Sets the `<html lang="...">` language tag after validating it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidLang`] if `lang` is not a valid ASCII BCP-47 style tag.
    pub fn lang(mut self, lang: impl Into<String>) -> Result<Self, Error> {
        let lang = lang.into();
        validate_lang(&lang)?;
        self.lang = lang;
        Ok(self)
    }

    /// Sets the Content Security Policy nonce applied to inline styles, stylesheets, and scripts.
    #[must_use]
    pub fn csp_nonce(mut self, nonce: Option<CspNonce>) -> Self {
        self.csp_nonce = nonce;
        self
    }

    /// Replaces the asset URLs and SRI hashes.
    #[must_use]
    pub fn assets(mut self, assets: Assets) -> Self {
        self.assets = assets;
        self
    }

    /// Adds a static HTTP header to `GraphiQL.createFetcher({ headers })`.
    ///
    /// Header values are redacted in `Debug` output.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidHeaderName`] or [`Error::InvalidHeaderValue`] if the name or value
    /// contains invalid or control characters.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Result<Self, Error> {
        let name = name.into();
        let value = value.into();
        validate_header_name(&name)?;
        validate_header_value(&name, &value)?;
        self.headers.insert(name, value);
        Ok(self)
    }

    /// Sets a CSRF token rendered into `<meta name="csrf-token" content="...">` and forwarded on
    /// GraphQL requests via the CSRF header (`X-CSRF-TOKEN` by default).
    ///
    /// PHP equivalent: the session authentication recipe in `mll-lab/laravel-graphiql`'s README.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidCsrfToken`] if `token` is empty or contains ASCII control bytes.
    pub fn csrf_token(mut self, token: impl Into<String>) -> Result<Self, Error> {
        let token = token.into();
        validate_csrf_token(&token)?;
        self.csrf_token = Some(token);
        Ok(self)
    }

    /// Overrides the header name used when [`Self::csrf_token`] is set (default: `"X-CSRF-TOKEN"`).
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidHeaderName`] if `name` is not a valid HTTP header token.
    pub fn csrf_header_name(mut self, name: impl Into<String>) -> Result<Self, Error> {
        let name = name.into();
        validate_header_name(&name)?;
        self.csrf_header_name = name;
        Ok(self)
    }

    /// Returns the configured static fetcher headers.
    #[must_use]
    pub const fn headers(&self) -> &BTreeMap<String, String> {
        &self.headers
    }

    /// Returns the configured CSRF token, if any.
    #[must_use]
    pub fn csrf_token_value(&self) -> Option<&str> {
        self.csrf_token.as_deref()
    }

    /// Returns the CSRF header name used when a CSRF token is configured.
    #[must_use]
    pub fn csrf_header(&self) -> &str {
        &self.csrf_header_name
    }

    /// Renders this configuration as a complete HTML5 document.
    #[must_use]
    pub fn render(&self) -> String {
        render_html(self)
    }
}

/// Renders the GraphiQL 4 HTML document for `options`.
///
/// Every HTML attribute and text node is HTML-escaped; every JavaScript string inside `<script>`
/// is JSON/JS-escaped with `<`, `>`, `&`, `'`, `\u2028`, and `\u2029` escaped to prevent script
/// breakout.
///
/// PHP equivalent: rendering `graphiql::index` (`views/index.blade.php`).
#[must_use]
pub fn render_html(options: &PageOptions) -> String {
    let mut out = String::with_capacity(2048);
    let nonce = options.csp_nonce.as_ref().map(CspNonce::as_str);

    out.push_str("<!DOCTYPE html>\n<html lang=\"");
    write_escaped_html(&mut out, &options.lang);
    out.push_str("\">\n<head>\n");
    out.push_str("    <meta charset=\"UTF-8\" />\n");
    out.push_str("    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\" />\n");

    if let Some(csrf_token) = &options.csrf_token {
        out.push_str("    <meta name=\"csrf-token\" content=\"");
        write_escaped_html(&mut out, csrf_token);
        out.push_str("\" />\n");
    }

    out.push_str("    <title>");
    write_escaped_html(&mut out, &options.title);
    out.push_str("</title>\n");

    out.push_str("    <style");
    write_nonce_attr(&mut out, nonce);
    out.push_str(
        ">\n\
        \x20       body {\n\
        \x20           margin: 0;\n\
        \x20           overflow: hidden; /* in Firefox */\n\
        \x20       }\n\
        \n\
        \x20       #graphiql {\n\
        \x20           height: 100dvh;\n\
        \x20       }\n\
        \n\
        \x20       #graphiql-loading {\n\
        \x20           height: 100%;\n\
        \x20           display: flex;\n\
        \x20           align-items: center;\n\
        \x20           justify-content: center;\n\
        \x20           font-size: 4rem;\n\
        \x20       }\n\
        \n\
        \x20       .docExplorerWrap {\n\
        \x20           /* Allow scrolling, see https://github.com/graphql/graphiql/issues/3098. */\n\
        \x20           overflow: auto !important;\n\
        \x20       }\n\
        \x20   </style>\n",
    );

    write_script_tag(&mut out, "    ", &options.assets.react_js, nonce);
    write_script_tag(&mut out, "    ", &options.assets.react_dom_js, nonce);
    write_stylesheet_tag(&mut out, "    ", &options.assets.graphiql_css, nonce);
    write_stylesheet_tag(&mut out, "    ", &options.assets.plugin_explorer_css, nonce);

    out.push_str("    <link rel=\"shortcut icon\" href=\"");
    write_escaped_html(&mut out, options.assets.favicon.url.as_str());
    out.push_str("\" />\n");

    out.push_str("</head>\n\n<body>\n\n");
    out.push_str("<div id=\"graphiql\">\n");
    out.push_str("    <div id=\"graphiql-loading\">Loading…</div>\n");
    out.push_str("</div>\n\n");

    write_script_tag(&mut out, "", &options.assets.graphiql_js, nonce);
    write_script_tag(&mut out, "", &options.assets.plugin_explorer_js, nonce);

    out.push_str("<script");
    write_nonce_attr(&mut out, nonce);
    out.push_str(">\n");
    out.push_str("    const fetcher = GraphiQL.createFetcher({\n");
    out.push_str("        url: ");
    write_js_string(&mut out, options.endpoint.as_str());
    out.push_str(",\n");
    out.push_str("        subscriptionUrl: ");
    write_js_string(
        &mut out,
        options
            .subscription_endpoint
            .as_ref()
            .map_or("", SubscriptionUrl::as_str),
    );
    out.push_str(",\n");

    if !options.headers.is_empty() || options.csrf_token.is_some() {
        out.push_str("        headers: {\n");
        for (name, value) in &options.headers {
            if options.csrf_token.is_some() && name.eq_ignore_ascii_case(&options.csrf_header_name) {
                continue;
            }
            out.push_str("            ");
            write_js_string(&mut out, name);
            out.push_str(": ");
            write_js_string(&mut out, value);
            out.push_str(",\n");
        }
        if options.csrf_token.is_some() {
            out.push_str("            ");
            write_js_string(&mut out, &options.csrf_header_name);
            out.push_str(": document.querySelector('meta[name=\"csrf-token\"]')?.content ?? '',\n");
        }
        out.push_str("        },\n");
    }

    out.push_str(
        "    });\n\
        \x20   const explorer = GraphiQLPluginExplorer.explorerPlugin();\n\
        \n\
        \x20   function GraphiQLWithExplorer() {\n\
        \x20       return React.createElement(GraphiQL, {\n\
        \x20           fetcher,\n\
        \x20           plugins: [\n\
        \x20               explorer,\n\
        \x20           ],\n\
        \x20       });\n\
        \x20   }\n\
        \n\
        \x20   ReactDOM.render(\n\
        \x20       React.createElement(GraphiQLWithExplorer),\n\
        \x20       document.getElementById('graphiql'),\n\
        \x20   );\n\
        </script>\n\n\
        </body>\n\
        </html>\n",
    );

    out
}

fn write_nonce_attr(out: &mut String, nonce: Option<&str>) {
    if let Some(nonce) = nonce {
        out.push_str(" nonce=\"");
        write_escaped_html(out, nonce);
        out.push('"');
    }
}

fn write_sri_and_cors(out: &mut String, asset: &Asset) {
    if let Some(integrity) = &asset.integrity {
        out.push_str(" integrity=\"");
        write_escaped_html(out, integrity.as_str());
        out.push('"');
    }
    if let Some(crossorigin) = asset.crossorigin {
        out.push_str(" crossorigin=\"");
        out.push_str(crossorigin.as_str());
        out.push('"');
    }
}

fn write_script_tag(out: &mut String, indent: &str, asset: &Asset, nonce: Option<&str>) {
    out.push_str(indent);
    out.push_str("<script src=\"");
    write_escaped_html(out, asset.url.as_str());
    out.push('"');
    write_sri_and_cors(out, asset);
    write_nonce_attr(out, nonce);
    out.push_str("></script>\n");
}

fn write_stylesheet_tag(out: &mut String, indent: &str, asset: &Asset, nonce: Option<&str>) {
    out.push_str(indent);
    out.push_str("<link rel=\"stylesheet\" href=\"");
    write_escaped_html(out, asset.url.as_str());
    out.push('"');
    write_sri_and_cors(out, asset);
    write_nonce_attr(out, nonce);
    out.push_str(" />\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AssetUrl, CrossOrigin, SriAlgorithm, SriHash};

    #[test]
    fn renders_default_page_with_sri_and_crossorigin() {
        let html = render_html(&PageOptions::new());
        assert!(html.starts_with("<!DOCTYPE html>\n<html lang=\"en\">"));
        assert!(html.contains("<title>GraphiQL</title>"));
        assert!(html.contains("integrity=\"sha384-DGyLxAyjq0f9SPpVevD6IgztCFlnMF6oW/XQGmfe+IsZ8TqEiDrcHkMLKI6fiB/Z\" crossorigin=\"anonymous\""));
        assert!(html.contains("url: \"/graphql\","));
        assert!(html.contains("subscriptionUrl: \"\","));
        assert!(html.contains("GraphiQLPluginExplorer.explorerPlugin()"));
        assert!(html.contains("ReactDOM.render("));
        assert!(!html.contains("nonce="));
    }

    #[test]
    fn renders_csp_nonce_on_all_styles_stylesheets_and_scripts() {
        let nonce = CspNonce::parse("rAnDoM123+/=").unwrap();
        let html = render_html(&PageOptions::new().csp_nonce(Some(nonce)));
        // 1 inline <style>, 2 stylesheet <link>, 4 external <script>, 1 inline <script> = 8 nonces
        assert_eq!(html.matches(r#"nonce="rAnDoM123+/=""#).count(), 8);
    }

    #[test]
    fn escapes_title_endpoints_headers_and_csrf_without_script_breakout() {
        let options = PageOptions::new()
            .endpoint(EndpointUrl::parse("/graphql?a='&b=</script>\\").unwrap())
            .subscription_endpoint(Some(
                SubscriptionUrl::parse("wss://example.com/ws?q=\"</script>").unwrap(),
            ))
            .title("<script>alert('xss')</script> & \"GraphiQL\"")
            .header("X-Custom", "a</script>\"'\\b")
            .unwrap()
            .csrf_token("tok\"en<>'&")
            .unwrap();

        let html = render_html(&options);
        assert!(html.contains(
            "<title>&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt; &amp; &quot;GraphiQL&quot;</title>"
        ));
        assert!(html.contains(r#"<meta name="csrf-token" content="tok&quot;en&lt;&gt;&#39;&amp;" />"#));
        // Only the 4 external script tags + 1 inline script tag close with </script>.
        assert_eq!(html.matches("</script>").count(), 5);
        assert!(html.contains(r#"url: "/graphql?a=\u0027\u0026b=\u003c/script\u003e\\","#));
        assert!(html.contains(r#""X-Custom": "a\u003c/script\u003e\"\u0027\\b","#));
        assert!(html.contains(
            r#""X-CSRF-TOKEN": document.querySelector('meta[name="csrf-token"]')?.content ?? '',"#
        ));
    }

    #[test]
    fn debug_redacts_header_values_and_csrf_tokens() {
        let options = PageOptions::new()
            .header("Authorization", "Bearer top-secret-token")
            .unwrap()
            .csrf_token("csrf-secret-value")
            .unwrap()
            .csp_nonce(Some(CspNonce::parse("nonce-secret-123").unwrap()));

        let dbg = format!("{options:?}");
        assert!(!dbg.contains("top-secret-token"));
        assert!(!dbg.contains("csrf-secret-value"));
        assert!(!dbg.contains("nonce-secret-123"));
        assert!(dbg.contains("Authorization"));
    }

    #[test]
    fn custom_asset_integrity_and_crossorigin_render() {
        let mut assets = Assets::cdn();
        let hash = SriHash::compute(SriAlgorithm::Sha256, b"custom");
        assets.graphiql_js = Asset::with_integrity(
            AssetUrl::parse("https://cdn.example.com/graphiql.js").unwrap(),
            hash.clone(),
        )
        .crossorigin(CrossOrigin::UseCredentials);

        let html = render_html(&PageOptions::new().assets(assets));
        assert!(html.contains(&format!(
            r#"<script src="https://cdn.example.com/graphiql.js" integrity="{hash}" crossorigin="use-credentials"></script>"#
        )));
    }
}
