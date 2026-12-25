# Android 版 Open Band 10

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · **中文** · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[下载 Android 8.0+ 版本](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 可在 Android 8.0（API 26）及更高版本上通过低功耗蓝牙（BLE）直接连接您的 Huawei Band 10。无需华为账号或 Google Play 服务，健康记录完全保存在手机本地，仅在获取 Open-Meteo 天气预报时访问网络。

## 安装与连接

1. 从同一发布版本下载 `OpenBand10-v….apk` 和 `SHA256SUMS`。可用 `sha256sum -c --ignore-missing SHA256SUMS` 校验文件。如 Android 提示，请允许安装未知来源应用，然后直接安装 APK。
2. 先同步旧设备上未保存的历史记录并断开连接。重新配对可能会替换原有连接。若手环已与当前手机配对，直接重连即可，无需重置。
3. 在 **今日** 页面打开设备卡片，授予蓝牙权限，选择 **搜索 Band 10** 并点击您的手环。首次配对时请填写个人资料并在手环上确认。
4. 连接后自动开始同步，并通过前台服务保持连接。下拉可刷新。如个人资料未确认，请在 **手环 → 个人资料与目标** 中重试。

## 日常使用

- **今日与健康** — 发起实时心率或压力测量，查看每日记录、睡眠阶段、血氧和每周趋势。
- **锻炼** — 授予精确位置权限以记录户外 GPS 轨迹。手环请求 GPS 时自动开始记录，停止或断开时结束。
- **手环** — 管理闹钟、兼容表盘（194 × 368）、相册自定义照片表盘、提醒、查找手机与天气。自动天气使用 Open-Meteo；潮汐估算不适用于航海导航。
- **通知与音乐** — 为 Open Band 10 开启 **通知使用权**，即可将手机通知推送到手环并在腕上控制各类媒体应用（Spotify、YouTube Music 等）。
- **归档** — 在设备本地导入或导出 JSON、CSV 以及适用于 AI 分析的健康摘要。

## 通过 Wi-Fi 连接 Linux

保持手环与 Android 手机连接。在同一受信任网络中参照 [Wi-Fi 连接步骤](../../docs/i18n/README.zh.md#通过-wi-fi-与-linux-配合使用)：在 Linux 的 **手环 → 手机 · Wi-Fi** 启动会话，再在 Android 上打开 **手环 → Linux PC** 并扫描二维码（基于 CameraX + ZXing 离线识别）。

加密会话会自动补齐两端的近期记录并将保存的 GPS 轨迹同步到 Linux。保持 Android 应用打开即可从桌面端发起测量。

## 开发

在仓库根目录使用 Gradle 运行单元测试并构建 APK（需 JDK 17 与 Android SDK 35）：

```sh
cd android
./gradlew --no-daemon testDebugUnitTest assembleDebug
```

或运行 `./.github/scripts/build-android.sh` 自动构建、校验 APK 结构与签名，并生成 `dist/OpenBand10-v<version>.apk` 与 `SHA256SUMS`。

[天气协议](../../docs/weather-protocol.md) · [隐私与安全](../../SECURITY.md) · [致谢](../../NOTICE)
