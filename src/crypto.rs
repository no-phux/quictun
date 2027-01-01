//! The TLS crypto every quictun endpoint uses.

/// AWS-LC's provider with post-quantum X25519MLKEM768 as the only key
/// exchange.
///
/// There is no classical fallback: a peer without the hybrid fails the
/// handshake, so nothing recorded on the way can be opened later by breaking an
/// elliptic curve. The hybrid stays sealed if either half falls.
///
/// Both rustls backends are compiled in, so rustls cannot pick a process
/// default: every config names this provider (clippy.toml bans the builders
/// that would not).
#[must_use]
pub fn provider() -> rustls::crypto::CryptoProvider {
    use rustls::crypto::aws_lc_rs;
    rustls::crypto::CryptoProvider {
        kx_groups: vec![aws_lc_rs::kx_group::X25519MLKEM768],
        ..aws_lc_rs::default_provider()
    }
}

/// [`provider`], and X25519 for a public server that has no hybrid yet.
///
/// Only for the ACME CA's own HTTPS: Let's Encrypt's API refuses the hybrid (as
/// of December 2026). What passes there is signed, and public in the end.
#[cfg(feature = "acme")]
pub(crate) fn public_web_provider() -> rustls::crypto::CryptoProvider {
    let mut provider = provider();
    provider
        .kx_groups
        .push(rustls::crypto::aws_lc_rs::kx_group::X25519);
    provider
}

#[cfg(test)]
mod tests {
    /// The group a pinned client and `server` agree on, handshaking in
    /// memory, or why they agree on none.
    #[cfg(feature = "provision")]
    fn negotiated(
        server: rustls::ServerConfig,
        pin: &str,
    ) -> Result<rustls::NamedGroup, rustls::Error> {
        use std::sync::Arc;

        let client = crate::pin::stream_client_config(pin).unwrap();
        let name = rustls::pki_types::ServerName::try_from("route").unwrap();
        let mut client = rustls::ClientConnection::new(Arc::new(client), name).unwrap();
        let mut server = rustls::ServerConnection::new(Arc::new(server)).unwrap();
        while client.is_handshaking() || server.is_handshaking() {
            let mut wire = Vec::new();
            client.write_tls(&mut wire).unwrap();
            // One read takes 4 KiB at most, and an ML-DSA flight is longer.
            let mut unread = wire.as_slice();
            while !unread.is_empty() {
                server.read_tls(&mut unread).unwrap();
                server.process_new_packets()?;
            }
            wire.clear();
            server.write_tls(&mut wire).unwrap();
            let mut unread = wire.as_slice();
            while !unread.is_empty() {
                client.read_tls(&mut unread).unwrap();
                client.process_new_packets()?;
            }
        }
        Ok(client.negotiated_key_exchange_group().unwrap().name())
    }

    #[cfg(feature = "provision")]
    #[test]
    fn quictun_endpoints_take_only_post_quantum() {
        let dir = tempfile::tempdir().unwrap();
        let ours = crate::testing::server_tls(dir.path(), None);
        let certs = crate::cert::load_certs(&dir.path().join("cert.pem")).unwrap();
        let pin = crate::pin::fingerprint(&certs[0]);
        assert_eq!(
            negotiated(ours, &pin).unwrap(),
            rustls::NamedGroup::X25519MLKEM768
        );

        let classical = rcgen::generate_simple_self_signed(vec!["route".to_owned()]).unwrap();
        let mut elliptic = rustls::crypto::aws_lc_rs::default_provider();
        elliptic.kx_groups = vec![
            rustls::crypto::aws_lc_rs::kx_group::X25519,
            rustls::crypto::aws_lc_rs::kx_group::SECP256R1,
        ];
        let old = rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(elliptic))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![classical.cert.der().clone()],
                rustls::pki_types::PrivateKeyDer::Pkcs8(
                    classical.signing_key.serialize_der().into(),
                ),
            )
            .unwrap();
        assert_eq!(
            negotiated(old, &pin).unwrap_err(),
            rustls::Error::PeerIncompatible(rustls::PeerIncompatible::NoKxGroupsInCommon)
        );
    }
}
