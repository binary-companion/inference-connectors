//! OpenAI Responses API with Structured Outputs (`text.format`).

use super::json;
use super::structured::{evidence_texts, instructions, schema, selector};
use crate::{ChoiceId, Choices, DecisionRequest, FailureReason};
use serde_json::{Value, json};

pub(super) fn encode(model: &str, req: &DecisionRequest) -> Value {
    let evidence = evidence_texts(req, "input_text");
    json!({
        "model": model,
        "instructions": instructions(req),
        "input": [{ "role": "user", "content": evidence }],
        "text": { "format": {
            "type": "json_schema",
            "name": "decision",
            "strict": true,
            "schema": schema(req),
        }},
        "store": false,
    })
}

pub(super) fn decode(doc: &Value, allowed: &Choices) -> Result<ChoiceId, FailureReason> {
    let items: &[Value] = json::get(doc, "output")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice);
    fn parts(item: &Value) -> &[Value] {
        json::get(item, "content")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }
    fn type_of(v: &Value) -> Option<&str> {
        json::get(v, "type").and_then(Value::as_str)
    }

    // A refusal wins over everything else, including a valid-looking choice.
    let refused = items.iter().any(|item| {
        type_of(item) == Some("refusal")
            || parts(item).iter().any(|p| type_of(p) == Some("refusal"))
    });
    if refused {
        return Err(FailureReason::Refused);
    }
    match json::get(doc, "status").and_then(Value::as_str) {
        Some("completed") => {}
        Some("failed") => return Err(FailureReason::ProviderError),
        Some("incomplete") => {
            let reason = json::get(doc, "incomplete_details").and_then(|d| json::get(d, "reason"));
            return Err(
                if reason.and_then(Value::as_str) == Some("content_filter") {
                    FailureReason::Refused
                } else {
                    FailureReason::InvalidOutput
                },
            );
        }
        _ => return Err(FailureReason::InvalidOutput),
    }

    let mut output = None;
    for item in items {
        match type_of(item) {
            Some("reasoning") => {}
            Some("message") => match parts(item) {
                [] => {}
                [part] if output.is_none() => output = Some(part),
                _ => return Err(FailureReason::InvalidOutput),
            },
            _ => return Err(FailureReason::InvalidOutput),
        }
    }
    let block = output.ok_or(FailureReason::InvalidOutput)?;
    selector(block, "output_text", allowed)
}
