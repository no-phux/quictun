//! The TLS crypto every quictun endpoint uses.

/// Ring's provider with post-quantum X25519MLKEM768 offered first.
///
/// A session recorded today stays private against a future quantum computer.
/// A peer without it falls back to ring's X25519.
///
/// Both rustls backends are compiled in, so rustls cannot pick a process
/// default: every config names this provider (clippy.toml bans the builders
/// that would not).
#[must_use]
pub fn provider() -> rustls::crypto::CryptoProvider {
    let mut provider = rustls::crypto::ring::default_provider();
    provider
        .kx_groups
        .insert(0, rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768);
    provider
}

#[cfg(test)]
mod tests {
    #[test]
    fn post_quantum_is_offered_first() {
        let groups = super::provider().kx_groups;
        assert_eq!(
            groups.first().map(|group| group.name()),
            Some(rustls::NamedGroup::X25519MLKEM768)
        );
        assert!(
            groups
                .iter()
                .any(|group| group.name() == rustls::NamedGroup::X25519)
        );
    }

    /// The group a pinned client and `server` agree on, handshaking in
    /// memory.
    #[cfg(feature = "provision")]
    fn negotiated(server: rustls::ServerConfig, pin: &str) -> rustls::NamedGroup {
        use std::sync::Arc;

        let client = crate::pin::stream_client_config(pin).unwrap();
        let name = rustls::pki_types::ServerName::try_from("route").unwrap();
        let mut client = rustls::ClientConnection::new(Arc::new(client), name).unwrap();
        let mut server = rustls::ServerConnection::new(Arc::new(server)).unwrap();
        while client.is_handshaking() || server.is_handshaking() {
            let mut wire = Vec::new();
            client.write_tls(&mut wire).unwrap();
            server.read_tls(&mut wire.as_slice()).unwrap();
            server.process_new_packets().unwrap();
            wire.clear();
            server.write_tls(&mut wire).unwrap();
            client.read_tls(&mut wire.as_slice()).unwrap();
            client.process_new_packets().unwrap();
        }
        client.negotiated_key_exchange_group().unwrap().name()
    }

    #[cfg(feature = "provision")]
    #[test]
    fn quictun_endpoints_negotiate_post_quantum_and_old_peers_fall_back() {
        let dir = tempfile::tempdir().unwrap();
        let ours = crate::testing::server_tls(dir.path(), None);
        let certs = crate::cert::load_certs(&dir.path().join("cert.pem")).unwrap();
        let pin = crate::pin::fingerprint(&certs[0]);
        assert_eq!(negotiated(ours, &pin), rustls::NamedGroup::X25519MLKEM768);

        let old = rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            certs,
            crate::cert::load_key(&dir.path().join("key.pem")).unwrap(),
        )
        .unwrap();
        assert_eq!(negotiated(old, &pin), rustls::NamedGroup::X25519);
    }
}
