# Contributing

Thanks for helping improve Brown Dust 2 Mod Manager. There are two main ways to contribute: reporting issues and contributing code.

## Reporting Issues

Found a bug or have an idea? [Open an issue](https://github.com/bruhnn/BD2ModManager/issues/new).

Before opening one, please [search existing issues](https://github.com/bruhnn/BD2ModManager/issues?q=is%3Aissue) to see if it was already reported.

### Bug reports

A good bug report includes:

- **App version** (shown in the app, or the release you downloaded)
- **What happened** and **what you expected** to happen
- **Steps to reproduce** the problem
- **Logs**: open **Logs** in the app, copy them to the clipboard, and paste them into the issue
- **Screenshots** if the problem is visual

### Feature requests

Describe the problem you want to solve, not only the solution. Examples or screenshots from other apps are welcome.

## Contributing Code

The app is built with [Tauri 2](https://tauri.app/) (Rust) and [Vue 3](https://vuejs.org/) (TypeScript).

### Requirements

- [Node.js](https://nodejs.org/) 20.19 or newer
- [pnpm](https://pnpm.io/) 10
- [Rust](https://www.rust-lang.org/tools/install) (stable)
- The [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system

### Setup

```bash
git clone https://github.com/bruhnn/BD2ModManager.git
cd BD2ModManager
pnpm install
pnpm download:modpreview   # downloads the built-in Mod Preview
pnpm tauri dev             # runs the app in development mode
```

### Project layout

```text
src/            Vue frontend
src/locales/    Translations (en-US is the source language)
src-tauri/      Rust backend
scripts/        Build helper scripts
docs/           Translated READMEs and screenshots
```

### Before opening a pull request

1. Create a branch from `main`.
2. Keep each pull request focused on one change.
3. Make sure the frontend type-checks and the app builds:
   ```bash
   pnpm type-check
   pnpm tauri build --no-sign   # release builds are signed in CI
   ```
4. If you added or changed UI text, update `src/locales/en-US.json` and check the other locales:
   ```bash
   pnpm i18n:check
   ```
5. Describe what changed and why in the pull request, with screenshots for UI changes.

### Translations

Translations live in `src/locales/`. To improve one, edit its JSON file. To add a new language, copy `en-US.json`, translate the values (not the keys), and register it in `src/i18n.ts`. Then add it to the language lists in `src/pages/settings/tabs/GeneralTab.vue` and `src/components/modals/WelcomeModal.vue`.
