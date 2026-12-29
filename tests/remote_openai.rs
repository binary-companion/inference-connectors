//! OpenAi adapter: the shared conformance shape plus the per-adapter suite, all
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
use remote_support::OpenAi;

full_suite!(OpenAi);

fn completed(output: serde_json::Value) -> DecisionOutcome {
    let body = serde_json::json!({"status": "completed", "output": output});
    remote_support::outcome::<OpenAi>(
        &support::request(),
        remote_support::Reply::ok(body.to_string()),
    )
}

#[test]
fn validate_every_message_even_beside_a_valid_choice() {
    use remote_support::{chosen, failed};
    use serde_json::json;

    let text = json!({"type": "output_text", "text": r#"{"choice":"red"}"#});
    let valid = json!({"type": "message", "content": [text]});
    assert_eq!(
        completed(json!([{"type": "reasoning"}, valid])),
        chosen("red")
    );
    for sibling in [
        json!({"type": "message"}),
        json!({"type": "message", "content": null}),
        json!({"type": "message", "content": []}),
        json!({"type": "message", "content": "invalid"}),
        valid.clone(),
    ] {
        assert_eq!(
            completed(json!([sibling, valid])),
            failed(FailureReason::InvalidOutput),
            "{sibling}"
        );
    }
    assert_eq!(
        completed(json!([{"type": "message", "content": [text, text]}])),
        failed(FailureReason::InvalidOutput)
    );
}

#[test]
fn refusal_takes_precedence_over_malformed_siblings() {
    use serde_json::json;

    let output = json!([
        {"type": "message", "content": null},
        {"type": "message", "content": [{"type": "refusal", "refusal": "policy"}]}
    ]);
    assert_eq!(
        completed(output),
        remote_support::failed(FailureReason::Refused)
    );
}
