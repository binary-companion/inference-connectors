//! Generated tests for malformed replies and strict JSON handling.
use super::*;
use crate::support::request;
use inference_connectors::{DecisionOutcome, FailureReason};
use proptest::prelude::*;
use serde_json::{Value, json};
use std::fmt::Write as _;

fn invalid() -> DecisionOutcome {
    failed(FailureReason::InvalidOutput)
}

fn assert_invalid<P: Proto>(reply: Reply, context: &str) {
    assert_eq!(
        outcome::<P>(&request(), reply),
        invalid(),
        "{}: {context}",
        P::NAME
    );
}

fn assert_chosen_red<P: Proto>(reply: Reply, context: &str) {
    assert_eq!(
        outcome::<P>(&request(), reply),
        chosen("red"),
        "{}: {context}",
        P::NAME
    );
}

/// Build a valid reply body with extra raw fields inserted at the top level.
fn with_top_level_fields<P: Proto>(fields: &str) -> Reply {
    let body = valid::<P>("red").body;
    assert_eq!(body.first(), Some(&b'{'));
    let mut raw = Vec::with_capacity(body.len() + fields.len());
    raw.push(b'{');
    raw.extend_from_slice(fields.as_bytes());
    raw.extend_from_slice(&body[1..]);
    Reply::ok(raw)
}

fn key_strategy() -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop_oneof![
            Just('a'),
            Just('b'),
            Just('c'),
            Just('q'),
            Just('_'),
            Just('-'),
            Just(' '),
            Just('"'),
            Just('\\'),
            Just('\n'),
            Just('é'),
        ],
        1..5,
    )
    .prop_map(|chars| chars.into_iter().collect())
}

/// Write the same string using a `\u00xx` escape for every character.
fn escaped_json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        write!(&mut out, "\\u{:04x}", c as u32).unwrap();
    }
    out.push('"');
    out
}

fn unusual_part() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(json!(null)),
        any::<i64>().prop_map(|n| json!(n)),
        any::<bool>().prop_map(|b| json!(b)),
        "[a-z -]{1,12}".prop_map(|s| json!(format!("not json {s}"))),
        Just(json!([])),
        Just(json!({})),
        Just(json!({"type": "input_text", "text": "not json"})),
        Just(json!({"type": "output_text"})),
        Just(json!({"type": "output_text", "text": 7})),
        Just(json!({"type": "output_text", "text": "not json"})),
        Just(json!({"type": "unknown", "text": "not json"})),
    ]
}

fn unusual_content() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(json!({"type": "message"})),
        Just(json!({"type": "message", "content": null})),
        any::<i64>().prop_map(|n| json!({"type": "message", "content": n})),
        "[a-z -]{1,12}".prop_map(|s| json!({"type": "message", "content": s})),
        Just(json!({"type": "message", "content": {}})),
        Just(json!({"type": "message", "content": []})),
        prop::collection::vec(unusual_part(), 1..5)
            .prop_map(|parts| json!({"type": "message", "content": parts})),
    ]
}

