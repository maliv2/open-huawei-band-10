# Open Huawei Band 10

[English](../../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · **한국어** · [العربية](README.ar.md)

[최신 릴리스 다운로드](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Huawei Band 10을 Bluetooth로 **Linux, iPhone 또는 Android**에 연결하세요. 각 앱은 독립적으로 동작하며 기록을 기기에 로컬로 저장하고 Huawei 계정이 필요하지 않습니다. 스마트폰과 Linux를 함께 사용한다면 Wi-Fi로 동기화할 수 있습니다.

## 앱 선택

| | Huawei Band Linux | iPhone용 Open Band 10 | Android용 Open Band 10 |
|---|---|---|---|
| 다운로드 | Ubuntu 24.04 `.deb` 또는 Linux x86_64 `.tar.gz` | iOS 16+ · `OpenBand10-v…-unsigned.ipa` | Android 8.0+ · `OpenBand10-v….apk` |
| 첫 단계 | Linux Bluetooth 설정에서 페어링한 뒤 **밴드 → HiChain으로 페어링**을 선택하세요. | **설치 전 IPA에 서명하세요.** 기기 카드를 열고 **Band 10 찾기**를 탭하세요. | APK를 직접 설치하고 기기 카드를 연 뒤 **Band 10 찾기**를 탭하세요. |
| 플랫폼 기능 | 데스크톱 패널, Apple 건강 XML 가져오기 및 암호화 백업 | 야외 GPS 경로 및 위치 기반 일기예보 | 야외 GPS 경로, 알림 전달, 범용 음악 제어 및 오프라인 QR 동기화 (Google Play 서비스 불필요) |
| 안내 | [Linux 설치 및 빌드 가이드](linux.ko.md) | [iPhone 설치 및 서명 가이드](../../ios/i18n/README.ko.md) | [Android 설치 및 빌드 가이드](../../android/i18n/README.ko.md) |

새로 페어링할 때는 프로필을 입력하고 밴드에서 확인하세요. 이미 iPhone이나 Android에 연결되어 있다면 다시 페어링하지 않고 Wi-Fi로 Linux를 추가할 수 있습니다.

## 세 앱의 공통 기능

- 걸음 수, 거리, 칼로리, 수면 단계, 운동 기록을 확인하고 심박수, 혈중 산소, 스트레스 추이를 추적합니다.
- 심박수 또는 스트레스 측정을 시작하고 알람과 목표를 설정하며 호환 워치 페이스를 설치합니다.
- 일기예보, 달의 위상, 조수 정보를 밴드로 전송하고 알림을 받으며 손목에서 음악을 제어합니다. 지원 여부는 권한 및 펌웨어에 따라 다릅니다.
- 단일 공유 [`locales/`](../../locales/i18n/README.ko.md) 폴더를 통해 **12개 기본 언어**(English, Türkçe, Deutsch, Español, Français, Italiano, Português, Русский, 中文, 日本語, 한국어, العربية)를 전환할 수 있으며, JSON 파일 하나만 추가하면 Linux·iPhone·Android 모두에 새 언어를 추가할 수 있습니다.

<p align="center">
  <img src="../images/today-en.png" width="520" alt="활동 합계와 수면 타임라인이 표시된 Linux 오늘 화면">
  <br><em>샘플 데이터가 표시된 Huawei Band Linux</em>
</p>

## 저장 공간 사용량

세 앱 모두 기기에 부담을 주지 않도록 가볍고 빠르게 설계되었습니다:

- **공식 앱보다 약 149배 작은 기본 앱 크기(99.3% 감소):** iPhone에서 **Open Band 10**의 기본 크기는 **4.7 MB**인 반면 **HUAWEI Health: Europe**은 **701.3 MB**이며, 일일 동기화, 건강 기록, 수면, 운동, GPS 경로, 날씨, 워치 페이스, 알람, 알림, 음악 제어를 모두 로컬로 처리합니다.
- **최적화된 로컬 저장소:**
  - **iOS:** delta-varint + LZFSE 바이너리 형식으로 동일 기기의 *문서 및 데이터*를 **2.6 MB → 1.4 MB(약 46% 감소)**로 줄이고 건강 아카이브 파일을 **약 40–65배** 압축했습니다.
  - **Linux:** `health.sqlite` 정규화와 `routes.sqlite`의 일별 GPS 경로 압축으로 로컬 DB 크기를 **약 8.7배(약 88.6% 감소)** 줄였습니다.
  - 이전 버전의 데이터는 첫 실행 시 자동으로 무손실 마이그레이션됩니다.

## Wi-Fi로 Linux와 함께 사용하기

밴드를 iPhone 또는 Android에 연결된 상태로 유지하세요. 같은 신뢰할 수 있는 네트워크에서 Linux의 **밴드 → 휴대폰 · Wi-Fi → Wi-Fi 세션 시작**을 열고, 휴대폰의 **밴드 → Linux PC**에서 3분 이내에 QR 코드를 스캔하세요.

암호화된 세션이 양쪽 기기의 최근 기록 공백을 채우고 저장된 GPS 경로를 Linux로 복사합니다.

[번역 (`locales/`)](../../locales/i18n/README.ko.md) · [개인정보 및 보안](../../SECURITY.md) · [크레딧](../../NOTICE) · [AGPL-3.0-or-later](../../LICENSE)

이 독립 프로젝트는 Huawei와 무관합니다.
