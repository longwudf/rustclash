<p align="center">
  <img src="assets/icon.svg" width="96" height="96" alt="RustClash Logo" />
</p>

<h1 align="center">RustClash</h1>

<p align="center">
  <strong>纯 Rust 零 GC 超轻 OpenClash 代理与分流引擎（OpenWrt 原生适配版）</strong><br/>
  <a href="https://github.com/longwudf/rustclash">github.com/longwudf/rustclash</a> · <a href="https://github.com/longwudf/zteplus-plugin-zteclash">ZTEPlus 路由器插件版 (ZTEClash)</a>
</p>

---

## v1.0.1 使用说明

暂停分流后，新的 DNS 查询不再分配 Fake-IP，仍有映射的旧地址可走直连。健康检查会分别探测 DNS 的 UDP、TCP 处理循环和透明转发循环。它不检测外网可达性。

透明转发仅覆盖 IPv4 TCP 的 Fake-IP 地址段和指定网段。内置 GEOIP 使用精简网段表，规则与协议兼容范围以实测为准。请先备份配置。

## 项目简介

**RustClash** 是使用 **100% Pure Rust**（静态 musl 编译、零 C 依赖、零垃圾回收）从零打造的超轻 OpenWrt 透明代理与分流引擎，专为小闪存 / 小内存 OpenWrt 路由器与软路由设计：

- ARM64 主程序约 3.4 MiB。运行内存随订阅、规则和并发连接数变化。
- **原生 OpenWrt 集成**：
  - 自动适配 **`fw4` (`nftables`, OpenWrt 22.03 / 23.05 / 24.10+)** 与 **`fw3` (`iptables`, OpenWrt ≤ 21.02)** 透明重定向；
  - 自动接管 `dnsmasq` 上游并在停用时干净回滚；
  - 原生 `procd` 守护进程、`/etc/config/rustclash` UCI 配置与 `/tmp/dhcp.leases` 局域网设备发现；
  - 内置 **LuCI 菜单项（服务 → RustClash）** 与独立 Web 面板（默认 `:9090`，支持亮/暗主题切换）。
- **兼容常用 Clash 功能**：
  - 采用 OpenClash 风格的 LuCI 现代界面与中文术语；
  - **协议支持**：`DIRECT` / `REJECT` / `Shadowsocks` (AEAD & **SS-2022 BLAKE3**) / `Trojan` / `VMess` / `VLESS` / `AnyTLS`（多路复用 + 指纹绑定）/ `Hysteria2`（QUIC + 端口跳跃）/ `TUIC v5` / `SOCKS5` / `HTTP` / `dialer-proxy` 链式代理；
  - **规则与分流**：原生策略组（`select` / `url-test` / `fallback` / `load-balance`）、常用 Clash 规则、内置 MetaCubeX `.mrs` 懒加载、远程 `Rule-Providers`（支持 GitHub CDN 加速）、Fake-IP（黑白名单模式）、DoH、TLS SNI / HTTP Host 域名嗅探、局域网黑白名单与单设备直连分流、仅代理常用端口与 WAN 绕过；
  - **诊断与兼容**：IP 归属双路检测、网站连通性检测、流媒体解锁检测、DNS 诊断、规则链路模拟、PAC 配置生成（`/proxy.pac`）、Clash YAML 导出、Clash External Controller API（同源界面或 Bearer 客户端）。

> 如果你使用的是中兴路由器上的 **ZTEPlus** 插件体系，请移步专用版 👉 **[longwudf/zteplus-plugin-zteclash](https://github.com/longwudf/zteplus-plugin-zteclash)**。

---

## 快速安装（OpenWrt）

### 管理认证与升级

- OpenWrt 服务默认只在 LAN IPv4 的 9090 端口提供管理界面。首次启动后通过 SSH 执行 `cat /etc/rustclash/admin.token` 获取随机密码，用户名为 `admin`。升级会保留此文件。已有非空 `controller_secret` 时优先使用该值，两者都要求 16–256 个非空格可打印 ASCII 字符。变更后请重启服务。
- 独立运行时默认绑定 127.0.0.1。HTTP 无传输加密，请仅在可信网络使用，远程访问请使用加密隧道。API 使用 `Authorization: Bearer <密码>`。仅健康检查和 PAC 脚本允许匿名读取。第三方跨域面板需要同源代理。
- 服务在必需端口就绪后才接管网络。启动失败或子进程退出时，守护脚本会尝试移除重定向和 DNS 配置。接管及恢复会重启 dnsmasq，期间可能短暂影响解析。若已有其他 DNS 或防火墙插件，请先核对端口和配置。
- 下列 IPK 适用于使用 opkg 的系统，使用 apk 的固件请勿直接安装 IPK。

### 方式一：安装 `.ipk` 包（推荐）

从 [Releases](https://github.com/longwudf/rustclash/releases) 下载对应架构的 `.ipk`（如 `rustclash_1.0.1-1_aarch64_generic.ipk`），上传到路由器 `/tmp/` 后执行：

```sh
opkg update
opkg install /tmp/rustclash_1.0.1-1_aarch64_generic.ipk
```

安装完成后会自动启用并启动服务：
- **LuCI 后台**：登录 OpenWrt LuCI → **服务 → RustClash**
- **独立面板**：浏览器打开 `http://<路由器IP>:9090/`

### 方式二：通用 Tarball 安装

```sh
tar -xzf rustclash-1.0.1-linux-aarch64_generic.tar.gz
cd rustclash && ./install.sh
```

---

## UCI 配置（`/etc/config/rustclash`）

```uci
config rustclash 'config'
	option enabled '1'
	option web_port '9090'
	option dns_port '7874'
	option redir_port '7892'
	option lan_bridge 'br-lan'
	option upstream_dns ''
	option hijack_dns '1'
	option transparent_tcp '1'
```

修改后执行 `/etc/init.d/rustclash restart` 即可生效。

---

## 从源码构建

```powershell
# 编译 ARM64 musl 静态二进制并打包 OpenWrt .ipk 与 .tar.gz
.\scripts\pack-openwrt.ps1
```

推送 `v*` 标签至 GitHub 后，`.github/workflows/release.yml` 将自动构建 `aarch64_generic`、`x86_64`、`arm_cortex-a7_neon-vfpv4` 多架构 `.ipk` 与 `.tar.gz` 并发布至 GitHub Releases。

## 开源协议

[MIT License](LICENSE) © [longwudf](https://github.com/longwudf)
