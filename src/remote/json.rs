//! Strict JSON reading shared by the codecs. `serde_json` stays private to
//! this module tree.

use serde_json::Value;
use std::collections::HashSet;

/// Parses `bytes` as one JSON document, rejecting syntax errors, trailing
/// data and any object with a repeated key (which `serde_json` would resolve
/// silently to the last value).
pub(super) fn parse(bytes: &[u8]) -> Option<Value> {
    let v = serde_json::from_slice(bytes).ok()?;
    (!has_duplicate_keys(bytes)).then_some(v)
}

/// Scans syntactically valid JSON for repeated object keys. Keys are compared
/// after unescaping, so `"a"` and `"\u0061"` collide.
fn has_duplicate_keys(b: &[u8]) -> bool {
    // One entry per open container: `Some(keys)` for an object, `None` for an array.
    let mut stack: Vec<Option<HashSet<String>>> = Vec::new();
    let mut prev = 0u8;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match c {
            b'{' => stack.push(Some(HashSet::new())),
            b'[' => stack.push(None),
            b'}' | b']' => {
                stack.pop();
            }
            b'"' => {
                let start = i;
                i += 1;
                while b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                let is_key = matches!(prev, b'{' | b',') && matches!(stack.last(), Some(Some(_)));
                if is_key {
                    let Ok(key) = serde_json::from_slice::<String>(&b[start..=i]) else {
                        return true;
                    };
                    if let Some(Some(keys)) = stack.last_mut() {
                        if !keys.insert(key) {
                            return true;
                        }
                    }
                }
                prev = b'"';
                i += 1;
                continue;
            }
            _ => {}
        }
        if !c.is_ascii_whitespace() {
            prev = c;
        }
        i += 1;
    }
    false
}

/// `value[key]` as an object member, if `value` is an object.
pub(super) fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object()?.get(key)
}

/// `value[key]` as a string, if `value` is an object and the member is a string.
pub(super) fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    get(v, key).and_then(Value::as_str)
}

/// `value[key]` as an array slice, if `value` is an object and the member is an array.
pub(super) fn array<'a>(v: &'a Value, key: &str) -> Option<&'a [Value]> {
    get(v, key).and_then(Value::as_array).map(Vec::as_slice)
}

/// True when `key` is present with a value other than `null`.
pub(super) fn present(v: &Value, key: &str) -> bool {
    get(v, key).is_some_and(|x| !x.is_null())
}
