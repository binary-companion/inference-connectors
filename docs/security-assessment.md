# Security assessment

Assessment date: 2026-12-29
Assessor: Scott O'Bryan, Binary Companion LLC (project maintainer)
Scope: `inference-connectors` source, CI configuration and release workflow.

## Summary

This is a self-assessment against the OpenSSF OSPS Baseline. The library has a
small attack surface: it performs no I/O, holds no credentials and forbids unsafe
code. The main security properties are strict validation of provider output,
isolation of untrusted evidence, explicit provider selection without fallback,
and host-controlled cancellation and transport.

## Findings and status

| Area | Assessment | Action |
|---|---|---|
| Untrusted provider output | Satisfied. Exact selector and identity checks are centralized in `checked`; malformed responses fail closed. | Keep tests for malformed, refusal and truncation cases. |
| Credential handling | Satisfied by design. The crate stores no credentials and accepts none in `RemoteConfig`; the host transport owns them. | Document host transport responsibilities in the user guide and threat model. |
| Cancellation and deadlines | Satisfied with documented limitation. Host signals race provider work; blocking `poll` is cooperative. | Keep the limitation visible in docs and API comments. |
| Dependency risk | Satisfied. Minimal dependencies, exact pins and `Cargo.lock`; OSV-Scanner gate added in `.github/workflows/security.yml`. | Review Dependabot and scan findings under `docs/vulnerability-management.md`. |
| Static analysis | Satisfied. Semgrep scans Rust and secret rules and blocks error-level findings. | Triage any warning-level finding within the policy period. |
| Release integrity | Satisfied. Release workflow creates a source archive and SHA-256 manifest and attests both with GitHub build provenance (Sigstore keyless OIDC). | Document verification in `docs/release-verification.md`. |
| Access and review | Partial. Branch protection requires pull requests and status checks; the sole maintainer limitation is recorded in `GOVERNANCE.md`. | Add a second reviewer when the project gains one; review permissions at least yearly. |
| Vulnerability disclosure | Satisfied process. Private reporting and a public advisory log are documented. | Publish an advisory for each confirmed vulnerability. |

No open critical or high severity security defects were identified during this
assessment. Residual risks are listed in [`docs/threat-model.md`](threat-model.md).
This assessment will be reviewed at least once every 12 months or after a
significant architecture or release-process change.
