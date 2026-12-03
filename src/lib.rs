//! A blind QUIC tunnel relay.
//!
//! A service behind NAT dials **out** and registers a tunnel for a route;
//! consumers dial **in** naming the route in the TLS server name. Per
//! consumer the relay opens one stream over the tunnel and splices the two
//! without reading them. What the peers run inside (their own TLS, ideally)
//! is opaque: the relay routes on one label and forwards bytes.
//!
//! Versus TCP over a WebSocket bridge, QUIC gives each consumer its own
//! stream (no head-of-line blocking across the tunnel), survives the
//! service's address changing (migration), and puts both legs on one UDP
//! endpoint and handshake budget.
//!
//! - [`Protocol`]: a deployment's ALPNs, connection-ID tag, and policies.
//!   Nothing here names an application.
//! - [`tunnel`]: the wire (stream-0 token preamble, close codes, CID tag).
//! - [`connect`]: the client legs, a service's [`connect::Tunnel`] and a
//!   consumer's [`connect::dial_route`], pinning the relay's leaf ([`pin`]).
//! - [`relay`] (feature `relay`): the relay, with an optional TCP ingress
//!   for clients that cannot speak QUIC.
//! - [`forward`] (feature `forward`): TCP forwarding with TLS end to end;
//!   what `expose` and `connect` run.
//! - [`window`]: the congestion-tracked send window the relay holds its
//!   consumer writers to; for any quinn writer on a slow path.
//! - [`cert`], [`secret_file`] (feature `provision`): self-signed
//!   certificates and owner-only secret files.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(rustdoc::private_intra_doc_links)]

#[cfg(feature = "acme")]
pub mod acme;
#[cfg(feature = "provision")]
pub mod cert;
pub mod connect;
#[cfg(feature = "forward")]
pub mod forward;
pub mod pin;
#[cfg(feature = "relay")]
pub mod relay;
#[cfg(feature = "provision")]
pub mod secret_file;
#[cfg(feature = "relay")]
mod splice;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod tunnel;
pub mod window;

pub use tunnel::CidTag;
pub use window::{SendWindow, TrackedSend};

/// Compiles the README's example, so the published front page cannot rot.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

/// What a bridge does when one direction reaches end of stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HalfClose {
    /// Forward the FIN and end the whole bridge: the other direction stops.
    /// Frees a bridge as soon as either peer is done, for protocols whose
    /// peers never half-close.
    #[default]
    EndsBridge,
    /// Forward the FIN and keep the other direction flowing, as TCP does: a
    /// client can half-close and still read the whole reply.
    Propagate,
}

/// Streams one `quictun` consumer connection may open at once: one per
/// forwarded TCP connection in `connect`.
pub const QUICTUN_CONSUMER_STREAMS: u32 = 256;

/// What makes a relay deployment its own: the tunnel ALPN, the consumer
/// ALPNs, and the initial connection-ID tag.
///
/// The negotiated ALPN alone decides a leg, never the bytes a peer sends, so
/// the tunnel ALPN must differ from every consumer ALPN ([`Self::validate`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Protocol {
    /// The ALPN a service's tunnel offers.
    pub tunnel_alpn: Vec<u8>,
    /// The ALPNs a consumer may offer; the relay admits any and forwards
    /// blindly.
    pub consumer_alpns: Vec<Vec<u8>>,
    /// Tag on a tunnel dial's initial destination connection ID, so the
    /// relay picks the tunnel's flow control before the handshake.
    pub cid_tag: CidTag,
    /// What a bridge does when one direction finishes.
    pub half_close: HalfClose,
    /// Streams one consumer connection may have bridged at once. `1` bridges
    /// only the first and refuses the rest, for a service that treats each
    /// tunnel stream as its own authenticated consumer. Above one, every
    /// stream gets its own tunnel stream, so a client reuses one connection
    /// and one handshake for many requests.
    pub consumer_streams: u32,
}

impl Protocol {
    /// A single-consumer-ALPN protocol whose bridges end when either direction
    /// finishes ([`HalfClose::EndsBridge`]), bridging one stream per consumer.
    #[must_use]
    pub fn new(tunnel_alpn: &[u8], consumer_alpn: &[u8], cid_tag: CidTag) -> Self {
        Self {
            tunnel_alpn: tunnel_alpn.to_vec(),
            consumer_alpns: vec![consumer_alpn.to_vec()],
            cid_tag,
            half_close: HalfClose::EndsBridge,
            consumer_streams: 1,
        }
    }

    /// The protocol the `quictun` binary speaks: `quictun-tunnel/1` for
    /// tunnels, `quictun/1` for consumers, tag `qtnT`, TCP half-close
    /// ([`HalfClose::Propagate`]), and [`QUICTUN_CONSUMER_STREAMS`].
    #[must_use]
    pub fn quictun() -> Self {
        Self {
            half_close: HalfClose::Propagate,
            consumer_streams: QUICTUN_CONSUMER_STREAMS,
            ..Self::new(b"quictun-tunnel/1", b"quictun/1", CidTag(*b"qtnT"))
        }
    }

    /// Check the ALPNs can decide a leg: none empty, at least one consumer
    /// ALPN, the tunnel ALPN never among them, and at least one stream.
    ///
    /// # Errors
    ///
    /// The rule broken.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.tunnel_alpn.is_empty() {
            return Err("the tunnel ALPN is empty");
        }
        if self.consumer_alpns.is_empty() {
            return Err("no consumer ALPN");
        }
        if self.consumer_alpns.iter().any(Vec::is_empty) {
            return Err("a consumer ALPN is empty");
        }
        if self.consumer_alpns.contains(&self.tunnel_alpn) {
            return Err("the tunnel ALPN is also a consumer ALPN");
        }
        if self.consumer_streams == 0 {
            return Err("a consumer must be allowed at least one stream");
        }
        Ok(())
    }

    /// Whether `alpn` is one of [`Self::consumer_alpns`].
    #[must_use]
    pub fn is_consumer_alpn(&self, alpn: &[u8]) -> bool {
        self.consumer_alpns.iter().any(|offered| offered == alpn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_protocol_must_tell_its_legs_apart() {
        let tag = CidTag(*b"test");
        assert!(Protocol::new(b"t/1", b"c/1", tag).validate().is_ok());
        assert!(Protocol::new(b"", b"c/1", tag).validate().is_err());
        assert!(Protocol::new(b"t/1", b"", tag).validate().is_err());
        assert!(Protocol::new(b"same", b"same", tag).validate().is_err());
        let mut none = Protocol::new(b"t/1", b"c/1", tag);
        none.consumer_alpns.clear();
        assert!(none.validate().is_err());
        let mut two = Protocol::new(b"t/1", b"c/1", tag);
        two.consumer_alpns.push(b"h3".to_vec());
        assert!(two.validate().is_ok());
        assert!(two.is_consumer_alpn(b"h3") && !two.is_consumer_alpn(b"t/1"));
    }
}
