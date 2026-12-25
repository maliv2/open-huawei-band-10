# Open Huawei Band 10

[English](../../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · **Español** · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Descargar la última versión](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Conecta tu Huawei Band 10 a **Linux, iPhone o Android** por Bluetooth. Cada app funciona de forma independiente, guarda tu historial en tu dispositivo y no requiere cuenta de Huawei. Si usas Linux junto con tu teléfono, puedes sincronizarlos por Wi-Fi.

## Elige tu app

| | Huawei Band Linux | Open Band 10 para iPhone | Open Band 10 para Android |
|---|---|---|---|
| Descarga | Ubuntu 24.04 `.deb` o Linux x86_64 `.tar.gz` | iOS 16+ · `OpenBand10-v…-unsigned.ipa` | Android 8.0+ · `OpenBand10-v….apk` |
| Primer paso | Empareja en los ajustes Bluetooth de Linux y elige **Pulsera → Emparejar por HiChain**. | **Firma el IPA antes de instalar.** Abre la tarjeta del dispositivo y pulsa **Buscar Band 10**. | Instala el APK directamente, abre la tarjeta del dispositivo y pulsa **Buscar Band 10**. |
| Funciones por plataforma | Panel de escritorio, importación XML de Apple Salud y copias cifradas | Rutas GPS al aire libre y pronósticos por ubicación | Rutas GPS al aire libre, reenvío de notificaciones, control universal de música y sincronización QR sin conexión (sin Google Play Services) |
| Guía | [Guía de instalación y compilación en Linux](linux.es.md) | [Instalación y firma en iPhone](../../ios/i18n/README.es.md) | [Guía de instalación y compilación en Android](../../android/i18n/README.es.md) |

En un emparejamiento nuevo, introduce tu perfil y confirma en la pulsera. Si la pulsera ya está conectada a tu iPhone o Android, usa Wi-Fi para añadir Linux sin volver a emparejarla.

## Qué hacen las tres apps

- Consulta pasos, distancia, calorías, fases del sueño y entrenamientos. Sigue la frecuencia cardíaca, el oxígeno en sangre y el estrés a lo largo del tiempo.
- Inicia mediciones de pulso o estrés, configura alarmas y objetivos e instala esferas compatibles.
- Envía pronósticos del tiempo, fases lunares y mareas a la pulsera, recibe notificaciones y controla la música desde la muñeca. La disponibilidad depende de los permisos y el firmware.
- Cambia entre **12 idiomas integrados** (English, Türkçe, Deutsch, Español, Français, Italiano, Português, Русский, 中文, 日本語, 한국어, العربية) desde una única carpeta compartida [`locales/`](../../locales/i18n/README.es.md) — cualquiera puede añadir un nuevo idioma para Linux, iPhone y Android agregando un solo archivo JSON.

<p align="center">
  <img src="../images/today-en.png" width="520" alt="Pantalla Hoy en Linux con totales de actividad y línea de sueño">
  <br><em>Huawei Band Linux con datos de ejemplo</em>
</p>

## Uso de almacenamiento

Las tres apps están diseñadas para ser ligeras y rápidas sin sobrecargar tu dispositivo:

- **Tamaño base ~149× menor que la app oficial (99,3 % menos):** En iPhone, **Open Band 10** ocupa **4,7 MB** frente a **701,3 MB** de **HUAWEI Health: Europe**, gestionando localmente sincronización diaria, historial de salud, fases del sueño, entrenamientos, rutas GPS, clima, esferas, alarmas, notificaciones y control de música.
- **Almacenamiento local optimizado:**
  - **iOS:** El formato binario delta-varint + LZFSE redujo *Documentos y datos* en el mismo dispositivo de **2,6 MB → 1,4 MB (~46 % menos)** y comprimió el archivo de salud **~40–65×**.
  - **Linux:** La normalización de `health.sqlite` y la compresión diaria de rutas GPS en `routes.sqlite` redujeron el tamaño de la base de datos local **~8,7× (~88,6 % menos)**.
  - Los datos de versiones anteriores se migran automáticamente sin pérdida al iniciar por primera vez.

## Usar con Linux por Wi-Fi

Mantén la pulsera conectada a tu iPhone o Android. En la misma red de confianza, abre **Pulsera → Teléfono · Wi-Fi → Iniciar sesión Wi-Fi** en Linux. En tu teléfono, abre **Pulsera → PC Linux** y escanea el código QR en tres minutos.

La sesión cifrada completa los huecos del historial reciente en ambos dispositivos y copia las rutas GPS guardadas a Linux.

[Traducciones (`locales/`)](../../locales/i18n/README.es.md) · [Privacidad y seguridad](../../SECURITY.md) · [Créditos](../../NOTICE) · [AGPL-3.0-or-later](../../LICENSE)

Este proyecto independiente no está afiliado con Huawei.
