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
    let items: &[Value] = json::array(doc, "output").unwrap_or(&[]);
    fn parts(item: &Value) -> Option<&[Value]> {
        json::array(item, "content")
    }
    fn type_of(v: &Value) -> Option<&str> {
        json::text(v, "type")
    }

    // A refusal wins over everything else, including a valid-looking choice.
    let refused = items.iter().any(|item| {
        type_of(item) == Some("refusal")
            || parts(item)
                .is_some_and(|content| content.iter().any(|p| type_of(p) == Some("refusal")))
    });
    if refused {
        return Err(FailureReason::Refused);
    }
    match json::text(doc, "status") {
        Some("completed") => {}
        Some("failed") => return Err(FailureReason::ProviderError),
        Some("incomplete") => {
            let reason = json::get(doc, "incomplete_details").and_then(|d| json::text(d, "reason"));
            return Err(if reason == Some("content_filter") {
                FailureReason::Refused
            } else {
                FailureReason::InvalidOutput
            });
        }
        _ => return Err(FailureReason::InvalidOutput),
    }

    let mut output = None;
    for item in items {
        match type_of(item) {
            Some("reasoning") => {}
            Some("message") => match parts(item) {
                // Empty content is invalid, and only one message may carry the one part.
                Some([part]) if output.is_none() => output = Some(part),
                _ => return Err(FailureReason::InvalidOutput),
            },
            _ => return Err(FailureReason::InvalidOutput),
        }
    }
    let block = output.ok_or(FailureReason::InvalidOutput)?;
    selector(block, "output_text", allowed)
}
