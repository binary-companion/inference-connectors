# VEX statements

The machine-readable OpenVEX record is [`vex.json`](../vex.json). It is updated
when a vulnerability scanner or dependency advisory reports a vulnerability in a
component that does not affect this project.

## Current status

As of 2026-12-29, no vulnerability has been assessed as non-exploitable, so
`vex.json` has no statements. An entry must include the product, vulnerability
identifier, status (`not_affected`, `affected`, `fixed` or `under_investigation`),
a justification and an impact statement explaining why the vulnerable code is
not reachable or cannot be exploited. Each suppression also names an owner and
review date so it is rechecked when dependencies or code change.

The policy for handling scan findings is in
[`docs/vulnerability-management.md`](vulnerability-management.md).
