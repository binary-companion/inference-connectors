//! Opt-in smoke tests against the real provider APIs. They catch drift that the
//! synthetic fixtures cannot. Each test is `#[ignore]`: it needs a real key,
//! costs a little money and needs `curl` on the path. All evidence is made up.
//!
//! ```sh
//! ANTHROPIC_API_KEY=... cargo test --locked --features remote --test remote_live \
//!     -- --ignored --exact anthropic
//! ```
//!
//! `<PREFIX>_SMOKE_MODEL` and `<PREFIX>_SMOKE_ENDPOINT` override the defaults,
//! where the prefix is `OPENAI`, `ANTHROPIC` or `TYPESAFE`. The key is sent to
//! whatever endpoint you set.
//!
//! These never run on pull requests; see `.github/workflows/live-smoke.yml`.
#![cfg(feature = "remote")]

use futures::executor::block_on;
use inference_connectors::remote::*;
use inference_connectors::*;
use serde_json::Value;
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TIMEOUT_SECONDS: u64 = 60;

type Constructor = fn(RemoteConfig, Arc<dyn Transport>) -> RemoteProvider;

struct Live {
    constructor: Constructor,
    prefix: &'static str,
    endpoint: &'static str,
    model: &'static str,
    /// Header name and the text that precedes the key in its value.
    auth: (&'static str, &'static str),
}

#[test]
#[ignore = "live: needs OPENAI_API_KEY"]
fn openai() {
    smoke(Live {
        constructor: RemoteProvider::openai,
        prefix: "OPENAI",
        endpoint: "https://api.openai.com/v1/responses",
        model: "gpt-6-luna",
        auth: ("authorization", "Bearer "),
    });
}

#[test]
#[ignore = "live: needs ANTHROPIC_API_KEY"]
fn anthropic() {
    smoke(Live {
        constructor: RemoteProvider::anthropic,
        prefix: "ANTHROPIC",
        endpoint: "https://api.anthropic.com/v1/messages",
        model: "claude-haiku-5-5",
        auth: ("x-api-key", ""),
    });
}

#[test]
#[ignore = "live: needs TYPESAFE_API_KEY"]
fn jev() {
    smoke(Live {
        constructor: RemoteProvider::jev,
        prefix: "TYPESAFE",
        endpoint: "https://api.typesafe.ai/v1/systemone",
        model: "jev-latest",
        auth: ("authorization", "Bearer "),
    });
}

/// Asks one question with an obvious answer through the real adapter.
fn smoke(live: Live) {
    let setting = |name: &str| {
        let value = std::env::var(format!("{}_{name}", live.prefix)).ok()?;
        Some(value.trim().to_owned()).filter(|v| !v.is_empty())
    };
    let key = setting("API_KEY")
        .unwrap_or_else(|| panic!("set {}_API_KEY to run this live test", live.prefix));
    let endpoint = setting("SMOKE_ENDPOINT").unwrap_or_else(|| live.endpoint.into());
    let model = setting("SMOKE_MODEL").unwrap_or_else(|| live.model.into());

    let transport = Arc::new(Curl {
        auth: (live.auth.0, format!("{}{key}", live.auth.1)),
        reply: Mutex::new(None),
    });
    let config = RemoteConfig::new(&endpoint, &model)
        .unwrap()
        .with_provider_id("live")
        .unwrap();
    let mut registry = SendRegistry::default();
    registry
        .register(Box::new((live.constructor)(config, transport.clone())))
        .unwrap();

    let outcome = block_on(registry.decide("live", &request())).unwrap();

    let expected = DecisionOutcome::Chosen {
        choice: ChoiceId("red".into()),
        provider: ProviderIdentity {
            provider_id: "live".into(),
            model_id: model,
        },
    };
    assert_eq!(outcome, expected, "{}", transport.report());
}

fn request() -> DecisionRequest {
    let choices = ["red", "green", "blue"]
        .map(|id| Choice {
            id: ChoiceId(id.into()),
            description: format!("The sample is {id}."),
        })
        .to_vec();
    DecisionRequest {
        decision: DecisionId::parse("smoke.sample_colour.v1").unwrap(),
        question: "What colour is the sample?".into(),
        choices: Choices::new(choices).unwrap(),
        evidence: vec![EvidenceItem(
            "Made-up test data: the sample is bright red.".into(),
        )],
        policy: RequestPolicy::new(
            Instant::now() + Duration::from_secs(TIMEOUT_SECONDS),
            Arc::new(Never),
        ),
    }
}

