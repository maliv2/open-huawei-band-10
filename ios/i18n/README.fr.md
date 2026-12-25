# Open Band 10 pour iPhone

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · **Français** · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Télécharger pour iOS 16+](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 se connecte directement à votre Huawei Band 10 en Bluetooth. Vous pouvez synchroniser et consulter votre historique loin de votre ordinateur. Les prévisions météo nécessitent un accès Internet.

## Installer et connecter

1. Téléchargez l’IPA non signé et `SHA256SUMS` de la même version. Vérifiez le fichier avant signature sous Linux avec `sha256sum -c --ignore-missing SHA256SUMS`. **Signez l’IPA pour votre iPhone avant l’installation.** Vous pouvez aussi ouvrir `BandRoute.xcodeproj` dans Xcode, choisir votre équipe et un identifiant unique dans **Signing & Capabilities**, puis exécuter sur l’appareil.
2. Synchronisez l’historique en attente sur l’appareil précédent et déconnectez-le. Un nouvel appairage peut remplacer la connexion existante. Si le bracelet fonctionne déjà avec cet iPhone, reconnectez-le sans réinitialiser.
3. Touchez la carte de l’appareil dans **Aujourd’hui**, autorisez le Bluetooth, choisissez **Rechercher Band 10** et sélectionnez votre bracelet. Pour un nouvel appairage, renseignez votre profil et confirmez au poignet.
4. La synchronisation démarre à la connexion. Tirez vers le bas pour actualiser. Si votre profil n’a pas été confirmé, réessayez sous **Bracelet → Profil et objectifs**.

## Utilisation quotidienne

- **Aujourd’hui et Santé** — Touchez l’icône cœur ou stress pour mesurer. Ouvrez une carte pour explorer l’historique, les phases de sommeil et les tendances hebdomadaires.
- **Entraînements** — Autorisez la localisation précise pour les tracés extérieurs. L’enregistrement commence lorsque le bracelet demande le GPS et s’arrête à la fin ou à la déconnexion.
- **Bracelet** — Gérez alarmes, cadrans compatibles, alertes et météo. Choisissez une ville fixe pour éviter l’accès à la position. La météo automatique utilise les noms de lieux Apple et Open-Meteo ; les estimations de marées ne conviennent pas à la navigation.
- **Musique et notifications** — Autorisez l’accès média pour Apple Music. Activez le partage des notifications iOS uniquement si vous souhaitez voir vos messages sur le bracelet.
- **Archives** — Importez ou exportez des fichiers JSON et CSV jusqu’à 128 Mio. Activez la protection par mot de passe avant partage. Les exports excluent les tracés GPS et les clés d’appairage.

## Connecter à Linux en Wi-Fi

Gardez le bracelet connecté à l’iPhone. Suivez les [étapes Wi-Fi](../../docs/i18n/README.fr.md#utiliser-avec-linux-en-wi-fi) sur un réseau de confiance et gardez le QR code privé. Tant que l’app téléphone est ouverte, le PC peut lancer des mesures, synchroniser, envoyer la météo et modifier les réglages pris en charge.

La synchronisation complète les 30 derniers jours et actualise la journée en cours. Les valeurs locales existantes restent prioritaires et les tracés enregistrés sont copiés automatiquement vers Linux. Pour révoquer l’accès, choisissez **Oublier le PC** sur iPhone et **Oublier l’iPhone** sur Linux.

## Développement

Depuis la racine du dépôt, exécutez `./ios/tests/run.sh` pour les tests simulés Bluetooth et protocole. Avec Swift et un SDK Darwin Swift sous Linux, `./ios/build-linux.sh` génère un IPA non signé dans `target/`. Les releases GitHub utilisent Xcode.

Le service domestique optionnel sous Linux (`ios/share.sh`) sert le dernier build sur `/OpenBand10.ipa` en HTTP sur le port 53317 (à utiliser uniquement sur un réseau domestique de confiance ; la signature reste requise).

[Cartographie du protocole](../mapping/README.md) · [Protocole météo](../../docs/weather-protocol.md) · [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) · [Apple Notification Center Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterService_Reference/Specification/Specification.html) · [Crédits](../../NOTICE)
