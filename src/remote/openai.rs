//! OpenAI Responses API with Structured Outputs (`text.format`).

use super::{evidence_texts, instructions, json, schema, selector};
use crate::{ChoiceId, Choices, DecisionRequest, FailureReason};
use serde_json::{Value, json};

pub(super) fn encode(model: &str, req: &DecisionRequest) -> Value {
    let evidence: Vec<Value> = evidence_texts(req)
        .into_iter()
        .map(|t| json!({ "type": "input_text", "text": t }))
        .collect();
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
    if !doc.is_object() {
        return Err(FailureReason::InvalidOutput);
    }
    if json::present(doc, "error") {
        return Err(FailureReason::ProviderError);
    }
    let items: &[Value] = json::get(doc, "output")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice);
    let parts = |item: &Value| -> Vec<Value> {
        json::get(item, "content")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let type_of = |v: &Value| {
        json::get(v, "type")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };

    // A refusal wins over everything else, including a valid-looking choice.
    let refused = items.iter().any(|item| {
        type_of(item).as_deref() == Some("refusal")
            || parts(item)
                .iter()
                .any(|p| type_of(p).as_deref() == Some("refusal"))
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

    let mut texts = Vec::new();
    for item in items {
        match type_of(item).as_deref() {
            Some("reasoning") => {}
            Some("message") => {
                // Missing, null, non-array and empty content all arrive empty.
                let content = parts(item);
                if content.is_empty() {
                    return Err(FailureReason::InvalidOutput);
                }
                for part in content {
                    match (type_of(&part).as_deref(), json::get(&part, "text")) {
                        (Some("output_text"), Some(Value::String(t))) => texts.push(t.clone()),
                        _ => return Err(FailureReason::InvalidOutput),
                    }
                }
            }
            _ => return Err(FailureReason::InvalidOutput),
        }
    }
    match texts.as_slice() {
        [text] => selector(text, allowed),
        _ => Err(FailureReason::InvalidOutput),
    }
}
