use crate::{BoxFuture, ChoiceId, DecisionId, DecisionRequest};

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
