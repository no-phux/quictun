# Changelog

All notable changes to quictun are recorded here. Versions follow
[Semantic Versioning](https://semver.org/); before 1.0, a breaking change
bumps the minor version. Entries after 0.1.0 are written by release-please
from the commit log.

## 0.1.0 (2026-12-02)

The first release from this repository. quictun was developed inside
[phux](https://github.com/no-phux/phux) as its relay and moved here with its
history.

### Features

* The relay: one QUIC endpoint for service tunnels and consumers, a route
  gate at the TLS layer, a route-token store that is re-read when it changes,
  relay-wide and per-route connection caps, and an opaque splice.
* TCP ingress for clients without QUIC, routed by the TLS ClientHello's
  server name.
* The client legs: `Tunnel` for a service and `dial_route` for a consumer,
  pinning the relay's certificate by SHA-256 fingerprint.
* TCP forwarding with TLS at the service (`expose`, `connect`), with
  half-close propagated and many consumers on one QUIC connection.
* Public certificates for an exposed service by ACME TLS-ALPN-01 through the
  relay, renewed before they expire.
* A congestion-tracked QUIC send window for any quinn writer.
* The `quictun` binary: `relay`, `pair`, `expose`, `connect`.
