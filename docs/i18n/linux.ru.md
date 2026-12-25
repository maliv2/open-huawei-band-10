# Huawei Band Linux

[English](../linux.md) · [Türkçe](linux.tr.md) · [Deutsch](linux.de.md) · [Español](linux.es.md) · [Français](linux.fr.md) · [Italiano](linux.it.md) · [Português](linux.pt.md) · **Русский** · [中文](linux.zh.md) · [日本語](linux.ja.md) · [한국어](linux.ko.md) · [العربية](linux.ar.md) · [Обзор](README.ru.md)

## Начало работы

Понадобятся Huawei Band 10 и ПК с Linux и Bluetooth LE. Этот независимый проект не связан с Huawei.

1. **Установите приложение.** Скачайте пакет Ubuntu 24.04 (`.deb`) или архив Linux x86_64 (`.tar.gz`) на странице [Releases](https://github.com/maliv2/open-huawei-band-10/releases/latest), установите `.deb` или распакуйте архив и запустите `huawei-band-linux`.
2. **Выполните сопряжение в Linux.** Откройте настройки Bluetooth и подключите Band 10 при разблокированном системном хранилище ключей.
3. **Подтвердите на браслете.** В приложении выберите **Браслет → Сопряжение через HiChain**, введите рост, вес, дату рождения и пол и подтвердите запрос на браслете. Ключ сохраняется для автоматического переподключения.
4. **Выберите «Синхронизировать всё»** на экране **Сегодня**. В **Настройках** можно задать автосинхронизацию (15/30/60 мин), сменить тему и выбрать любой из 12 языков приложения, не меняя язык браслета.

<p align="center">
  <img src="../images/today-en.png" width="560" alt="Экран Сегодня с дневными показателями и графиком сна">
  <br><em>Экран Сегодня в тёмной теме с графиком сна и итогами дня (пример данных).</em>
</p>

## Ежедневное использование

- **Живые измерения:** Нажмите **Пульс** или **Стресс** на экране **Сегодня** (для стресса оставайтесь неподвижны ~40 с).
- **Сон и тренды:** Наведите курсор на **Фазы сна** или используйте стрелки; сравнивайте дни в разделе **Здоровье → Общий сон** и копируйте отчёт в буфер обмена.
- **Тренировки:** Откройте **Тренировки**, чтобы посмотреть графики пульса, SpO₂, пульсовых зон и восстановления.
- **Настройка браслета:** Управляйте будильниками, целью шагов, погодой [Open-Meteo](https://open-meteo.com/) (фазы Луны и приливы), совместимыми циферблатами `.hwt` (194 × 368), панелью рабочего стола (трей / панель Omarchy), уведомлениями, управлением музыкой MPRIS и **Поиском браслета / телефона**.

## Данные и резервные копии

- Локальный архив SQLite (`~/.local/share/huawei-band-linux/health.sqlite`) и экспорт CSV/JSON хранятся без шифрования с правами только для вашего пользователя.
- Импортируйте **Apple Health XML** через **Архив → Импорт Apple Health XML**.
- Для переноса на другой ПК или перед сбросом создайте шифрованную копию `.bandvault` в разделе **Архив** или **Браслет → Резервная копия браслета**.

## Сборка из исходного кода

Требуются Rust 1.99.1 ([mise.toml](../../mise.toml)), компилятор C, `pkg-config`, GTK 4.10+, libadwaita 1.5+, OpenSSL, BlueZ, D-Bus, `secret-tool` и `curl`.

```sh
# Arch Linux / Omarchy
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl iproute2 qrencode
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

Пакет Arch: `cd packaging && makepkg -si`. В Debian/Ubuntu установите `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools gnome-keyring curl iproute2 qrencode`.

[Руководство iPhone](../../ios/i18n/README.ru.md) · [Руководство Android](../../android/i18n/README.ru.md) · [Конфиденциальность и безопасность](../../SECURITY.md) · [AGPL-3.0-or-later](../../LICENSE) · [Благодарности](../../NOTICE)
