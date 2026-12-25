# Open Band 10 para Android

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · **Português** · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Baixar para Android 8.0+](https://github.com/maliv2/open-huawei-band-10/releases/latest)

O Open Band 10 conecta-se diretamente à sua Huawei Band 10 via Bluetooth Low Energy no Android 8.0 (API 26) ou superior. Funciona sem conta Huawei nem Google Play Services, mantém o histórico de saúde no celular e usa internet apenas para previsões do Open-Meteo.

## Instalar e conectar

1. Baixe `OpenBand10-v….apk` e `SHA256SUMS` da mesma versão. Você pode verificar o download com `sha256sum -c --ignore-missing SHA256SUMS`. Permita instalar apps desconhecidos se o Android solicitar e instale o APK diretamente.
2. Sincronize qualquer histórico não salvo no dispositivo anterior e desconecte-o. Um novo pareamento pode substituir a conexão anterior. Se a pulseira já funciona com este celular, reconecte sem redefini-la.
3. Abra o cartão do dispositivo em **Hoje**, conceda permissões de Bluetooth, escolha **Procurar Band 10** e selecione sua pulseira. Em um novo pareamento, preencha seu perfil e confirme no pulso.
4. A sincronização começa automaticamente ao conectar e permanece ativa por um serviço em primeiro plano. Puxe para baixo para atualizar. Se o perfil não foi confirmado, tente novamente em **Pulseira → Perfil e metas**.

## Uso diário

- **Hoje e Saúde** — Inicie medições ao vivo de batimentos ou estresse e explore histórico diário, estágios do sono, SpO₂ e tendências semanais.
- **Treinos** — Permita localização precisa para rotas GPS ao ar livre. A gravação inicia quando a pulseira solicita GPS e termina ao parar ou desconectar.
- **Pulseira** — Gerencie alarmes, mostradores compatíveis (194 × 368), mostradores com fotos da galeria, alertas, Encontrar telefone e clima. O clima automático usa Open-Meteo; estimativas de maré não servem para navegação.
- **Notificações e música** — Ative o **Acesso a notificações** para o Open Band 10 para encaminhar notificações ao pulso e controlar músicas em apps de mídia (Spotify, YouTube Music etc.).
- **Arquivo** — Importe ou exporte resumos de saúde em JSON, CSV e formato pronto para IA localmente no dispositivo.

## Conectar ao Linux via Wi-Fi

Mantenha a pulseira conectada ao seu Android. Siga os [passos de Wi-Fi](../../docs/i18n/README.pt.md#usar-com-linux-via-wi-fi) em uma rede confiável: inicie uma sessão no Linux em **Pulseira → Telefone · Wi-Fi**, abra **Pulseira → PC Linux** no Android e escaneie o código QR (offline via CameraX + ZXing).

A sessão criptografada preenche lacunas no histórico recente de ambos os dispositivos e copia as rotas GPS salvas para o Linux. Mantenha o app Android aberto para iniciar medições pelo computador.

## Desenvolvimento

Na raiz do repositório, execute testes unitários e compile o APK com Gradle (requer JDK 17 e Android SDK 35):

```sh
cd android
./gradlew --no-daemon testDebugUnitTest assembleDebug
```

Ou execute `./.github/scripts/build-android.sh` para compilar, verificar estrutura e assinatura do APK e gerar `dist/OpenBand10-v<version>.apk` com `SHA256SUMS`.

[Protocolo de clima](../../docs/weather-protocol.md) · [Privacidade e segurança](../../SECURITY.md) · [Créditos](../../NOTICE)
