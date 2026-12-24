//! Jev / TypeSafe System One: a native `choice` question, not a chat model.

use super::{json, select};
use crate::{Choices, DecisionRequest, FailureReason};
use serde_json::{Value, json};

/// The question key. It is a fixed correlation label, never the decision ID.
const QUESTION: &str = "decision";

pub(super) fn encode(model: &str, req: &DecisionRequest) -> Value {
    let criteria: serde_json::Map<String, Value> = req
        .choices
        .items()
        .iter()
        .map(|c| (c.id.0.clone(), Value::String(c.description.clone())))
        .collect();
    let evidence: Vec<&str> = req.evidence.iter().map(|e| e.0.as_str()).collect();
    json!({
        "model": model,
        "state": { "evidence": evidence },
        "questions": {
            QUESTION: {
                "type": "choice",
                "instructions": req.question,
                "criteria": criteria,
            }
        },
    })
}

pub(super) fn decode(doc: &Value, allowed: &Choices) -> Result<crate::ChoiceId, FailureReason> {
    if !doc.is_object() {
        return Err(FailureReason::InvalidOutput);
    }
    if json::present(doc, "error") {
        return Err(FailureReason::ProviderError);
    }
    let answer = json::get(doc, "answers")
        .and_then(|a| json::get(a, QUESTION))
        .ok_or(FailureReason::InvalidOutput)?;
    // Jev documents no refusal marker. A refusal field on the envelope or the
    // answer is rejected defensively so it can never accompany a choice.
    if json::present(doc, "refusal") || json::present(answer, "refusal") {
        return Err(FailureReason::Refused);
    }
    if json::get(answer, "type").and_then(Value::as_str) != Some("choice") {
        return Err(FailureReason::InvalidOutput);
    }
    // `confidence` and `probabilities` are deliberately never read.
    select(json::get(answer, "choice"), allowed)
}
