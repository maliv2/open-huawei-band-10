# Traduções (`locales/`)

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · **Português** · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

Os três aplicativos (**Linux**, **iPhone** e **Android**) compartilham esta única pasta `locales/`.
Você pode adicionar um novo idioma a todas as plataformas de uma vez adicionando **apenas um arquivo JSON**, sem alterar código Rust, Swift ou Kotlin.

## Idiomas incluídos

| Código | Idioma | Direção |
|---|---|---|
| `en` | English | LTR |
| `tr` | Türkçe | LTR |
| `de` | Deutsch | LTR |
| `es` | Español | LTR |
| `fr` | Français | LTR |
| `it` | Italiano | LTR |
| `pt` | Português | LTR |
| `ru` | Русский | LTR |
| `zh` | 简体中文 | LTR |
| `ja` | 日本語 | LTR |
| `ko` | 한국어 | LTR |
| `ar` | العربية | RTL |

## Adicionar um novo idioma

1. Copie `locales/en.json` para `locales/<código>.json` usando um código BCP-47 (por exemplo `locales/nl.json`, `locales/pl.json` ou `locales/pt-BR.json`).
2. Atualize o bloco `_meta` no topo do arquivo:
   ```json
   "_meta": {
     "code": "nl",
     "name": "Nederlands",
     "english_name": "Dutch",
     "direction": "ltr"
   }
   ```
   - `code` deve corresponder ao nome do arquivo (`nl.json` → `"nl"`).
   - `name` aparece no seletor de **Idioma** do aplicativo.
   - `direction` é `"ltr"` ou `"rtl"`.
3. Traduza os valores dentro de `"strings"`.
   - Mantenha as chaves (lado esquerdo) inalteradas.
   - Preserve os marcadores numerados `{0}`, `{1}`, `{2}` (você pode reordená-los conforme a gramática).
   - Qualquer chave ausente ou vazia volta automaticamente para o inglês.
4. Valide o arquivo:
   ```sh
   python3 scripts/check-locales.py
   ```
5. Recompile qualquer plataforma:
   - **Linux:** `cargo build --locked` (`build.rs` embute automaticamente cada `locales/*.json`).
   - **iPhone:** Xcode e `./ios/build-linux.sh` empacotam automaticamente a pasta `locales/`.
   - **Android:** O Gradle copia automaticamente `locales/*.json` para `assets/locales/`.
