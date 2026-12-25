# iPhone용 Open Band 10

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · **한국어** · [العربية](README.ar.md)

[iOS 16+용 다운로드](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10은 Bluetooth로 Huawei Band 10에 직접 연결됩니다. 컴퓨터가 없어도 기록을 동기화하고 확인할 수 있으며, 일기예보는 인터넷 연결이 필요합니다.

## 설치 및 연결

1. 같은 릴리스에서 미서명 IPA와 `SHA256SUMS`를 다운로드합니다. 서명 전 Linux에서 `sha256sum -c --ignore-missing SHA256SUMS`로 검증할 수 있습니다. **설치 전에 iPhone용으로 IPA에 서명하세요.** 또는 Xcode에서 `BandRoute.xcodeproj`를 열고 **Signing & Capabilities**에서 팀과 고유 Bundle ID를 설정해 기기에서 실행할 수 있습니다.
2. 이전 기기에서 저장되지 않은 기록을 동기화하고 연결을 해제하세요. 새 페어링은 이전 연결을 대체할 수 있습니다. 이미 이 iPhone에서 사용 중이라면 초기화 없이 다시 연결하세요.
3. **오늘** 화면의 기기 카드를 탭하고 Bluetooth를 허용한 뒤 **Band 10 찾기**에서 밴드를 선택하세요. 새 페어링 시 프로필을 입력하고 손목에서 확인하세요.
4. 연결되면 동기화가 시작됩니다. 아래로 당겨 새로고침할 수 있으며, 프로필이 확인되지 않았다면 **밴드 → 프로필 및 목표**에서 다시 시도하세요.

## 일상 사용

- **오늘 및 건강** — 심박 또는 스트레스 아이콘을 탭해 측정하고, 카드를 열어 기록·수면 단계·주간 추이를 확인하세요.
- **운동** — 야외 경로를 위해 정확한 위치 권한을 허용하세요. 밴드가 GPS를 요청하면 기록이 시작되고 중단되거나 연결이 끊기면 종료됩니다.
- **밴드** — 알람, 호환 워치 페이스, 알림, 날씨를 관리합니다. 위치 접근을 피하려면 고정 도시를 선택하세요. 자동 날씨는 Apple 지명과 Open-Meteo를 사용하며 조수 추정치는 항해용이 아닙니다.
- **음악 및 알림** — Apple Music을 위해 미디어 접근을 허용하세요. 밴드에서 메시지를 보려면 iOS 알림 공유를 켜세요.
- **아카이브** — 최대 128 MiB의 JSON·CSV 파일을 가져오거나 내보냅니다. 공유 전 비밀번호 보호를 켜세요(GPS 경로와 페어링 키는 제외됩니다).

## Wi-Fi로 Linux에 연결하기

밴드를 iPhone에 연결된 상태로 두세요. 신뢰할 수 있는 네트워크에서 [Wi-Fi 설정 단계](../../docs/i18n/README.ko.md#wi-fi로-linux와-함께-사용하기)를 따르고 QR 코드는 비공개로 유지하세요. 앱이 열려 있는 동안 PC에서 측정 요청, 동기화, 날씨 전송 및 지원 설정 변경을 할 수 있습니다.

동기화는 최근 30일의 공백을 채우고 당일 기록을 갱신합니다. 기존 로컬 값이 우선하며 저장된 경로는 자동으로 Linux에 복사됩니다. 접근을 해제하려면 iPhone에서 **PC 지우기**, Linux에서 **iPhone 지우기**를 선택하세요.

## 개발

저장소 루트에서 `./ios/tests/run.sh`로 시뮬레이션 Bluetooth 및 프로토콜 테스트를 실행합니다. Linux에서 Swift와 Darwin Swift SDK가 있으면 `./ios/build-linux.sh`로 `target/`에 미서명 IPA를 생성할 수 있습니다(GitHub 릴리스는 Xcode 사용).

선택 사항인 Linux 홈 서비스(`ios/share.sh`)는 포트 53317 HTTP `/OpenBand10.ipa`에서 최신 빌드를 제공합니다(신뢰할 수 있는 홈 네트워크 전용, 서명 필수).

[프로토콜 매핑](../mapping/README.md) · [날씨 프로토콜](../../docs/weather-protocol.md) · [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) · [Apple Notification Center Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterService_Reference/Specification/Specification.html) · [크레딧](../../NOTICE)
