# Open Band 10 para iPhone

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · **Español** · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Descargar para iOS 16+](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 se conecta directamente a tu Huawei Band 10 por Bluetooth. Puedes sincronizar y revisar tu historial lejos del ordenador. Los pronósticos del tiempo requieren acceso a internet.

## Instalar y conectar

1. Descarga el IPA sin firmar y `SHA256SUMS` de la misma versión. Verifica el archivo antes de firmarlo en Linux con `sha256sum -c --ignore-missing SHA256SUMS`. **Firma el IPA para tu iPhone antes de instalarlo.** También puedes abrir `BandRoute.xcodeproj` en Xcode, elegir tu equipo y un identificador único en **Signing & Capabilities** y ejecutarlo en tu dispositivo.
2. Sincroniza el historial pendiente en el dispositivo anterior y desconéctalo. Un nuevo emparejamiento puede reemplazar la conexión anterior. Si la pulsera ya funciona con este iPhone, vuelve a conectar sin restablecerla.
3. Pulsa la tarjeta del dispositivo en **Hoy**, permite Bluetooth, elige **Buscar Band 10** y selecciona tu pulsera. En un emparejamiento nuevo, completa tu perfil y confirma en la muñeca. Si aparece la configuración sin cuenta, revisa los avisos antes de continuar.
4. La sincronización comienza al conectar. Desliza hacia abajo para actualizar. Si tu perfil no se confirmó, vuelve a intentarlo en **Pulsera → Perfil y objetivos**.

## Uso diario

- **Hoy y Salud** — Toca el icono de corazón o estrés para medir. Abre una tarjeta para ver historial, fases del sueño y tendencias semanales.
- **Entrenamientos** — Permite ubicación precisa para rutas al aire libre. La grabación empieza cuando la pulsera pide GPS y termina al detenerse o desconectarse. La grabación en segundo plano depende de los permisos de iOS.
- **Pulsera** — Gestiona alarmas, esferas compatibles, alertas y clima. Elige una ciudad fija para evitar acceso a la ubicación. El clima automático usa nombres de lugar de Apple y pronósticos de Open-Meteo; las mareas estimadas no sirven para navegación.
- **Música y notificaciones** — Permite acceso multimedia para Apple Music. Activa compartir notificaciones de iOS solo si deseas ver mensajes en la pulsera.
- **Archivo** — Importa o exporta archivos JSON y CSV de hasta 128 MiB. Activa la contraseña antes de compartir. Las exportaciones excluyen rutas GPS y claves de emparejamiento. Haz copia de seguridad antes de cambiar el identificador de app.

## Conectar a Linux por Wi-Fi

Mantén la pulsera conectada al iPhone. Sigue los [pasos de Wi-Fi](../../docs/i18n/README.es.md#usar-con-linux-por-wi-fi) en una red de confianza y mantén privado el código QR. Mientras la app del teléfono esté abierta, el PC puede solicitar mediciones, sincronizar, enviar el tiempo y cambiar ajustes compatibles.

La sincronización completa huecos de los últimos 30 días y actualiza el último día. Los valores locales existentes tienen prioridad. Las rutas guardadas se copian a Linux automáticamente. Para revocar acceso, elige **Olvidar PC** en iPhone y **Olvidar iPhone** en Linux.

## Desarrollo

Desde la raíz del repositorio, ejecuta `./ios/tests/run.sh` para pruebas simuladas de Bluetooth y protocolo. Con Swift y un SDK Darwin Swift en Linux, `./ios/build-linux.sh` genera un IPA sin firmar en `target/`. Los lanzamientos de GitHub usan Xcode.

El servicio doméstico opcional en Linux (`ios/share.sh`) sirve la compilación más reciente en `/OpenBand10.ipa` por HTTP en el puerto 53317 (úsalo solo en una red doméstica de confianza; sigue requiriendo firma).

[Mapa de protocolo](../mapping/README.md) · [Protocolo del tiempo](../../docs/weather-protocol.md) · [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) · [Apple Notification Center Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterService_Reference/Specification/Specification.html) · [Créditos](../../NOTICE)
