# Open Band 10 para iPhone

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · **Português** · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Baixar para iOS 16+](https://github.com/maliv2/open-huawei-band-10/releases/latest)

O Open Band 10 conecta-se diretamente à sua Huawei Band 10 via Bluetooth. Você pode sincronizar e consultar seu histórico longe do computador. Previsões do tempo requerem acesso à internet.

## Instalar e conectar

1. Baixe o IPA sem assinatura e `SHA256SUMS` da mesma versão. Verifique o arquivo antes de assinar no Linux com `sha256sum -c --ignore-missing SHA256SUMS`. **Assine o IPA para o seu iPhone antes de instalar.** Como alternativa, abra `BandRoute.xcodeproj` no Xcode, escolha sua equipe e um identificador único em **Signing & Capabilities** e execute no aparelho.
2. Sincronize o histórico pendente no aparelho anterior e desconecte-o. Um novo pareamento pode substituir a conexão anterior. Se a pulseira já funciona com este iPhone, reconecte sem redefinir.
3. Toque no cartão do dispositivo em **Hoje**, permita Bluetooth, escolha **Procurar Band 10** e selecione sua pulseira. Em um novo pareamento, preencha seu perfil e confirme no pulso.
4. A sincronização inicia ao conectar. Puxe para baixo para atualizar. Se o perfil não foi confirmado, tente novamente em **Pulseira → Perfil e metas**.

## Uso diário

- **Hoje e Saúde** — Toque no ícone de coração ou estresse para medir. Abra um cartão para ver histórico, estágios do sono e tendências semanais.
- **Treinos** — Permita localização precisa para rotas ao ar livre. A gravação começa quando a pulseira solicita GPS e termina quando para ou desconecta.
- **Pulseira** — Gerencie alarmes, mostradores compatíveis, alertas e clima. Escolha uma cidade fixa para evitar acesso à localização. O clima automático usa nomes de locais da Apple e previsões do Open-Meteo; estimativas de maré não servem para navegação.
- **Música e notificações** — Permita acesso à mídia para o Apple Music. Ative o compartilhamento de notificações do iOS apenas se quiser ver mensagens na pulseira.
- **Arquivo** — Importe ou exporte arquivos JSON e CSV de até 128 MiB. Ative a senha antes de compartilhar. Exportações excluem rotas GPS e chaves de pareamento.

## Conectar ao Linux via Wi-Fi

Mantenha a pulseira conectada ao iPhone. Siga os [passos de Wi-Fi](../../docs/i18n/README.pt.md#usar-com-linux-via-wi-fi) em uma rede confiável e mantenha o código QR privado. Com o app aberto no celular, o PC pode pedir medições, sincronizar, enviar clima e alterar configurações compatíveis.

A sincronização preenche lacunas dos últimos 30 dias e atualiza o dia atual. Valores locais existentes têm prioridade e rotas salvas são copiadas automaticamente para o Linux. Para revogar o acesso, escolha **Esquecer PC** no iPhone e **Esquecer iPhone** no Linux.

## Desenvolvimento

Na raiz do repositório, execute `./ios/tests/run.sh` para testes simulados de Bluetooth e protocolo. Com Swift e um Darwin Swift SDK no Linux, `./ios/build-linux.sh` gera um IPA sem assinatura em `target/`. As releases do GitHub usam Xcode.

O serviço doméstico opcional no Linux (`ios/share.sh`) serve a compilação mais recente em `/OpenBand10.ipa` via HTTP na porta 53317 (use apenas em rede doméstica confiável; assinatura continua obrigatória).

[Mapeamento de protocolo](../mapping/README.md) · [Protocolo de clima](../../docs/weather-protocol.md) · [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) · [Apple Notification Center Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterService_Reference/Specification/Specification.html) · [Créditos](../../NOTICE)
