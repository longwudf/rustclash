use super::*;
use crate::config::{
    AppConfig, DeviceRule, GroupKind, LoadBalanceStrategy, Node, RunMode, SubscriptionSource,
};
use std::net::Ipv4Addr;
use tokio::net::UdpSocket;
use tokio::time::timeout;

const PLAY: &[u8] = b"\x01\x23\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x04play\x0agoogleapis\x03com\x00\x00\x01\x00\x01";

async fn fixture() -> (Arc<AppState>, AppConfig, TcpListener) {
    let dns = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let dir = std::env::temp_dir().join(format!("r3-{}", rand::random::<u64>()));
    let state = AppState::init(
        "127.0.0.1".parse().unwrap(),
        dns.local_addr().unwrap(),
        dir.clone(),
        dir,
        String::new(),
    );
    tokio::spawn(async move {
        let mut buf = [0; 512];
        loop {
            let (n, peer) = dns.recv_from(&mut buf).await.unwrap();
            let mut ans = buf[..n].to_vec();
            ans[2] = 0x81;
            ans[3] = 0x80;
            if ans[n - 3] == 1 {
                ans[7] = 1;
                ans.extend_from_slice(&[192, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 127, 0, 0, 1]);
            }
            dns.send_to(&ans, peer).await.unwrap();
        }
    });
    let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut cfg = AppConfig::default();
    cfg.enabled = true;
    cfg.sniff.enabled = false;
    cfg.sources.push(SubscriptionSource {
        nodes: ["node-a", "node-b"]
            .iter()
            .map(|name| Node {
                name: name.to_string(),
                kind: "socks5".into(),
                server: "127.0.0.1".into(),
                port: proxy.local_addr().unwrap().port(),
                dialer_proxy: Some("DIRECT".into()),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    });
    cfg.groups[0].selected = Some("node-a".into());
    cfg.devices.push(DeviceRule {
        key: "192.168.1.9".into(),
        label: String::new(),
        target: "DIRECT".into(),
    });
    state.apply_config(cfg.clone(), false).unwrap();
    (state, cfg, proxy)
}

async fn mapped(state: &AppState, port: u16) -> SocketAddr {
    let response = state.dns.handle_query(PLAY).await.unwrap();
    let addr = Ipv4Addr::from(<[u8; 4]>::try_from(&response[response.len() - 4..]).unwrap());
    assert_eq!(addr.octets()[..2], [198, 18]);
    SocketAddr::new(addr.into(), port)
}

// Only the kernel's original-destination lookup is simulated. Both TCP legs,
// SOCKS negotiation, the DNS responder and the production relay are real.
async fn open(state: &Arc<AppState>, dest: SocketAddr, peer: &str) -> TcpStream {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap())
        .await
        .unwrap();
    let (stream, _) = listener.accept().await.unwrap();
    tokio::spawn(redirect_to(
        stream,
        peer.parse().unwrap(),
        dest,
        state.clone(),
    ));
    client
}

async fn accept_proxy(proxy: &TcpListener) -> TcpStream {
    let (mut stream, _) = proxy.accept().await.unwrap();
    let mut hello = [0; 3];
    stream.read_exact(&mut hello).await.unwrap();
    assert_eq!(hello, [5, 1, 0]);
    stream.write_all(&[5, 0]).await.unwrap();
    let mut header = [0; 5];
    stream.read_exact(&mut header).await.unwrap();
    assert_eq!(&header[..4], &[5, 1, 0, 3]);
    let mut host = vec![0; header[4] as usize];
    stream.read_exact(&mut host).await.unwrap();
    assert_eq!(host, b"play.googleapis.com");
    stream.read_u16().await.unwrap();
    stream
        .write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])
        .await
        .unwrap();
    stream
}

async fn exchange(client: &mut TcpStream, remote: &mut TcpStream) {
    client.write_all(b"a").await.unwrap();
    assert_eq!(remote.read_u8().await.unwrap(), b'a');
    remote.write_all(b"b").await.unwrap();
    assert_eq!(client.read_u8().await.unwrap(), b'b');
}

