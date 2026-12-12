//! Validated URL, CSP nonce, language tag, header, and local path types.
//!
//! Provenance: security-hardened port of `GraphiQLController::maybeURL` and `GraphiQLAsset` path
//! helpers from `mll-lab/laravel-graphiql` v4.2.0 (MIT).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use url::Url;

use crate::Error;

const MAX_NONCE_LEN: usize = 512;
const MAX_LANG_LEN: usize = 35;

/// Validated GraphQL HTTP endpoint URL.
///
/// Accepts same-origin relative paths beginning with `/` (excluding protocol-relative `//` or `/\`)
/// and absolute `http://` or `https://` URLs. Rejects unsafe schemes such as `javascript:` or
/// `data:` and ASCII control characters.
///
/// PHP equivalent: `routes.<uri>.endpoint` passed through `GraphiQLController::maybeURL()`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EndpointUrl(String);

impl EndpointUrl {
    /// Validates and constructs an [`EndpointUrl`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidEndpointUrl`] if the URL is empty, has surrounding whitespace or
    /// control characters, is protocol-relative (`//`), or uses a scheme other than `http`/`https`.
    pub fn parse(input: impl Into<String>) -> Result<Self, Error> {
        let value = input.into();
        validate_http_or_relative(&value, &["http", "https"]).map_err(|reason| {
            Error::InvalidEndpointUrl {
                value: value.clone(),
                reason,
            }
        })?;
        Ok(Self(value))
    }

    /// The default GraphQL endpoint (`"/graphql"`).
    ///
    /// PHP equivalent: `config('graphiql.routes./graphiql.endpoint')`.
    #[must_use]
    pub fn default_graphql() -> Self {
        Self("/graphql".to_owned())
    }

    /// The validated endpoint URL string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for EndpointUrl {
    fn default() -> Self {
        Self::default_graphql()
    }
}

impl fmt::Display for EndpointUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for EndpointUrl {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl Serialize for EndpointUrl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for EndpointUrl {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::parse(raw).map_err(serde::de::Error::custom)
    }
}

/// Validated GraphQL subscription endpoint URL.
///
/// Accepts same-origin relative paths beginning with `/` (excluding `//` or `/\`) and absolute
/// `ws://`, `wss://`, `http://`, or `https://` URLs. Rejects unsafe schemes such as `javascript:`
/// or `data:` and ASCII control characters.
///
/// PHP equivalent: `routes.<uri>.subscription-endpoint` / `GRAPHIQL_SUBSCRIPTION_ENDPOINT`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SubscriptionUrl(String);

impl SubscriptionUrl {
    /// Validates and constructs a [`SubscriptionUrl`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidSubscriptionUrl`] if the URL is invalid or uses a disallowed scheme.
    pub fn parse(input: impl Into<String>) -> Result<Self, Error> {
        let value = input.into();
        validate_http_or_relative(&value, &["ws", "wss", "http", "https"]).map_err(|reason| {
            Error::InvalidSubscriptionUrl {
                value: value.clone(),
                reason,
            }
        })?;
        Ok(Self(value))
    }

    /// The validated subscription URL string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SubscriptionUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for SubscriptionUrl {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl Serialize for SubscriptionUrl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for SubscriptionUrl {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::parse(raw).map_err(serde::de::Error::custom)
    }
}

/// Validated URL for a GraphiQL `<script>`, `<link rel="stylesheet">`, or favicon asset.
///
/// Accepts same-origin relative paths beginning with `/` (excluding `//` or `/\`) and absolute
/// `http://` or `https://` URLs. Rejects `javascript:`, `data:`, `vbscript:`, and control bytes.
///
/// PHP equivalent: return values of `GraphiQLAsset::*()` methods.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AssetUrl(String);

impl AssetUrl {
    /// Validates and constructs an [`AssetUrl`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidAssetUrl`] if the URL is invalid or uses a disallowed scheme.
    pub fn parse(input: impl Into<String>) -> Result<Self, Error> {
        let value = input.into();
        validate_http_or_relative(&value, &["http", "https"]).map_err(|reason| Error::InvalidAssetUrl {
            value: value.clone(),
            reason,
        })?;
        Ok(Self(value))
    }

    /// Whether this URL uses `https://` (case-insensitive per RFC 3986).
    #[must_use]
    pub fn is_https(&self) -> bool {
        self.0
            .as_bytes()
            .get(..8)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"https://"))
    }

    /// Whether this URL is an absolute `http://` or `https://` URL.
    #[must_use]
    pub fn is_absolute(&self) -> bool {
        !self.0.starts_with('/')
    }

    /// The validated asset URL string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AssetUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for AssetUrl {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl Serialize for AssetUrl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for AssetUrl {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::parse(raw).map_err(serde::de::Error::custom)
    }
}

/// Validated Content Security Policy nonce applied to `<style>`, `<link rel="stylesheet">`, and
/// `<script>` elements.
///
/// Accepts non-empty ASCII token characters (`[A-Za-z0-9+/=_-]`, up to 512 bytes) matching CSP3
/// base64/base64url/alphanumeric nonces. Redacted in `Debug` output.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct CspNonce(String);

