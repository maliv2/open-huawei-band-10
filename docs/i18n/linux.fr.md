# Huawei Band Linux

[English](../linux.md) · [Türkçe](linux.tr.md) · [Deutsch](linux.de.md) · [Español](linux.es.md) · **Français** · [Italiano](linux.it.md) · [Português](linux.pt.md) · [Русский](linux.ru.md) · [中文](linux.zh.md) · [日本語](linux.ja.md) · [한국어](linux.ko.md) · [العربية](linux.ar.md) · [Vue d’ensemble](README.fr.md)

## Prise en main

Vous avez besoin d’un Huawei Band 10 et d’un PC Linux avec Bluetooth LE. Ce projet indépendant n’est pas affilié à Huawei.

1. **Installez l’application.** Téléchargez le paquet Ubuntu 24.04 (`.deb`) ou l’archive Linux x86_64 (`.tar.gz`) depuis [Releases](https://github.com/maliv2/open-huawei-band-10/releases/latest), puis installez le `.deb` ou extrayez et lancez `huawei-band-linux`.
2. **Associez sous Linux.** Ouvrez les paramètres Bluetooth et associez votre Band 10 avec le trousseau système déverrouillé.
3. **Confirmez au poignet.** Dans l’app, choisissez **Bracelet → Associer via HiChain**, saisissez taille, poids, date de naissance et sexe, puis acceptez sur le bracelet. La clé est enregistrée pour une reconnexion automatique.
4. **Choisissez Tout synchroniser** dans **Aujourd’hui**. Dans **Paramètres**, planifiez une synchronisation (15/30/60 min), changez de thème ou sélectionnez l’une des 12 langues sans modifier la langue du bracelet.

<p align="center">
  <img src="../images/today-en.png" width="560" alt="Écran Aujourd'hui avec totaux quotidiens et chronologie du sommeil">
  <br><em>Écran Aujourd’hui en mode sombre avec chronologie du sommeil et totaux (données d’exemple).</em>
</p>

## Utilisation quotidienne

- **Mesures en direct :** Cliquez sur **Fréquence cardiaque** ou **Stress** dans **Aujourd’hui** (restez immobile environ 40 s pour le stress).
- **Sommeil et tendances :** Survolez **Phases de sommeil** ou utilisez les flèches ; comparez les jours dans **Santé → Sommeil total** et copiez le résumé dans le presse-papiers.
- **Entraînements :** Ouvrez **Entraînements** pour consulter les courbes de fréquence cardiaque, SpO₂, zones et récupération.
- **Personnalisation :** Gérez alarmes, objectif de pas, météo [Open-Meteo](https://open-meteo.com/) (lune et marées), cadrans `.hwt` compatibles (194 × 368), panneau bureau (zone de notification / barre Omarchy), notifications, contrôle musical MPRIS et **Localiser le bracelet / téléphone**.

## Données et sauvegardes

- L’archive SQLite locale (`~/.local/share/huawei-band-linux/health.sqlite`) et les exports CSV/JSON sont non chiffrés et réservés à votre compte utilisateur.
- Importez **Apple Santé XML** via **Archives → Importer Apple Health XML**.
- Pour changer de PC ou réinitialiser le bracelet, créez une sauvegarde chiffrée `.bandvault` dans **Archives** ou **Bracelet → Sauvegarde du bracelet**.

## Compiler depuis les sources

Nécessite Rust 1.99.1 ([mise.toml](../../mise.toml)), compilateur C, `pkg-config`, GTK 4.10+, libadwaita 1.5+, OpenSSL, BlueZ, D-Bus, `secret-tool` et `curl`.

```sh
# Arch Linux / Omarchy
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl iproute2 qrencode
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

Paquet Arch : `cd packaging && makepkg -si`. Sous Debian/Ubuntu, installez `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools gnome-keyring curl iproute2 qrencode`.

[Guide iPhone](../../ios/i18n/README.fr.md) · [Guide Android](../../android/i18n/README.fr.md) · [Confidentialité et sécurité](../../SECURITY.md) · [AGPL-3.0-or-later](../../LICENSE) · [Crédits](../../NOTICE)
