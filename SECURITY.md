# Security policy

## Reporting a vulnerability

Please report security problems privately. Use the **Report a vulnerability** button on the
[Security tab](https://github.com/binary-companion/inference-connectors/security/advisories/new)
to open a private security advisory. If you cannot use GitHub, email
[sobryan@binarycompanion.com](mailto:sobryan@binarycompanion.com).

Do not open a public issue for a security problem. Please include what you found, how to
reproduce it, and the impact you expect. You can expect an acknowledgement within a few days.

## In scope

- Request and response handling in the provider adapters
- Validation of untrusted evidence and model output
- Handling of cancellation, deadlines and host-supplied transports
- Credential and endpoint handling in host integrations

## Supported versions

Only the latest release receives security fixes. The support period starts at
publication and ends when a newer release is published, or 12 months after the
release date if no newer release exists, whichever comes first. See
[`SUPPORT.md`](SUPPORT.md) for the full support scope and duration.

## Public advisories

Confirmed vulnerabilities are published through GitHub Security Advisories and
recorded in [`docs/security-advisories.md`](docs/security-advisories.md).

## Related policies

- [Secrets and credentials](docs/secrets-management.md)
- [Threat model](docs/threat-model.md) and [security assessment](docs/security-assessment.md)
- [Vulnerability management](docs/vulnerability-management.md) and [VEX](docs/vex.md)
- [Governance and access review](GOVERNANCE.md)
- [Release verification](docs/release-verification.md)

## Bounty

Inference Connectors is maintained by Binary Companion LLC. There is no bug bounty.
