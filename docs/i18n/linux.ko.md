# Huawei Band Linux

[English](../linux.md) · [Türkçe](linux.tr.md) · [Deutsch](linux.de.md) · [Español](linux.es.md) · [Français](linux.fr.md) · [Italiano](linux.it.md) · [Português](linux.pt.md) · [Русский](linux.ru.md) · [中文](linux.zh.md) · [日本語](linux.ja.md) · **한국어** · [العربية](linux.ar.md) · [개요](README.ko.md)

## 시작하기

Huawei Band 10과 Bluetooth LE를 지원하는 Linux PC가 필요합니다. 이 독립 프로젝트는 Huawei와 무관합니다.

1. **앱 설치.** [Releases](https://github.com/maliv2/open-huawei-band-10/releases/latest)에서 Ubuntu 24.04 패키지(`.deb`) 또는 Linux x86_64 압축 파일(`.tar.gz`)을 받아 설치하거나 압축을 풀어 `huawei-band-linux`를 실행합니다.
2. **Linux에서 페어링.** Bluetooth 설정에서 Band 10을 페어링하고 시스템 키링 잠금을 해제하세요.
3. **손목에서 확인.** 앱에서 **밴드 → HiChain으로 페어링**을 선택해 키·체중·생년월일·성별을 입력하고 밴드에서 승인하세요. 키가 저장되어 다음부터 자동 재연결을 시도합니다.
4. **오늘 → 모두 동기화**를 선택하세요. **설정**에서 자동 동기화(15/30/60분), 테마, 12개 앱 언어를 변경할 수 있으며 밴드 언어는 유지됩니다.

<p align="center">
  <img src="../images/today-en.png" width="560" alt="다크 모드의 오늘 화면(활동 합계 및 수면 타임라인)">
  <br><em>다크 모드의 오늘 화면과 수면 타임라인(샘플 데이터).</em>
</p>

## 일상 사용

- **실시간 측정:** **오늘**에서 **심박수** 또는 **스트레스**를 선택하세요(스트레스는 약 40초간 움직이지 마세요).
- **수면 및 추이:** **수면 단계**에 마우스를 올리거나 방향키로 탐색하고, **건강 → 총 수면**에서 날짜별 비교 및 요약 복사를 할 수 있습니다.
- **운동:** **운동**에서 심박수·SpO₂·심박 구간·회복 시간을 확인하세요.
- **맞춤 설정:** 알람, 걸음 목표, [Open-Meteo](https://open-meteo.com/) 날씨(달의 위상·조수 포함), 호환 `.hwt` 워치 페이스(194 × 368), 데스크톱 패널(트레이 / Omarchy 바), 알림 전달, MPRIS 음악 제어, **밴드 / 휴대폰 찾기**를 지원합니다.

## 데이터 및 백업

- 로컬 SQLite 아카이브(`~/.local/share/huawei-band-linux/health.sqlite`)와 CSV/JSON 내보내기는 암호화되지 않으며 사용자 계정 전용 권한으로 보호됩니다.
- **아카이브 → Apple Health XML 가져오기**로 데이터를 가져올 수 있습니다.
- PC 이전이나 공장 초기화 전에는 **아카이브** 또는 **밴드 → 밴드 백업**에서 암호화된 `.bandvault` 백업을 만드세요.

## 소스에서 빌드

Rust 1.99.1([mise.toml](../../mise.toml)), C 컴파일러, `pkg-config`, GTK 4.10+, libadwaita 1.5+, OpenSSL, BlueZ, D-Bus, `secret-tool`, `curl`이 필요합니다.

```sh
# Arch Linux / Omarchy
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl iproute2 qrencode
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

Arch 패키지: `cd packaging && makepkg -si`. Debian/Ubuntu에서는 `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools gnome-keyring curl iproute2 qrencode`를 설치하세요.

[iPhone 가이드](../../ios/i18n/README.ko.md) · [Android 가이드](../../android/i18n/README.ko.md) · [개인정보 및 보안](../../SECURITY.md) · [AGPL-3.0-or-later](../../LICENSE) · [크레딧](../../NOTICE)
