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
