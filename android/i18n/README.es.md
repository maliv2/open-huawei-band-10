# Open Band 10 para Android

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · **Español** · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Descargar para Android 8.0+](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 se conecta directamente a tu Huawei Band 10 por Bluetooth Low Energy en Android 8.0 (API 26) y versiones posteriores. Funciona sin cuenta de Huawei ni Google Play Services, guarda tu historial de salud en el teléfono y solo usa internet para pronósticos de Open-Meteo.

## Instalar y conectar

1. Descarga `OpenBand10-v….apk` y `SHA256SUMS` de la misma versión. Puedes verificar la descarga con `sha256sum -c --ignore-missing SHA256SUMS`. Permite instalar apps desconocidas si Android lo solicita e instala el APK directamente.
2. Sincroniza el historial no guardado en el dispositivo anterior y desconéctalo. Un nuevo emparejamiento puede reemplazar la conexión anterior. Si la pulsera ya funciona con este teléfono, vuelve a conectar sin restablecerla.
3. Abre la tarjeta del dispositivo en **Hoy**, concede los permisos Bluetooth, elige **Buscar Band 10** y selecciona tu pulsera. En un emparejamiento nuevo, completa tu perfil y confirma en la muñeca.
4. La sincronización comienza automáticamente al conectar y se mantiene activa con un servicio en primer plano. Desliza hacia abajo para actualizar. Si tu perfil no se confirmó, vuelve a intentarlo en **Pulsera → Perfil y objetivos**.

## Uso diario

- **Hoy y Salud** — Inicia mediciones en vivo de pulso o estrés y consulta historial diario, fases del sueño, SpO₂ y tendencias semanales.
- **Entrenamientos** — Permite ubicación precisa para rutas GPS al aire libre. La grabación empieza cuando la pulsera pide GPS y termina al detenerse o desconectarse.
- **Pulsera** — Gestiona alarmas, esferas compatibles (194 × 368), esferas de foto desde galería, alertas, Buscar teléfono y clima. El clima automático usa Open-Meteo; las mareas estimadas no sirven para navegación.
- **Notificaciones y música** — Activa el **Acceso a notificaciones** para Open Band 10 para reenviar notificaciones a la muñeca y controlar la música en apps multimedia (Spotify, YouTube Music, etc.).
- **Archivo** — Importa o exporta resúmenes de salud en JSON, CSV y formato listo para IA localmente en tu dispositivo.

## Conectar a Linux por Wi-Fi

Mantén la pulsera conectada a tu teléfono Android. Sigue los [pasos de Wi-Fi](../../docs/i18n/README.es.md#usar-con-linux-por-wi-fi) en una red de confianza: inicia sesión en Linux en **Pulsera → Teléfono · Wi-Fi**, abre **Pulsera → PC Linux** en Android y escanea el código QR (sin conexión vía CameraX + ZXing).

La sesión cifrada completa huecos del historial reciente en ambos dispositivos y copia las rutas GPS guardadas a Linux. Mantén abierta la app de Android para iniciar mediciones desde el escritorio.

## Desarrollo

Desde la raíz del repositorio, ejecuta pruebas unitarias y compila el APK con Gradle (requiere JDK 17 y Android SDK 35):

```sh
cd android
./gradlew --no-daemon testDebugUnitTest assembleDebug
```

O ejecuta `./.github/scripts/build-android.sh` para compilar, verificar la estructura y firma del APK y generar `dist/OpenBand10-v<version>.apk` con `SHA256SUMS`.

[Protocolo del tiempo](../../docs/weather-protocol.md) · [Privacidad y seguridad](../../SECURITY.md) · [Créditos](../../NOTICE)
