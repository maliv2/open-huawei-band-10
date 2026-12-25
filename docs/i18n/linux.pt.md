# Huawei Band Linux

[English](../linux.md) · [Türkçe](linux.tr.md) · [Deutsch](linux.de.md) · [Español](linux.es.md) · [Français](linux.fr.md) · [Italiano](linux.it.md) · **Português** · [Русский](linux.ru.md) · [中文](linux.zh.md) · [日本語](linux.ja.md) · [한국어](linux.ko.md) · [العربية](linux.ar.md) · [Visão geral](README.pt.md)

## Primeiros passos

Você precisa de uma Huawei Band 10 e um PC Linux com Bluetooth LE. Este projeto independente não tem vínculo com a Huawei.

1. **Instale o aplicativo.** Baixe o pacote Ubuntu 24.04 (`.deb`) ou o arquivo Linux x86_64 (`.tar.gz`) em [Releases](https://github.com/maliv2/open-huawei-band-10/releases/latest) e instale o `.deb` ou extraia e execute `huawei-band-linux`.
2. **Pareie no Linux.** Abra as configurações Bluetooth e pareie sua Band 10 com o chaveiro do sistema desbloqueado.
3. **Confirme no pulso.** No app, escolha **Pulseira → Parear via HiChain**, informe altura, peso, data de nascimento e sexo e aceite na pulseira. A chave é salva para reconexão automática.
4. **Selecione Sincronizar tudo** em **Hoje**. Em **Configurações**, agende sincronização automática (15/30/60 min), mude o tema ou escolha qualquer um dos 12 idiomas sem alterar o idioma da pulseira.

<p align="center">
  <img src="../images/today-en.png" width="560" alt="Tela Hoje com totais diários e linha do tempo do sono">
  <br><em>Tela Hoje no modo escuro com linha do tempo do sono e totais (dados de exemplo).</em>
</p>

## Uso diário

- **Medições ao vivo:** Clique em **Frequência cardíaca** ou **Estresse** em **Hoje** (fique parado por cerca de 40 s para estresse).
- **Sono e tendências:** Passe o mouse sobre **Estágios do sono** ou use as setas; compare dias em **Saúde → Sono total** e copie resumos para a área de transferência.
- **Treinos:** Abra **Treinos** para ver gráficos de pulso, SpO₂, zonas cardíacas e recuperação.
- **Personalização:** Gerencie alarmes, meta de passos, clima [Open-Meteo](https://open-meteo.com/) (lua e marés), mostradores `.hwt` compatíveis (194 × 368), painel de desktop (bandeja / barra Omarchy), notificações, controle de música MPRIS e **Encontrar pulseira / telefone**.

## Dados e backups

- O arquivo SQLite local (`~/.local/share/huawei-band-linux/health.sqlite`) e as exportações CSV/JSON não são criptografados e ficam restritos à sua conta de usuário.
- Importe **Apple Saúde XML** em **Arquivo → Importar Apple Health XML**.
- Para trocar de PC ou redefinir de fábrica, crie um backup criptografado `.bandvault` em **Arquivo** ou **Pulseira → Backup da pulseira**.

## Compilar a partir do código-fonte

Requer Rust 1.99.1 ([mise.toml](../../mise.toml)), compilador C, `pkg-config`, GTK 4.10+, libadwaita 1.5+, OpenSSL, BlueZ, D-Bus, `secret-tool` e `curl`.

```sh
# Arch Linux / Omarchy
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl iproute2 qrencode
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

Pacote Arch: `cd packaging && makepkg -si`. No Debian/Ubuntu instale `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools gnome-keyring curl iproute2 qrencode`.

[Guia iPhone](../../ios/i18n/README.pt.md) · [Guia Android](../../android/i18n/README.pt.md) · [Privacidade e segurança](../../SECURITY.md) · [AGPL-3.0-or-later](../../LICENSE) · [Créditos](../../NOTICE)
