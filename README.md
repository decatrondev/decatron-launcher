# Decatron Launcher

> Provisional name. The name lives only in `brand.json`.

An open-source launcher for Minecraft: Java Edition, for Windows and Linux, built with Tauri and Rust.
It is designed for playing in community: instances, mod loaders, mods and modpacks, multiple Microsoft
accounts, and series that streamers create from Decatron.

**Status:** in development. The website (https://launcher.decatron.net) and the app skeleton exist: window,
navigation, language and theme. It does not install or launch the game yet.

[Español](README.es.md)

## Repository layout
| Path | What it is |
|------|------------|
| `apps/landing` | Website (React + Vite) |
| `apps/launcher` | Desktop app: React UI in `src/`, Tauri + Rust program in `src-tauri/` |
| `packages/ui` | Design tokens and React components shared by the website and the launcher |
| `packages/i18n` | Spanish and English texts |
| `services/web` | Website API (Rust + Axum + PostgreSQL) |
| `brand.json` | Name, domain and contact: the only place they are written |

## Development
```sh
npm install
npm run dev        # website on http://localhost:5194
npm run check      # translations, brand, types and build
cargo build -p launcher-web
```
The API needs `services/web/.env` (see `.env.example`).

### Desktop app
```sh
npm run dev:app    # opens the app; the UI is served on http://localhost:5195
npm run check:app  # translations, brand, types and UI build
cargo test -p launcher-app
```
On Linux, Tauri's system libraries are required (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, among others).
The window does not use the system frame: the title bar and its buttons are part of the UI.
Every change to the app is compiled on Windows and Linux in GitHub Actions (`.github/workflows/app.yml`).

### `/admin` panel
Internal panel with its own sign-in (argon2 + 12-hour sessions), `VIEWER`, `ADMIN` and `SUPERADMIN` roles,
and Markdown documents read from `DOCS_ROOT`. Each folder may have a `_meta.json` with `title`,
`role` (minimum role), `order` and `files` (file order). Users are created from the panel (`SUPERADMIN` only)
or from the console; the temporary password is printed to standard output and must be changed at first sign-in:
```sh
launcher-web create-user <email> <VIEWER|ADMIN|SUPERADMIN>
launcher-web reset-password <email>
```
Tests: `cargo test` (rules) and `cargo test -- --ignored` (end to end against the test database in
`TEST_DATABASE_URL`, which must end in `_test`).

## License
[AGPL-3.0](LICENSE).

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.