impl CspNonce {
    /// Validates and constructs a [`CspNonce`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidNonce`] if `input` is empty, longer than 512 bytes, or contains
    /// characters outside `[A-Za-z0-9+/=_-]`.
    pub fn parse(input: impl Into<String>) -> Result<Self, Error> {
        let value = input.into();
        if value.is_empty() {
            return Err(Error::InvalidNonce {
                reason: "nonce must not be empty".to_owned(),
            });
        }
        if value.len() > MAX_NONCE_LEN {
            return Err(Error::InvalidNonce {
                reason: format!("nonce exceeds {MAX_NONCE_LEN} bytes"),
            });
        }
        if !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'_' | b'-'))
        {
            return Err(Error::InvalidNonce {
                reason: "nonce may contain only ASCII base64/base64url characters ([A-Za-z0-9+/=_-])"
                    .to_owned(),
            });
        }
        Ok(Self(value))
    }

    /// The validated nonce string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for CspNonce {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CspNonce([redacted])")
    }
}

impl FromStr for CspNonce {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Validates a relative path beneath `public/` (such as `"vendor/graphiql/graphiql.js"`).
///
/// Rejects absolute paths, backslashes, control characters, empty segments, Windows drive prefixes,
/// and `.` or `..` traversal components.
///
/// PHP equivalent: the `$path` parameter of `GraphiQLAsset::publicPath($path)`.
///
/// # Errors
///
/// Returns [`Error::InvalidLocalAssetPath`] when `path` could escape `public/` or is malformed.
pub fn validate_local_asset_path(path: &str) -> Result<&str, Error> {
    let fail = |reason: &str| Error::InvalidLocalAssetPath {
        path: path.to_owned(),
        reason: reason.to_owned(),
    };

    if path.is_empty() {
        return Err(fail("local asset path must not be empty"));
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return Err(fail("local asset path must be relative, without a leading slash"));
    }
    if path.contains('\\') {
        return Err(fail("local asset path must use `/` separators, not `\\`"));
    }
    if path.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(fail("local asset path must not contain control characters"));
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(fail(
                "local asset path must not contain empty, `.`, or `..` segments",
            ));
        }
        if segment.contains(':') {
            return Err(fail("local asset path segments must not contain `:`"));
        }
    }
    Ok(path)
}

/// Validates an HTML `lang` attribute value (e.g. `"en"`, `"en-US"`, `"zh-Hant"`).
pub(crate) fn validate_lang(lang: &str) -> Result<(), Error> {
    if lang.is_empty() || lang.len() > MAX_LANG_LEN {
        return Err(Error::InvalidLang {
            value: lang.to_owned(),
            reason: format!("lang must be 1..={MAX_LANG_LEN} ASCII characters"),
        });
    }
    if !lang.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || lang.starts_with('-')
        || lang.ends_with('-')
        || lang.contains("--")
    {
        return Err(Error::InvalidLang {
            value: lang.to_owned(),
            reason:
                "lang must be a BCP-47 style ASCII tag containing only letters, digits, and single hyphens"
                    .to_owned(),
        });
    }
    Ok(())
}

/// Validates a GraphiQL fetcher HTTP header name (RFC 9110 token).
pub(crate) fn validate_header_name(name: &str) -> Result<(), Error> {
    if name.is_empty() {
        return Err(Error::InvalidHeaderName {
            value: name.to_owned(),
            reason: "header name must not be empty".to_owned(),
        });
    }
    let valid = name.bytes().all(|b| {
        b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'!' | b'#'
                    | b'$'
                    | b'%'
                    | b'&'
                    | b'\''
                    | b'*'
                    | b'+'
                    | b'-'
                    | b'.'
                    | b'^'
                    | b'_'
                    | b'`'
                    | b'|'
                    | b'~'
            )
    });
    if !valid {
        return Err(Error::InvalidHeaderName {
            value: name.to_owned(),
            reason: "header name must contain only valid HTTP token characters".to_owned(),
        });
    }
    Ok(())
}

/// Validates a GraphiQL fetcher HTTP header value (rejects control bytes such as CR/LF/NUL).
pub(crate) fn validate_header_value(name: &str, value: &str) -> Result<(), Error> {
    if value.bytes().any(|b| (b < 0x20 && b != b'\t') || b == 0x7f) {
        return Err(Error::InvalidHeaderValue {
            name: name.to_owned(),
            reason: "header value must not contain CR, LF, NUL, or other ASCII control characters".to_owned(),
        });
    }
    Ok(())
}

/// Validates a CSRF token value embedded in `<meta name="csrf-token">`.
pub(crate) fn validate_csrf_token(token: &str) -> Result<(), Error> {
    if token.is_empty() {
        return Err(Error::InvalidCsrfToken {
            reason: "CSRF token must not be empty".to_owned(),
        });
    }
    if token.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(Error::InvalidCsrfToken {
            reason: "CSRF token must not contain ASCII control characters".to_owned(),
        });
    }
    Ok(())
}

