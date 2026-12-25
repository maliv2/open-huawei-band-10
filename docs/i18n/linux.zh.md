# Huawei Band Linux

[English](../linux.md) · [Türkçe](linux.tr.md) · [Deutsch](linux.de.md) · [Español](linux.es.md) · [Français](linux.fr.md) · [Italiano](linux.it.md) · [Português](linux.pt.md) · [Русский](linux.ru.md) · **中文** · [日本語](linux.ja.md) · [한국어](linux.ko.md) · [العربية](linux.ar.md) · [概览](README.zh.md)

## 快速开始

需要一块 Huawei Band 10 和支持低功耗蓝牙（BLE）的 Linux 电脑。本项目为独立开源项目，与华为无任何关联。

1. **安装应用。** 从 [Releases](https://github.com/maliv2/open-huawei-band-10/releases/latest) 下载 Ubuntu 24.04 安装包（`.deb`）或 Linux x86_64 压缩包（`.tar.gz`），安装 `.deb` 或解压后运行 `huawei-band-linux`。
2. **在 Linux 中配对。** 打开蓝牙设置并配对 Band 10，确保系统密钥环已解锁。
3. **在手腕上确认。** 在应用中选择 **手环 → 通过 HiChain 配对**，输入身高、体重、出生日期和性别，并在手环上确认。应用会保存密钥以便下次自动重连。
4. **在「今日」选择「全部同步」。** 在 **设置** 中可开启定时同步（15/30/60 分钟）、切换主题或在 12 种应用语言之间切换，且不会更改手环语言。

<p align="center">
  <img src="../images/today-en.png" width="560" alt="深色模式下的今日界面，包含活动汇总与睡眠时间轴">
  <br><em>深色模式下的今日界面与睡眠时间轴（示例数据）。</em>
</p>

## 日常使用

- **实时测量：** 在 **今日** 点击 **心率** 或 **压力**（压力测量请保持静止约 40 秒）。
- **睡眠与趋势：** 悬停查看 **睡眠阶段** 或使用方向键浏览；在 **健康 → 总睡眠** 中对比多日数据，并可复制睡眠摘要到剪贴板。
- **锻炼：** 打开 **锻炼** 查看心率、血氧、心率区间和恢复时间曲线。
- **自定义手环：** 管理闹钟、步数目标、[Open-Meteo](https://open-meteo.com/) 天气（含月相与潮汐）、兼容 `.hwt` 表盘（194 × 368）、桌面面板（托盘 / Omarchy 栏）、通知转发、MPRIS 音乐控制以及 **查找手环 / 手机**。

## 数据与备份

- 本地 SQLite 归档（`~/.local/share/huawei-band-linux/health.sqlite`）及 CSV/JSON 导出均未加密，仅限当前用户访问。
- 可通过 **归档 → 导入 Apple Health XML** 导入苹果健康数据。
- 迁移至新电脑或恢复出厂设置前，请在 **归档** 或 **手环 → 手环备份** 中创建加密的 `.bandvault` 备份。

## 从源码构建

需要 Rust 1.99.1（[mise.toml](../../mise.toml)）、C 编译器、`pkg-config`、GTK 4.10+、libadwaita 1.5+、OpenSSL、BlueZ、D-Bus、`secret-tool` 和 `curl`。

```sh
# Arch Linux / Omarchy
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl iproute2 qrencode
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

构建 Arch 软件包：`cd packaging && makepkg -si`。Debian/Ubuntu 请安装 `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools gnome-keyring curl iproute2 qrencode`。

[iPhone 指南](../../ios/i18n/README.zh.md) · [Android 指南](../../android/i18n/README.zh.md) · [隐私与安全](../../SECURITY.md) · [AGPL-3.0-or-later](../../LICENSE) · [致谢](../../NOTICE)
