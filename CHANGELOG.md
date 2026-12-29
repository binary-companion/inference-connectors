# Changelog

All notable functional and security changes are recorded here. Release tags are
the versions. GitHub release notes are generated from merged pull requests and
this file records the user-visible and security-relevant summary.

## Changelog

### 0.2.2 - 2026-12-29

- Release automation stamps the version into the tagged source. No public API
  change and no security fix.

### 0.2.1 - 2026-12-27

- CI checks the library on its declared minimum Rust version (1.85).
- Releases publish automatically on non-docs pushes to `main`.
- Release scripts and workflow checks were extended.

### 0.2.0 - 2026-12-26

- Added the opt-in `remote` feature with `DecisionProvider` adapters for Jev
  (TypeSafe System One), OpenAI Responses Structured Outputs and Anthropic
  Messages Structured Outputs.
- The host supplies the transport and credentials; the crate ships no HTTP
  client and handles no keys.
- Remote output is validated strictly: only exact allowed choices with the
  pinned identity are accepted, evidence stays separate from instructions, and
  there is no retry or fallback. The default build has no runtime dependencies.

### 0.1.0 - 2026-12-16

- First tagged source release of the portable Rust typed-decision contract.
- Includes explicit provider registration without fallback, validated finite
  choices, opt-in abstention, host-observed cancellation and deadlines, and the
  opt-in fake conformance provider and colour example. No runtime dependencies.
