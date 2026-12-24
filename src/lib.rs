#![forbid(unsafe_code)]

use std::{future::Future, pin::Pin, sync::Arc, time::Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequestError {
    Version,
    Choices,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionId(String);

impl DecisionId {
    /// Parses a decision ID using the final `.v` as the separator between the
    /// namespace and version. The namespace must not be empty after trimming.
    ///
    /// The version must be a positive ASCII decimal: it consists of one or more
    /// ASCII digits, with at least one nonzero digit. It is checked without
    /// converting it to an integer.
    ///
    /// The input is preserved verbatim, including namespace whitespace and any
    /// leading zeroes in the version.
    pub fn parse(s: &str) -> Result<Self, RequestError> {
        let (name, v) = s.rsplit_once(".v").ok_or(RequestError::Version)?;
        if name.trim().is_empty()
            || v.is_empty()
            || !v.bytes().all(|b| b.is_ascii_digit())
            || v.bytes().all(|b| b == b'0')
        {
            return Err(RequestError::Version);
        }
        Ok(Self(s.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A choice identifier. The inner string is public so that invalid provider
/// output can still be represented; only [`Choices`] validates identifiers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ChoiceId(pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: ChoiceId,
    pub description: String,
}

/// A validated finite choice set: at least two choices, each with a non-empty
/// ID of ASCII alphanumerics, `_`, `.` or `-`, unique (case-sensitive).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choices(Vec<Choice>);

impl Choices {
    pub fn new(choices: Vec<Choice>) -> Result<Self, RequestError> {
        let mut seen = std::collections::HashSet::new();
        if choices.len() < 2
            || choices.iter().any(|c| {
                c.id.0.is_empty()
                    || !c
                        .id
                        .0
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
                    || !seen.insert(&c.id)
            })
        {
            return Err(RequestError::Choices);
        }
        Ok(Self(choices))
    }

    pub fn items(&self) -> &[Choice] {
        &self.0
    }
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Caller-supplied wake sources for one request: cancellation and deadline
/// timing. Waits must wake on signal, tolerate drop and never block.
/// Cancellation is sticky: once signalled, every later `cancelled()` completes.
pub trait RequestControl: Send + Sync {
    fn cancelled(&self) -> BoxFuture<'_, ()>;
    fn sleep_until(&self, deadline: Instant) -> BoxFuture<'_, ()>;
}

/// Caller policy for a request. Abstention is rejected unless the caller opts
/// in: [`RequestPolicy::new`] sets `allow_abstention` to `false`.
pub struct RequestPolicy {
    pub deadline: Instant,
    pub control: Arc<dyn RequestControl>,
    pub allow_abstention: bool,
}

impl RequestPolicy {
    pub fn new(deadline: Instant, control: Arc<dyn RequestControl>) -> Self {
        Self {
            deadline,
            control,
            allow_abstention: false,
        }
    }
}

/// Untrusted evidence. It is kept apart from instructions and must never be
/// concatenated into [`DecisionRequest::question`].
pub struct EvidenceItem(pub String);

pub struct DecisionRequest {
    pub decision: DecisionId,
    pub question: String,
    pub choices: Choices,
    pub evidence: Vec<EvidenceItem>,
    pub policy: RequestPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderIdentity {
    pub provider_id: String,
    pub model_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailureReason {
    Unavailable,
    /// The registry observed the host deadline or timer.
    TimedOut,
    /// The registry observed host cancellation.
    Cancelled,
    Refused,
    InvalidOutput,
    ProviderError,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecisionOutcome {
    Chosen {
        choice: ChoiceId,
        provider: ProviderIdentity,
    },
    Abstained {
        provider: ProviderIdentity,
    },
    Failed {
        reason: FailureReason,
        provider: Option<ProviderIdentity>,
    },
}

#[derive(Clone)]
pub enum ExecutionLocation {
    OnDevice,
    Remote { provider_hostname: String },
}

#[derive(Clone)]
pub enum Availability {
    Available,
    Unavailable { reason: String },
}

pub type Capabilities = std::collections::BTreeMap<String, bool>;

#[derive(Clone)]
pub struct ProviderDescriptor {
    pub identity: ProviderIdentity,
    pub execution: ExecutionLocation,
    pub capabilities: Capabilities,
    pub availability: Availability,
    pub supported: Vec<DecisionId>,
}

/// Raw adapter seam. Consumers call Registry::decide for validated results.
///
/// The trait is object-safe and deliberately not `Send`: a thread-confined
/// provider may hold `Rc`. The returned future is `Send`, so such a provider
/// must copy owned `Send` state out synchronously and keep no thread-affine
/// value across a suspension point.
pub trait DecisionProvider {
    fn descriptor(&self) -> ProviderDescriptor;
    fn decide<'a>(&'a self, req: &'a DecisionRequest) -> BoxFuture<'a, DecisionOutcome>;
}

/// Returned when a provider ID is already registered. The earlier entry is
/// kept; registration never replaces or shadows it.
#[derive(Debug, PartialEq, Eq)]
pub struct DuplicateProvider;

/// Explicit host-owned provider registry. Entry order is for inspection only
/// and is never a selection or trust order.
pub struct Registry<P: DecisionProvider + ?Sized = dyn DecisionProvider> {
    entries: Vec<(String, Box<P>)>,
}

/// Registry specialization whose providers are `Send + Sync`.
pub type SendRegistry = Registry<dyn DecisionProvider + Send + Sync>;

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }
}

impl<P: DecisionProvider + ?Sized> Default for Registry<P> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<P: DecisionProvider + ?Sized> Registry<P> {
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(id, _)| id.as_str())
    }

    pub fn register(&mut self, p: Box<P>) -> Result<(), DuplicateProvider> {
        let id = p.descriptor().identity.provider_id;
        if self.ids().any(|s| s == id) {
            return Err(DuplicateProvider);
        }
        self.entries.push((id, p));
        Ok(())
    }
}

fn failed(reason: FailureReason, provider: Option<ProviderIdentity>) -> DecisionOutcome {
    DecisionOutcome::Failed { reason, provider }
}

impl<P: DecisionProvider + ?Sized> Registry<P> {
    /// Dispatches only to the provider named by `id`. There is no fallback: an
    /// unknown ID is `Unavailable` with no provider. Preflight (identity,
    /// supported decisions, availability) runs before the provider is invoked.
    ///
    /// A request already cancelled or past its deadline never reaches the
    /// provider (cancellation wins ties). In flight, the provider future is
    /// raced against cancellation and the deadline; dropping the returned
    /// future drops the provider future. Enforcement is cooperative: a provider
    /// that blocks inside `poll` cannot be preempted. Answers are validated by
    /// `checked`.
    pub async fn decide(
        &self,
        id: &str,
        r: &DecisionRequest,
    ) -> Result<DecisionOutcome, RequestError> {
        let Some((_, p)) = self.entries.iter().find(|(k, _)| k == id) else {
            return Ok(failed(FailureReason::Unavailable, None));
        };
        let d = p.descriptor();
        if d.identity.provider_id != id {
            return Ok(failed(FailureReason::InvalidOutput, None));
        }
        if !d.supported.is_empty() && !d.supported.contains(&r.decision) {
            return Err(RequestError::Unsupported);
        }
        if matches!(d.availability, Availability::Unavailable { .. }) {
            return Ok(failed(FailureReason::Unavailable, Some(d.identity)));
        }
        let mut cancel = r.policy.control.cancelled();
        let mut timer = r.policy.control.sleep_until(r.policy.deadline);
        let mut stop = |cx: &mut std::task::Context<'_>| {
            if cancel.as_mut().poll(cx).is_ready() {
                Some(FailureReason::Cancelled)
            } else if Instant::now() >= r.policy.deadline || timer.as_mut().poll(cx).is_ready() {
                Some(FailureReason::TimedOut)
            } else {
                None
            }
        };
        if let Some(reason) = std::future::poll_fn(|cx| std::task::Poll::Ready(stop(cx))).await {
            return Ok(failed(reason, Some(d.identity)));
        }
        let mut work = p.decide(r);
        // Race the provider against both signals. `stop` is checked first on
        // every poll (cancellation wins ties) and again after the provider
        // completes, so a result that raced a signal is discarded. The poll_fn
        // returns Ready exactly once, so no future is polled after completion.
        let result = std::future::poll_fn(|cx| {
            use std::task::Poll;
            if let Some(reason) = stop(cx) {
                return Poll::Ready(Err(reason));
            }
            match work.as_mut().poll(cx) {
                Poll::Pending => Poll::Pending,
                Poll::Ready(out) => Poll::Ready(match stop(cx) {
                    Some(reason) => Err(reason),
                    None => Ok(out),
                }),
            }
        })
        .await;
        Ok(match result {
            Ok(out) => checked(r, d.identity, out),
            Err(reason) => failed(reason, Some(d.identity)),
        })
    }
}

/// Accepts a provider answer only if it names the dispatched identity and, for
/// a choice, an exact member of the request's choices. Anything else is
/// `InvalidOutput`. A failure always carries the dispatched identity.
fn checked(r: &DecisionRequest, id: ProviderIdentity, out: DecisionOutcome) -> DecisionOutcome {
    match &out {
        DecisionOutcome::Chosen { choice, provider }
            if *provider == id && r.choices.items().iter().any(|c| c.id == *choice) =>
        {
            out
        }
        DecisionOutcome::Abstained { provider } if *provider == id && r.policy.allow_abstention => {
            out
        }
        DecisionOutcome::Failed { reason, provider }
            if provider.as_ref().is_none_or(|p| *p == id) =>
        {
            let reason = match reason {
                FailureReason::TimedOut | FailureReason::Cancelled => FailureReason::ProviderError,
                other => other.clone(),
            };
            failed(reason, Some(id))
        }
        _ => failed(FailureReason::InvalidOutput, Some(id)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(&'static str);
    impl DecisionProvider for Fixed {
        fn descriptor(&self) -> ProviderDescriptor {
            ProviderDescriptor {
                identity: ProviderIdentity {
                    provider_id: "b".into(),
                    model_id: self.0.into(),
                },
                execution: ExecutionLocation::OnDevice,
                capabilities: Capabilities::new(),
                availability: Availability::Available,
                supported: vec![],
            }
        }
        fn decide<'a>(&'a self, _: &'a DecisionRequest) -> BoxFuture<'a, DecisionOutcome> {
            unreachable!("registration tests never dispatch")
        }
    }

    #[test]
    fn duplicate_keeps_original_entry() {
        let mut reg = Registry::new();
        reg.register(Box::new(Fixed("original"))).unwrap();
        assert_eq!(
            reg.register(Box::new(Fixed("second"))),
            Err(DuplicateProvider)
        );
        assert_eq!(reg.entries.len(), 1);
        assert_eq!(reg.entries[0].1.descriptor().identity.model_id, "original");
    }
}

#[cfg(feature = "fake")]
pub mod fake {
    use super::*;
    pub struct FakeProvider {
        pub descriptor: ProviderDescriptor,
        pub output: DecisionOutcome,
    }
    impl DecisionProvider for FakeProvider {
        fn descriptor(&self) -> ProviderDescriptor {
            self.descriptor.clone()
        }
        fn decide<'a>(&'a self, _: &'a DecisionRequest) -> BoxFuture<'a, DecisionOutcome> {
            Box::pin(std::future::ready(self.output.clone()))
        }
    }
}

#[cfg(feature = "remote")]
pub mod remote;
