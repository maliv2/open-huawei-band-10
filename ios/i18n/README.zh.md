# iPhone 版 Open Band 10

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · **中文** · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[下载 iOS 16+ 版本](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 可通过蓝牙直接连接您的 Huawei Band 10。无需电脑也能随时同步并查看历史记录；天气预报需要联网。

## 安装与连接

1. 从同一发布版本下载未签名的 IPA 与 `SHA256SUMS`。签名前可在 Linux 上使用 `sha256sum -c --ignore-missing SHA256SUMS` 校验。**安装前请先为您的 iPhone 签名 IPA。** 也可在 Xcode 中打开 `BandRoute.xcodeproj`，在 **Signing & Capabilities** 中选择您的开发团队和唯一包名后直接运行到设备。
2. 先同步旧设备上未保存的数据并断开连接。新配对可能会覆盖旧连接。若手环已与此 iPhone 配对，直接重连即可，无需重置。
3. 在 **今日** 点击设备卡片，允许蓝牙权限，选择 **搜索 Band 10** 并点击您的手环。首次配对时填写个人资料并在手腕上确认。
4. 连接后自动开始同步，下拉可刷新。若资料未确认，请在 **手环 → 个人资料与目标** 中重试。

## 日常使用

- **今日与健康** — 点击心率或压力图标即可测量；点开卡片可查看历史记录、睡眠阶段和每周趋势。
- **锻炼** — 授予精确位置权限以记录户外轨迹。手环请求 GPS 时开始记录，停止或断开时结束；后台记录取决于 iOS 权限。
- **手环** — 管理闹钟、兼容表盘、提醒和天气。可选择固定城市以避免位置访问。自动天气使用 Apple 地名和 Open-Meteo 预报；潮汐估算不可用于航海导航。
- **音乐与通知** — 允许访问媒体库以控制 Apple Music；仅在希望手环显示消息时开启 iOS 通知共享。
- **归档** — 导入或导出最大 128 MiB 的 JSON 与 CSV 文件。分享前请开启密码保护；导出不包含 GPS 轨迹和配对密钥。

## 通过 Wi-Fi 连接 Linux

保持手环与 iPhone 连接。在受信任网络中按照 [Wi-Fi 步骤](../../docs/i18n/README.zh.md#通过-wi-fi-与-linux-配合使用) 操作，并妥善保管二维码。只要手机应用处于打开状态，电脑即可请求测量、同步数据、推送天气并修改支持的设置。

同步会补齐最近 30 天的缺失记录并刷新当天数据，优先保留本地已有值，并自动将已保存的轨迹复制到 Linux。如需撤销访问，请在 iPhone 上选择 **忘记电脑**，在 Linux 上选择 **忘记 iPhone**。

## 开发

在仓库根目录运行 `./ios/tests/run.sh` 进行模拟蓝牙与协议测试。在 Linux 上配合 Swift 与 Darwin Swift SDK 运行 `./ios/build-linux.sh` 可在 `target/` 生成未签名 IPA；GitHub 发布版使用 Xcode 构建。

可选的 Linux 家庭局域网服务（`ios/share.sh`）可通过 HTTP 53317 端口在 `/OpenBand10.ipa` 提供最新构建（仅限受信任家庭网络，仍需签名）。

[协议映射](../mapping/README.md) · [天气协议](../../docs/weather-protocol.md) · [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) · [Apple Notification Center Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterService_Reference/Specification/Specification.html) · [致谢](../../NOTICE)
