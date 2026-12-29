#![forbid(unsafe_code)]

mod provider;
mod registry;
mod request;

pub use provider::{
    Availability, Capabilities, DecisionOutcome, DecisionProvider, ExecutionLocation,
    FailureReason, ProviderDescriptor, ProviderIdentity,
};
pub use registry::{DuplicateProvider, Registry, SendRegistry};
pub use request::{
    BoxFuture, Choice, ChoiceId, Choices, DecisionId, DecisionRequest, EvidenceItem,
    RequestControl, RequestError, RequestPolicy,
};

#[cfg(feature = "fake")]
pub mod fake;

#[cfg(feature = "remote")]
pub mod remote;
