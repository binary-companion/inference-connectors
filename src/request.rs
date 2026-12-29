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

    pub(crate) fn contains_id(&self, id: &str) -> bool {
        self.0.iter().any(|choice| choice.id.0 == id)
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
