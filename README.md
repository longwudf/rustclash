<p align="center">
  <img src="assets/icon.svg" width="84" height="84" alt="RustClash" />
</p>

<h1 align="center">RustClash</h1>

<p align="center"><strong>面向 OpenWrt 的纯 Rust 轻量级透明代理与智能分流服务</strong></p>

<p align="center">
  <a href="https://github.com/longwudf/rustclash/releases/latest">下载最新版</a> ·
  <a href="docs/guide.md">安装与使用指南</a> ·
  <a href="https://github.com/longwudf/rustclash/raw/refs/heads/main/docs/media/demo.mp4">演示视频（MP4）</a>
</p>

---

**RustClash** 是面向 OpenWrt 路由器与软路由的纯 Rust 透明代理与智能分流服务，采用静态编译、无垃圾回收架构，在低闪存与低内存占用下提供完整的多协议出站、规则分流、DNS 代理、订阅与策略组管理以及 LuCI / 独立 Web 控制面板。

| 核心特性 | 客观表现 |
|---|---|
| **轻量化架构** | `musl` 纯 Rust 静态单文件（零 C 依赖、零 GC），低内存模式将并发测速限制为 2 个节点，适配小闪存与低内存设备 |
| **多协议与传输** | 支持 VLESS（含 REALITY / XTLS-Vision）、VMess、Trojan、Shadowsocks（含 SS-2022）、AnyTLS、Hysteria2、TUIC v5 及 SOCKS5/HTTP，覆盖主流传输与浏览器 TLS 指纹 |
| **规则与路由体系** | 兼容 Clash YAML / sing-box JSON / Base64 / 分享链接及 `proxy-providers` 外部代理集；支持多订阅切换、策略组调度、内置 `.mrs` 规则集与设备级策略 |
| **DNS 与连接管理** | 支持 Fake-IP / Redir-Host 模式、自定义 DoH/UDP 上游、TLS/HTTP 域名嗅探与流量控制，切换模式或出口时仅重连受影响的连接 |
| **多架构原生部署** | 提供 `aarch64_generic` / `x86_64` / `arm_cortex-a7_neon-vfpv4` / `mipsel_24kc` 的 `.apk`（OpenWrt APK v3）、`.ipk`（opkg）与 `.tar.gz`，集成 LuCI / UCI 与管理认证 |

![RustClash 运行状态，展示当前出口、订阅用量和流量曲线](docs/media/overview.png)

<details>
<summary><strong>▶ 展开观看 19 秒演示</strong> · 切换节点、查看实时连接和 DNS 设置</summary>

![切换节点、查看实时连接和 DNS 设置](docs/media/preview.gif)

[下载带中文字幕的 MP4](https://github.com/longwudf/rustclash/raw/refs/heads/main/docs/media/demo.mp4)

</details>

## 1.1.0 开发预览

本分支基于 1.0.6，采用固定的 rillroute-core v0.7.2，保留 OpenWrt 多实例 DNS 接管、LuCI 登录和 MT7621 构建。多个订阅可以为同一入口域名设置不同解析器。升级测试前请阅读[迁移与回退说明](docs/core-migration.md)，备份数据目录并检查旧节点。

## 功能概览

- **协议与传输层**：内置 Shadowsocks（含 SS-2022 BLAKE3 与插件）、Trojan、VMess（AEAD）、VLESS（含 REALITY / `xtls-rprx-vision`）、AnyTLS（会话复用与证书指纹绑定）、Hysteria2（QUIC / Salamander / 端口跳跃）、TUIC v5、SOCKS5/HTTP 以及 `dialer-proxy` 链式代理；覆盖 TCP、TLS 1.3/1.2、浏览器 TLS 指纹、WebSocket（含 0-RTT Early Data）、HTTPUpgrade、HTTP/2、gRPC、XHTTP 与 QUIC。
- **订阅、策略组与规则**：支持多订阅管理与快速切换、手动选择（`select`）、自动选优（`url-test`）、故障切换（`fallback`）与负载均衡（`load-balance`）；支持常见 Clash 规则语法、内置 MetaCubeX `.mrs` 按需加载、远程 `Rule-Providers` 与局域网设备分流。
- **DNS、嗅探与流量控制**：支持 Fake-IP（黑/白名单过滤）、自定义 UDP/TCP/DoH 上游、`nameserver-policy`、自定义 Hosts、TLS SNI / HTTP Host 透明嗅探、常用端口限制以及目标 IP/端口绕过。
- **Web 控制台与工具**：提供 LuCI 与独立 Web 面板，内置运行状态概览、快捷出口切换、实时流量统计、生效规则检索、活动连接管理、网络连通与归属诊断、PAC 生成与 YAML/JSON 配置导入导出，并兼容标准外部控制 API 与局域网混合代理（SOCKS5/HTTP）。

| 策略组与节点 | 实时连接 |
| :---: | :---: |
| [![RustClash 策略组与节点](docs/media/groups.png)](docs/media/groups.png) | [![连接目标、出口节点与命中规则](docs/media/connections.png)](docs/media/connections.png) |

<sub>截图和视频使用示例数据，节点延迟与流量仅用于展示界面。</sub>

---

## 适用环境与快速安装

- 支持 OpenWrt `aarch64_generic`、`x86_64`、`arm_cortex-a7_neon-vfpv4` 与 `mipsel_24kc` 架构，支持 IPv4 本机与 LAN 透明转发。默认按 Fake-IP 和指定地址接管 TCP，可选全量公网、自定义网段及 UDP 转发。详见[部署指南](docs/guide.md)。
- 前往 [Releases](https://github.com/longwudf/rustclash/releases/latest) 下载对应架构的 `.apk`（新版 OpenWrt `apk` 固件）、`.ipk`（`opkg` 固件）或 `.tar.gz`，按 [安装与使用指南](docs/guide.md) 即可一键部署并在 LuCI（**服务 → RustClash**）或独立面板中管理。

[安装与使用指南](docs/guide.md) · [ZTEPlus 插件 ZTEClash](https://github.com/longwudf/zteplus-plugin-zteclash) · [GNU GPL v3.0 许可证](LICENSE)
