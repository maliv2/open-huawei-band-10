# Open Huawei Band 10

[English](../../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · **中文** · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[下载最新版本](https://github.com/maliv2/open-huawei-band-10/releases/latest)

通过蓝牙将您的 Huawei Band 10 连接到 **Linux、iPhone 或 Android**。每个应用均可独立运行，数据完全保存在本地设备，无需华为账号。如果同时使用手机和 Linux，可通过 Wi-Fi 同步。

## 选择应用

| | Huawei Band Linux | iPhone 版 Open Band 10 | Android 版 Open Band 10 |
|---|---|---|---|
| 下载 | Ubuntu 24.04 `.deb` 或 Linux x86_64 `.tar.gz` | iOS 16+ · `OpenBand10-v…-unsigned.ipa` | Android 8.0+ · `OpenBand10-v….apk` |
| 第一步 | 在 Linux 蓝牙设置中配对，然后选择 **手环 → 通过 HiChain 配对**。 | **安装前请先签名 IPA。** 打开设备卡片并点击 **搜索 Band 10**。 | 直接安装 APK，打开设备卡片并点击 **搜索 Band 10**。 |
| 平台特性 | 桌面面板、Apple 健康 XML 导入与加密备份 | 户外 GPS 轨迹与定位天气预报 | 户外 GPS 轨迹、通知转发、通用音乐控制与离线二维码同步（无需 Google Play 服务） |
| 指南 | [Linux 安装与构建指南](linux.zh.md) | [iPhone 安装与签名指南](../../ios/i18n/README.zh.md) | [Android 安装与构建指南](../../android/i18n/README.zh.md) |

首次配对时请输入个人资料并在手环上确认。如果手环已连接至 iPhone 或 Android，可通过 Wi-Fi 添加 Linux，无需重新配对。

## 三端通用功能

- 查看步数、距离、卡路里、睡眠阶段和锻炼记录，长期追踪心率、血氧和压力变化。
- 发起心率或压力测量，设置闹钟与目标，并安装兼容表盘。
- 向手环推送天气预报、月相和潮汐信息，接收通知并在手腕上控制音乐播放。可用性取决于权限和固件版本。
- 内置 **12 种语言**（English, Türkçe, Deutsch, Español, Français, Italiano, Português, Русский, 中文, 日本語, 한국어, العربية），由统一的 [`locales/`](../../locales/i18n/README.zh.md) 目录驱动——只需添加一个 JSON 文件即可同时为 Linux、iPhone 和 Android 新增语言支持。

<p align="center">
  <img src="../images/today-en.png" width="520" alt="Linux 今日界面，展示活动统计与睡眠时间轴">
  <br><em>使用示例数据的 Huawei Band Linux</em>
</p>

## 存储占用

三款应用均以轻巧高速为设计目标：

- **基础安装包比官方应用小约 149 倍（减少 99.3%）：** 在 iPhone 上，**Open Band 10** 基础大小仅 **4.7 MB**，而 **HUAWEI Health: Europe** 高达 **701.3 MB**，同时完整提供本地同步、健康历史、睡眠阶段、锻炼、GPS 轨迹、天气、表盘、闹钟、通知和音乐控制。
- **优化的本地存储：**
  - **iOS：** 采用 delta-varint + LZFSE 二进制格式后，同一设备上的 *文稿与数据* 从 **2.6 MB 降至 1.4 MB（减少约 46%）**，健康归档文件压缩 **约 40–65 倍**。
  - **Linux：** 规范化 `health.sqlite` 并按天压缩 `routes.sqlite` 中的 GPS 轨迹后，本地数据库体积缩小 **约 8.7 倍（减少约 88.6%）**。
  - 旧版本数据会在首次启动时自动无损迁移。

## 通过 Wi-Fi 与 Linux 配合使用

保持手环与 iPhone 或 Android 连接。在同一受信任网络下，在 Linux 上打开 **手环 → 手机 · Wi-Fi → 启动 Wi-Fi 会话**；在手机上打开 **手环 → Linux PC** 并在三分钟内扫描二维码。

加密会话会自动补齐两端的近期历史记录，并将保存的 GPS 轨迹同步到 Linux。

[翻译 (`locales/`)](../../locales/i18n/README.zh.md) · [隐私与安全](../../SECURITY.md) · [致谢](../../NOTICE) · [AGPL-3.0-or-later](../../LICENSE)

本项目为独立开源项目，与华为无任何关联。
