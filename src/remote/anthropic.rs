//! Anthropic Messages API with Structured Outputs (`output_config.format`).

use super::{evidence_texts, instructions, json, schema, selector};
use crate::{ChoiceId, Choices, DecisionRequest, FailureReason};
use serde_json::{Value, json};

/// The protocol version header. It is protocol data, not a credential.
pub(super) const VERSION: &str = "2023-06-01";

/// Room for thinking. Current models think by default, and thinking counts
/// toward `max_tokens`. It is a ceiling: only tokens used are billed.
const THINKING_ROOM: usize = 16_000;

pub(super) fn encode(model: &str, req: &DecisionRequest) -> Value {
    let evidence: Vec<Value> = evidence_texts(req)
        .into_iter()
        .map(|t| json!({ "type": "text", "text": t }))
        .collect();
    let longest_id = req.choices.items().iter().map(|c| c.id.0.len()).max();
    json!({
        "model": model,
        // A selector token is at most one per byte; the JSON wrapper fits in the room.
        "max_tokens": THINKING_ROOM + longest_id.unwrap_or(0),
        "system": instructions(req),
        "messages": [{ "role": "user", "content": evidence }],
        "output_config": { "format": { "type": "json_schema", "schema": schema(req) } },
    })
}

pub(super) fn decode(doc: &Value, allowed: &Choices) -> Result<ChoiceId, FailureReason> {
    if !doc.is_object() {
        return Err(FailureReason::InvalidOutput);
    }
    if json::get(doc, "type").and_then(Value::as_str) == Some("error")
        || json::present(doc, "error")
    {
        return Err(FailureReason::ProviderError);
    }
    // A refusal stop wins over any content, including a valid-looking choice.
    match json::get(doc, "stop_reason").and_then(Value::as_str) {
        Some("refusal") => return Err(FailureReason::Refused),
        Some("end_turn") => {}
        // `max_tokens` truncation, `pause_turn`, `tool_use`, or absent.
        _ => return Err(FailureReason::InvalidOutput),
    }
    let blocks = json::get(doc, "content")
        .and_then(Value::as_array)
        .ok_or(FailureReason::InvalidOutput)?;
    let mut texts = Vec::new();
    for block in blocks {
        match (
            json::get(block, "type").and_then(Value::as_str),
            json::get(block, "text"),
        ) {
            (Some("text"), Some(Value::String(t))) => texts.push(t.as_str()),
            // Reasoning is never the answer.
            (Some("thinking" | "redacted_thinking"), _) => {}
            _ => return Err(FailureReason::InvalidOutput),
        }
    }
    match texts.as_slice() {
        [text] => selector(text, allowed),
        _ => Err(FailureReason::InvalidOutput),
    }
}
