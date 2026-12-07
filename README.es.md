# Decatron Launcher

> Nombre provisional. El nombre vive solo en `brand.json`.

Launcher de código abierto para Minecraft: Java Edition, para Windows y Linux, hecho con Tauri y Rust.
Pensado para jugar en comunidad: instancias, mod loaders, mods y modpacks, varias cuentas Microsoft y
series que los streamers crean desde Decatron.

**Estado:** en desarrollo. Por ahora solo existe la web (https://launcher.decatron.net).

[English](README.md)

## Estructura del repo
| Ruta | Qué es |
|------|--------|
| `apps/landing` | Web (React + Vite) |
| `packages/ui` | Tokens de diseño compartidos por la web y el launcher |
| `packages/i18n` | Textos en español e inglés |
| `services/web` | API de la web (Rust + Axum + PostgreSQL) |
| `brand.json` | Nombre, dominio y contacto: el único lugar donde se escriben |

## Desarrollo
```sh
npm install
npm run dev        # web en http://localhost:5194
npm run check      # traducciones, marca, tipos y build
cargo build -p launcher-web
```
La API necesita `services/web/.env` (ver `.env.example`).

## Licencia
[AGPL-3.0](LICENSE).

No es un producto oficial de Minecraft. No está aprobado por Mojang ni Microsoft, ni asociado con ellos.
