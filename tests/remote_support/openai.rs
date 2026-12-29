use super::{OpenAi, Reply, chosen, failed, outcome};
use crate::support::request;
use inference_connectors::{DecisionOutcome, FailureReason};
use serde_json::{Value, json};

fn completed(output: Value) -> DecisionOutcome {
    let body = json!({"status": "completed", "output": output});
    outcome::<OpenAi>(&request(), Reply::ok(body.to_string()))
}

#[test]
fn validate_every_message_even_beside_a_valid_choice() {
    let text = json!({"type": "output_text", "text": r#"{"choice":"red"}"#});
    let valid = json!({"type": "message", "content": [text]});
    assert_eq!(
        completed(json!([{"type": "reasoning"}, valid])),
        chosen("red")
    );
    for sibling in [
        json!({"type": "message"}),
        json!({"type": "message", "content": null}),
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
fn empty_message_content_is_invalid() {
    let text = json!({"type": "output_text", "text": r#"{"choice":"red"}"#});
    let valid = json!({"type": "message", "content": [text]});
    let empty = json!({"type": "message", "content": []});
    assert_eq!(
        completed(json!([empty.clone()])),
        failed(FailureReason::InvalidOutput)
    );
    assert_eq!(
        completed(json!([empty.clone(), valid.clone()])),
        failed(FailureReason::InvalidOutput)
    );
    assert_eq!(
        completed(json!([valid, empty])),
        failed(FailureReason::InvalidOutput)
    );
}

#[test]
fn refusal_takes_precedence_over_malformed_siblings() {
    let output = json!([
        {"type": "message", "content": null},
        {"type": "message", "content": [{"type": "refusal", "refusal": "policy"}]}
    ]);
    assert_eq!(completed(output), failed(FailureReason::Refused));
}
