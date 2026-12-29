//! Jev / TypeSafe System One fixtures: native `choice` question shape.
use super::{Proto, Reply, strings};
use inference_connectors::remote::*;
use serde_json::Value;
use std::sync::Arc;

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
