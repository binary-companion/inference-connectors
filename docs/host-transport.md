# Host transport guide

The `remote` adapters turn a decision request into one HTTP `POST`. They do
not send it. The host supplies a `Transport`, so the host owns connection,
TLS, proxy, redirect, timeout and credential policy.

The crate adds no HTTP client and no runtime dependency. The default build has
none. The `remote` feature adds only `serde_json`. Use the HTTP stack and
runtime that the host already has.

## What the adapter passes to the transport

`TransportRequest` carries:

- `url`: the configured endpoint, exactly as supplied to `RemoteConfig`.
- `headers`: protocol headers only, such as `content-type`, `accept` and
  `anthropic-version`.
- `body`: JSON bytes with the question, choice IDs and descriptions, and
  untrusted evidence.

The request never carries a credential.

`TransportResponse` returns the HTTP `status`, response `headers` and the full
response `body`. The adapter reads only `status` and `body`. `headers` are for
the host and are never interpreted.

Return one response, or one `TransportError`. Do not change the status or
rewrite the response body. If the HTTP stack decodes content encoding, return
the decoded bytes. If the adapter receives compressed or truncated bytes, it
treats them as invalid output.

## Approve the destination before sending

`RemoteConfig::new` checks the URL shape. It accepts only `https://` URLs with
a valid host, bracketed IPv6 or port. It rejects credentials, whitespace and
forbidden authority characters. It does not decide whether the destination is
approved. The hostname in the provider descriptor is reporting only.

The host remains responsible for destination approval:

- Check the request URL against the approved scheme, host and port for that
  provider. Check the path too if host policy needs it.
- Do this before you attach credentials or send the body.
- Use the same URL parsing and canonicalisation as the HTTP client. Do not
  compare raw strings alone.
- Verify the TLS certificate and hostname. Do not disable certificate checks
  or allow an HTTPS-to-HTTP downgrade.
- If endpoints can come from untrusted input, block loopback, link-local and
  private network addresses. Re-check after DNS resolution if the client
  resolves names itself.
- Apply the same check to proxy targets, including the target of a proxy
  `CONNECT` request.

If the destination is not approved, do not send the request. Return
`TransportError::Unavailable` because no exchange happened.

## Attach credentials only for the approved destination

`RemoteConfig` holds the endpoint and model only. `TransportRequest` holds
protocol headers only. The adapter never sees, stores or sends a credential.

The host transport attaches the credential that the approved provider needs.
Keep secrets in the host's secret store or runtime configuration. Do not put
them in `RemoteConfig`, a source file, the endpoint path or a query string.

- Add the credential after the destination passes approval.
- Add it as the header the provider expects.
- Keep the protocol headers from `TransportRequest`. Do not replace them.
- Never forward the credential to another destination, including on a
  redirect.
- Do not write the credential to logs, metrics or error messages.

## Redirects

A 3xx status is not a 2xx status. The adapter maps every non-2xx status to
`Failed(ProviderError)`. It does not inspect the redirect target.

The safest choice is to not follow redirects. Return the 3xx response, or
return `TransportError::Failed` if the client cannot produce one. Do not
change a 3xx into a successful response.

If host policy follows redirects, then for every hop:

- Re-check destination approval before sending the next request.
- Reject any HTTPS-to-HTTP downgrade.
- Remove credentials, cookies and other sensitive headers when the scheme,
  host or port changes.
- Limit the number of hops.
- Keep the request method and body semantics. Do not turn the `POST` into a
  `GET`.
- Never send the body or a credential to a destination the host has not
  approved.

Do not follow redirects automatically in the HTTP client unless it can enforce
these rules.

## Timeouts and cancellation

The registry owns the decision deadline and host cancellation. The host passes
`RequestPolicy` and `RequestControl` for this. The transport has no deadline or
cancellation handle. When the host cancels or the deadline passes, the
registry drops the transport future. The adapters never return `Cancelled` or
`TimedOut`. Only the registry does.

The transport future must be cancel-safe:

- On drop, stop the exchange. Abort the HTTP request and close the connection
  or response stream.
- Do not leave a detached task that keeps sending or reading after drop.
- Tie any background work to the future with a drop guard or cancellation
  token.
- Do not block inside `poll`. If the host uses a blocking HTTP client, offload
  the call to a worker and signal cancellation on drop. Use bounded timeouts so
  the worker cannot run forever.
- Discard late results after drop. Do not update shared state from them.

The transport should also use its own finite timeouts for DNS lookup, connect,
TLS handshake, response headers and body reads. A hung socket should not rely
only on the registry deadline.

Map transport failures as follows:

- The destination could not be reached: `TransportError::Unavailable`.
  This becomes `Failed(Unavailable)`.
- The exchange failed after connection or part-way through: for example a
  timeout, reset connection or truncated body: `TransportError::Failed`.
  This becomes `Failed(ProviderError)`.
- Do not return a transport timeout as a `TimedOut` outcome. Only the registry
  can produce that outcome.
- Do not retry, change endpoint or change model inside `send`. The library
  makes one decision attempt per call, with no retry or fallback.

## Bound request and response bodies

The library does not cap request or response size. The host transport must set
its own limits.

For requests, cap the body and header sizes before sending. The body can hold
large untrusted evidence. Reject an over-limit request without sending it.
Do not truncate the body; truncated JSON is malformed.

For responses, cap all of these:

- the response header count and total header size;
- the declared `Content-Length`, if present;
- the bytes actually read from the body;
- the decompressed size when content encoding is used, to stop compression
  bombs.

Read the body in chunks and stop when a limit is exceeded. Treat
`Content-Length` as a hint from the remote server, not a trusted size. If a
limit is exceeded, return `TransportError::Failed`. Do not return a truncated
success response.

## Log safely

The request body contains untrusted evidence, choice descriptions and the
question. The response body can echo evidence or provider text. Keep both out
of logs, traces and metrics.

- Never log a request body or response body.
- Never log header values. They can contain API keys, tokens or cookies.
  Header names are usually safe; log only names if you need them.
- `TransportRequest` and `TransportResponse` implement `Debug` with bodies
  omitted. `TransportRequest` still shows the full URL, so treat the query
  string as possibly sensitive and redact it if needed.
- Prefer logging the approved host, status code, body byte counts, duration,
  provider ID and model ID, and the decision outcome.
- Do not log raw client errors if they include request headers, URLs or body
  snippets. Log a fixed category such as `unavailable`, `timeout`,
  `status` or `too_large`.
- Keep credentials and evidence out of error messages and metrics labels.

## Quick checklist

1. Receive `TransportRequest`.
2. Approve scheme, host and port, including the resolved address if relevant.
3. Attach the provider credential for that approved destination.
4. Send one `POST`, with no unapproved redirects.
5. Enforce header, body and decompression limits.
6. Return `TransportResponse` unchanged, or the correct `TransportError`.
7. On drop, cancel the exchange and stop background work.
8. Log only safe fields, never bodies or header values.
