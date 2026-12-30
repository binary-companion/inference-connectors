//! Anthropic Messages API with Structured Outputs (`output_config.format`).

use super::json;
use super::structured::{evidence_texts, instructions, schema, selector};
use crate::{ChoiceId, Choices, DecisionRequest, FailureReason};
use serde_json::{Value, json};

/// The protocol version header. It is protocol data, not a credential.
pub(super) const VERSION: &str = "2023-06-01";

/// Room for thinking. Current models think by default, and thinking counts
/// toward `max_tokens`. It is a ceiling: only tokens used are billed.
const THINKING_ROOM: usize = 16_000;

pub(super) fn encode(model: &str, req: &DecisionRequest) -> Value {
    let evidence = evidence_texts(req, "text");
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
    if json::text(doc, "type") == Some("error") {
        return Err(FailureReason::ProviderError);
    }
    // A refusal stop wins over any content, including a valid-looking choice.
    match json::text(doc, "stop_reason") {
        Some("refusal") => return Err(FailureReason::Refused),
        Some("end_turn") => {}
        // `max_tokens` truncation, `pause_turn`, `tool_use`, or absent.
        _ => return Err(FailureReason::InvalidOutput),
    }
    let blocks = json::array(doc, "content").ok_or(FailureReason::InvalidOutput)?;
    // Reasoning is never the answer.
    let mut answers = blocks.iter().filter(|block| {
        !matches!(
            json::text(block, "type"),
            Some("thinking" | "redacted_thinking")
        )
    });
    match (answers.next(), answers.next()) {
        (Some(block), None) => selector(block, "text", allowed),
        _ => Err(FailureReason::InvalidOutput),
    }
}