/// `curl` enforces the time limit, so no signal ever fires here.
struct Never;
impl RequestControl for Never {
    fn cancelled(&self) -> BoxFuture<'_, ()> {
        Box::pin(std::future::pending())
    }
    fn sleep_until(&self, _: Instant) -> BoxFuture<'_, ()> {
        Box::pin(std::future::pending())
    }
}

/// A transport that shells out to `curl`, so the crate needs no HTTP client.
/// It blocks, which is fine for one test request but not for a real host.
struct Curl {
    auth: (&'static str, String),
    reply: Mutex<Option<(u16, Vec<u8>)>>,
}

impl Curl {
    fn exchange(&self, request: TransportRequest) -> Result<TransportResponse, TransportError> {
        // Everything goes through stdin, so the key never appears in the
        // process list or on disk. `curl` does not follow redirects.
        let mut config = format!(
            "url = {}\nproto = \"=https\"\nmax-time = {TIMEOUT_SECONDS}\n\
             max-filesize = 1048576\nwrite-out = \"\\n%{{http_code}}\"\n",
            quoted(&request.url)
        );
        for (name, value) in &request.headers {
            config += &format!("header = {}\n", quoted(&format!("{name}: {value}")));
        }
        let (name, value) = &self.auth;
        config += &format!("header = {}\n", quoted(&format!("{name}: {value}")));
        let body = String::from_utf8(request.body).expect("the adapter sends UTF-8 JSON");
        config += &format!("data-binary = {}\n", quoted(&body));

        // `-q` must come first: it stops a local curlrc changing the request.
        let mut child = Command::new("curl")
            .args(["-q", "--silent", "--show-error", "--config", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("curl is installed");
        child
            .stdin
            .take()
            .expect("piped stdin")
            .write_all(config.as_bytes())
            .expect("curl reads its config");
        let output = child.wait_with_output().expect("curl finishes");
        if !output.status.success() {
            eprintln!("{}", String::from_utf8_lossy(&output.stderr));
            // 6: the host did not resolve. 7: the connection failed.
            return Err(match output.status.code() {
                Some(6 | 7) => TransportError::Unavailable,
                _ => TransportError::Failed,
            });
        }
        let split = output
            .stdout
            .iter()
            .rposition(|b| *b == b'\n')
            .expect("curl writes the status on its own line");
        let status = std::str::from_utf8(&output.stdout[split + 1..])
            .ok()
            .and_then(|s| s.parse().ok())
            .expect("curl writes a numeric status");
        let body = output.stdout[..split].to_vec();
        *self.reply.lock().unwrap() = Some((status, body.clone()));
        Ok(TransportResponse {
            status,
            headers: Vec::new(),
            body,
        })
    }

    /// What to print on failure. Logs of this repository are public, and error
    /// messages can echo part of a key, so a failed status shows only the
    /// error type and code. A 2xx reply answers made-up evidence and is shown.
    fn report(&self) -> String {
        match &*self.reply.lock().unwrap() {
            None => "no HTTP response".into(),
            Some((status @ 200..300, body)) => {
                let text: String = String::from_utf8_lossy(body).chars().take(4000).collect();
                format!("HTTP {status}: {text}")
            }
            Some((status, body)) => {
                let doc: Value = serde_json::from_slice(body).unwrap_or_default();
                format!(
                    "HTTP {status}: error type {}, code {}",
                    doc["error"]["type"], doc["error"]["code"]
                )
            }
        }
    }
}

impl Transport for Curl {
    fn send(
        &self,
        request: TransportRequest,
    ) -> BoxFuture<'_, Result<TransportResponse, TransportError>> {
        Box::pin(std::future::ready(self.exchange(request)))
    }
}

/// One quoted value in a `curl` config file.
fn quoted(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\r', "\\r")
        .replace('\n', "\\n");
    format!("\"{escaped}\"")
}
