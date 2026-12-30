//! Dispatch synthetic replies through a real adapter and registry.
mod anthropic;
mod fixtures;
mod generated;
mod openai;
mod recording;
pub mod suite;

pub use fixtures::{Anthropic, Jev, OpenAi};
use fixtures::{Proto, valid};
use futures::executor::block_on;
use inference_connectors::remote::*;
use inference_connectors::*;
use recording::{HOST_SECRET, Mode, Recording, Reply};
use std::sync::Arc;

pub const ENDPOINT: &str = "https://models.example.test/v1/decide";

pub fn config(model: &str) -> RemoteConfig {
    RemoteConfig::new(ENDPOINT, model)
        .unwrap()
        .with_provider_id("p")
        .unwrap()
}

pub fn adapter<P: Proto>(t: Arc<Recording>) -> RemoteProvider {
    P::provider(config("m1"), t)
}

pub fn run<P: Proto>(r: &DecisionRequest, reply: Reply) -> (DecisionOutcome, Arc<Recording>) {
    let t = Recording::replying(reply);
    let mut reg = SendRegistry::default();
    reg.register(Box::new(adapter::<P>(t.clone()))).unwrap();
    (block_on(reg.decide("p", r)).unwrap(), t)
}

pub fn outcome<P: Proto>(r: &DecisionRequest, reply: Reply) -> DecisionOutcome {
    run::<P>(r, reply).0
}

fn chosen(choice: &str) -> DecisionOutcome {
    crate::support::choose("p", choice)
}

fn failed(reason: FailureReason) -> DecisionOutcome {
    crate::support::failure(reason, Some("p"))
}

/// Maps a scripted outcome to the wire reply that would produce it, for the
/// outcomes an adapter can express. `None` for the rest (abstention, another
/// identity, host-observed stops), which no wire reply can produce.
pub fn script<P: Proto>(out: &DecisionOutcome) -> Option<Mode> {
    use FailureReason::*;
    match out {
        DecisionOutcome::Chosen { choice, provider }
            if provider.provider_id == "p" && provider.model_id == "m1" =>
        {
            Some(Mode::Reply(valid::<P>(&choice.0)))
        }
        DecisionOutcome::Failed {
            reason,
            provider: Some(p),
        } if p.provider_id == "p" && p.model_id == "m1" => match reason {
            Unavailable => Some(Mode::Error(TransportError::Unavailable)),
            Refused => Some(Mode::Reply(P::refusal_only())),
            InvalidOutput => Some(Mode::Reply(Reply::ok("not json"))),
            ProviderError => Some(Mode::Reply(Reply::status(500, "{}"))),
            TimedOut | Cancelled => None,
        },
        _ => None,
    }
}

/// Runs the existing contract-test `answer` shape through a real adapter. Where
/// a scripted outcome has no wire form, a provider that returns it verbatim
/// stands in, so the registry's checks are still what is under test.
pub fn answer<P: Proto>(r: &DecisionRequest, out: DecisionOutcome) -> DecisionOutcome {
    let mut reg = SendRegistry::default();
    match script::<P>(&out) {
        Some(mode) => reg
            .register(Box::new(adapter::<P>(Recording::new(mode))))
            .unwrap(),
        None => reg.register(Box::new(Verbatim(out))).unwrap(),
    }
    block_on(reg.decide("p", r)).unwrap()
}

struct Verbatim(DecisionOutcome);
impl DecisionProvider for Verbatim {
    fn descriptor(&self) -> ProviderDescriptor {
        crate::support::descriptor("p")
    }
    fn decide<'a>(&'a self, _: &'a DecisionRequest) -> BoxFuture<'a, DecisionOutcome> {
        Box::pin(std::future::ready(self.0.clone()))
    }
}
