<p align="center">
  <img src="assets/icon.svg" width="76" height="76" alt="RustClash" />
</p>

<h1 align="center">RustClash</h1>

<p align="center"><strong>面向 OpenWrt 的轻量级 Rust 代理与分流服务</strong></p>

<p align="center">
  <a href="https://github.com/longwudf/rustclash/releases/latest">下载安装包</a> ·
  <a href="docs/guide.md">安装与使用</a> ·
  <a href="https://github.com/longwudf/rustclash/raw/refs/heads/main/docs/media/demo.mp4">演示视频（MP4）</a>
</p>

在 OpenWrt 上集中管理订阅、节点和分流规则。打开 LuCI 中的 RustClash 面板，就能查看哪台设备在访问哪个域名、命中了什么规则，以及使用了哪个出口。

![RustClash 运行状态，展示当前出口、订阅用量和流量曲线](docs/media/overview.png)

<details>
<summary><strong>▶ 展开观看 19 秒演示</strong> · 切换节点、查看实时连接和 DNS 设置</summary>

![切换节点、查看实时连接和 DNS 设置](docs/media/preview.gif)

[下载带中文字幕的 MP4](https://github.com/longwudf/rustclash/raw/refs/heads/main/docs/media/demo.mp4)

</details>

## 从选择节点到检查连接

- **选择出口**　导入订阅后，可以手动指定节点，也可以让策略组按延迟自动选择，在节点不可用时切换到备用线路。
- **核对分流结果**　按客户端、域名或节点筛选实时连接，查看匹配规则、流量和连接时长。
- **管理 DNS**　配置 Fake-IP 过滤、DoH 和自定义 Hosts，为不同域名指定上游 DNS。

| 策略组与节点 | 实时连接 |
| :---: | :---: |
| [![RustClash 策略组与节点](docs/media/groups.png)](docs/media/groups.png) | [![连接目标、出口节点与命中规则](docs/media/connections.png)](docs/media/connections.png) |

<sub>截图和视频使用示例数据，节点延迟与流量仅用于展示界面。</sub>

提供 ARM64、ARMv7 和 x86_64 安装包，支持通过 LuCI 或独立 Web 面板管理。透明转发范围为指定 IPv4 网段的 TCP 流量。

[使用指南](docs/guide.md) · [ZTEPlus 插件 ZTEClash](https://github.com/longwudf/zteplus-plugin-zteclash) · [MIT 许可证](LICENSE)
