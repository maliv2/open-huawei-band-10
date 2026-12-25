# Open Huawei Band 10

[English](../../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · **Français** · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Télécharger la dernière version](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Connectez votre Huawei Band 10 à **Linux, iPhone ou Android** en Bluetooth. Chaque application fonctionne de manière autonome, conserve votre historique localement et ne nécessite aucun compte Huawei. Si vous utilisez Linux avec votre téléphone, vous pouvez les synchroniser en Wi-Fi.

## Choisir votre application

| | Huawei Band Linux | Open Band 10 pour iPhone | Open Band 10 pour Android |
|---|---|---|---|
| Téléchargement | Ubuntu 24.04 `.deb` ou Linux x86_64 `.tar.gz` | iOS 16+ · `OpenBand10-v…-unsigned.ipa` | Android 8.0+ · `OpenBand10-v….apk` |
| Première étape | Associez dans les paramètres Bluetooth Linux, puis choisissez **Bracelet → Associer via HiChain**. | **Signez l’IPA avant l’installation.** Ouvrez la carte de l’appareil et touchez **Rechercher Band 10**. | Installez l’APK directement, ouvrez la carte de l’appareil et touchez **Rechercher Band 10**. |
| Fonctions par plateforme | Panneau de bureau, import XML Apple Santé et sauvegardes chiffrées | Tracés GPS en extérieur et météo géolocalisée | Tracés GPS en extérieur, transfert des notifications, contrôle musical universel et synchro QR hors ligne (sans Google Play Services) |
| Guide | [Installation et compilation Linux](linux.fr.md) | [Installation et signature iPhone](../../ios/i18n/README.fr.md) | [Installation et compilation Android](../../android/i18n/README.fr.md) |

Lors d’un nouvel appairage, saisissez votre profil et confirmez sur le bracelet. S’il est déjà connecté à votre iPhone ou Android, utilisez le Wi-Fi pour ajouter Linux sans réappairer le bracelet.

## Fonctionnalités communes aux trois applications

- Consultez pas, distance, calories, phases de sommeil et entraînements. Suivez fréquence cardiaque, oxygène sanguin et stress dans le temps.
- Lancez une mesure de fréquence cardiaque ou de stress, réglez alarmes et objectifs et installez des cadrans compatibles.
- Envoyez météo, phases lunaires et marées au bracelet, recevez vos notifications et contrôlez la musique depuis votre poignet. La disponibilité dépend des autorisations et du firmware.
- Basculez entre **12 langues intégrées** (English, Türkçe, Deutsch, Español, Français, Italiano, Português, Русский, 中文, 日本語, 한국어, العربية) grâce à un dossier partagé unique [`locales/`](../../locales/i18n/README.fr.md) — chacun peut ajouter une nouvelle langue pour Linux, iPhone et Android avec un seul fichier JSON.

<p align="center">
  <img src="../images/today-en.png" width="520" alt="Écran Aujourd'hui sous Linux avec totaux d'activité et chronologie du sommeil">
  <br><em>Huawei Band Linux avec données d’exemple</em>
</p>

## Empreinte de stockage

Les trois applications sont conçues pour rester légères et rapides sans encombrer votre appareil :

- **Taille de base ~149× plus petite que l’app officielle (99,3 % plus petite) :** Sur iPhone, **Open Band 10** pèse **4,7 Mo** contre **701,3 Mo** pour **HUAWEI Health: Europe**, tout en gérant localement synchronisation quotidienne, historique santé, sommeil, entraînements, tracés GPS, météo, cadrans, alarmes, notifications et contrôle musical.
- **Stockage local optimisé :**
  - **iOS :** Le format binaire delta-varint + LZFSE a réduit *Documents et données* sur le même appareil de **2,6 Mo → 1,4 Mo (~46 % de moins)** et compressé l’archive santé de **~40–65×**.
  - **Linux :** La normalisation de `health.sqlite` et la compression quotidienne des tracés GPS dans `routes.sqlite` ont réduit la base locale de **~8,7× (~88,6 % de moins)**.
  - Les données existantes des versions antérieures sont migrées automatiquement et sans perte au premier lancement.

## Utiliser avec Linux en Wi-Fi

Gardez le bracelet connecté à votre iPhone ou Android. Sur le même réseau de confiance, ouvrez **Bracelet → Téléphone · Wi-Fi → Démarrer la session Wi-Fi** sur Linux. Sur votre téléphone, ouvrez **Bracelet → PC Linux** et scannez le QR code sous trois minutes.

La session chiffrée complète l’historique récent sur les deux appareils et copie les tracés GPS enregistrés vers Linux.

[Traductions (`locales/`)](../../locales/i18n/README.fr.md) · [Confidentialité et sécurité](../../SECURITY.md) · [Crédits](../../NOTICE) · [AGPL-3.0-or-later](../../LICENSE)

Ce projet indépendant n’est pas affilié à Huawei.
