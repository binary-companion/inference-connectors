//! Anthropic adapter: the shared conformance shape plus the per-adapter suite, all
//! against synthetic fixtures and a recording fake transport.
#![cfg(feature = "remote")]
// `tests/support` is shared unchanged; not every helper is used here.
#![allow(dead_code)]
use inference_connectors::*;
#[macro_use]
mod remote_support;
// The contract-test shape from `tests/support`, unchanged: it calls `answer`
// below, which routes each scripted outcome through the adapter and registry.
mod support;
use remote_support::Anthropic;

full_suite!(Anthropic);
