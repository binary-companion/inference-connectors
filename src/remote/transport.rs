//! The host-supplied transport seam.
//!
//! The crate ships no HTTP client. The host implements [`Transport`] and so
//! owns connection, TLS, proxy, redirect, timeout and credential policy. A
//! request never carries a credential: the host transport attaches whatever
//! authentication the configured destination needs, and must not forward it to
//! a different destination (for example on a redirect).

use crate::BoxFuture;

/// One HTTP `POST` the adapter wants sent. It carries protocol headers only,
/// never credentials.
#[derive(Clone, PartialEq, Eq)]
pub struct TransportRequest {
    /// The endpoint exactly as configured by the host.
    pub url: String,
    /// Protocol headers such as `content-type`. Names are lowercase.
    pub headers: Vec<(String, String)>,
    /// The JSON request body.
    pub body: Vec<u8>,
}

/// `Debug` shows the URL and header names only: the body holds untrusted
/// evidence, which must stay out of logs.
impl std::fmt::Debug for TransportRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransportRequest")
            .field("url", &self.url)
            .field(
                "headers",
                &self.headers.iter().map(|(k, _)| k).collect::<Vec<_>>(),
            )
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// What the host transport got back. The adapter reads `status` and `body`;
/// `headers` are carried for the host's own use and are never interpreted.
#[derive(Clone, PartialEq, Eq)]
pub struct TransportResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// `Debug` omits the body for the same reason as [`TransportRequest`].
impl std::fmt::Debug for TransportResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransportResponse")
            .field("status", &self.status)
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// The transport could not produce a response.
///
/// A transport-level timeout is [`TransportError::Failed`], never a timeout
/// outcome: only the registry, observing the host deadline, reports
/// `TimedOut`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportError {
    /// The destination could not be reached; reported as `Unavailable`.
    Unavailable,
    /// The exchange failed part-way; reported as `ProviderError`.
    Failed,
}

/// Sends one request and returns its response. Implemented by the host.
///
/// The returned future must be cancel-safe: the registry drops it on host
/// cancellation or deadline, and the transport must then abandon the exchange.
/// It must not follow redirects to a destination the host has not approved.
pub trait Transport: Send + Sync {
    fn send(
        &self,
        request: TransportRequest,
    ) -> BoxFuture<'_, Result<TransportResponse, TransportError>>;
}
