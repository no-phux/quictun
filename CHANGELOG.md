# Changelog

All notable changes to quictun are recorded here. Versions follow
[Semantic Versioning](https://semver.org/); before 1.0, a breaking change bumps
the minor. Entries after 0.1.0 are written by release-please from the commit
log.

## [0.3.1](https://github.com/no-phux/quictun/compare/v0.3.0...v0.3.1) (2027-01-01)


### Bug Fixes

* **deps:** leave all cryptography to AWS-LC, and forbid ring ([d613a45](https://github.com/no-phux/quictun/commit/d613a456d124fea4e35884913c22f09a72234f00))

## [0.3.0](https://github.com/no-phux/quictun/compare/v0.2.0...v0.3.0) (2026-12-31)


### ⚠ BREAKING CHANGES

* a peer without X25519MLKEM768 (quictun 0.1) can no longer connect. A relay certificate that already exists keeps working, pin and all.

### Features

* take only post-quantum key exchange, and sign with ML-DSA-87 ([5349fc3](https://github.com/no-phux/quictun/commit/5349fc3f210bd3f01f0f800d3445570073b97457))

## [0.2.0](https://github.com/no-phux/quictun/compare/v0.1.0...v0.2.0) (2026-12-07)


### Features

* offer post-quantum X25519MLKEM768 key exchange ([f0f1015](https://github.com/no-phux/quictun/commit/f0f1015c07d3ae09c80a2b4554a7d35a5e92511e))


### Bug Fixes

* **deps:** update serde_json to 1.0.157 for RUSTSEC-2026-0649 and -0650 ([0524f55](https://github.com/no-phux/quictun/commit/0524f55baff053d50a7665a19a8975f704ca6bd4))
* **deps:** update yanked pin-project-lite to 0.2.19 ([6cae875](https://github.com/no-phux/quictun/commit/6cae87554ccc64bfe6bf3e50cf0ce88b8dac99e2))

## 0.1.0 (2026-12-02)

The first release from this repository. quictun was developed inside
[phux](https://github.com/no-phux/phux) as its relay and moved here with its
history.
### Features

* The relay: one QUIC endpoint for service tunnels and consumers, a TLS-layer
  route gate, a token store re-read when it changes, relay-wide and per-route
  caps, and an opaque splice.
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