proptest! {
    #[test]
    fn generated_malformed_response_bodies_are_rejected(
        cut_percent in 0u8..100,
        junk in "[A-Za-z0-9]{1,8}",
        bytes in prop::collection::vec(any::<u8>(), 0..128),
    ) {
        fn check<P: Proto>(cut_percent: u8, junk: &str, bytes: &[u8]) {
            let good = valid::<P>("red").body;
            let cut = good.len() * cut_percent as usize / 100;
            assert_invalid::<P>(Reply::ok(good[..cut].to_vec()), "truncated");

            let mut trailing = good.clone();
            trailing.extend_from_slice(junk.as_bytes());
            assert_invalid::<P>(Reply::ok(trailing), "trailing data");

            let mut leading = junk.as_bytes().to_vec();
            leading.extend_from_slice(&good);
            assert_invalid::<P>(Reply::ok(leading), "leading junk");

            let mut invalid_utf8 = vec![0xff];
            invalid_utf8.extend_from_slice(bytes);
            assert_invalid::<P>(Reply::ok(invalid_utf8), "invalid UTF-8");
        }

        check::<Jev>(cut_percent, &junk, &bytes);
        check::<OpenAi>(cut_percent, &junk, &bytes);
        check::<Anthropic>(cut_percent, &junk, &bytes);
    }

    #[test]
    fn generated_duplicate_keys_are_rejected(key in key_strategy()) {
        let quoted = serde_json::to_string(&key).unwrap();
        let fields = format!(r#"{quoted}:true,{quoted}:false"#);
        assert_invalid::<Jev>(Jev::wrap(&fields, "r"), "selector duplicate");
        assert_invalid::<OpenAi>(OpenAi::wrap(&fields, "r"), "selector duplicate");
        assert_invalid::<Anthropic>(Anthropic::wrap(&fields, "r"), "selector duplicate");

        let top = format!(r#"{quoted}:1,{quoted}:2,"#);
        assert_invalid::<Jev>(with_top_level_fields::<Jev>(&top), "top-level duplicate");
        assert_invalid::<OpenAi>(
            with_top_level_fields::<OpenAi>(&top),
            "top-level duplicate",
        );
        assert_invalid::<Anthropic>(
            with_top_level_fields::<Anthropic>(&top),
            "top-level duplicate",
        );

        let nested = format!(r#""generated_probe":{{{quoted}:1,{quoted}:2}},"#);
        assert_invalid::<Jev>(with_top_level_fields::<Jev>(&nested), "nested duplicate");
        assert_invalid::<OpenAi>(
            with_top_level_fields::<OpenAi>(&nested),
            "nested duplicate",
        );
        assert_invalid::<Anthropic>(
            with_top_level_fields::<Anthropic>(&nested),
            "nested duplicate",
        );
    }

    #[test]
    fn generated_escaped_keys_compare_by_value(
        key in key_strategy(),
        other in key_strategy(),
    ) {
        prop_assume!(key != other);
        let literal = serde_json::to_string(&key).unwrap();
        let escaped = escaped_json_string(&key);
        let escaped_other = escaped_json_string(&other);
        prop_assume!(literal != escaped);

        let fields = format!(r#"{literal}:true,{escaped}:false"#);
        assert_invalid::<Jev>(Jev::wrap(&fields, "r"), "selector escaped duplicate");
        assert_invalid::<OpenAi>(
            OpenAi::wrap(&fields, "r"),
            "selector escaped duplicate",
        );
        assert_invalid::<Anthropic>(
            Anthropic::wrap(&fields, "r"),
            "selector escaped duplicate",
        );

        let nested_duplicate = format!(r#""generated_probe":{{{literal}:1,{escaped}:2}},"#);
        assert_invalid::<Jev>(
            with_top_level_fields::<Jev>(&nested_duplicate),
            "nested escaped duplicate",
        );
        assert_invalid::<OpenAi>(
            with_top_level_fields::<OpenAi>(&nested_duplicate),
            "nested escaped duplicate",
        );
        assert_invalid::<Anthropic>(
            with_top_level_fields::<Anthropic>(&nested_duplicate),
            "nested escaped duplicate",
        );

        let unique_nested = format!(r#""generated_probe":{{{literal}:1,{escaped_other}:2}},"#);
        assert_chosen_red::<Jev>(
            with_top_level_fields::<Jev>(&unique_nested),
            "nested distinct escaped keys",
        );
        assert_chosen_red::<OpenAi>(
            with_top_level_fields::<OpenAi>(&unique_nested),
            "nested distinct escaped keys",
        );
        assert_chosen_red::<Anthropic>(
            with_top_level_fields::<Anthropic>(&unique_nested),
            "nested distinct escaped keys",
        );
    }

    #[test]
    fn generated_unusual_openai_content_items_are_rejected(item in unusual_content()) {
        let text = json!({"type": "output_text", "text": r#"{"choice":"red"}"#});
        let valid = json!({"type": "message", "content": [text]});
        for output in [
            json!([item.clone()]),
            json!([item.clone(), valid.clone()]),
            json!([valid, item]),
        ] {
            let body = json!({"status": "completed", "output": output});
            assert_invalid::<OpenAi>(Reply::ok(body.to_string()), "unusual content");
        }
    }
}
