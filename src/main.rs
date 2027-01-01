mod auth;
mod state;
mod web;
use rillroute_core::{dns, geosite, netutil, outbound, rules, tls, transport};
use state::{config, sub};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

struct CliArgs {
    web_addr: SocketAddr,
    dns_addr: SocketAddr,
    redir_addr: SocketAddr,
    tproxy_addr: Option<SocketAddr>,
    routing_mark: Option<u32>,
    lan_ip: IpAddr,
    upstream_dns: SocketAddr,
    data_dir: PathBuf,
    assets_dir: PathBuf,
    lan_bridge: String,
}

fn detect_openwrt_upstream_dns() -> Option<SocketAddr> {
    for path in [
        "/tmp/resolv.conf.d/resolv.conf.auto",
        "/tmp/resolv.conf.auto",
    ] {
        if let Ok(txt) = std::fs::read_to_string(path) {
            for line in txt.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("nameserver") {
                    if let Ok(ip) = rest.trim().parse::<IpAddr>() {
                        if !ip.is_loopback() && !ip.is_unspecified() {
                            return Some(SocketAddr::new(ip, 53));
                        }
                    }
                }
            }
        }
    }
    None
}

fn parse_args() -> CliArgs {
    let mut web_addr: SocketAddr = std::env::var("RUSTCLASH_WEB_ADDR")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 9090));
    let mut dns_addr: SocketAddr = std::env::var("RUSTCLASH_DNS_ADDR")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 7874));
    let mut redir_addr: SocketAddr = std::env::var("RUSTCLASH_REDIR_ADDR")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 7892));
    let mut routing_mark = std::env::var("RUSTCLASH_ROUTING_MARK").ok();
    let mut tproxy_addr = None;
    let mut lan_ip: IpAddr = std::env::var("RUSTCLASH_LAN_IP")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    let mut upstream_dns: SocketAddr = std::env::var("RUSTCLASH_UPSTREAM_DNS")
        .ok()
        .and_then(|s| s.parse().ok())
        .or_else(detect_openwrt_upstream_dns)
        .unwrap_or_else(|| SocketAddr::new(IpAddr::V4(Ipv4Addr::new(223, 5, 5, 5)), 53));
    let mut data_dir = std::env::var("RUSTCLASH_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/etc/rustclash"));
    let mut assets_dir = std::env::var("RUSTCLASH_ASSETS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let sys = PathBuf::from("/usr/share/rustclash/assets");
            if sys.exists() {
                sys
            } else {
                PathBuf::from("./assets")
            }
        });
    let mut lan_bridge = std::env::var("RUSTCLASH_LAN_BRIDGE").unwrap_or_else(|_| "br-lan".into());

    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-v" | "--version" => {
                println!(
                    "RustClash v{} (Pure Rust OpenWrt Edition)",
                    env!("CARGO_PKG_VERSION")
                );
                std::process::exit(0);
            }
            "-h" | "--help" => {
                println!(
                    "RustClash v{} — Pure Rust zero-GC transparent proxy & rule engine for OpenWrt\n\
                     Repo: https://github.com/longwudf/rustclash\n\n\
                     Options:\n\
                       --web-addr <IP:PORT>       Web UI & Clash API (default 127.0.0.1:9090)\n\
                       --dns-addr <IP:PORT>       DNS listener (default 127.0.0.1:7874)\n\
                       --redir-addr <IP:PORT>     Transparent TCP redirect (default 127.0.0.1:7892)\n\
                       --routing-mark <u32>       Linux SO_MARK (nonzero)\n\
                       --tproxy-addr <IP:PORT>    Linux TPROXY\n\
                       --lan-ip <IP>              Router LAN IPv4 for mixed proxy/PAC (default 0.0.0.0)\n\
                       --upstream-dns <IP:PORT>   Upstream DNS (default auto from resolv.conf.auto)\n\
                       --data-dir <DIR>           Config/data dir (default /etc/rustclash)\n\
                       --assets-dir <DIR>         Web UI assets dir (default /usr/share/rustclash/assets)\n\
                       --lan-bridge <IFACE>       LAN bridge for ARP table (default br-lan)",
                    env!("CARGO_PKG_VERSION")
                );
                std::process::exit(0);
            }
            "--web-addr" if i + 1 < args.len() => {
                i += 1;
                if let Ok(a) = args[i].parse() {
                    web_addr = a;
                }
            }
            "--dns-addr" if i + 1 < args.len() => {
                i += 1;
                if let Ok(a) = args[i].parse() {
                    dns_addr = a;
                }
            }
            "--routing-mark" | "--tproxy-addr" => {
                let key = &args[i];
                i += 1;
                let Some(value) = args.get(i) else {
                    eprintln!("{key} 缺少参数");
                    std::process::exit(2);
                };
                if key == "--routing-mark" {
                    routing_mark = Some(value.clone());
                } else {
                    tproxy_addr = Some(
                        value
                            .parse::<SocketAddr>()
                            .ok()
                            .filter(|a| !a.ip().is_unspecified() && a.port() != 0)
                            .unwrap_or_else(|| {
                                eprintln!("需要明确的 TPROXY 监听地址");
                                std::process::exit(2)
                            }),
                    );
                }
            }
            "--redir-addr" if i + 1 < args.len() => {
                i += 1;
                if let Ok(a) = args[i].parse() {
                    redir_addr = a;
                }
            }
            "--lan-ip" if i + 1 < args.len() => {
                i += 1;
                if let Ok(a) = args[i].parse() {
                    lan_ip = a;
                }
            }
            "--upstream-dns" if i + 1 < args.len() => {
                i += 1;
                if let Ok(a) = args[i].parse() {
                    upstream_dns = a;
                }
            }
            "--data-dir" if i + 1 < args.len() => {
                i += 1;
                data_dir = PathBuf::from(&args[i]);
            }
            "--assets-dir" if i + 1 < args.len() => {
                i += 1;
                assets_dir = PathBuf::from(&args[i]);
            }
            "--lan-bridge" if i + 1 < args.len() => {
                i += 1;
                lan_bridge = args[i].clone();
            }
            _ => {}
        }
        i += 1;
    }

    CliArgs {
        web_addr,
        dns_addr,
        redir_addr: if redir_addr.ip().is_unspecified() {
            SocketAddr::new(
                if lan_ip.is_unspecified() {
                    IpAddr::V4(Ipv4Addr::LOCALHOST)
                } else {
                    lan_ip
                },
                redir_addr.port(),
            )
        } else {
            redir_addr
        },
        routing_mark: routing_mark.map(|v| {
            v.parse::<u32>()
                .ok()
                .filter(|m| *m != 0)
                .unwrap_or_else(|| {
                    eprintln!("routing-mark 必须为非零 u32");
                    std::process::exit(2)
                })
        }),
        tproxy_addr,
        lan_ip,
        upstream_dns,
        data_dir,
        assets_dir,
        lan_bridge,
    }
}

