//! Recording transport with scripted responses and drop tracking.
use inference_connectors::BoxFuture;
use inference_connectors::remote::*;
use serde_json::Value;
use std::sync::{Arc, Mutex};

/// Stands in for a host credential. Only the host transport may know it.
pub const HOST_SECRET: &str = "sk-synthetic-host-secret-0000";

#[derive(Clone, Debug)]
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn ok(body: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 200,
            body: body.into(),
        }
    }
    pub fn status(status: u16, body: &str) -> Self {
        Self {
            status,
            body: body.into(),
        }
    }
}

pub enum Mode {
    Reply(Reply),
    Error(TransportError),
    /// Never completes; used for host deadline and cancellation tests.
    Pending,
}

/// Records every request and answers per `mode`. It holds the "host secret" a
/// real transport would attach; the adapter never sees it.
pub struct Recording {
    pub mode: Mode,
    pub seen: Mutex<Vec<TransportRequest>>,
    pub dropped: Arc<std::sync::atomic::AtomicUsize>,
    secret: &'static str,
}

struct DropFlag(Arc<std::sync::atomic::AtomicUsize>);
impl Drop for DropFlag {
    fn drop(&mut self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Recording {
    pub fn new(mode: Mode) -> Arc<Self> {
        Arc::new(Self {
            mode,
            seen: Mutex::default(),
            dropped: Arc::default(),
            secret: HOST_SECRET,
        })
    }
    pub fn replying(r: Reply) -> Arc<Self> {
        Self::new(Mode::Reply(r))
    }
    pub fn requests(&self) -> Vec<TransportRequest> {
        self.seen.lock().unwrap().clone()
    }
    pub fn body(&self) -> Value {
        let reqs = self.requests();
        assert_eq!(reqs.len(), 1, "exactly one request per decision");
        serde_json::from_slice(&reqs[0].body).unwrap()
    }
}

impl Transport for Recording {
    fn send(
        &self,
        request: TransportRequest,
    ) -> BoxFuture<'_, Result<TransportResponse, TransportError>> {
        self.seen.lock().unwrap().push(request);
        let flag = DropFlag(self.dropped.clone());
        let _host_would_attach = self.secret;
        match &self.mode {
            Mode::Reply(r) => {
                let r = r.clone();
                Box::pin(async move {
                    let _flag = flag;
                    Ok(TransportResponse {
                        status: r.status,
                        headers: vec![("content-type".into(), "application/json".into())],
                        body: r.body,
                    })
                })
            }
            Mode::Error(e) => {
                let e = *e;
                Box::pin(async move { Err(e) })
            }
            Mode::Pending => Box::pin(async move {
                let _flag = flag;
                std::future::pending().await
            }),
        }
    }
}
