//! Local TLS test data is public, for tests only. The disposable CA key was discarded.
//! The production agent exclusively uses WebPKI roots. No global trust store changes.
use super::*;
use rustls::{
    ServerConfig, ServerConnection, StreamOwned,
    pki_types::{CertificateDer, PrivatePkcs8KeyDer},
};
use std::{
    io::{ErrorKind, Read, Write},
    net::TcpListener,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

fn exercise(trust_test_ca: bool) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let config = ServerConfig::builder_with_provider(Arc::new(rustls_rustcrypto::provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(
                include_bytes!("loopback.der").to_vec(),
            )],
            PrivatePkcs8KeyDer::from(include_bytes!("loopback-test-only.pk8").to_vec()).into(),
        )
        .unwrap();
    let handle = thread::spawn(move || {
        listener.set_nonblocking(true).unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        let socket = loop {
            match listener.accept() {
                Ok((s, _)) => break s,
                Err(e) if e.kind() == ErrorKind::WouldBlock && Instant::now() < until => {
                    thread::sleep(Duration::from_millis(5))
                }
                Err(e) => panic!("TLS client did not connect {e}"),
            }
        };
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        socket
            .set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let server = ServerConnection::new(Arc::new(config)).unwrap();
        let mut stream = StreamOwned::new(server, socket);
        let mut request = Vec::new();
        while request.len() < 16384 && !request.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            if let Err(err) = stream.read_exact(&mut byte) {
                assert!(!trust_test_ca, "{err}");
                return;
            }
            request.push(byte[0]);
        }
        assert!(trust_test_ca && request.starts_with(b"GET /tls HTTP/1.1\r\n"));
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 6\r\nConnection: close\r\n\r\nsecure").unwrap();
        stream.flush().unwrap();
    });
    let mut page = Runtime::new(&format!("https://{addr}/"), "").unwrap();
    if trust_test_ca {
        let mut network = Network::new(page.state.base.clone());
        network.root = Some(include_bytes!("test-root.der").to_vec());
        page.set_transport(Some(network.transport()));
    } else {
        page.set_network_enabled(true);
    }
    assert!(
        page.eval(
            "void fetch('/tls').then(r=>r.text()).catch(e=>e.name).then(v=>globalThis.outcome=v)"
        )
        .passed()
    );
    let completion = page.advance(5, 20);
    assert!(completion.passed(), "{completion:?}");
    handle.join().unwrap();
    assert_eq!(
        page.eval("outcome").value,
        if trust_test_ca { "secure" } else { "TypeError" }
    );
}
#[test]
fn local_https_checks_certificate_trust_and_body() {
    thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            exercise(false);
            exercise(true);
        })
        .unwrap()
        .join()
        .unwrap();
}
#[test]
fn https_negotiates_h2_and_reads_data() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let mut config = ServerConfig::builder_with_provider(Arc::new(rustls_rustcrypto::provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(
                include_bytes!("loopback.der").to_vec(),
            )],
            PrivatePkcs8KeyDer::from(include_bytes!("loopback-test-only.pk8").to_vec()).into(),
        )
        .unwrap();
    config.alpn_protocols = vec![b"h2".to_vec()];
    let handle = thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async move {
                tokio::time::timeout(Duration::from_secs(10), async move {
                    let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                    let (socket, _) = listener.accept().await.unwrap();
                    let stream = tokio_rustls::TlsAcceptor::from(Arc::new(config))
                        .accept(socket)
                        .await
                        .unwrap();
                    assert_eq!(stream.get_ref().1.alpn_protocol(), Some(&b"h2"[..]));
                    let mut session = h2::server::handshake(stream).await.unwrap();
                    let (req, mut send) = session.accept().await.unwrap().unwrap();
                    assert_eq!(req.uri().path(), "/h2");
                    let mut body = send
                        .send_response(
                            http::Response::builder().status(200).body(()).unwrap(),
                            false,
                        )
                        .unwrap();
                    body.send_data("over h2".into(), true).unwrap();
                    drop(body);
                    drop(send);
                    drop(req);
                    session.graceful_shutdown();
                    let _ = std::future::poll_fn(|cx| session.poll_closed(cx)).await;
                })
                .await
                .unwrap();
            });
    });
    let url = Url::parse(&format!("https://{addr}/h2")).unwrap();
    let mut client = Network::new(url.clone());
    client.root = Some(include_bytes!("test-root.der").to_vec());
    let reply = client.exchange(&url, Request::default()).unwrap();
    assert_eq!(reply.body, b"over h2");
    drop(client);
    handle.join().unwrap();
}
