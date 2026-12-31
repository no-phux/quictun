# quictun

[![ci](https://github.com/no-phux/quictun/actions/workflows/ci.yml/badge.svg)](https://github.com/no-phux/quictun/actions/workflows/ci.yml)

A blind QUIC tunnel relay. A service behind NAT dials **out** and holds one
tunnel for a route; consumers dial **in** naming the route in the TLS server
name. Per consumer the relay opens one QUIC stream over the tunnel and
splices the two without reading them.

The relay routes on one label and forwards bytes. If the peers run their own
TLS inside the stream (they should), the relay sees only ciphertext and
metadata: addresses, the route, record sizes and timing. It holds no key for
the session.

## Why QUIC

The usual design is TCP over a WebSocket bridge. QUIC improves on it:

- **No head-of-line blocking across consumers.** Each consumer is its own
  stream with its own flow-control window, so one stalled consumer never
  holds back another.
- **Bounded lag.** The relay holds each consumer's send window to the path's
  congestion window (`window`) and gives each tunnel stream a small receive
  window, so a slow consumer pushes back on the service within about a round
  trip instead of queueing seconds of data.
- **Survives roaming.** Connection migration keeps a tunnel alive when the
  service's address changes.
- **One endpoint.** Tunnels and consumers share one UDP socket and handshake
  budget; the negotiated ALPN decides the leg, never what a peer sends.

## Install

Prebuilt binaries for Linux (x86_64, aarch64) and macOS (Apple silicon) are
attached to each [release](https://github.com/no-phux/quictun/releases).
Or build from source with a Rust toolchain:

```sh
cargo install --locked --git https://github.com/no-phux/quictun --tag v0.3.0 # x-release-please-version
```

## Quick start

Expose a local web server on a laptop behind NAT, then reach it from
another machine:

```sh
# On the relay host (a VPS with a public UDP port):
quictun pair --route laptop          # prints the route token and relay pin
quictun relay --listen 0.0.0.0:4433  # prints the relay pin again

# On the laptop, with the token saved to an owner-only file:
quictun expose --relay relay.example.com:4433 --relay-pin <RELAY_PIN> \
               --token-file ~/.laptop-token --to 127.0.0.1:8080
                                     # prints the service pin

# Anywhere:
quictun connect --relay relay.example.com:4433 --relay-pin <RELAY_PIN> \
                --route laptop --service-pin <SERVICE_PIN> --listen 127.0.0.1:9000
curl http://127.0.0.1:9000/
```

`expose` terminates TLS on every bridged stream and `connect` pins its
certificate, so even a plaintext service crosses the relay as ciphertext.
With `--passthrough` on both ends the stream is forwarded raw, for a target
that runs TLS itself.

`connect` carries every local connection as its own stream on one QUIC
connection: one handshake, no head-of-line blocking between them.

**Browsers and other clients without QUIC:** run the relay with
`--tcp-listen 0.0.0.0:443 --domain tunnel.example.com` and point
`*.tunnel.example.com` at it. The relay reads only the TLS ClientHello's
server name, routes `laptop.tunnel.example.com` to route `laptop`, and
forwards the encrypted bytes; TLS still ends at the laptop, whose certificate
browsers must trust. Let `expose` get one from Let's Encrypt:

```sh
quictun expose --relay relay.example.com:4433 --relay-pin <RELAY_PIN> \
               --token-file ~/.laptop-token --to 127.0.0.1:8080 \
               --acme-domain laptop.tunnel.example.com --acme-email you@example.com
curl https://laptop.tunnel.example.com/
```

Validation is TLS-ALPN-01: the CA connects to the name on port 443, the
relay routes that connection like any other, and the laptop answers. No
inbound port at the laptop, no change at the relay, and the certificate's key
never leaves the laptop. It renews once a third of its lifetime is left.
`connect --service-name laptop.tunnel.example.com` then verifies the service
as a browser does, so renewal never breaks a pin. `--cert` and `--key` still
take any certificate you already have.

## Security model

The relay is built to be run by someone the two ends do not trust with their
data.

- **What the relay can see.** Source addresses, the route name, when streams
  open and close, and the size and timing of what crosses. It parses two
  things: a tunnel's stream-0 token preamble, and on the TCP ingress the
  server name in a ClientHello.
- **What keeps the content from it.** Nothing in the relay; the two ends do,
  by running TLS inside the stream. `expose` terminates TLS at the service and
  `connect` pins that certificate (`--service-pin`) or verifies it by name
  (`--service-name`), so a curious or compromised relay can drop, delay, or
  misroute a stream but cannot read or alter it. A library user who puts
  plaintext in the stream, or `--passthrough` to a non-TLS target, gives the
  relay that plaintext.
- **How the ends know the relay.** The relay serves one self-signed
  certificate; services and consumers pin its SHA-256 fingerprint. No CA and
  no name check.
- **Recorded traffic and quantum computers.** Every TLS session quictun runs
  (to the relay, and `expose`/`connect` inside the stream) uses the hybrid
  post-quantum key exchange X25519MLKEM768 and nothing else, so a session
  recorded today stays private against a future quantum computer. A peer
  without it, such as quictun 0.1, cannot connect. The one exception is the
  HTTPS to the ACME CA, since Let's Encrypt's API does not have it yet. The
  relay's own certificate is ML-DSA-87.
- **Who may serve a route.** Whoever presents the route's token: 256 random
  bits, compared in constant time, kept in an owner-only file the relay
  refuses to read when another account could have written it. A token holder
  can take the route over, since a newer tunnel replaces the old. Deleting the
  token's line revokes it.
- **Who may reach a route.** Anyone who knows its name. Route names are not
  secrets and the relay does not authenticate consumers; that is the service's
  job, inside the stream.
- **Public names put the CA in the trust path.** With the TCP ingress and a
  CA-issued certificate, a consumer trusts any certificate a public CA issues
  for the name. The relay answers port 443 for that name, so its operator
  could pass the same TLS-ALPN-01 validation the service does. A pinned
  `connect --service-pin` does not have this exposure.
- **Availability.** Unfinished handshakes are bounded by a permit budget and
  a per-address share, connections by relay-wide and per-route caps (see
  [Operating it](#operating-it)). The relay can still refuse or drop anything;
  it is the path.

Report a vulnerability as [SECURITY.md](./SECURITY.md) describes.

## Library use

```toml
[dependencies]
quictun = { git = "https://github.com/no-phux/quictun", tag = "v0.3.0", default-features = false } # x-release-please-version
```

| Piece | What it is |
|---|---|
| `Protocol` | The tunnel ALPN, consumer ALPNs, connection-ID tag, half-close rule, and streams per consumer connection. Nothing names an application; `Protocol::quictun()` is the binary's. |
| `tunnel` | The wire: stream-0 token preamble, close codes, tagged connection ID. |
| `connect` | The client legs: a service's `Tunnel` and a consumer's `dial_route`, pinning the relay's leaf. |
| `relay` | The relay: endpoint, TLS-layer route gate, token store, caps, optional TCP ingress, splice (feature `relay`, default). |
| `forward` | TCP forwarding with TLS at the service: `expose` and `connect` (feature `forward`, default). |
| `acme` | Public certificates for an exposed service by ACME TLS-ALPN-01 through the relay (feature `acme`, default). |
| `pin` | Leaf-certificate pinning by SHA-256 fingerprint. |
| `window` | A congestion-tracked QUIC send window for any quinn writer. |
| `cert`, `secret_file` | Self-signed certificates and owner-only secret files (feature `provision`). |

### Features

| Feature | Default | Adds |
|---|---|---|
| (none) | | The wire, client legs, pinning, send window: what a client build needs. |
| `provision` | | `cert` and `secret_file`, for whoever terminates TLS. |
| `relay` | yes | The relay. Implies `provision`. |
| `forward` | yes | `expose` and `connect`. Implies `provision`. |
| `acme` | with `cli` | ACME certificates for an exposed service. Implies `forward`. |
| `cli` | yes | The `quictun` binary. Implies `relay`, `forward`, and `acme`. |
| `testing` | | `testing::DropProxy`, a UDP proxy that drops packets, for tests. |

### Example

```rust,no_run
use quictun::connect::{RelayAddr, Tunnel, dial_route};
use quictun::relay::{RelayConfig, RelayRuntime, cert_fingerprint, mint_route_token};
use quictun::{CidTag, Protocol};

# async fn demo() -> Result<(), Box<dyn std::error::Error>> {
let protocol = Protocol::new(b"myapp-tunnel/1", b"myapp/1", CidTag(*b"myaT"));

// The relay: three files in a state directory, one UDP port.
let dir = quictun::relay::state_dir("myapp-relay");
let config = RelayConfig::in_dir("0.0.0.0:4433".parse()?, &dir, protocol.clone());
let token = hex::decode(mint_route_token(&config.tokens_path, "laptop")?)?;
let pin = { quictun::relay::ensure_self_signed(&config.cert_path, &config.key_path)?;
            cert_fingerprint(&config.cert_path)? };
tokio::spawn(RelayRuntime::new(config).run_async(std::future::pending()));

// The service: dial out once, then take one stream per consumer.
let relay = RelayAddr { addr: "203.0.113.7:4433".parse()?, pin };
let tunnel = Tunnel::open(&relay, &protocol, &token).await?;
tokio::spawn(async move {
    while let Ok((_send, _recv)) = tunnel.accept().await {
        // Run your TLS server here, over this stream.
    }
});

// A consumer: name the route in the server name.
let (_endpoint, _conn, _send, _recv) = dial_route(&relay, "laptop", b"myapp/1").await?;
# Ok(()) }
```

## Operating it

- **Routes** are lowercase DNS labels: not secrets, not authentication.
- **Route tokens** are 256-bit values, one per line as `<64-char hex> <route>`
  in an owner-only file. Revoke by deleting the line. The relay re-reads the
  file whenever it changes.
- **A newer tunnel for a route replaces the old one** (last-writer-wins); the
  old closes with `RECLAIMED`.
- **On QUIC, unknown routes are refused during the TLS handshake**, before any
  application byte flows, and an enrolled route with no live tunnel closes
  with `ROUTE_OFFLINE`. **On the TCP ingress** the relay just drops the socket
  after reading the ClientHello: no alert, no code.
- **Stalled clients cannot take the relay.** Until a QUIC peer finishes its
  handshake, or a TCP peer's ClientHello names a live route, it holds only a
  handshake permit and its address's share, never a connection slot. Bridged
  TCP sockets use keepalive, so a vanished peer frees its slot.
- **Half-close is the protocol's choice.** `HalfClose::Propagate` (the
  binary's) forwards each FIN and keeps the other direction flowing, as TCP
  does. `HalfClose::EndsBridge` (`Protocol::new`'s default) ends the bridge
  when either direction finishes, for protocols whose peers never half-close.
- **Tenants share fairly.** `--max-conns` caps the relay; `--max-conns-per-route`
  caps one route's concurrent consumers (QUIC and TCP together), and a refused
  QUIC consumer closes with `OVER_CAP`. Consumers are unauthenticated at the
  relay, so anyone who knows a route name can fill its cap; the cap protects
  the other routes, not the route itself. Accounts and billing belong to
  whatever writes the token store.

## Development

```sh
just check    # format, clippy, feature matrix, tests, docs, cargo-deny
```

`just` lists every maintenance task. [AGENTS.md](./AGENTS.md) covers
conventions and how a release is cut; [CHANGELOG.md](./CHANGELOG.md) what each
one changed. The wire is stable within a major version.

quictun began as the relay inside [phux](https://github.com/no-phux/phux),
which still uses it. It depends on nothing of phux's.

## License

Apache-2.0. See [LICENSE](./LICENSE).
