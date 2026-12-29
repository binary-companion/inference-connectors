//! Protocol-specific synthetic replies and request inspection.
use super::recording::Reply;
use inference_connectors::remote::*;
use serde_json::{Value, json};
use std::sync::Arc;

/// A protocol's synthetic fixtures. `fields` is the raw inner JSON of the
/// selector (for example `"choice":"red"`); the fixture wraps it in the
/// protocol's reply envelope.
pub trait Proto {
    const NAME: &'static str;
    /// Whether unknown fields next to the selector are a schema violation.
    const STRICT_SELECTOR: bool;
    fn provider(cfg: RemoteConfig, t: Arc<dyn Transport>) -> RemoteProvider;
    fn wrap(fields: &str, resolved_model: &str) -> Reply;
    /// A reply carrying a refusal marker and an otherwise valid `choice`.
    fn refusal_with_choice(choice: &str) -> Reply;
    fn refusal_only() -> Reply;
    /// A truncated or content-filtered stop whose payload still parses to
    /// `choice`. `None` where the protocol has no such marker.
    fn truncated_but_valid(choice: &str) -> Option<Reply>;
    fn provider_error_in_ok_body() -> Reply;
    fn envelope_extras(choice: &str) -> Reply;
    fn instruction_texts(body: &Value) -> Vec<String>;
    fn evidence_texts(body: &Value) -> Vec<String>;
    fn wire_choice_set(body: &Value) -> Vec<String>;
}

