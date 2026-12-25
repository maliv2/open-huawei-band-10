# Open Band 10 pour Android

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · **Français** · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Télécharger pour Android 8.0+](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 se connecte directement à votre Huawei Band 10 en Bluetooth Low Energy sur Android 8.0 (API 26) et supérieur. L’application fonctionne sans compte Huawei ni Google Play Services, conserve votre historique santé localement et n’utilise Internet que pour les prévisions Open-Meteo.

## Installer et connecter

1. Téléchargez `OpenBand10-v….apk` et `SHA256SUMS` de la même version. Vous pouvez vérifier le téléchargement avec `sha256sum -c --ignore-missing SHA256SUMS`. Autorisez les sources inconnues si Android le demande, puis installez l’APK directement.
2. Synchronisez l’historique non enregistré sur l’appareil précédent et déconnectez-le. Un nouvel appairage peut remplacer la connexion existante. Si le bracelet fonctionne déjà avec ce téléphone, reconnectez-le sans réinitialisation.
3. Ouvrez la carte de l’appareil dans **Aujourd’hui**, autorisez le Bluetooth, choisissez **Rechercher Band 10** et sélectionnez votre bracelet. Pour un nouvel appairage, renseignez votre profil et confirmez au poignet.
4. La synchronisation démarre automatiquement à la connexion et reste active via un service au premier plan. Tirez vers le bas pour actualiser. Si le profil n’a pas été confirmé, réessayez sous **Bracelet → Profil et objectifs**.

## Utilisation quotidienne

- **Aujourd’hui et Santé** — Lancez une mesure en direct de fréquence cardiaque ou de stress et consultez l’historique quotidien, les phases de sommeil, la SpO₂ et les tendances hebdomadaires.
- **Entraînements** — Autorisez la localisation précise pour les tracés GPS en extérieur. L’enregistrement commence lorsque le bracelet demande le GPS et s’arrête à la fin ou à la déconnexion.
- **Bracelet** — Gérez alarmes, cadrans compatibles (194 × 368), cadrans photo depuis la galerie, alertes, Localiser le téléphone et météo. La météo automatique utilise Open-Meteo ; les estimations de marées ne conviennent pas à la navigation.
- **Notifications et musique** — Activez l’**Accès aux notifications** pour Open Band 10 afin de transférer les notifications au poignet et contrôler la musique dans vos apps (Spotify, YouTube Music, etc.).
- **Archives** — Importez ou exportez localement vos données en JSON, CSV et résumés prêts pour l’IA.

## Connecter à Linux en Wi-Fi

Gardez le bracelet connecté à votre téléphone Android. Suivez les [étapes Wi-Fi](../../docs/i18n/README.fr.md#utiliser-avec-linux-en-wi-fi) sur un réseau de confiance : démarrez une session sur Linux sous **Bracelet → Téléphone · Wi-Fi**, puis ouvrez **Bracelet → PC Linux** sur Android et scannez le QR code (hors ligne via CameraX + ZXing).

La session chiffrée complète l’historique récent sur les deux appareils et copie les tracés GPS enregistrés vers Linux. Gardez l’application Android ouverte pour lancer des mesures depuis le bureau.

## Développement

Depuis la racine du dépôt, lancez les tests unitaires et compilez l’APK avec Gradle (JDK 17 et Android SDK 35 requis) :

```sh
cd android
./gradlew --no-daemon testDebugUnitTest assembleDebug
```

Ou exécutez `./.github/scripts/build-android.sh` pour compiler, vérifier la structure et la signature de l’APK et générer `dist/OpenBand10-v<version>.apk` avec `SHA256SUMS`.

[Protocole météo](../../docs/weather-protocol.md) · [Confidentialité et sécurité](../../SECURITY.md) · [Crédits](../../NOTICE)