async fn closed(client: &mut TcpStream) {
    let result = timeout(Duration::from_millis(500), client.read(&mut [0]))
        .await
        .unwrap();
    assert!(
        matches!(result, Ok(0)) || result.unwrap_err().kind() == io::ErrorKind::ConnectionReset
    );
}

#[tokio::test(flavor = "current_thread")]
async fn play_reuses_cached_address_and_only_changed_tcp_flows_close() {
    timeout(Duration::from_secs(5), async {
        let (state, mut cfg, proxy) = fixture().await;
        let direct = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let dest = mapped(&state, direct.local_addr().unwrap().port()).await;
        let mut keep = open(&state, dest, "192.168.1.9:4000").await;
        let mut local = direct.accept().await.unwrap().0;
        exchange(&mut keep, &mut local).await;
        let mut play = open(&state, dest, "192.168.1.8:4001").await;
        let mut upstream = accept_proxy(&proxy).await;
        exchange(&mut play, &mut upstream).await;
        for mode in [RunMode::Global, RunMode::Rule] {
            cfg.mode = mode;
            state.apply_config(cfg.clone(), false).unwrap();
            exchange(&mut play, &mut upstream).await;
        }
        cfg.mode = RunMode::Direct;
        state.apply_config(cfg.clone(), false).unwrap();
        closed(&mut play).await;
        closed(&mut upstream).await;
        exchange(&mut keep, &mut local).await;
        assert_eq!(mapped(&state, dest.port()).await, dest);
        let mut play = open(&state, dest, "192.168.1.8:4002").await;
        let mut real = direct.accept().await.unwrap().0;
        exchange(&mut play, &mut real).await;
        cfg.mode = RunMode::Rule;
        state.apply_config(cfg.clone(), false).unwrap();
        closed(&mut play).await;
        exchange(&mut keep, &mut local).await;
        // Replay the cached address without a new client DNS lookup.
        let mut play = open(&state, dest, "192.168.1.8:4003").await;
        let mut upstream = accept_proxy(&proxy).await;
        exchange(&mut play, &mut upstream).await;
        cfg.groups[0].selected = Some("node-b".into());
        state.apply_config(cfg.clone(), false).unwrap();
        closed(&mut play).await;
        exchange(&mut keep, &mut local).await;
        assert_eq!(state.telemetry.snapshot_flows().len(), 1);
        assert_eq!(state.telemetry.failed.load(Ordering::Relaxed), 0);
        state.telemetry.disconnect_all();
        closed(&mut keep).await;
        assert_eq!(state.dns.fake_pool.lock().unwrap().flush(), 1);
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "current_thread")]
async fn pause_cancels_stalled_handshake_even_if_immediately_resumed() {
    timeout(Duration::from_secs(3), async {
        let (state, mut cfg, proxy) = fixture().await;
        let mut play = open(&state, mapped(&state, 443).await, "192.168.1.8:4001").await;
        let mut pending = proxy.accept().await.unwrap().0;
        pending.read_exact(&mut [0; 3]).await.unwrap();
        cfg.enabled = false;
        state.apply_config(cfg.clone(), false).unwrap();
        cfg.enabled = true;
        state.apply_config(cfg, false).unwrap();
        closed(&mut play).await;
        closed(&mut pending).await;
        assert!(state.telemetry.snapshot_flows().is_empty());
        assert_eq!(state.telemetry.opened.load(Ordering::Relaxed), 0);
        assert_eq!(state.telemetry.active.load(Ordering::Relaxed), 0);
        assert_eq!(state.telemetry.failed.load(Ordering::Relaxed), 0);
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "current_thread")]
async fn mixed_clients_relay_and_recheck_their_actual_exit() {
    timeout(Duration::from_secs(4), async {
        let (state, mut cfg, proxy) = fixture().await;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut clients = Vec::new();
        for protocol in ["connect", "http", "socks"] {
            let mut client = TcpStream::connect(listener.local_addr().unwrap()).await.unwrap();
            let (server, peer) = listener.accept().await.unwrap();
            tokio::spawn(handle_mixed_conn(server, peer, state.clone(), cfg.mixed.clone()));
            match protocol {
                "connect" => client.write_all(b"CONNECT play.googleapis.com:443 HTTP/1.1\r\n\r\nx").await.unwrap(),
                "http" => client.write_all(b"GET http://play.googleapis.com/app HTTP/1.1\r\nHost: play.googleapis.com\r\nProxy-Connection: keep-alive\r\n\r\n").await.unwrap(),
                _ => {
                    client.write_all(&[5,1,0]).await.unwrap();
                    let mut greeting = [0;2];
                    client.read_exact(&mut greeting).await.unwrap();
                    assert_eq!(greeting, [5,0]);
                    client.write_all(b"\x05\x01\x00\x03\x13play.googleapis.com\x01\xbb").await.unwrap();
                }
            }
            let mut remote = accept_proxy(&proxy).await;
            match protocol {
                "connect" => {
                    let response = b"HTTP/1.1 200 Connection Established\r\n\r\n";
                    let mut received = vec![0;response.len()];
                    client.read_exact(&mut received).await.unwrap();
                    assert_eq!(received, response);
                    assert_eq!(remote.read_u8().await.unwrap(), b'x');
                }
                "http" => {
                    let request = b"GET /app HTTP/1.1\r\nHost: play.googleapis.com\r\n\r\n";
                    let mut received = vec![0;request.len()];
                    remote.read_exact(&mut received).await.unwrap();
                    assert_eq!(received, request);
                }
                _ => {
                    let mut reply = [0;10];
                    client.read_exact(&mut reply).await.unwrap();
                    assert_eq!(&reply[..2], &[5,0]);
                }
            }
            exchange(&mut client, &mut remote).await;
            clients.push((client, remote));
        }
        cfg.mode = RunMode::Global;
        state.apply_config(cfg.clone(), false).unwrap();
        for (client, remote) in &mut clients {
            exchange(client, remote).await;
        }
        cfg.mode = RunMode::Direct;
        state.apply_config(cfg, false).unwrap();
        for (client, remote) in &mut clients {
            closed(client).await;
            closed(remote).await;
        }
        assert_eq!(state.telemetry.active.load(Ordering::Relaxed), 0);
        assert_eq!(state.telemetry.opened.load(Ordering::Relaxed), 3);
    }).await.unwrap();
}

#[tokio::test(flavor = "current_thread")]
async fn round_robin_and_fixed_mixed_exit_survive_unrelated_edits() {
    let (state, mut cfg, _proxy) = fixture().await;
    cfg.groups[0].kind = GroupKind::LoadBalance;
    cfg.groups[0].strategy = LoadBalanceStrategy::RoundRobin;
    cfg.groups[0].proxies = vec!["node-a".into(), "node-b".into()];
    cfg.mixed.use_rules = false;
    cfg.mixed.exit_target = "PROXY".into();
    state.apply_config(cfg.clone(), false).unwrap();
    let route = FlowRoute::mixed(
        &state,
        TargetAddr::Domain("play.googleapis.com".into(), 443),
        "192.168.1.8".parse().unwrap(),
    );
    let resolve = || {
        route.resolve(
            &state.rules.read().unwrap(),
            &state.proxies.read().unwrap(),
            &cfg.mixed,
            None,
        )
    };
    let (out, chain, desc) = resolve();
    assert_eq!(out.name(), "node-a");
    let (_, _, _, mut close) = state.telemetry.register_flow(
        route.clone(),
        chain,
        out.name().into(),
        desc,
        "HTTP CONNECT".into(),
    );
    cfg.mode = RunMode::Direct;
    state.apply_config(cfg.clone(), false).unwrap();
    state.recheck_routes();
    assert!(matches!(
        close.try_recv(),
        Err(tokio::sync::oneshot::error::TryRecvError::Empty)
    ));
    assert_eq!(resolve().0.name(), "node-b");
    cfg.mixed.use_rules = true;
    state.apply_config(cfg, false).unwrap();
    close.try_recv().unwrap();
}