pub fn valid<P: Proto>(choice: &str) -> Reply {
    P::wrap(&format!(r#""choice":{}"#, json!(choice)), "resolved-1")
}

// ---------------------------------------------------------------- Jev

pub struct Jev;
impl Proto for Jev {
    const NAME: &'static str = "jev";
    const STRICT_SELECTOR: bool = false;
    fn provider(cfg: RemoteConfig, t: Arc<dyn Transport>) -> RemoteProvider {
        RemoteProvider::jev(cfg, t)
    }
    fn wrap(fields: &str, resolved: &str) -> Reply {
        let sep = if fields.is_empty() { "" } else { "," };
        Reply::ok(format!(
            r#"{{"model":"{resolved}","answers":{{"decision":{{"type":"choice"{sep}{fields},"confidence":0.97,"probabilities":{{"red":0.97,"green":0.02,"blue":0.01}}}}}},"usage":{{"input_tokens":3,"output_tokens":1}}}}"#
        ))
    }
    fn refusal_with_choice(choice: &str) -> Reply {
        Reply::ok(format!(
            r#"{{"model":"jev-1.0","answers":{{"decision":{{"type":"choice","choice":"{choice}","refusal":"policy"}}}}}}"#
        ))
    }
    fn refusal_only() -> Reply {
        Reply::ok(
            r#"{"model":"jev-1.0","answers":{"decision":{"type":"choice","refusal":"policy"}}}"#,
        )
    }
    fn truncated_but_valid(_: &str) -> Option<Reply> {
        None
    }
    fn provider_error_in_ok_body() -> Reply {
        Reply::ok(r#"{"error":{"message":"upstream failed"}}"#)
    }
    fn envelope_extras(choice: &str) -> Reply {
        Reply::ok(format!(
            r#"{{"id":"x","model":"jev-1.0","trace":[1,2],"answers":{{"decision":{{"type":"choice","choice":"{choice}","legend":null}},"other":{{"type":"noul","noul":0.5}}}},"usage":{{}}}}"#
        ))
    }
    fn instruction_texts(body: &Value) -> Vec<String> {
        let q = &body["questions"]["decision"];
        let mut v = vec![q["instructions"].as_str().unwrap().to_string()];
        for (k, d) in q["criteria"].as_object().unwrap() {
            v.push(k.clone());
            v.push(d.as_str().unwrap().to_string());
        }
        v
    }
    fn evidence_texts(body: &Value) -> Vec<String> {
        strings(&body["state"]["evidence"])
    }
    fn wire_choice_set(body: &Value) -> Vec<String> {
        let mut v: Vec<String> = body["questions"]["decision"]["criteria"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        v.sort();
        v
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

fn schema_choices(schema: &Value) -> Vec<String> {
    assert_eq!(schema["additionalProperties"], json!(false));
    assert_eq!(schema["required"], json!(["choice"]));
    strings(&schema["properties"]["choice"]["enum"])
}

fn block_texts(content: &Value) -> Vec<String> {
    content
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part["text"].as_str().unwrap().to_owned())
        .collect()
}

// ------------------------------------------------------------- OpenAI

pub struct OpenAi;
fn openai_reply(status: &str, extra: Value, parts: Value, model: &str) -> Reply {
    let mut v = json!({
        "id": "resp_1", "object": "response", "status": status, "model": model,
        "output": [
            {"type": "reasoning", "id": "rs_1", "summary": []},
            {"type": "message", "role": "assistant", "content": parts},
        ],
        "usage": {"input_tokens": 3, "output_tokens": 1},
    });
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    Reply::ok(v.to_string())
}
impl Proto for OpenAi {
    const NAME: &'static str = "openai";
    const STRICT_SELECTOR: bool = true;
    fn provider(cfg: RemoteConfig, t: Arc<dyn Transport>) -> RemoteProvider {
        RemoteProvider::openai(cfg, t)
    }
    fn wrap(fields: &str, resolved: &str) -> Reply {
        let text = format!("{{{fields}}}");
        openai_reply(
            "completed",
            json!({}),
            json!([{"type": "output_text", "text": text, "annotations": []}]),
            resolved,
        )
    }
    fn refusal_with_choice(choice: &str) -> Reply {
        openai_reply(
            "completed",
            json!({}),
            json!([
                {"type": "output_text", "text": json!({"choice": choice}).to_string()},
                {"type": "refusal", "refusal": "I can't help with that."},
            ]),
            "gpt-resolved",
        )
    }
    fn refusal_only() -> Reply {
        openai_reply(
            "completed",
            json!({}),
            json!([{"type": "refusal", "refusal": "I can't help with that."}]),
            "gpt-resolved",
        )
    }
    fn truncated_but_valid(choice: &str) -> Option<Reply> {
        Some(openai_reply(
            "incomplete",
            json!({"incomplete_details": {"reason": "max_output_tokens"}}),
            json!([{"type": "output_text", "text": json!({"choice": choice}).to_string()}]),
            "gpt-resolved",
        ))
    }
    fn provider_error_in_ok_body() -> Reply {
        Reply::ok(
            r#"{"id":"r","status":"failed","error":{"code":"server_error","message":"x"},"output":[]}"#,
        )
    }
    fn envelope_extras(choice: &str) -> Reply {
        openai_reply(
            "completed",
            json!({"metadata": {"k": "v"}, "service_tier": "default", "future_field": [1]}),
            json!([{"type": "output_text", "text": json!({"choice": choice}).to_string(), "logprobs": []}]),
            "gpt-resolved",
        )
    }
    fn instruction_texts(body: &Value) -> Vec<String> {
        vec![body["instructions"].as_str().unwrap().to_string()]
    }
    fn evidence_texts(body: &Value) -> Vec<String> {
        block_texts(&body["input"][0]["content"])
    }
    fn wire_choice_set(body: &Value) -> Vec<String> {
        let f = &body["text"]["format"];
        assert_eq!(f["strict"], json!(true));
        schema_choices(&f["schema"])
    }
}

// ---------------------------------------------------------- Anthropic

pub struct Anthropic;
fn anthropic_reply(stop: &str, text: &str, model: &str) -> Reply {
    Reply::ok(
        json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": model,
            "content": [{"type": "text", "text": text}],
            "stop_reason": stop, "stop_sequence": null,
            "usage": {"input_tokens": 3, "output_tokens": 1},
        })
        .to_string(),
    )
}
impl Proto for Anthropic {
    const NAME: &'static str = "anthropic";
    const STRICT_SELECTOR: bool = true;
    fn provider(cfg: RemoteConfig, t: Arc<dyn Transport>) -> RemoteProvider {
        RemoteProvider::anthropic(cfg, t)
    }
    fn wrap(fields: &str, resolved: &str) -> Reply {
        anthropic_reply("end_turn", &format!("{{{fields}}}"), resolved)
    }
    fn refusal_with_choice(choice: &str) -> Reply {
        anthropic_reply(
            "refusal",
            &json!({"choice": choice}).to_string(),
            "claude-resolved",
        )
    }
    fn refusal_only() -> Reply {
        anthropic_reply("refusal", "", "claude-resolved")
    }
    fn truncated_but_valid(choice: &str) -> Option<Reply> {
        Some(anthropic_reply(
            "max_tokens",
            &json!({"choice": choice}).to_string(),
            "claude-resolved",
        ))
    }
    fn provider_error_in_ok_body() -> Reply {
        Reply::ok(r#"{"type":"error","error":{"type":"overloaded_error","message":"x"}}"#)
    }
    fn envelope_extras(choice: &str) -> Reply {
        Reply::ok(
            json!({
                "id": "m", "type": "message", "role": "assistant", "model": "claude-resolved",
                "content": [{"type": "text", "text": json!({"choice": choice}).to_string(), "citations": null}],
                "stop_reason": "end_turn", "container": null, "future_field": {"a": 1},
                "usage": {"input_tokens": 1, "output_tokens": 1, "service_tier": "standard"},
            })
            .to_string(),
        )
    }
    fn instruction_texts(body: &Value) -> Vec<String> {
        vec![body["system"].as_str().unwrap().to_string()]
    }
    fn evidence_texts(body: &Value) -> Vec<String> {
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
        assert_eq!(body["messages"][0]["role"], json!("user"));
        block_texts(&body["messages"][0]["content"])
    }
    fn wire_choice_set(body: &Value) -> Vec<String> {
        let f = &body["output_config"]["format"];
        assert_eq!(f["type"], json!("json_schema"));
        schema_choices(&f["schema"])
    }
}
