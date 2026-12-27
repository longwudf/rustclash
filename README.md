<p align="center">
  <img src="assets/icon.svg" width="84" height="84" alt="RustClash" />
</p>

<h1 align="center">RustClash</h1>

<p align="center"><strong>面向 OpenWrt 的纯 Rust 零 GC 超轻透明代理与智能分流服务</strong></p>

<p align="center">
  <a href="https://github.com/longwudf/rustclash/releases/latest">下载最新版</a> ·
  <a href="docs/guide.md">安装与使用指南</a> ·
  <a href="https://github.com/longwudf/rustclash/raw/refs/heads/main/docs/media/demo.mp4">演示视频（MP4）</a>
</p>

---

**RustClash** 专为 OpenWrt 路由器与软路由打造，采用 100% 纯 Rust 静态编译（零 C 依赖、零垃圾回收），在极小闪存与内存开销下提供全屋透明代理、策略组自动选优、多协议出站、单设备分流与 LuCI / 独立 Web 一体化管理。

| 核心优势 | 实测表现 |
|---|---|
| **极致轻量 · 零 GC** | `musl` 静态单文件，安装包仅 **~2.3 MiB**，运行常驻内存约 **5–15 MiB**，无 GC 抖动，老旧与小闪存路由器亦可流畅运行 |
| **无感切换 · 精准断连** | 支持 Fake-IP 与短 TTL 策略，直连/规则/全局模式切换或自动换线时仅断开出口变化的连接，国内视频与直连长连接零中断 |
| **智能选优 · 自动容灾** | 支持按「手选节点池 / 指定订阅 / 所有订阅」创建 `url-test` 自动选优与 `fallback` 故障切换组，并发测速、阈值防抖、故障即刻切换 |
| **精细分流 · 设备可控** | 兼容 Clash YAML / sing-box JSON / Base64 订阅；支持按 MAC / IP 单独指定设备走直连、代理或拦截，实时检索生效规则与活动连接 |
| **原生集成 · 安全可控** | 提供 `aarch64_generic` / `x86_64` / `arm_cortex-a7_neon-vfpv4` 的 `.apk`（OpenWrt APK v3）、`.ipk`（opkg）与 `.tar.gz`，深度接入 LuCI 与 UCI，默认开启管理认证与端口就绪守护 |

![RustClash 运行状态，展示当前出口、订阅用量和流量曲线](docs/media/overview.png)

<details>
<summary><strong>▶ 展开观看 19 秒演示</strong> · 切换节点、查看实时连接和 DNS 设置</summary>

![切换节点、查看实时连接和 DNS 设置](docs/media/preview.gif)

[下载带中文字幕的 MP4](https://github.com/longwudf/rustclash/raw/refs/heads/main/docs/media/demo.mp4)

</details>

## 主要能力

- **全协议与传输支持**：内置 Shadowsocks（含 SS-2022 BLAKE3 与插件）、Trojan、VMess（AEAD）、VLESS、AnyTLS（会话复用与指纹绑定）、Hysteria2（QUIC + 端口跳跃）、TUIC v5、SOCKS5/HTTP 以及 `dialer-proxy` 链式代理；覆盖 TCP、TLS 1.3/1.2、WebSocket、HTTP/2、gRPC、XHTTP 与 QUIC。
- **策略组与规则引擎**：支持手动选择、自动选优（`url-test`）、故障切换（`fallback`）与负载均衡（`load-balance`）；支持常见 Clash 规则语法、内置 MetaCubeX `.mrs` 按需懒加载与远程 `Rule-Providers`（支持 GitHub 加速代理）。
- **DNS、嗅探与流量控制**：支持 Fake-IP（黑/白名单过滤模式）、自定义 UDP/TCP/DoH 上游、`nameserver-policy`、自定义 Hosts、TLS SNI / HTTP Host 透明嗅探、仅代理常用端口（防 BT/P2P 走代理）以及 WAN 目标 IP/端口绕过。
- **一站式管理与诊断**：提供 LuCI 与独立 Web 面板，内置实时流量曲线、生效规则检索、实时连接管理、IP 归属双路检测、网站连通性检测、流媒体解锁检测、DNS 诊断、PAC 生成与配置 YAML/JSON 导出，并兼容标准控制 API 与局域网混合代理（SOCKS5/HTTP）。

| 策略组与节点 | 实时连接 |
| :---: | :---: |
| [![RustClash 策略组与节点](docs/media/groups.png)](docs/media/groups.png) | [![连接目标、出口节点与命中规则](docs/media/connections.png)](docs/media/connections.png) |

<sub>截图和视频使用示例数据，节点延迟与流量仅用于展示界面。</sub>

---

## 适用环境与快速安装

- 支持 OpenWrt `aarch64_generic`、`x86_64` 与 `arm_cortex-a7_neon-vfpv4` 架构，透明转发覆盖指定 IPv4 网段的 TCP 流量。
- 前往 [Releases](https://github.com/longwudf/rustclash/releases/latest) 下载对应架构的 `.apk`（新版 OpenWrt `apk` 固件）、`.ipk`（`opkg` 固件）或 `.tar.gz`，按 [安装与使用指南](docs/guide.md) 即可一键部署并在 LuCI（**服务 → RustClash**）或独立面板中管理。

[安装与使用指南](docs/guide.md) · [ZTEPlus 插件 ZTEClash](https://github.com/longwudf/zteplus-plugin-zteclash) · [MIT 许可证](LICENSE)
