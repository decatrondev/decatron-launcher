# Decatron Launcher

> Provisional name. The name lives only in `brand.json`.

An open-source launcher for Minecraft: Java Edition, for Windows and Linux, built with Tauri and Rust.
It is designed for playing in community: instances, mod loaders, mods and modpacks, multiple Microsoft
accounts, and series that streamers create from Decatron.

**Status:** in development. Only the website exists so far (https://launcher.decatron.net).

[Español](README.es.md)

## Repository layout
| Path | What it is |
|------|------------|
| `apps/landing` | Website (React + Vite) |
| `packages/ui` | Design tokens shared by the website and the launcher |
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

## License
[AGPL-3.0](LICENSE).

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.
