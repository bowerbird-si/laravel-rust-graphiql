//! HTML and inline-JavaScript escaping helpers.
//!
//! Provenance: replaces Blade `{{ ... }}` interpolation from `mll-lab/laravel-graphiql` v4.2.0
//! (MIT) `views/index.blade.php` with context-aware HTML and JavaScript string escaping.

use std::fmt::Write as _;

/// Escapes `input` for safe inclusion in HTML text content and double- or single-quoted attributes.
///
/// Escapes `&`, `<`, `>`, `"`, and `'`.
///
/// ```
/// use laravel_rust_graphiql_core::escape_html;
///
/// assert_eq!(
///     escape_html(r#"<script>"a" & 'b'</script>"#),
///     "&lt;script&gt;&quot;a&quot; &amp; &#39;b&#39;&lt;/script&gt;"
/// );
/// ```
#[must_use]
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    write_escaped_html(&mut out, input);
    out
}

/// Appends HTML-escaped text to `out`.
pub(crate) fn write_escaped_html(out: &mut String, input: &str) {
    let mut last = 0;
    for (idx, byte) in input.bytes().enumerate() {
        let replacement = match byte {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            b'\'' => "&#39;",
            _ => continue,
        };
        if last < idx {
            out.push_str(&input[last..idx]);
        }
        out.push_str(replacement);
        last = idx + 1;
    }
    if last < input.len() {
        out.push_str(&input[last..]);
    }
}

/// Encodes `input` as a double-quoted JavaScript/JSON string literal safe for direct embedding
/// inside an HTML `<script>` element.
///
/// Escapes backslashes, double quotes, ASCII control characters, `<`, `>`, `&`, `'`, and Unicode
/// line/paragraph separators (`U+2028`, `U+2029`) so `</script>`, HTML comment markers (`<!--`,
/// `-->`), quotes, and trailing backslashes can never break out of the script context.
///
/// ```
/// use laravel_rust_graphiql_core::escape_js_string;
///
/// assert_eq!(
///     escape_js_string("/graphql?a='&b=</script>\\"),
///     r#""/graphql?a=\u0027\u0026b=\u003c/script\u003e\\""#
/// );
/// ```
#[must_use]
pub fn escape_js_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    write_js_string(&mut out, input);
    out
}

/// Appends a double-quoted, `<script>`-safe JavaScript/JSON string literal to `out`.
pub(crate) fn write_js_string(out: &mut String, input: &str) {
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\'' => out.push_str("\\u0027"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_escaping_handles_all_five_special_characters() {
        assert_eq!(escape_html("plain text"), "plain text");
        assert_eq!(
            escape_html(r#"<div attr="x" title='y'>&</div>"#),
            "&lt;div attr=&quot;x&quot; title=&#39;y&#39;&gt;&amp;&lt;/div&gt;"
        );
        assert_eq!(escape_html("GraphiQL — café"), "GraphiQL — café");
    }

    #[test]
    fn js_string_escaping_prevents_script_breakout_and_roundtrips_via_json() {
        let tricky = "/graphql?a='&b=</script>\\<!--\n\r\t\x00\u{2028}\u{2029}\"";
        let encoded = escape_js_string(tricky);
        assert!(!encoded.contains("</script>"));
        assert!(!encoded.contains('<'));
        assert!(!encoded.contains('>'));
        assert!(!encoded.contains('&'));
        assert!(!encoded.contains('\''));
        assert!(!encoded.contains('\n'));
        assert!(!encoded.contains('\u{2028}'));
        assert!(!encoded.contains('\u{2029}'));

        let decoded: String = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, tricky);
    }
}
