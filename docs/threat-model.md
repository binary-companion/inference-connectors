# Threat model

This threat model covers the `inference-connectors` library, its remote
adapters and its release pipeline. It was reviewed on 2026-12-29.

## Assets

- Host credentials and API keys used by the host transport.
- The integrity and confidentiality of meeting or application evidence sent in
  requests and returned in provider responses.
- Correctness and integrity of decisions returned to the host.
- Source code and release artifacts, including the signed hash manifest.

## Actors and trust boundaries

- **Host application:** trusted to choose providers, implement `Transport`,
  approve destinations and enforce its own authorization policy.
- **Provider (local or remote):** untrusted for output validation and availability.
- **External network and provider service:** untrusted; TLS and authentication are
  owned by the host transport.
- **Evidence and question text:** untrusted input that may attempt prompt
  injection or produce malformed output.
- **Contributors and CI:** code changes are untrusted until reviewed and merged;
  pull requests run without repository secrets.

Boundaries are the `DecisionProvider` seam, the `Transport` seam and the
repository/CI release boundary.

## Threats and mitigations

| Threat | Mitigation |
|---|---|
| Model output selects an unlisted choice, changes case or adds fields | `Registry::checked` accepts only an exact allowed choice with the pinned identity; remote decoders reject malformed or extra output. |
| Prompt injection in evidence changes instructions or leaks credentials | Evidence is sent separately from instructions; the crate has no credentials, no HTTP client and no logging of request bodies. Hosts must keep evidence out of logs. |
| Refusal or truncated response is treated as a vote | Refusal and incomplete output map to `Refused`/`InvalidOutput`; failures are never returned as a choice. |
| Provider returns a different identity or another model | The registry checks descriptor identity before dispatch and pins the configured identity in the result. |
| Retry or fallback sends data to an unintended provider | One request, one provider, no retry, no fallback and no model substitution. |
| Credentials sent in a URL or forwarded on redirect | `RemoteConfig` rejects non-HTTPS URLs, userinfo and whitespace; transport contract forbids forwarding credentials to unapproved destinations. |
| A slow or hung provider blocks the host | Host-supplied cancellation/deadline futures race the provider; the future is dropped on cancellation or timeout. |
| A provider blocks inside `poll` | Documented residual risk: cancellation is cooperative and cannot preempt a blocking poll. |
| Malicious dependency or vulnerable crate in CI | Exact dependency pins, committed `Cargo.lock`, `--locked` builds, OSV-Scanner SCA gate and license review policy. |
| Release tampering or substitution | Releases are created only by the protected-branch release workflow; source archive hash manifest is signed with Sigstore keyless OIDC. |
| Secret committed to the repository | GitHub secret scanning and push protection, no secrets in source, platform-owned secret storage and documented rotation policy. |

## Residual risks

- The host transport is trusted for TLS validation, destination allow-listing,
  redirect policy and credential attachment. The library cannot protect a host
  that forwards credentials to an unapproved destination.
- A malicious or compromised model provider can return any allowed choice; the
  library validates syntax and identity, not the truthfulness of the decision.
- Cancellation and deadlines are cooperative as documented above.
- Local build environments and maintainer machines are outside the library's
  control; release signing uses GitHub OIDC rather than a long-lived key.
