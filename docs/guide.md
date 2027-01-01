# RustClash 安装与使用

[返回项目首页](../README.md) · [下载发布包](https://github.com/longwudf/rustclash/releases/latest)

## 安装前准备

先备份原有配置。以下示例使用 aarch64_generic 安装包，请按固件架构和所选版本替换文件名。

### MT7621 与低内存设备

MT7621 设备可选 `mipsel_24kc`。请同时核对固件和软件源架构，区分大端与小端。登录 GitHub 后，在 [CI](https://github.com/longwudf/rustclash/actions/workflows/ci.yml) 的成功运行中下载 `rustclash-mipsel_24kc`，其中包含 APK、IPK 和压缩包。旧版 Release 不会补发新架构包。Linux x86_64 开发机可用 `sh scripts/build-mipsel.sh` 复现构建，需要 rustup、curl、zstd、binutils 和 qemu-user。

`rustclash.config.low_memory` 默认为 `auto`，内存不超过 256 MiB 时最多同时测速 2 个节点，面板最多返回最近 120 条事件和 60 个速度采样点，核心内部缓存上限见[迁移说明](core-migration.md)。设为 `1` 强制启用，设为 `0` 关闭，重启服务生效。代理连接上限独立计算，192 至 768 MiB（不含）为 160 条。单向关闭后，另一方向仍持续传输时不会按固定时长强制断开。

### 管理认证与网络接管

- LuCI 管理员进入「服务 → RustClash」，选择「使用 LuCI 身份进入面板」。签发操作需要 rpcd 允许执行对应的 init 命令。一次性凭据 30 秒内有效，面板会话最长 30 分钟，刷新或会话过期后从 LuCI 重新进入。退出 LuCI 不会撤销已签发的独立会话，请在共用设备上关闭面板。
- LuCI 分开显示核心进程、DNS 配置及 Fake-IP 验证、透明代理规则。点击面板「检测出口联网」可使用配置的测速地址验证出口。该项不能覆盖所有终端，使用加密 DNS 的设备仍可能绕过普通 DNS 接管。
- fw4 下启用透明代理和 DNS 接管后，LAN 发往公网的 IPv4 TCP/UDP 53 请求转交本机 DNS。默认模式下 Fake-IP 和缓存地址段的 UDP 443 会被拒绝，以便支持回退的客户端使用 TCP。仅支持 UDP 的应用可能受影响。
- 脚本读取运行配置的 `conf-dir`，支持旧版目录和实例目录。多实例时从 `/var/etc/dnsmasq.conf.*` 文件名选择 LAN 对应的后缀，设置 `rustclash.config.dnsmasq_instance`。如果生成的配置中有显式全局上游、同名文件或实例不明确，脚本会中止接管。先备份 DHCP 设置，将全局 DNS 移到独立的 resolv 文件并配置 `resolvfile`，保留分域规则，或关闭 `hijack_dns` 自行管理。脚本不改写 DHCP 的 UCI 配置。
- 进程退出时会移除本服务的防火墙规则和 DNS 片段。可执行 `/etc/init.d/rustclash check_network` 和 `logread -e rustclash` 检查结果。更新订阅失败时保留该来源的节点和最后成功更新时间，定时更新错误可在事件中查看。


- OpenWrt 服务默认只在 LAN IPv4 的 9090 端口提供管理界面。首次启动后通过 SSH 执行 `cat /etc/rustclash/admin.token` 获取随机密码，用户名为 `admin`。升级会保留此文件。已有非空 `controller_secret` 时优先使用该值，两者都要求 16–256 个非空格可打印 ASCII 字符。变更后请重启服务。
- 独立运行时默认绑定 127.0.0.1。HTTP 无传输加密，请仅在可信网络使用，远程访问请使用加密隧道。API 使用 `Authorization: Bearer <密码>`。仅健康检查和 PAC 脚本允许匿名读取。第三方跨域面板需要同源代理。
- 服务在必需端口就绪后才接管网络。启动失败或子进程退出时，守护脚本会尝试移除重定向和 DNS 配置。接管及恢复会重启 dnsmasq，期间可能短暂影响解析。若已有其他 DNS 或防火墙插件，请先核对端口和配置。
- 使用 `apk` 的新版 OpenWrt（25.12 / Snapshot 等）请下载 `.apk` 包；使用 `opkg` 的 OpenWrt（24.10 及更早版本）请下载 `.ipk` 包，两者请勿混装。

### 方式一：安装 `.apk` 包（OpenWrt APK 固件）

从 [Releases](https://github.com/longwudf/rustclash/releases) 下载对应架构的 `.apk`（如 `rustclash_1.0.6-r2_aarch64_generic.apk`，可用 `apk --print-arch` 确认架构），上传到路由器 `/tmp/` 后执行：

```sh
apk add --allow-untrusted /tmp/rustclash_1.0.6-r2_aarch64_generic.apk
```

### 方式二：安装 `.ipk` 包（OpenWrt opkg 固件）

从 [Releases](https://github.com/longwudf/rustclash/releases) 下载对应架构的 `.ipk`（如 `rustclash_1.0.6-2_aarch64_generic.ipk`，可用 `opkg print-architecture` 确认架构），上传到路由器 `/tmp/` 后执行：

```sh
opkg update
opkg install /tmp/rustclash_1.0.6-2_aarch64_generic.ipk
```

安装完成后会自动启用并启动服务：
- **LuCI 后台**：登录 OpenWrt LuCI → **服务 → RustClash**
- **独立面板**：浏览器打开 `http://<路由器IP>:9090/`

### 方式三：使用压缩包安装

压缩包中的脚本依赖 OpenWrt 的目录结构和服务管理工具。请在解压前核对校验值。

```sh
tar -xzf rustclash-1.0.6-linux-aarch64_generic.tar.gz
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

## 从控制面板检查分流

1. 在 **配置订阅** 中导入订阅或配置文件。在 **控制面板 → 策略组与节点** 中选择出口。
2. 启用分流后，打开 **控制面板 → 实时连接**。通过客户端 IP 或域名筛选，核对出口节点和命中规则。
3. 在 **插件设置 → DNS 设置** 中检查 Fake-IP 过滤模式、域名解析策略和自定义 Hosts。修改后点击 **保存配置**。

![DNS 设置示例](media/dns.png)

## 协议与规则

- **协议支持**：`DIRECT` / `REJECT` / `Shadowsocks` (AEAD & **SS-2022 BLAKE3**) / `Trojan` / `VMess` / `VLESS` / `AnyTLS`（多路复用 + 指纹绑定）/ `Hysteria2`（QUIC + 端口跳跃）/ `TUIC v5` / `SOCKS5` / `HTTP` / `dialer-proxy` 链式代理；
- **规则与分流**：原生策略组（`select` / `url-test` / `fallback` / `load-balance`）、常用 Clash 规则、内置 MetaCubeX `.mrs` 懒加载、远程 `Rule-Providers`（支持 GitHub CDN 加速）、Fake-IP（黑白名单模式）、DoH、TLS SNI / HTTP Host 域名嗅探、局域网黑白名单与单设备直连分流、仅代理常用端口与 WAN 绕过；
- **诊断与兼容**：IP 归属双路检测、网站连通性检测、流媒体解锁检测、DNS 诊断、规则链路模拟、PAC 配置生成（`/proxy.pac`）、Clash YAML 导出、Clash External Controller API（同源界面或 Bearer 客户端）。

## 运行范围

透明转发只覆盖 Fake-IP 和指定网段的 IPv4 TCP 流量。内置 GEOIP 使用精简网段表。暂停分流后，新的 DNS 查询不再分配 Fake-IP，仍有映射的旧地址可走直连。

健康检查会分别探测 DNS 的 UDP、TCP 处理循环和透明转发循环。外网和节点是否可达，需要另外检查。

## 从源码构建

```powershell
# 编译 ARM64 musl 静态二进制并打包 OpenWrt .ipk 与 .tar.gz
.\scripts\pack-openwrt.ps1
```

推送 `v*` 标签至 GitHub 后，`.github/workflows/release.yml` 将自动构建 `aarch64_generic`、`x86_64`、`arm_cortex-a7_neon-vfpv4` 多架构 `.apk`、`.ipk` 与 `.tar.gz` 并发布至 GitHub Releases。

## 首页分流选择

在首页选择分流预设会同时切换到规则模式。设备策略和自定义规则优先匹配，导入的 MATCH 规则可能覆盖预设。

| 分流预设 | 默认行为 |
| --- | --- |
| 绕过大陆 | 大陆域名直连，其余域名走代理。 |
| 仅代理列表 | 只代理内置列表中的域名，其余直连。可在「规则设置」中启用内置代理列表。 |
| 关闭绕过 | 关闭区域绕过，域名默认走代理，保留内网直连。 |
| 自定义 | 仅按自定义规则分流，未命中时直连。 |

直连和全局模式下不选中任何预设。切回规则模式可恢复上次选择。核心暂停时只保存选择，不自动启动。切换影响新的 DNS 查询和连接，现有长连接保持原路径。混合代理选用固定出口时独立于首页分流。可在「插件设置」的「内核测试」中检查规则命中。

## 暂停与恢复

「本次运行」从启用分流开始计时。暂停后停止计时，重新启用从零开始。刷新页面、切换预设和重新加载配置不会重置计时。后台管理进程在暂停期间仍然运行。

使用 Fake-IP 时，暂停期间仍返回真实地址。对恢复后应走代理的域名，插件将暂停期间发给客户端的地址记录 TTL 限制在 1 秒以内。切换到直连模式时，按规则需要代理的域名仍保留 Fake-IP 映射并直接连接目标，切换模式或策略组出口时仅断开出口实际发生变化的 TCP 连接，国内与直连长连接保持不断流。

## 自动选优与故障切换

可在 **控制面板 → 策略组与节点** 中点击「⚡ 新建自动选优」或在导入订阅时勾选自动生成，按「所有订阅 / 指定订阅 / 手选节点池」创建 `url-test` 自动选优或 `fallback` 故障切换组。支持不限节点数 4 并发测速队列、阈值防抖、故障即刻切换、保存后自动加入主策略组并立即触发首轮测速。

### IPv4 透明接管选项

在 /etc/config/rustclash 的 config 段设置，修改后执行 `/etc/init.d/rustclash restart`。先备份配置并保留本机管理入口。

| 选项 | 默认值 | 用法 |
|---|---|---|
| proxy_router | 1 | 同时处理本机 OUTPUT；0 仅处理 LAN |
| routing_mark | 354 | 非零十进制出站标记，必须与其他服务和 tproxy_mark 区分 |
| redirect_mode | fakeip | fakeip 处理映射池、预设消息服务地址和特定缓存端口；all 处理公网 TCP；custom 仅处理指定范围 |
| redirect_cidrs | 空 | custom 时必填，如 `198.18.0.0/16, 11.0.0.0/8`。需要映射时请包含映射池 |
| quic_reject | 1 | 阻断匹配范围的 UDP 443，0 放行。开启透明 UDP 后停用阻断 |
| transparent_udp | 0 | 依赖 transparent_tcp、fw4、nftables、kmod-nft-tproxy、ip-full 和支持 UDP 的出口 |
| tproxy_port | 7893 | 仅绑定回环，用于接收透明 UDP |
| tproxy_mark | 1 | 仅用于本机策略重路由及 TPROXY |
| tproxy_table | 100 | 选择未占用的专用表（1–252），预留规则优先级 10354 |

私网、回环、保留地址和 LAN 直连网段绕过接管。all 会增加连接和内存负担，实际出口由域名嗅探、规则及国内 IP 数据决定。fw3 提供 TCP 与 UDP 443 阻断，不支持透明 UDP。检查 `/etc/init.d/rustclash check_network`、`ip -4 rule` 和 `nft list table inet rustclash`。停用透明 UDP 并重启即可恢复默认 TCP 模式。

直接运行可使用 `--routing-mark 354` 或 RUSTCLASH_ROUTING_MARK。指定 LAN 的 --redir-addr 会同时绑定对应回环端口。--tproxy-addr 需要系统透明代理权限，直接运行不会修改防火墙。
