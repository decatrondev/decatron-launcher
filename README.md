# Decatron Launcher

> Provisional name. The name lives only in `brand.json`.

An open-source launcher for Minecraft: Java Edition, for Windows and Linux, built with Tauri and Rust.
It is designed for playing in community: instances, mod loaders, mods and modpacks, multiple Microsoft
accounts, and series that streamers create from Decatron.

**Status:** in development. The website (https://launcher.decatron.net) exists, and the app already creates
instances ([how they work](docs/app/instances.md)) and installs Minecraft versions and their Java from Mojang,
checking every file's fingerprint ([how it works](docs/app/versions.md)), plus the Fabric, Quilt, Forge and
NeoForge loaders ([loaders](docs/app/loaders.md)), mods from Modrinth ([mods](docs/app/mods.md)), resource packs and shaders ([details](docs/app/packs.md)), and imports Modrinth modpacks and MultiMC/Prism instances ([import](docs/app/import.md)). Modrinth modpacks can be updated keeping what is yours ([how](docs/app/update-modpacks.md)).
It also launches the game ([playing](docs/app/playing.md)) with one or more Microsoft accounts ([accounts](docs/app/accounts.md)), and lets you ask to join streamers' series and play on their server ([series](docs/app/series.md)).
[Updates](docs/app/updates.md) the [Windows installer](docs/app/installing.md) and the Linux Flatpak are done. Download it from the [download page](https://launcher.decatron.net/descargar).

[Español](README.es.md)

## Repository layout
| Path | What it is |
|------|------------|
| `apps/landing` | Website (React + Vite) |
| `apps/launcher` | Desktop app: React UI in `src/`, Tauri + Rust program in `src-tauri/` |
| `apps/setup` | Windows installer and uninstaller, with its own window |
| `packaging/flatpak` | Linux Flatpak (`build.sh`) |
| `crates/core` | Pure rules: Mojang files, per-system rules, libraries, Java and launch arguments (no network or disk) |
| `crates/meta` | Downloads from Mojang with fingerprint checks, retries and cancelling; install, repair and remove versions and Java |
| `crates/loaders` | Loaders: version lists, Fabric and Quilt profiles, and the official Forge and NeoForge installers (run without a window) |
| `crates/mods` | Mods from Modrinth: search, install with required dependencies, recognize files by fingerprint, update, turn on/off and remove |
| `crates/auth` | Microsoft accounts: sign-in with the browser or a code, Xbox and Minecraft, purchase check, and the session encrypted on the computer; and the optional Decatron account |
| `crates/release` | The launcher's version list: format, signature and verification |
| `crates/updater` | Updater: checked download, replacement, and going back if the new version doesn't open |
| `crates/import` | Import: Modrinth modpacks (`.mrpack`) and MultiMC/Prism instances, with checked paths, allowed servers and fingerprints |
| `crates/instances` | Instances on disk: create, rename, duplicate, delete to the trash and store their settings |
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
cargo test -p launcher-app -p launcher-core -p launcher-meta -p launcher-instances -p launcher-loaders -p launcher-mods -p launcher-import -p launcher-auth -p launcher-release -p launcher-updater -p launcher-setup
```
A separate test downloads a real version and its Java from Mojang (hundreds of MB), only when asked:
`LAUNCHER_REAL_DIR=/temp/folder cargo test -p launcher-meta --test real_mojang -- --ignored`.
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
