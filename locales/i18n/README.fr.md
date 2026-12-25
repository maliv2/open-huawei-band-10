# Traductions (`locales/`)

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · **Français** · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

Les trois applications (**Linux**, **iPhone** et **Android**) partagent cet unique dossier `locales/`.
Vous pouvez ajouter une nouvelle langue sur toutes les plateformes à la fois en ajoutant **un seul fichier JSON**, sans modifier de code Rust, Swift ou Kotlin.

## Langues incluses

| Code | Langue | Direction |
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

## Ajouter une nouvelle langue

1. Copiez `locales/en.json` vers `locales/<code>.json` avec un code BCP-47 (par exemple `locales/nl.json`, `locales/pl.json` ou `locales/pt-BR.json`).
2. Mettez à jour le bloc `_meta` en haut du fichier :
   ```json
   "_meta": {
     "code": "nl",
     "name": "Nederlands",
     "english_name": "Dutch",
     "direction": "ltr"
   }
   ```
   - `code` doit correspondre au nom du fichier (`nl.json` → `"nl"`).
   - `name` apparaît dans le sélecteur de **Langue** de l’application.
   - `direction` vaut `"ltr"` ou `"rtl"`.
3. Traduisez les valeurs dans `"strings"`.
   - Ne modifiez pas les clés (côté gauche).
   - Conservez les paramètres numérotés `{0}`, `{1}`, `{2}` (vous pouvez les réordonner selon la grammaire).
   - Toute clé manquante ou vide bascule automatiquement sur l’anglais.
4. Validez votre fichier :
   ```sh
   python3 scripts/check-locales.py
   ```
5. Recompilez la plateforme de votre choix :
   - **Linux :** `cargo build --locked` (`build.rs` intègre automatiquement tous les `locales/*.json`).
   - **iPhone :** Xcode et `./ios/build-linux.sh` incluent automatiquement le dossier `locales/`.
   - **Android :** Gradle copie automatiquement `locales/*.json` dans `assets/locales/`.
