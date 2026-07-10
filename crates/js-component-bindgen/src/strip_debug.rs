//! Post-render removal of `_debugLog(...)` call statements from generated JS.
//!
//! The debug scaffolding is emitted inline throughout the intrinsics and the
//! per-trampoline bindings, guarded by a runtime `JCO_DEBUG` env check that a
//! minifier cannot prove false — so the argument payloads (large string and
//! object literals, easily half the unminified output) survive any
//! minification. Stripping the rendered output is the one place that catches
//! every emission without threading a flag through ~140 template strings.
//!
//! The scanner is string- and comment-aware (single/double quotes, template
//! literals with nested `${}` code, line/block comments), so quotes or a
//! `_debugLog(` inside a retained literal can never derail the pass. A call's
//! trailing `;` and its own line break are consumed with it; everything else
//! is copied through byte-for-byte. Calls are only recognized in statement-ish
//! positions (not after `.`), and the intrinsic's own `const _debugLog = …`
//! definition is left in place — it is a few lines and other intrinsics
//! register it as a dependency.

/// Remove every `<fn_name>(…)` call (plus trailing `;` and line break) from
/// JS source `src`.
pub(crate) fn strip_debug_calls(src: &str, fn_name: &str) -> String {
    let bytes = src.as_bytes();
    let needle = fn_name.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut copy_from = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' | b'"' => i = skip_string(bytes, i),
            b'`' => i = skip_template(bytes, i),
            b'/' if bytes.get(i + 1) == Some(&b'/') => i = skip_line_comment(bytes, i),
            b'/' if bytes.get(i + 1) == Some(&b'*') => i = skip_block_comment(bytes, i),
            _ if bytes[i..].starts_with(needle)
                && (i == 0 || (!is_ident_char(bytes[i - 1]) && bytes[i - 1] != b'.')) =>
            {
                // Only a CALL — `_debugLog(` (whitespace tolerated) — never the
                // `const _debugLog = …` definition or a longer identifier.
                let mut j = i + needle.len();
                while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                    j += 1;
                }
                if bytes.get(j) == Some(&b'(') {
                    out.push_str(&src[copy_from..i]);
                    i = skip_call_tail(bytes, j);
                    copy_from = i;
                } else {
                    i += needle.len();
                }
            }
            _ => i += 1,
        }
    }
    out.push_str(&src[copy_from..]);
    out
}

fn is_ident_char(b: u8) -> bool {
    b == b'_' || b == b'$' || b.is_ascii_alphanumeric()
}

/// From an opening quote, to just past the closing quote.
fn skip_string(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b if b == quote => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// From an opening backtick, to just past the closing backtick; `${…}` spans
/// are consumed as nested code.
fn skip_template(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'`' => return i + 1,
            b'$' if bytes.get(i + 1) == Some(&b'{') => i = skip_braced_code(bytes, i + 1),
            _ => i += 1,
        }
    }
    bytes.len()
}

/// From an opening `{`, to just past the matching `}` (string/template/
/// comment-aware).
fn skip_braced_code(bytes: &[u8], open: usize) -> usize {
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return i;
                }
            }
            b'\'' | b'"' => i = skip_string(bytes, i),
            b'`' => i = skip_template(bytes, i),
            b'/' if bytes.get(i + 1) == Some(&b'/') => i = skip_line_comment(bytes, i),
            b'/' if bytes.get(i + 1) == Some(&b'*') => i = skip_block_comment(bytes, i),
            _ => i += 1,
        }
    }
    bytes.len()
}

fn skip_line_comment(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 2;
    while i < bytes.len() && bytes[i] != b'\n' {
        i += 1;
    }
    i
}

fn skip_block_comment(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 2;
    while i + 1 < bytes.len() {
        if bytes[i] == b'*' && bytes[i + 1] == b'/' {
            return i + 2;
        }
        i += 1;
    }
    bytes.len()
}

/// From the call's opening `(`, to just past the balanced `)`, an optional
/// `;`, and at most one following line break.
fn skip_call_tail(bytes: &[u8], open_paren: usize) -> usize {
    let mut depth = 0usize;
    let mut i = open_paren;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => {
                depth += 1;
                i += 1;
            }
            b')' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    break;
                }
            }
            b'\'' | b'"' => i = skip_string(bytes, i),
            b'`' => i = skip_template(bytes, i),
            b'/' if bytes.get(i + 1) == Some(&b'/') => i = skip_line_comment(bytes, i),
            b'/' if bytes.get(i + 1) == Some(&b'*') => i = skip_block_comment(bytes, i),
            _ => i += 1,
        }
    }
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    if bytes.get(i) == Some(&b';') {
        i += 1;
    }
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    if bytes.get(i) == Some(&b'\r') {
        i += 1;
    }
    if bytes.get(i) == Some(&b'\n') {
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(src: &str) -> String {
        strip_debug_calls(src, "_debugLog")
    }

    #[test]
    fn strips_simple_statement() {
        assert_eq!(
            strip("a();\n_debugLog('x');\nb();\n"),
            "a();\nb();\n"
        );
    }

    #[test]
    fn strips_multiline_object_args() {
        let src = "a();\n_debugLog('enter', {\n  value: v,\n  t: typeof v,\n});\nb();\n";
        assert_eq!(strip(src), "a();\nb();\n");
    }

    #[test]
    fn strips_args_with_parens_inside_strings() {
        let src = "_debugLog('[lift()] args (sync, @ enter)', { ctx });\nrest();\n";
        assert_eq!(strip(src), "rest();\n");
    }

    #[test]
    fn strips_template_literal_args_with_interpolation() {
        let src = "_debugLog(`ran out of range storageLen = [${ctx.storageLen}]`);\nrest();\n";
        assert_eq!(strip(src), "rest();\n");
    }

    #[test]
    fn template_interpolation_with_nested_string_and_paren() {
        let src = "_debugLog(`x ${fn('a)b')} y`);\nrest();\n";
        assert_eq!(strip(src), "rest();\n");
    }

    #[test]
    fn keeps_definition() {
        let src = "const _debugLog = (...args) => {\n  if (!x) { return; }\n  console.debug(...args);\n};\n";
        assert_eq!(strip(src), src);
    }

    #[test]
    fn keeps_name_inside_retained_string() {
        let src = "const s = 'call _debugLog(x) later';\n";
        assert_eq!(strip(src), src);
    }

    #[test]
    fn keeps_name_inside_comment() {
        let src = "// _debugLog('woo')\n/* _debugLog('woo') */\nrest();\n";
        assert_eq!(strip(src), src);
    }

    #[test]
    fn keeps_longer_identifiers_and_member_calls() {
        let src = "_debugLogger('x');\nobj._debugLog('x');\n";
        assert_eq!(strip(src), src);
    }

    #[test]
    fn strips_expression_without_semicolon() {
        assert_eq!(strip("_debugLog('x')\nrest();\n"), "rest();\n");
    }

    #[test]
    fn preserves_utf8_passthrough() {
        let src = "const s = 'héllo — ✅';\n_debugLog('gone');\nrest();\n";
        assert_eq!(strip(src), "const s = 'héllo — ✅';\nrest();\n");
    }
}
