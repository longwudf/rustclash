use super::*;
use crate::config::{Node, SubscriptionSource};
use crate::state::AppState;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

fn node(name: &str, port: u16) -> Node {
    Node {
        name: name.into(),
        kind: "http".into(),
        server: "127.0.0.1".into(),
        port,
        dialer_proxy: Some("DIRECT".into()),
        ..Default::default()
    }
}

fn config() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.enabled = true;
    cfg.sources.push(SubscriptionSource {
        id: "one".into(),
        nodes: vec![node("a", 1), node("b", 2)],
        ..Default::default()
    });
    cfg
}

fn build(cfg: &AppConfig) -> ProxyManager {
    ProxyManager::build(cfg, "127.0.0.1:1".parse().unwrap())
}

#[test]
fn fastest_threshold_failure_recovery_and_ordered_fallback() {
    let pm = build(&config());
    let auto = &pm.groups["AUTO"];
    let fallback = &pm.groups["FALLBACK"];
    for (a, b, fastest, first) in [
        (61, 60, "b", "a"), // first sample always picks the minimum
        (10, 60, "b", "a"), // exactly 50ms faster: retain the current exit
        (9, 60, "a", "a"),
        (-1, 200, "b", "b"), // failed exit ignores threshold
        (-1, -1, "b", "b"),
        (40, 41, "a", "a"), // both recovered
        (60, 60, "a", "a"),
    ] {
        let results = HashMap::from([("a".into(), a), ("b".into(), b)]);
        auto.finish_check(&results);
        fallback.finish_check(&results);
        assert_eq!(*auto.current.read().unwrap(), fastest);
        assert_eq!(*fallback.current.read().unwrap(), first);
    }
}

#[test]
fn source_scope_refresh_duplicates_and_no_cross_source_fallback() {
    let mut cfg = config();
    cfg.sources.push(SubscriptionSource {
        id: "two".into(),
        nodes: vec![node("a", 3), node("other", 4)],
        ..Default::default()
    });
    let group = &mut cfg.groups[1];
    group.source_id = Some("one".into());
    group.proxies = vec!["other".into()];
    group.exclude_filter = Some("^b$".into());
    let pm = build(&cfg);
    assert_eq!(pm.groups["AUTO"].members, ["a [one]"]);
    assert_eq!(pm.resolve("AUTO", "").0.name(), "a [one]");
    cfg.sources[0].nodes.push(node("new", 5));
    let updated = build(&cfg);
    updated.inherit_runtime(&pm);
    assert_eq!(updated.groups["AUTO"].members, ["a [one]", "new"]);
    cfg.sources.remove(0);
    let empty = build(&cfg);
    assert!(empty.groups["AUTO"].members.is_empty());
    assert_eq!(empty.resolve("AUTO", "").0.name(), "REJECT");
    assert!(!empty.due_groups("PROXY").contains(&"AUTO".to_string()));
}

#[test]
fn lazy_nested_active_groups_intervals_overrides_and_preserved_config() {
    let mut cfg = config();
    cfg.urltest_tolerance = 12;
    cfg.urltest_interval = 45;
    cfg.groups[1].tolerance = 0;
    let pm = build(&cfg);
    assert_eq!(pm.due_groups("PROXY"), ["AUTO"]);
    assert!(pm.due_groups("DIRECT").is_empty());
    pm.note_use(&["FALLBACK".into(), "a".into()]);
    assert_eq!(pm.due_groups("PROXY"), ["AUTO", "FALLBACK"]);
    let auto = &pm.groups["AUTO"];
    *auto.last_check.write().unwrap() = now_secs() - 20;
    assert_eq!(pm.due_groups("PROXY"), ["FALLBACK"]);
    assert_eq!(auto.tolerance, 12);
    assert_eq!(auto.interval, 45);
    assert_eq!(pm.snapshots()[1].config.tolerance, 0);
    cfg.urltest_tolerance = 0;
    cfg.urltest_interval = 0;
    let rebuilt = build(&cfg);
    assert_eq!(rebuilt.groups["AUTO"].tolerance, 0);
    assert_eq!(rebuilt.groups["AUTO"].interval, 300);
}

#[derive(Default)]
struct Gauge {
    active: AtomicUsize,
    peak: AtomicUsize,
    hits: AtomicUsize,
}

