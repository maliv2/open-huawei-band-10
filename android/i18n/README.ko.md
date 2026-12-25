# Android용 Open Band 10

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · **한국어** · [العربية](README.ar.md)

[Android 8.0+용 다운로드](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10은 Android 8.0(API 26) 이상에서 Huawei Band 10과 Bluetooth Low Energy로 직접 연결됩니다. Huawei 계정이나 Google Play 서비스 없이 동작하며 건강 기록을 휴대폰에 로컬로 저장하고, 인터넷은 Open-Meteo 일기예보에만 사용합니다.

## 설치 및 연결

1. 같은 릴리스에서 `OpenBand10-v….apk`와 `SHA256SUMS`를 다운로드합니다. `sha256sum -c --ignore-missing SHA256SUMS`로 검증할 수 있습니다. Android 안내에 따라 알 수 없는 앱 설치를 허용한 뒤 APK를 직접 설치하세요.
2. 이전 기기에서 저장되지 않은 기록을 동기화하고 연결을 해제하세요. 새 페어링은 이전 연결을 대체할 수 있습니다. 이미 이 휴대폰에서 사용 중이라면 초기화 없이 다시 연결하세요.
3. **오늘** 화면의 기기 카드를 열고 Bluetooth 권한을 허용한 뒤 **Band 10 찾기**에서 밴드를 선택하세요. 새 페어링 시 프로필을 입력하고 손목에서 확인하세요.
4. 연결되면 동기화가 자동 시작되며 포그라운드 서비스로 유지됩니다. 아래로 당겨 새로고침할 수 있습니다. 프로필이 확인되지 않았다면 **밴드 → 프로필 및 목표**에서 다시 시도하세요.

## 일상 사용

- **오늘 및 건강** — 실시간 심박수 또는 스트레스 측정을 시작하고 일별 기록, 수면 단계, SpO₂, 주간 추이를 확인합니다.
- **운동** — 야외 GPS 경로를 위해 정확한 위치 권한을 허용하세요. 밴드가 GPS를 요청하면 기록이 시작되고 중단되거나 연결이 끊기면 종료됩니다.
- **밴드** — 알람, 호환 워치 페이스(194 × 368), 갤러리 사진 워치 페이스, 알림, 휴대폰 찾기, 날씨를 관리합니다. 자동 날씨는 Open-Meteo를 사용하며 조수 추정치는 항해용이 아닙니다.
- **알림 및 음악** — Open Band 10의 **알림 접근 권한**을 켜면 휴대폰 알림을 손목으로 전달하고 미디어 앱(Spotify, YouTube Music 등)을 제어할 수 있습니다.
- **아카이브** — JSON, CSV 및 AI용 건강 요약을 기기에 로컬로 가져오거나 내보냅니다.

## Wi-Fi로 Linux에 연결하기

밴드를 Android 휴대폰에 연결된 상태로 두세요. 신뢰할 수 있는 네트워크에서 [Wi-Fi 설정 단계](../../docs/i18n/README.ko.md#wi-fi로-linux와-함께-사용하기)를 따르세요: Linux의 **밴드 → 휴대폰 · Wi-Fi**에서 세션을 시작하고 Android의 **밴드 → Linux PC**에서 QR 코드를 스캔하세요(CameraX + ZXing 오프라인 인식).

암호화된 세션이 양쪽 기기의 최근 기록 공백을 채우고 저장된 GPS 경로를 Linux로 복사합니다. 데스크톱에서 측정을 시작하려면 Android 앱을 열어 두세요.

## 개발

저장소 루트에서 Gradle로 단위 테스트와 APK 빌드를 실행합니다(JDK 17 및 Android SDK 35 필요):

```sh
cd android
./gradlew --no-daemon testDebugUnitTest assembleDebug
```

또는 `./.github/scripts/build-android.sh`를 실행해 빌드, APK 구조 및 서명 검증, `dist/OpenBand10-v<version>.apk` 및 `SHA256SUMS` 생성을 한 번에 수행할 수 있습니다.

[날씨 프로토콜](../../docs/weather-protocol.md) · [개인정보 및 보안](../../SECURITY.md) · [크레딧](../../NOTICE)
