# Open Huawei Band 10

[English](../../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · **Português** · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Baixar a versão mais recente](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Conecte sua Huawei Band 10 ao **Linux, iPhone ou Android** via Bluetooth. Cada aplicativo funciona de forma independente, mantém seu histórico no dispositivo e dispensa conta Huawei. Se você usa Linux junto com o celular, pode sincronizá-los por Wi-Fi.

## Escolha seu aplicativo

| | Huawei Band Linux | Open Band 10 para iPhone | Open Band 10 para Android |
|---|---|---|---|
| Download | Ubuntu 24.04 `.deb` ou Linux x86_64 `.tar.gz` | iOS 16+ · `OpenBand10-v…-unsigned.ipa` | Android 8.0+ · `OpenBand10-v….apk` |
| Primeiro passo | Pareie nas configurações Bluetooth do Linux e escolha **Pulseira → Parear via HiChain**. | **Assine o IPA antes de instalar.** Abra o cartão do dispositivo e toque em **Procurar Band 10**. | Instale o APK diretamente, abra o cartão do dispositivo e toque em **Procurar Band 10**. |
| Recursos por plataforma | Painel de desktop, importação XML do Apple Saúde e backups criptografados | Rotas GPS ao ar livre e previsão do tempo por localização | Rotas GPS ao ar livre, encaminhamento de notificações, controle universal de música e sincronização QR offline (sem Google Play Services) |
| Guia | [Instalação e compilação no Linux](linux.pt.md) | [Instalação e assinatura no iPhone](../../ios/i18n/README.pt.md) | [Instalação e compilação no Android](../../android/i18n/README.pt.md) |

Para um novo pareamento, informe seu perfil e confirme na pulseira. Se ela já estiver conectada ao seu iPhone ou Android, use Wi-Fi para adicionar o Linux sem parear novamente.

## O que os três apps fazem

- Consulte passos, distância, calorias, estágios do sono e treinos. Acompanhe frequência cardíaca, oxigênio no sangue e estresse ao longo do tempo.
- Inicie medições de batimentos ou estresse, configure alarmes e metas e instale mostradores compatíveis.
- Envie previsão do tempo, fases da lua e marés para a pulseira, receba notificações e controle a música pelo pulso. A disponibilidade depende de permissões e firmware.
- Alterne entre **12 idiomas integrados** (English, Türkçe, Deutsch, Español, Français, Italiano, Português, Русский, 中文, 日本語, 한국어, العربية) a partir de uma única pasta compartilhada [`locales/`](../../locales/i18n/README.pt.md) — qualquer pessoa pode adicionar um novo idioma para Linux, iPhone e Android adicionando apenas um arquivo JSON.

<p align="center">
  <img src="../images/today-en.png" width="520" alt="Tela Hoje no Linux com totais de atividade e linha do tempo do sono">
  <br><em>Huawei Band Linux com dados de exemplo</em>
</p>

## Uso de armazenamento

Os três aplicativos foram projetados para serem leves e rápidos sem sobrecarregar seu dispositivo:

- **Tamanho base ~149× menor que o app oficial (99,3 % menor):** No iPhone, o **Open Band 10** tem **4,7 MB** contra **701,3 MB** do **HUAWEI Health: Europe**, cuidando localmente de sincronização diária, histórico de saúde, sono, treinos, rotas GPS, clima, mostradores, alarmes, notificações e controle de música.
- **Armazenamento local otimizado:**
  - **iOS:** O formato binário delta-varint + LZFSE reduziu *Documentos e Dados* no mesmo aparelho de **2,6 MB → 1,4 MB (~46 % menos)** e comprimiu o arquivo de saúde em **~40–65×**.
  - **Linux:** A normalização de `health.sqlite` e a compressão diária das rotas GPS em `routes.sqlite` reduziram o banco local em **~8,7× (~88,6 % menos)**.
  - Dados de versões anteriores são migrados automaticamente e sem perdas na primeira abertura.

## Usar com Linux via Wi-Fi

Mantenha a pulseira conectada ao seu iPhone ou Android. Na mesma rede confiável, abra **Pulseira → Telefone · Wi-Fi → Iniciar sessão Wi-Fi** no Linux. No celular, abra **Pulseira → PC Linux** e escaneie o código QR em até três minutos.

A sessão criptografada preenche lacunas no histórico recente de ambos os dispositivos e copia as rotas GPS salvas para o Linux.

[Traduções (`locales/`)](../../locales/i18n/README.pt.md) · [Privacidade e segurança](../../SECURITY.md) · [Créditos](../../NOTICE) · [AGPL-3.0-or-later](../../LICENSE)

Este projeto independente não tem vínculo com a Huawei.