// A real loopback HTTP proxy answers CONNECT, then the HTTP probe itself.
// A negative delay simulates an unavailable outbound.
async fn mock(delay: Arc<std::sync::atomic::AtomicI64>, gauge: Arc<Gauge>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let gauge = gauge.clone();
            let ms = delay.load(Ordering::Relaxed);
            tokio::spawn(async move {
                let mut io = BufReader::new(stream);
                let mut line = String::new();
                loop {
                    line.clear();
                    if io.read_line(&mut line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    if line == "\r\n" {
                        break;
                    }
                }
                gauge.hits.fetch_add(1, Ordering::Relaxed);
                if ms < 0 {
                    return;
                }
                if io.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.is_err() {
                    return;
                }
                line.clear();
                if io.read_line(&mut line).await.unwrap_or(0) == 0 {
                    return;
                }
                assert_eq!(line, "GET /generate_204 HTTP/1.1\r\n");
                loop {
                    line.clear();
                    if io.read_line(&mut line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    if line == "\r\n" {
                        break;
                    }
                }
                let active = gauge.active.fetch_add(1, Ordering::Relaxed) + 1;
                gauge.peak.fetch_max(active, Ordering::Relaxed);
                tokio::time::sleep(Duration::from_millis(ms as u64)).await;
                gauge.active.fetch_sub(1, Ordering::Relaxed);
                let _ = io.write_all(b"HTTP/1.1 204 No Content\r\n\r\n").await;
            });
        }
    });
    port
}

fn state(cfg: AppConfig) -> Arc<AppState> {
    let path = std::env::temp_dir().join(format!("auto-{}", rand::random::<u64>()));
    let app = AppState::init(
        "127.0.0.1".parse().unwrap(),
        "127.0.0.1:1".parse().unwrap(),
        path.clone(),
        path,
        String::new(),
    );
    app.apply_config(cfg, false).unwrap();
    app
}

const TEST_URL: &str = "http://local.test/generate_204";

#[tokio::test(flavor = "current_thread")]
async fn all_members_including_33rd_share_four_concurrent_probes() {
    let gauge = Arc::new(Gauge::default());
    let slow = mock(Arc::new(15.into()), gauge.clone()).await;
    let fast = mock(Arc::new(0.into()), gauge.clone()).await;
    let mut cfg = config();
    cfg.groups[1].url = TEST_URL.into();
    cfg.groups[2].url = TEST_URL.into();
    cfg.sources[0].nodes = (1..=33)
        .map(|i| node(&format!("n{i}"), if i == 33 { fast } else { slow }))
        .collect();
    let app = state(cfg);
    let (one, two) = tokio::join!(app.check_group("AUTO"), app.check_group("FALLBACK"));
    assert_eq!(one.unwrap().len(), 33);
    assert_eq!(two.unwrap().len(), 33);
    assert_eq!(gauge.hits.load(Ordering::Relaxed), 66);
    assert_eq!(gauge.peak.load(Ordering::Relaxed), 4);
    let pm = app.proxies.read().unwrap();
    assert_eq!(pm.resolve("PROXY", "").0.name(), "n33");
    assert_eq!(pm.resolve("FALLBACK", "").0.name(), "n1");
}

#[tokio::test(flavor = "current_thread")]
async fn scheduled_switch_handles_slow_failure_pause_and_stale_results() {
    let gauge = Arc::new(Gauge::default());
    let a = Arc::new(std::sync::atomic::AtomicI64::new(90));
    let b = Arc::new(std::sync::atomic::AtomicI64::new(1));
    let mut cfg = config();
    cfg.groups[1].url = TEST_URL.into();
    cfg.sources[0].nodes[0].port = mock(a.clone(), gauge.clone()).await;
    cfg.sources[0].nodes[1].port = mock(b.clone(), gauge.clone()).await;
    let app = state(cfg.clone());
    let check = |expected: &'static str| {
        let app = app.clone();
        async move {
            let serial = app.serial.load(Ordering::Relaxed);
            *app.proxies.read().unwrap().groups["AUTO"]
                .last_check
                .write()
                .unwrap() = 0;
            app.schedule_checks();
            tokio::time::timeout(Duration::from_secs(2), async {
                while app.serial.load(Ordering::Relaxed) == serial {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .unwrap();
            assert_eq!(
                app.proxies.read().unwrap().resolve("PROXY", "").0.name(),
                expected
            );
        }
    };
    check("b").await;
    a.store(1, Ordering::Relaxed);
    b.store(100, Ordering::Relaxed);
    check("a").await;
    a.store(-1, Ordering::Relaxed);
    check("b").await;
    b.store(-1, Ordering::Relaxed);
    check("b").await;
    assert_eq!(gauge.hits.load(Ordering::Relaxed), 8);
    b.store(300, Ordering::Relaxed);
    let pending = app.check_group("AUTO");
    let pause = async {
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(app.check_group("AUTO").await.is_err());
        cfg.enabled = false;
        app.apply_config(cfg, false).unwrap();
        app.schedule_checks();
    };
    let (cancelled, _) = tokio::join!(pending, pause);
    assert!(cancelled.unwrap_err().contains("取消"));
    assert_eq!(gauge.hits.load(Ordering::Relaxed), 10);
}
