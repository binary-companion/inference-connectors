use super::{Anthropic, Reply, chosen, failed, outcome, run, valid};
use crate::support::request;
use inference_connectors::{DecisionOutcome, FailureReason};
use serde_json::{Value, json};

/// A completed reply holding `content`, sent through the adapter.
fn completed(content: Value) -> DecisionOutcome {
    let body = json!({"type": "message", "stop_reason": "end_turn", "content": content});
    outcome::<Anthropic>(&request(), Reply::ok(body.to_string()))
}

#[test]
fn thinking_blocks_before_the_text_are_ignored() {
    let reply = completed(json!([
        {"type": "thinking", "thinking": "", "signature": "sig"},
        {"type": "redacted_thinking", "data": "opaque"},
        {"type": "thinking", "thinking": r#"{"choice":"green"}"#, "signature": "sig"},
        {"type": "text", "text": r#"{"choice":"red"}"#},
    ]));
    assert_eq!(reply, chosen("red"));
}

#[test]
fn only_thinking_blocks_are_ignored() {
    let thinking = json!({"type": "thinking", "thinking": "", "signature": "sig"});
    let text = json!({"type": "text", "text": r#"{"choice":"red"}"#});
    for content in [
        json!([thinking]),
        json!([thinking, {"type": "tool_use", "id": "t", "name": "n", "input": {}}, text]),
        json!([thinking, text, text]),
    ] {
        assert_eq!(
            completed(content.clone()),
            failed(FailureReason::InvalidOutput),
            "{content}"
        );
    }
}

#[test]
fn max_tokens_leaves_room_for_thinking() {
    let (_, sent) = run::<Anthropic>(&request(), valid::<Anthropic>("red"));
    // Thinking counts toward `max_tokens`, and current models think by default.
    assert!(sent.body()["max_tokens"].as_u64().unwrap() >= 16_000);
}
