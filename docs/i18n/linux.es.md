# Huawei Band Linux

[English](../linux.md) · [Türkçe](linux.tr.md) · [Deutsch](linux.de.md) · **Español** · [Français](linux.fr.md) · [Italiano](linux.it.md) · [Português](linux.pt.md) · [Русский](linux.ru.md) · [中文](linux.zh.md) · [日本語](linux.ja.md) · [한국어](linux.ko.md) · [العربية](linux.ar.md) · [Resumen](README.es.md)

## Primeros pasos

Necesitas una Huawei Band 10 y un ordenador Linux con Bluetooth LE. Este proyecto independiente no está afiliado con Huawei.

1. **Instala la aplicación.** Descarga el paquete de Ubuntu 24.04 (`.deb`) o el archivo Linux x86_64 (`.tar.gz`) desde [Lanzamientos](https://github.com/maliv2/open-huawei-band-10/releases/latest). Instala el `.deb` o extrae el `.tar.gz` y ejecuta `huawei-band-linux`.
2. **Empareja en Linux.** Abre los ajustes de Bluetooth y empareja tu Band 10. Asegúrate de que el llavero del sistema esté desbloqueado.
3. **Confirma en la muñeca.** En la app, elige **Pulsera → Emparejar por HiChain**, introduce altura, peso, fecha de nacimiento y sexo, y acepta en la pulsera. La app guarda la clave y se reconecta automáticamente.
4. **Selecciona Sincronizar todo** en **Hoy**. En **Ajustes** puedes programar sincronización automática (15/30/60 min), cambiar tema o elegir cualquiera de los 12 idiomas sin cambiar el idioma de la pulsera.

<p align="center">
  <img src="../images/today-en.png" width="560" alt="Pantalla Hoy con totales diarios y línea de tiempo del sueño">
  <br><em>Pantalla Hoy en modo oscuro con cronología del sueño y totales diarios (datos de ejemplo).</em>
</p>

## Uso diario

- **Medición en vivo:** Pulsa **Frecuencia cardíaca** o **Estrés** en **Hoy** (mantente quieto unos 40 s para estrés).
- **Sueño y tendencias:** Pasa el cursor sobre **Fases del sueño** o usa las flechas; compara días en **Salud → Sueño total** y copia resúmenes al portapapeles.
- **Entrenamientos:** Abre **Entrenamientos** para revisar gráficas de pulso, SpO₂, zonas cardíacas y tiempo de recuperación.
- **Personalización:** Configura alarmas, objetivo de pasos, clima con [Open-Meteo](https://open-meteo.com/) (fases lunares y mareas), esferas `.hwt` compatibles (194 × 368), panel de escritorio (bandeja / barra Omarchy), notificaciones, control musical MPRIS y **Buscar pulsera / teléfono**.

## Datos y copias de seguridad

- El archivo SQLite local (`~/.local/share/huawei-band-linux/health.sqlite`) y las exportaciones CSV/JSON no están cifrados y solo son accesibles por tu usuario.
- Puedes importar **Apple Health XML** desde **Archivo → Importar Apple Health XML**.
- Para cambiar de PC o restablecer de fábrica, crea una copia cifrada `.bandvault` desde **Archivo** o **Pulsera → Copia de pulsera**.

## Compilar desde el código fuente

Requiere Rust 1.99.1 ([mise.toml](../../mise.toml)), compilador C, `pkg-config`, GTK 4.10+, libadwaita 1.5+, OpenSSL, BlueZ, D-Bus, `secret-tool` y `curl`.

```sh
# Arch Linux / Omarchy
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl iproute2 qrencode
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

Para un paquete Arch: `cd packaging && makepkg -si`. En Debian/Ubuntu instala `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools gnome-keyring curl iproute2 qrencode`.

[Guía de iPhone](../../ios/i18n/README.es.md) · [Guía de Android](../../android/i18n/README.es.md) · [Privacidad y seguridad](../../SECURITY.md) · [AGPL-3.0-or-later](../../LICENSE) · [Créditos](../../NOTICE)