fn validate_http_or_relative(value: &str, allowed_schemes: &[&str]) -> Result<(), String> {
    if value.is_empty() {
        return Err("URL must not be empty".to_owned());
    }
    if value.trim() != value {
        return Err("URL must not have leading or trailing whitespace".to_owned());
    }
    if value.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err("URL must not contain ASCII control characters".to_owned());
    }
    if value.starts_with('/') {
        if value.starts_with("//") || value.starts_with("/\\") {
            return Err("protocol-relative URLs (`//` or `/\\`) are not allowed".to_owned());
        }
        return Ok(());
    }

    let Some((_, after_colon)) = value.split_once(':') else {
        return Err("must be a root-relative path starting with `/` or an absolute URL".to_owned());
    };
    let Some(after_slashes) = after_colon.strip_prefix("//") else {
        return Err("absolute URL must use `://` authority syntax".to_owned());
    };
    if after_slashes.is_empty() || after_slashes.starts_with('/') || after_slashes.starts_with('\\') {
        return Err("absolute URL must include an explicit host after `://`".to_owned());
    }

    let parsed =
        Url::parse(value).map_err(|err| format!("must be a root-relative path or valid URL: {err}"))?;
    let scheme = parsed.scheme();
    if !allowed_schemes.contains(&scheme) {
        return Err(format!(
            "disallowed URL scheme `{scheme}`; allowed schemes are {}",
            allowed_schemes.join(", ")
        ));
    }
    if parsed.host_str().is_none_or(str::is_empty) {
        return Err("absolute URL must include a host".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_url_accepts_relative_and_http_https_and_rejects_unsafe() {
        assert!(EndpointUrl::parse("/graphql").is_ok());
        assert!(EndpointUrl::parse("/api/v1/graphql?foo=bar").is_ok());
        assert!(EndpointUrl::parse("http://localhost:8000/graphql").is_ok());
        assert!(EndpointUrl::parse("https://api.example.com/graphql").is_ok());
        assert!(
            AssetUrl::parse("Https://cdn.example.com/app.js")
                .unwrap()
                .is_https()
        );
        assert!(
            !AssetUrl::parse("http://cdn.example.com/app.js")
                .unwrap()
                .is_https()
        );
        assert!(!AssetUrl::parse("/vendor/graphiql/app.js").unwrap().is_https());
        // Multi-byte UTF-8 straddling byte index 8 must never panic.
        assert!(!AssetUrl::parse("/a:????Ѓpath").unwrap().is_https());

        for bad in [
            "",
            "graphql",
            "//evil.example/graphql",
            "/\\evil.example/graphql",
            "javascript:alert(1)",
            "JAVASCRIPT:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "vbscript:msgbox(1)",
            "ws://example.com/graphql",
            "file:///etc/passwd",
            "/graphql\nX-Injected: 1",
            " /graphql",
            "/graphql ",
        ] {
            assert!(
                EndpointUrl::parse(bad).is_err(),
                "expected endpoint URL to fail: {bad:?}"
            );
        }
    }

    #[test]
    fn subscription_url_accepts_ws_wss_http_https_and_relative() {
        assert!(SubscriptionUrl::parse("/graphql/ws").is_ok());
        assert!(SubscriptionUrl::parse("ws://localhost:8000/graphql").is_ok());
        assert!(SubscriptionUrl::parse("wss://api.example.com/graphql").is_ok());
        assert!(SubscriptionUrl::parse("https://api.example.com/graphql").is_ok());

        for bad in [
            "",
            "//evil.example/ws",
            "javascript:alert(1)",
            "data:text/plain,hi",
            "wss:///missing-host",
        ] {
            assert!(
                SubscriptionUrl::parse(bad).is_err(),
                "expected subscription URL to fail: {bad:?}"
            );
        }
    }

    #[test]
    fn csp_nonce_validates_and_redacts_debug() {
        let nonce = CspNonce::parse("abc123XYZ+/=_-").unwrap();
        assert_eq!(nonce.as_str(), "abc123XYZ+/=_-");
        assert_eq!(format!("{nonce:?}"), "CspNonce([redacted])");

        assert!(CspNonce::parse("").is_err());
        assert!(CspNonce::parse("bad\"nonce").is_err());
        assert!(CspNonce::parse("bad nonce").is_err());
        assert!(CspNonce::parse("bad<script>").is_err());
        assert!(CspNonce::parse("a".repeat(MAX_NONCE_LEN + 1)).is_err());
    }

    #[test]
    fn local_asset_path_blocks_traversal() {
        assert_eq!(
            validate_local_asset_path("vendor/graphiql/graphiql.js").unwrap(),
            "vendor/graphiql/graphiql.js"
        );
        for bad in [
            "",
            "/vendor/graphiql/graphiql.js",
            "../etc/passwd",
            "vendor/../../etc/passwd",
            "vendor/./graphiql.js",
            "vendor//graphiql.js",
            "vendor\\graphiql.js",
            "C:/vendor/graphiql.js",
            "vendor/graphiql\0.js",
        ] {
            assert!(
                validate_local_asset_path(bad).is_err(),
                "expected local path to fail: {bad:?}"
            );
        }
    }
}
