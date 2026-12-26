mod config;
mod dns;
mod geosite;
mod groups;
mod inbound;
mod netutil;
mod outbound;
mod quic_crypto;
mod rules;
mod state;
mod sub;
mod telemetry;
mod tls;
mod transport;
mod web;

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

struct CliArgs {
    web_addr: SocketAddr,
    dns_addr: SocketAddr,
    redir_addr: SocketAddr,
    lan_ip: IpAddr,
    upstream_dns: SocketAddr,
    data_dir: PathBuf,
    assets_dir: PathBuf,
    lan_bridge: String,
}

fn detect_openwrt_upstream_dns() -> Option<SocketAddr> {
    for path in ["/tmp/resolv.conf.d/resolv.conf.auto", "/tmp/resolv.conf.auto"] {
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
        .unwrap_or_else(|| SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 9090));
    let mut dns_addr: SocketAddr = std::env::var("RUSTCLASH_DNS_ADDR")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 7874));
    let mut redir_addr: SocketAddr = std::env::var("RUSTCLASH_REDIR_ADDR")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 7892));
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
                println!("RustClash v1.0.0 (Pure Rust OpenWrt Edition)");
                std::process::exit(0);
            }
            "-h" | "--help" => {
                println!(
                    "RustClash v1.0.0 — Pure Rust zero-GC OpenClash engine for OpenWrt\n\
                     Repo: https://github.com/longwudf/rustclash\n\n\
                     Options:\n\
                       --web-addr <IP:PORT>       Web UI & Clash API (default 0.0.0.0:9090)\n\
                       --dns-addr <IP:PORT>       DNS listener (default 127.0.0.1:7874)\n\
                       --redir-addr <IP:PORT>     Transparent TCP redirect (default 0.0.0.0:7892)\n\
                       --lan-ip <IP>              Router LAN IPv4 for mixed proxy/PAC (default 0.0.0.0)\n\
                       --upstream-dns <IP:PORT>   Upstream DNS (default auto from resolv.conf.auto)\n\
                       --data-dir <DIR>           Config/data dir (default /etc/rustclash)\n\
                       --assets-dir <DIR>         Web UI assets dir (default /usr/share/rustclash/assets)\n\
                       --lan-bridge <IFACE>       LAN bridge for ARP table (default br-lan)"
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
        redir_addr,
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

    rt.block_on(async_main());
}

async fn async_main() {
    let cli = parse_args();
    let _ = std::fs::create_dir_all(&cli.data_dir);

    let roots_ok = tls::init_roots(&cli.data_dir.to_string_lossy());
    eprintln!("RustClash v1.0.0 starting (system CA roots loaded: {roots_ok})");

    let state = state::AppState::init(
        cli.lan_ip,
        cli.upstream_dns,
        cli.data_dir,
        cli.assets_dir,
        cli.lan_bridge,
    );
    state.start_background_tasks();

    eprintln!(
        "RustClash listening: web={} dns={} redir={} upstream_dns={}",
        cli.web_addr, cli.dns_addr, cli.redir_addr, cli.upstream_dns
    );

    let dns_state = state.dns.clone();
    let dns_addr = cli.dns_addr;
    tokio::spawn(async move {
        if let Err(e) = dns::run_dns_servers(dns_addr, dns_state).await {
            eprintln!("DNS server error: {e}");
        }
    });

    let redir_state = state.clone();
    let redir_addr = cli.redir_addr;
    tokio::spawn(async move {
        if let Err(e) = inbound::run_redirect_server(redir_addr, redir_state).await {
            eprintln!("Redirect server error: {e}");
        }
    });

    let web_state = state.clone();
    let web_addr = cli.web_addr;
    tokio::spawn(async move {
        if let Err(e) = web::run_web_server(web_addr, web_state).await {
            eprintln!("Web server error: {e}");
        }
    });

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
                    state.reload_from_disk();
                }
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }

    eprintln!("RustClash shutting down cleanly");
    state.telemetry.disconnect_all();
}