fn main() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("failed to create tokio runtime");

    if let Err(e) = rt.block_on(async_main()) {
        eprintln!("Core service failed: {e}");
        std::process::exit(1);
    }
}

async fn async_main() -> std::io::Result<()> {
    let cli = parse_args();
    std::fs::create_dir_all(&cli.data_dir)?;

    let (dns_addr, redir_addr, web_addr) = (cli.dns_addr, cli.redir_addr, cli.web_addr);
    let web = tokio::net::TcpListener::bind(web_addr).await?;
    let state = state::AppState::init(cli)
        .await
        .map_err(std::io::Error::other)?;
    let token = auth::load_token(
        &state.data_dir,
        &state.config.read().unwrap().controller_secret,
    )?;
    if let Some(path) = std::env::var_os("RUSTCLASH_READY_FILE") {
        if (std::env::var("RUSTCLASH_NFT_CACHED").as_deref() == Ok("1")
            || std::env::var_os("RUSTCLASH_IPT_ACTIVE").is_some())
            && !state.config.read().unwrap().enabled
        {
            let mut marker = path.clone();
            marker.push(".paused");
            std::fs::write(marker, b"")?;
        }
        if state.health().await.0 != 200 {
            return Err(std::io::Error::other("监听器未就绪"));
        }
        std::fs::write(path, std::process::id().to_string())?;
    }
    eprintln!("RustClash v1.1.0 listening: web={web_addr} dns={dns_addr} redir={redir_addr}");
    let result = tokio::select! {
        r=web::run_web_server(web,state.clone(),token)=>r,
        _=wait_for_shutdown(&state)=>Ok(()),
        _=state.background()=>Err(std::io::Error::other("引擎监听异常")),
    };
    state.engine.shutdown().await;
    result
}

async fn wait_for_shutdown(_state: &std::sync::Arc<state::AppState>) {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut sigterm = signal(SignalKind::terminate()).expect("sigterm");
        let mut sigint = signal(SignalKind::interrupt()).expect("sigint");
        let mut sighup = signal(SignalKind::hangup()).expect("sighup");
        loop {
            tokio::select! {
                _ = sigterm.recv() => break,
                _ = sigint.recv() => break,
                _ = sighup.recv() => {
                    if let Err(e)=_state.reload_from_disk().await {_state.engine.telemetry().log("错误","热重载",&e);}
                }
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
