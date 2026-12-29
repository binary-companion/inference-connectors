//! Anthropic adapter: the shared conformance shape plus the per-adapter suite, all
//! against synthetic fixtures and a recording fake transport.
#![cfg(feature = "remote")]
// `tests/support` is shared unchanged; not every helper is used here.
#![allow(dead_code)]
use inference_connectors::*;
#[macro_use]
mod remote_support;
// The contract-test shape from `tests/support`, unchanged: it calls `answer`
// below, which routes each scripted outcome through the adapter and registry.
mod support;
use remote_support::Anthropic;

full_suite!(Anthropic);

/// A completed reply holding `content`, sent through the adapter.
fn completed(content: serde_json::Value) -> DecisionOutcome {
    let body =
        serde_json::json!({"type": "message", "stop_reason": "end_turn", "content": content});
    remote_support::outcome::<Anthropic>(
        &support::request(),
        remote_support::Reply::ok(body.to_string()),
    )
}

#[test]
fn thinking_blocks_before_the_text_are_ignored() {
    use serde_json::json;

    let reply = completed(json!([
        {"type": "thinking", "thinking": "", "signature": "sig"},
        {"type": "redacted_thinking", "data": "opaque"},
        {"type": "thinking", "thinking": r#"{"choice":"green"}"#, "signature": "sig"},
        {"type": "text", "text": r#"{"choice":"red"}"#},
    ]));
    assert_eq!(reply, remote_support::chosen("red"));
}

#[test]
fn only_thinking_blocks_are_ignored() {
    use serde_json::json;

    let thinking = json!({"type": "thinking", "thinking": "", "signature": "sig"});
    let text = json!({"type": "text", "text": r#"{"choice":"red"}"#});
    for content in [
        json!([thinking]),
        json!([thinking, {"type": "tool_use", "id": "t", "name": "n", "input": {}}, text]),
        json!([thinking, text, text]),
    ] {
        assert_eq!(
            completed(content.clone()),
            remote_support::failed(FailureReason::InvalidOutput),
            "{content}"
        );
    }
}

#[test]
fn max_tokens_leaves_room_for_thinking() {
    let (_, sent) = remote_support::run::<Anthropic>(
        &support::request(),
        remote_support::valid::<Anthropic>("red"),
    );
    // Thinking counts toward `max_tokens`, and current models think by default.
    assert!(sent.body()["max_tokens"].as_u64().unwrap() >= 16_000);
}
